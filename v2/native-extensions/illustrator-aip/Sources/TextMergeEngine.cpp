#include "TextMergeEngine.hpp"

#include <algorithm>
#include <cmath>

namespace ct_aip {
namespace {

double effective_baseline(const TextFrameSnapshot& frame) {
    if (frame.baseline_y != 0.0 || (frame.top == 0.0 && frame.bottom == 0.0)) {
        return frame.baseline_y;
    }
    return frame.bottom;
}

double median_dimension(const std::vector<TextFrameSnapshot>& frames, bool use_width) {
    std::vector<double> vals;
    vals.reserve(frames.size());
    for (const auto& f : frames) {
        const double v = use_width ? f.width() : f.height();
        if (v > 0.1) {
            vals.push_back(v);
        }
    }
    if (vals.empty()) {
        return 14.0;
    }
    std::sort(vals.begin(), vals.end());
    return vals[vals.size() / 2];
}

bool needs_ascii_space_between(const std::string& left_text, const std::string& right_text) {
    if (left_text.empty() || right_text.empty()) {
        return false;
    }
    const unsigned char last_ch = static_cast<unsigned char>(left_text.back());
    const unsigned char first_ch = static_cast<unsigned char>(right_text.front());
    if (last_ch == ' ' || last_ch == '\t' || first_ch == ' ' || first_ch == '\t') {
        return false;
    }
    return last_ch < 128 && first_ch < 128;
}

void append_frame_with_styles(
    const TextFrameSnapshot* item,
    MergedTextResult& result
) {
    const std::size_t base_offset = result.merged_text.size();
    result.merged_text.append(item->text);
    result.source_frame_order.push_back(item->frame_id);

    if (item->style_runs.empty()) {
        StyleRun fallback;
        fallback.start_byte = base_offset;
        fallback.length_bytes = item->text.size();
        result.style_runs.push_back(std::move(fallback));
        return;
    }

    for (const auto& run : item->style_runs) {
        if (run.start_byte >= item->text.size()) {
            continue;
        }
        StyleRun shifted = run;
        shifted.start_byte = base_offset + run.start_byte;
        shifted.length_bytes = std::min(run.length_bytes, item->text.size() - run.start_byte);
        if (shifted.length_bytes > 0) {
            result.style_runs.push_back(std::move(shifted));
        }
    }
}

struct LogicalLine {
    double anchor_coord = 0.0;
    double rotation_deg = 0.0;
    double min_edge = 0.0;
    double max_edge = 0.0;
    std::vector<const TextFrameSnapshot*> items;
};

MergedTextResult merge_vertical_rtl(
    const std::vector<const TextFrameSnapshot*>& non_empty,
    const std::vector<TextFrameSnapshot>& all_frames,
    const MergeOptions& options
) {
    MergedTextResult result;
    const double ref_col_w = median_dimension(all_frames, true);
    const double col_tol = std::max(1.0, ref_col_w * options.line_tolerance_ratio);

    std::vector<const TextFrameSnapshot*> ordered = non_empty;
    std::sort(ordered.begin(), ordered.end(), [](const TextFrameSnapshot* a, const TextFrameSnapshot* b) {
        if (std::abs(a->center_x() - b->center_x()) > 1e-6) {
            return a->center_x() > b->center_x();
        }
        return a->top < b->top;
    });

    std::vector<LogicalLine> cols;
    for (const auto* frame : ordered) {
        const double cx = frame->center_x();
        bool placed = false;
        for (auto& col : cols) {
            if (std::abs(cx - col.anchor_coord) <= col_tol &&
                std::abs(frame->rotation_deg - col.rotation_deg) <= options.rotation_tolerance_deg) {
                const double n = static_cast<double>(col.items.size());
                col.anchor_coord = (col.anchor_coord * n + cx) / (n + 1.0);
                col.min_edge = std::min(col.min_edge, frame->left);
                col.max_edge = std::max(col.max_edge, frame->right);
                col.items.push_back(frame);
                placed = true;
                break;
            }
        }
        if (!placed) {
            LogicalLine created;
            created.anchor_coord = cx;
            created.rotation_deg = frame->rotation_deg;
            created.min_edge = frame->left;
            created.max_edge = frame->right;
            created.items.push_back(frame);
            cols.push_back(std::move(created));
        }
    }

    // Traditional vertical CJK columns read right-to-left
    std::sort(cols.begin(), cols.end(), [](const LogicalLine& a, const LogicalLine& b) {
        return a.anchor_coord > b.anchor_coord;
    });
    for (auto& col : cols) {
        std::sort(col.items.begin(), col.items.end(), [](const TextFrameSnapshot* a, const TextFrameSnapshot* b) {
            return a->top < b->top;
        });
    }

    result.logical_line_count = cols.size();
    for (std::size_t col_idx = 0; col_idx < cols.size(); ++col_idx) {
        const auto& col = cols[col_idx];
        if (col_idx > 0) {
            const auto& prev_col = cols[col_idx - 1];
            const double col_gap = prev_col.min_edge - col.max_edge;
            if (col_gap > ref_col_w * options.paragraph_gap_ratio) {
                result.merged_text.append("\n\n");
            } else {
                result.merged_text.push_back('\n');
            }
        }
        for (const auto* item : col.items) {
            append_frame_with_styles(item, result);
        }
    }
    return result;
}

} // namespace

MergedTextResult TextMergeEngine::merge(
    const std::vector<TextFrameSnapshot>& frames,
    const MergeOptions& options
) {
    MergedTextResult result;
    std::vector<const TextFrameSnapshot*> non_empty;
    non_empty.reserve(frames.size());
    for (const auto& f : frames) {
        if (!f.text.empty()) {
            non_empty.push_back(&f);
        }
    }
    if (non_empty.empty()) {
        return result;
    }

    if (options.direction == WritingDirection::VerticalRTL) {
        return merge_vertical_rtl(non_empty, frames, options);
    }

    const double ref_height = median_dimension(frames, false);
    const double line_tol = std::max(1.0, ref_height * options.line_tolerance_ratio);

    std::sort(non_empty.begin(), non_empty.end(), [](const TextFrameSnapshot* a, const TextFrameSnapshot* b) {
        const double ay = effective_baseline(*a);
        const double by = effective_baseline(*b);
        if (std::abs(ay - by) > 1e-6) {
            return ay < by;
        }
        return a->left < b->left;
    });

    std::vector<LogicalLine> lines;
    for (const auto* frame : non_empty) {
        const double y = effective_baseline(*frame);
        bool placed = false;
        for (auto& line : lines) {
            if (std::abs(y - line.anchor_coord) <= line_tol &&
                std::abs(frame->rotation_deg - line.rotation_deg) <= options.rotation_tolerance_deg) {
                const double n = static_cast<double>(line.items.size());
                line.anchor_coord = (line.anchor_coord * n + y) / (n + 1.0);
                line.min_edge = std::min(line.min_edge, frame->top);
                line.max_edge = std::max(line.max_edge, frame->bottom);
                line.items.push_back(frame);
                placed = true;
                break;
            }
        }
        if (!placed) {
            LogicalLine created;
            created.anchor_coord = y;
            created.rotation_deg = frame->rotation_deg;
            created.min_edge = frame->top;
            created.max_edge = frame->bottom;
            created.items.push_back(frame);
            lines.push_back(std::move(created));
        }
    }

    std::sort(lines.begin(), lines.end(), [](const LogicalLine& a, const LogicalLine& b) {
        return a.anchor_coord < b.anchor_coord;
    });

    for (auto& line : lines) {
        std::sort(line.items.begin(), line.items.end(), [](const TextFrameSnapshot* a, const TextFrameSnapshot* b) {
            return a->left < b->left;
        });
    }

    result.logical_line_count = lines.size();

    for (std::size_t line_idx = 0; line_idx < lines.size(); ++line_idx) {
        const auto& line = lines[line_idx];
        if (line_idx > 0) {
            const auto& prev_line = lines[line_idx - 1];
            const double vertical_gap = line.min_edge - prev_line.max_edge;
            if (vertical_gap > ref_height * options.paragraph_gap_ratio) {
                result.merged_text.append("\n\n");
            } else {
                result.merged_text.push_back('\n');
            }
        }

        for (std::size_t item_idx = 0; item_idx < line.items.size(); ++item_idx) {
            const auto* item = line.items[item_idx];
            if (item_idx > 0) {
                const auto* prev = line.items[item_idx - 1];
                const double horizontal_gap = item->left - prev->right;
                const double approx_char_w = std::max(2.0, ref_height * 0.55);
                if (horizontal_gap > approx_char_w * options.space_gap_ratio &&
                    needs_ascii_space_between(prev->text, item->text)) {
                    result.merged_text.push_back(' ');
                }
            }
            append_frame_with_styles(item, result);
        }
    }

    return result;
}

} // namespace ct_aip
