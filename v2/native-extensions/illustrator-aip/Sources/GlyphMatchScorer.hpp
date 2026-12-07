#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace ct_aip {

/**
 * 8-bit 灰度字形位图（0 = 背景透明，>= 128 = 笔画前景）。
 */
struct GlyphBitmap {
    int width = 0;
    int height = 0;
    std::vector<std::uint8_t> pixels;

    bool valid() const {
        return width > 0 && height > 0 &&
               pixels.size() == static_cast<std::size_t>(width) * static_cast<std::size_t>(height);
    }
};

enum class ConfidenceLevel {
    High,
    Medium,
    Low,
};

struct CandidateGlyph {
    std::string font_id;
    std::string family;
    std::string style;
    bool requires_temp_activation = false;
    GlyphBitmap bitmap;
};

struct GlyphMatchResult {
    std::string font_id;
    std::string family;
    std::string style;
    bool requires_temp_activation = false;
    double score = 0.0;
    double iou = 0.0;
    double projection_similarity = 0.0;
    double edge_similarity = 0.0;
    double aspect_similarity = 0.0;
    double density_similarity = 0.0;
    ConfidenceLevel confidence = ConfidenceLevel::Low;
    bool ambiguous_top2 = false;
};

class GlyphMatchScorer {
public:
    static constexpr int kGridSize = 32;

    static std::vector<GlyphMatchResult> rank_candidates(
        const GlyphBitmap& outlined_glyph,
        const std::vector<CandidateGlyph>& candidates,
        std::size_t top_k = 5
    );
};

} // namespace ct_aip
