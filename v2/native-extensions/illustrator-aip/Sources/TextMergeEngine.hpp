#pragma once

#include <cstddef>
#include <string>
#include <vector>

namespace ct_aip {

enum class WritingDirection {
    HorizontalLTR,
    VerticalRTL,
};

struct StyleRun {
    std::size_t start_byte = 0;
    std::size_t length_bytes = 0;
    std::string font_family;
    std::string font_style;
    double font_size_pt = 12.0;
    std::string fill_hex = "#000000";
};

/**
 * 表示 Illustrator 文档中一个可编辑文本框的几何与样式快照。
 * 坐标约定：使用视觉屏幕坐标系（top < bottom，从上到下递增；left < right，从左到右递增）。
 * 宿主桥接层在从 Illustrator（Y 轴向上）采集时需将 Y 坐标取反归一化到此约定。
 */
struct TextFrameSnapshot {
    std::string frame_id;
    double left = 0.0;
    double top = 0.0;
    double right = 0.0;
    double bottom = 0.0;
    double baseline_y = 0.0;
    double rotation_deg = 0.0;
    std::string text;
    std::vector<StyleRun> style_runs;

    double width() const { return right > left ? (right - left) : 0.0; }
    double height() const { return bottom > top ? (bottom - top) : 0.0; }
    double center_x() const { return 0.5 * (left + right); }
};

struct MergeOptions {
    WritingDirection direction = WritingDirection::HorizontalLTR;
    // 判定同一逻辑行/列的最大基线差或列中心差与中位字高的比值
    double line_tolerance_ratio = 0.45;
    // 同行相邻文本框水平间隙大于「估算字符宽 × 该阈值」时插入空格
    double space_gap_ratio = 0.28;
    // 相邻逻辑行/列垂直或列间距大于「中位字高 × 该阈值」时插入空行分段
    double paragraph_gap_ratio = 1.65;
    // 旋转角偏差超过该阈值（度）时强制拆分为不同行
    double rotation_tolerance_deg = 12.0;
};

struct MergedTextResult {
    std::string merged_text;
    std::vector<StyleRun> style_runs;
    std::vector<std::string> source_frame_order;
    std::size_t logical_line_count = 0;
};

class TextMergeEngine {
public:
    static MergedTextResult merge(
        const std::vector<TextFrameSnapshot>& frames,
        const MergeOptions& options = MergeOptions{}
    );
};

} // namespace ct_aip
