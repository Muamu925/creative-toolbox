#include "GlyphMatchScorer.hpp"

#include <algorithm>
#include <array>
#include <cmath>

namespace ct_aip {
namespace {

constexpr std::uint8_t kInkThreshold = 128;
constexpr int kG = GlyphMatchScorer::kGridSize;

struct NormalizedGlyph {
    bool empty = true;
    double aspect_ratio = 1.0;
    double fill_density = 0.0;
    std::array<std::uint8_t, kG * kG> grid{};
    std::array<std::uint8_t, kG * kG> edge{};
    std::array<double, kG> row_proj{};
    std::array<double, kG> col_proj{};
};

NormalizedGlyph normalize_glyph(const GlyphBitmap& bmp) {
    NormalizedGlyph out;
    if (!bmp.valid()) {
        return out;
    }

    int min_x = bmp.width;
    int min_y = bmp.height;
    int max_x = -1;
    int max_y = -1;

    for (int y = 0; y < bmp.height; ++y) {
        for (int x = 0; x < bmp.width; ++x) {
            const std::uint8_t v = bmp.pixels[static_cast<std::size_t>(y * bmp.width + x)];
            if (v >= kInkThreshold) {
                min_x = std::min(min_x, x);
                min_y = std::min(min_y, y);
                max_x = std::max(max_x, x);
                max_y = std::max(max_y, y);
            }
        }
    }

    if (max_x < min_x || max_y < min_y) {
        return out;
    }

    const int crop_w = max_x - min_x + 1;
    const int crop_h = max_y - min_y + 1;
    out.empty = false;
    out.aspect_ratio = static_cast<double>(crop_w) / static_cast<double>(crop_h);

    int filled = 0;
    for (int gy = 0; gy < kG; ++gy) {
        const double src_yf = (static_cast<double>(gy) + 0.5) * static_cast<double>(crop_h) / static_cast<double>(kG);
        const int src_y = std::clamp(min_y + static_cast<int>(src_yf), min_y, max_y);
        for (int gx = 0; gx < kG; ++gx) {
            const double src_xf = (static_cast<double>(gx) + 0.5) * static_cast<double>(crop_w) / static_cast<double>(kG);
            const int src_x = std::clamp(min_x + static_cast<int>(src_xf), min_x, max_x);
            const std::uint8_t v = bmp.pixels[static_cast<std::size_t>(src_y * bmp.width + src_x)];
            const std::uint8_t on = v >= kInkThreshold ? 1 : 0;
            out.grid[static_cast<std::size_t>(gy * kG + gx)] = on;
            if (on != 0) {
                ++filled;
                out.row_proj[static_cast<std::size_t>(gy)] += 1.0;
                out.col_proj[static_cast<std::size_t>(gx)] += 1.0;
            }
        }
    }

    // Extract 1px foreground contour for Chamfer edge similarity
    for (int gy = 0; gy < kG; ++gy) {
        for (int gx = 0; gx < kG; ++gx) {
            if (out.grid[static_cast<std::size_t>(gy * kG + gx)] == 0) {
                continue;
            }
            const bool left_bg = (gx == 0) || (out.grid[static_cast<std::size_t>(gy * kG + (gx - 1))] == 0);
            const bool right_bg = (gx + 1 == kG) || (out.grid[static_cast<std::size_t>(gy * kG + (gx + 1))] == 0);
            const bool up_bg = (gy == 0) || (out.grid[static_cast<std::size_t>((gy - 1) * kG + gx)] == 0);
            const bool down_bg = (gy + 1 == kG) || (out.grid[static_cast<std::size_t>((gy + 1) * kG + gx)] == 0);
            if (left_bg || right_bg || up_bg || down_bg) {
                out.edge[static_cast<std::size_t>(gy * kG + gx)] = 1;
            }
        }
    }

    out.fill_density = static_cast<double>(filled) / static_cast<double>(kG * kG);
    return out;
}

double compute_aspect_similarity(double a, double b) {
    if (a <= 0.0 || b <= 0.0) {
        return 0.0;
    }
    return std::clamp(std::min(a, b) / std::max(a, b), 0.0, 1.0);
}

double cosine_similarity(const std::array<double, kG>& a, const std::array<double, kG>& b) {
    double dot = 0.0;
    double na = 0.0;
    double nb = 0.0;
    for (std::size_t i = 0; i < kG; ++i) {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    if (na <= 1e-12 || nb <= 1e-12) {
        return 0.0;
    }
    return std::clamp(dot / (std::sqrt(na) * std::sqrt(nb)), 0.0, 1.0);
}

double compute_edge_similarity(
    const std::array<std::uint8_t, kG * kG>& edge_a,
    const std::array<std::uint8_t, kG * kG>& edge_b
) {
    auto directed_match = [](const std::array<std::uint8_t, kG * kG>& src,
                             const std::array<std::uint8_t, kG * kG>& dst) -> double {
        int total = 0;
        double acc = 0.0;
        for (int y = 0; y < kG; ++y) {
            for (int x = 0; x < kG; ++x) {
                if (src[static_cast<std::size_t>(y * kG + x)] == 0) {
                    continue;
                }
                ++total;
                int best_d = 4;
                for (int dy = -2; dy <= 2 && best_d > 0; ++dy) {
                    const int ny = y + dy;
                    if (ny < 0 || ny >= kG) continue;
                    for (int dx = -2; dx <= 2; ++dx) {
                        const int nx = x + dx;
                        if (nx < 0 || nx >= kG) continue;
                        if (dst[static_cast<std::size_t>(ny * kG + nx)] != 0) {
                            best_d = std::min(best_d, std::abs(dx) + std::abs(dy));
                        }
                    }
                }
                acc += std::max(0.0, 1.0 - static_cast<double>(best_d) / 4.0);
            }
        }
        return total > 0 ? (acc / static_cast<double>(total)) : 0.0;
    };

    return 0.5 * (directed_match(edge_a, edge_b) + directed_match(edge_b, edge_a));
}

ConfidenceLevel classify_confidence(double score) {
    if (score >= 0.85) return ConfidenceLevel::High;
    if (score >= 0.68) return ConfidenceLevel::Medium;
    return ConfidenceLevel::Low;
}

} // namespace

std::vector<GlyphMatchResult> GlyphMatchScorer::rank_candidates(
    const GlyphBitmap& outlined_glyph,
    const std::vector<CandidateGlyph>& candidates,
    std::size_t top_k
) {
    std::vector<GlyphMatchResult> ranked;
    const NormalizedGlyph target = normalize_glyph(outlined_glyph);
    if (target.empty || candidates.empty() || top_k == 0) {
        return ranked;
    }

    ranked.reserve(candidates.size());
    for (const auto& cand : candidates) {
        const NormalizedGlyph norm = normalize_glyph(cand.bitmap);
        if (norm.empty) {
            continue;
        }

        int intersection = 0;
        int union_count = 0;
        for (std::size_t i = 0; i < target.grid.size(); ++i) {
            const bool a = target.grid[i] != 0;
            const bool b = norm.grid[i] != 0;
            if (a && b) {
                ++intersection;
            }
            if (a || b) {
                ++union_count;
            }
        }

        const double iou = union_count > 0
            ? static_cast<double>(intersection) / static_cast<double>(union_count)
            : 0.0;
        const double proj_sim = 0.5 * (
            cosine_similarity(target.row_proj, norm.row_proj) +
            cosine_similarity(target.col_proj, norm.col_proj)
        );
        const double edge_sim = compute_edge_similarity(target.edge, norm.edge);
        const double aspect_sim = compute_aspect_similarity(target.aspect_ratio, norm.aspect_ratio);
        const double density_sim = std::clamp(1.0 - std::abs(target.fill_density - norm.fill_density), 0.0, 1.0);

        // 五维融合评分：轮廓 IoU + 行列投影结构 + 1px 轮廓边缘倒角 + 宽高比 + 笔画粗细密度
        const double score =
            0.42 * iou +
            0.24 * proj_sim +
            0.16 * edge_sim +
            0.10 * aspect_sim +
            0.08 * density_sim;

        GlyphMatchResult item;
        item.font_id = cand.font_id;
        item.family = cand.family;
        item.style = cand.style;
        item.requires_temp_activation = cand.requires_temp_activation;
        item.score = score;
        item.iou = iou;
        item.projection_similarity = proj_sim;
        item.edge_similarity = edge_sim;
        item.aspect_similarity = aspect_sim;
        item.density_similarity = density_sim;
        item.confidence = classify_confidence(score);
        ranked.push_back(std::move(item));
    }

    std::sort(ranked.begin(), ranked.end(), [](const GlyphMatchResult& a, const GlyphMatchResult& b) {
        if (std::abs(a.score - b.score) > 1e-9) {
            return a.score > b.score;
        }
        return a.font_id < b.font_id;
    });

    if (ranked.size() >= 2 && (ranked[0].score - ranked[1].score) < 0.06) {
        ranked[0].ambiguous_top2 = true;
        ranked[1].ambiguous_top2 = true;
    }

    if (ranked.size() > top_k) {
        ranked.resize(top_k);
    }
    return ranked;
}

} // namespace ct_aip
