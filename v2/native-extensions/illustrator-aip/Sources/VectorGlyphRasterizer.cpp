#include "VectorGlyphRasterizer.hpp"

#include <algorithm>
#include <cmath>
#include <limits>

namespace ct_aip {
namespace {

constexpr int kBezierSteps = 12;

Point2D eval_cubic(const CubicSegment& seg, double t) {
    const double u = 1.0 - t;
    const double uu = u * u;
    const double uuu = uu * u;
    const double tt = t * t;
    const double ttt = tt * t;
    return Point2D{
        uuu * seg.p0.x + 3.0 * uu * t * seg.c1.x + 3.0 * u * tt * seg.c2.x + ttt * seg.p3.x,
        uuu * seg.p0.y + 3.0 * uu * t * seg.c1.y + 3.0 * u * tt * seg.c2.y + ttt * seg.p3.y
    };
}

std::vector<Point2D> flatten_subpath(const VectorSubpath& subpath) {
    std::vector<Point2D> pts;
    if (subpath.segments.empty()) {
        return pts;
    }
    pts.reserve(subpath.segments.size() * kBezierSteps + 2);
    for (std::size_t i = 0; i < subpath.segments.size(); ++i) {
        const auto& seg = subpath.segments[i];
        const int start_step = (i == 0) ? 0 : 1;
        for (int s = start_step; s <= kBezierSteps; ++s) {
            const double t = static_cast<double>(s) / static_cast<double>(kBezierSteps);
            pts.push_back(eval_cubic(seg, t));
        }
    }
    if (subpath.closed && pts.size() >= 2) {
        const auto& first = pts.front();
        const auto& last = pts.back();
        if (std::hypot(first.x - last.x, first.y - last.y) > 1e-6) {
            pts.push_back(first);
        }
    }
    return pts;
}

BoundingBox merge_boxes(const BoundingBox& a, const BoundingBox& b) {
    if (!a.valid) return b;
    if (!b.valid) return a;
    return BoundingBox{
        std::min(a.min_x, b.min_x),
        std::min(a.min_y, b.min_y),
        std::max(a.max_x, b.max_x),
        std::max(a.max_y, b.max_y),
        true
    };
}

BoundingBox shape_bounds(const OutlinedShape& shape) {
    BoundingBox box;
    double min_x = std::numeric_limits<double>::max();
    double min_y = std::numeric_limits<double>::max();
    double max_x = std::numeric_limits<double>::lowest();
    double max_y = std::numeric_limits<double>::lowest();
    bool any = false;

    for (const auto& sp : shape.subpaths) {
        const auto pts = flatten_subpath(sp);
        for (const auto& p : pts) {
            min_x = std::min(min_x, p.x);
            min_y = std::min(min_y, p.y);
            max_x = std::max(max_x, p.x);
            max_y = std::max(max_y, p.y);
            any = true;
        }
    }
    if (any) {
        box = BoundingBox{min_x, min_y, max_x, max_y, true};
    }
    return box;
}

bool boxes_should_merge(
    const BoundingBox& a,
    const BoundingBox& b,
    double est_glyph_size,
    double gap_ratio
) {
    if (!a.valid || !b.valid) {
        return false;
    }

    // 1. Complete containment or intersection (e.g., inner counter of 回/口)
    const double overlap_x = std::min(a.max_x, b.max_x) - std::max(a.min_x, b.min_x);
    const double overlap_y = std::min(a.max_y, b.max_y) - std::max(a.min_y, b.min_y);
    if (overlap_x >= -1e-6 && overlap_y >= -1e-6) {
        return true;
    }

    const BoundingBox combined = merge_boxes(a, b);
    const double max_cell_extent = est_glyph_size * 1.25;
    if (combined.width() > max_cell_extent || combined.height() > max_cell_extent) {
        return false;
    }

    const double gap_x = std::max(0.0, -overlap_x);
    const double gap_y = std::max(0.0, -overlap_y);
    const double max_gap = std::max(1.0, est_glyph_size * gap_ratio);

    // 2. Vertically stacked components sharing horizontal span (e.g., 'i'/'j' dot, 三, 上下结构汉字)
    if (overlap_x > 0.0 && gap_y <= max_gap) {
        return true;
    }

    // 3. Horizontally adjacent narrow radicals sharing vertical span (e.g., 左右结构汉字 林/明)
    const double min_h = std::max(1e-6, std::min(a.height(), b.height()));
    if (overlap_y >= min_h * 0.45 && gap_x <= max_gap) {
        return true;
    }

    return false;
}

} // namespace

BoundingBox VectorGlyphRasterizer::compute_bounds(const std::vector<OutlinedShape>& shapes) {
    BoundingBox total;
    for (const auto& shape : shapes) {
        total = merge_boxes(total, shape_bounds(shape));
    }
    return total;
}

GlyphBitmap VectorGlyphRasterizer::rasterize(
    const std::vector<OutlinedShape>& shapes,
    int target_size,
    int padding
) {
    GlyphBitmap bmp;
    if (shapes.empty() || target_size <= 2 * padding + 2) {
        return bmp;
    }

    const BoundingBox bounds = compute_bounds(shapes);
    if (!bounds.valid || bounds.width() < 1e-6 || bounds.height() < 1e-6) {
        return bmp;
    }

    bmp.width = target_size;
    bmp.height = target_size;
    bmp.pixels.assign(static_cast<std::size_t>(target_size * target_size), 0);

    const double draw_span = static_cast<double>(target_size - 2 * padding);
    const double scale = draw_span / std::max(bounds.width(), bounds.height());
    const double offset_x = padding + 0.5 * (draw_span - bounds.width() * scale);
    const double offset_y = padding + 0.5 * (draw_span - bounds.height() * scale);

    struct Edge {
        double x0 = 0.0;
        double y0 = 0.0;
        double x1 = 0.0;
        double y1 = 0.0;
    };

    std::vector<Edge> edges;
    for (const auto& shape : shapes) {
        for (const auto& sp : shape.subpaths) {
            const auto pts = flatten_subpath(sp);
            if (pts.size() < 2) {
                continue;
            }
            for (std::size_t i = 0; i + 1 < pts.size(); ++i) {
                const double x0 = (pts[i].x - bounds.min_x) * scale + offset_x;
                const double y0 = (pts[i].y - bounds.min_y) * scale + offset_y;
                const double x1 = (pts[i + 1].x - bounds.min_x) * scale + offset_x;
                const double y1 = (pts[i + 1].y - bounds.min_y) * scale + offset_y;
                if (std::abs(y1 - y0) > 1e-9) {
                    edges.push_back(Edge{x0, y0, x1, y1});
                }
            }
        }
    }

    if (edges.empty()) {
        return bmp;
    }

    std::vector<double> intersections;
    for (int py = 0; py < target_size; ++py) {
        const double scan_y = static_cast<double>(py) + 0.5;
        intersections.clear();
        for (const auto& e : edges) {
            const bool crosses = (e.y0 <= scan_y && e.y1 > scan_y) || (e.y1 <= scan_y && e.y0 > scan_y);
            if (!crosses) {
                continue;
            }
            const double t = (scan_y - e.y0) / (e.y1 - e.y0);
            intersections.push_back(e.x0 + t * (e.x1 - e.x0));
        }
        std::sort(intersections.begin(), intersections.end());
        for (std::size_t i = 0; i + 1 < intersections.size(); i += 2) {
            const int x_start = std::clamp(static_cast<int>(std::floor(intersections[i])), 0, target_size - 1);
            const int x_end = std::clamp(static_cast<int>(std::ceil(intersections[i + 1])), 0, target_size - 1);
            for (int px = x_start; px <= x_end; ++px) {
                const double sample_x = static_cast<double>(px) + 0.5;
                if (sample_x >= intersections[i] && sample_x <= intersections[i + 1]) {
                    bmp.pixels[static_cast<std::size_t>(py * target_size + px)] = 255;
                }
            }
        }
    }

    return bmp;
}

std::vector<GlyphCell> OutlineClusterer::cluster(
    const std::vector<OutlinedShape>& shapes,
    const ClusterOptions& options
) {
    struct RawItem {
        OutlinedShape shape;
        BoundingBox box;
    };
    std::vector<RawItem> items;
    items.reserve(shapes.size());
    std::vector<double> extents;

    for (const auto& s : shapes) {
        const BoundingBox b = shape_bounds(s);
        if (!b.valid) {
            continue;
        }
        extents.push_back(std::max(b.width(), b.height()));
        items.push_back(RawItem{s, b});
    }
    if (items.empty()) {
        return {};
    }

    std::sort(extents.begin(), extents.end());
    // Use upper-quartile extent as estimated full character size so tiny dots/strokes don't shrink it
    const double est_glyph_size = std::max(4.0, extents[(extents.size() * 3) / 4]);

    // Union-Find clustering
    std::vector<std::size_t> parent(items.size());
    for (std::size_t i = 0; i < items.size(); ++i) {
        parent[i] = i;
    }
    auto find_root = [&](std::size_t idx) {
        while (parent[idx] != idx) {
            parent[idx] = parent[parent[idx]];
            idx = parent[idx];
        }
        return idx;
    };

    // Iteratively merge until fixed point (handles 3+ stroke CJK characters like 三 or 川)
    bool changed = true;
    int guard_iters = 0;
    while (changed && guard_iters < 8) {
        changed = false;
        ++guard_iters;

        std::vector<BoundingBox> group_box(items.size());
        for (std::size_t i = 0; i < items.size(); ++i) {
            const std::size_t r = find_root(i);
            group_box[r] = merge_boxes(group_box[r], items[i].box);
        }

        for (std::size_t i = 0; i < items.size(); ++i) {
            for (std::size_t j = i + 1; j < items.size(); ++j) {
                const std::size_t ri = find_root(i);
                const std::size_t rj = find_root(j);
                if (ri == rj) {
                    continue;
                }
                if (boxes_should_merge(group_box[ri], group_box[rj], est_glyph_size, options.intra_glyph_gap_ratio)) {
                    parent[rj] = ri;
                    group_box[ri] = merge_boxes(group_box[ri], group_box[rj]);
                    changed = true;
                }
            }
        }
    }

    std::vector<std::size_t> root_to_cell(items.size(), static_cast<std::size_t>(-1));
    std::vector<GlyphCell> cells;
    for (std::size_t i = 0; i < items.size(); ++i) {
        const std::size_t r = find_root(i);
        if (root_to_cell[r] == static_cast<std::size_t>(-1)) {
            root_to_cell[r] = cells.size();
            cells.push_back(GlyphCell{});
        }
        auto& cell = cells[root_to_cell[r]];
        cell.bounds = merge_boxes(cell.bounds, items[i].box);
        cell.art_ids.push_back(items[i].shape.art_id);
        cell.shapes.push_back(items[i].shape);
    }

    const double line_tol = std::max(2.0, est_glyph_size * options.line_align_ratio);
    if (options.direction == ClusterReadingDirection::HorizontalLTR) {
        std::sort(cells.begin(), cells.end(), [line_tol](const GlyphCell& a, const GlyphCell& b) {
            if (std::abs(a.bounds.center_y() - b.bounds.center_y()) > line_tol) {
                return a.bounds.center_y() < b.bounds.center_y();
            }
            return a.bounds.min_x < b.bounds.min_x;
        });
    } else {
        // Traditional vertical CJK: columns right-to-left, glyphs top-to-bottom within each column
        std::sort(cells.begin(), cells.end(), [line_tol](const GlyphCell& a, const GlyphCell& b) {
            if (std::abs(a.bounds.center_x() - b.bounds.center_x()) > line_tol) {
                return a.bounds.center_x() > b.bounds.center_x();
            }
            return a.bounds.min_y < b.bounds.min_y;
        });
    }

    return cells;
}

} // namespace ct_aip
