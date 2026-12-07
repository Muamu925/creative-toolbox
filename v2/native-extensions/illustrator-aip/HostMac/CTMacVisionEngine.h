#pragma once

#include "../Sources/FontShelfBridge.hpp"
#include "../Sources/GlyphMatchScorer.hpp"
#include "../Sources/VectorGlyphRasterizer.hpp"

#include <string>
#include <vector>

namespace ct_aip {

struct VisionOcrResult {
    bool ok = false;
    std::string text;
    double confidence = 0.0;
    std::vector<std::string> lines;
    std::string error;
};

struct MatchedFontCandidate {
    std::string font_id;
    std::string family;
    std::string style;
    std::string postscript_name;
    std::string file_path;
    bool requires_temp_activation = false;
    double score = 0.0;
    double iou = 0.0;
    double projection_similarity = 0.0;
    double edge_similarity = 0.0;
    ConfidenceLevel confidence = ConfidenceLevel::Low;
    bool ambiguous_top2 = false;
};

struct FontMatchSummary {
    std::vector<MatchedFontCandidate> candidates;
    double estimated_font_size_pt = 12.0;
    std::size_t evaluated_fonts = 0;
};

class MacVisionFontEngine {
public:
    /// 将矢量贝塞尔轮廓直接渲染为高对比度 CoreGraphics 位图，并调用 macOS 原生 Vision 框架离线识别中英文文本。
    static VisionOcrResult recognize_outlines(const std::vector<OutlinedShape>& shapes);

    /// 使用 CoreText 渲染候选字体字形（同时支持系统字体与字体架中未安装的本地字体文件），
    /// 并调用 GlyphMatchScorer v2 五维指纹进行排序与字号反推。
    static FontMatchSummary match_fonts(
        const std::vector<GlyphCell>& cells,
        const std::string& recognized_utf8,
        const BridgedFontIndex& bridged_index,
        std::size_t top_k = 5
    );
};

} // namespace ct_aip
