#pragma once

#include "GlyphMatchScorer.hpp"

#include <cstdint>
#include <string>
#include <vector>

namespace ct_aip {

struct Point2D {
    double x = 0.0;
    double y = 0.0;
};

struct CubicSegment {
    Point2D p0;
    Point2D c1;
    Point2D c2;
    Point2D p3;
};

struct VectorSubpath {
    std::vector<CubicSegment> segments;
    bool closed = true;
};

struct BoundingBox {
    double min_x = 0.0;
    double min_y = 0.0;
    double max_x = 0.0;
    double max_y = 0.0;
    bool valid = false;

    double width() const { return valid && max_x > min_x ? (max_x - min_x) : 0.0; }
    double height() const { return valid && max_y > min_y ? (max_y - min_y) : 0.0; }
    double center_x() const { return 0.5 * (min_x + max_x); }
    double center_y() const { return 0.5 * (min_y + max_y); }
};

struct OutlinedShape {
    std::string art_id;
    std::vector<VectorSubpath> subpaths;
    std::string fill_hex = "#000000";
};

enum class ClusterReadingDirection {
    HorizontalLTR,
    VerticalRTL,
};

struct GlyphCell {
    BoundingBox bounds;
    std::vector<std::string> art_ids;
    std::vector<OutlinedShape> shapes;
};

struct ClusterOptions {
    ClusterReadingDirection direction = ClusterReadingDirection::HorizontalLTR;
    /// 同一字形内分离笔画（如汉字偏旁或 i/j 上点）允许合并的最大间距占估算字高比例
    double intra_glyph_gap_ratio = 0.22;
    /// 同一逻辑行/列的最大正交中心偏差占估算字高比例
    double line_align_ratio = 0.55;
};

class VectorGlyphRasterizer {
public:
    static BoundingBox compute_bounds(const std::vector<OutlinedShape>& shapes);

    /// 直接从矢量贝塞尔轮廓扫描线偶奇填充栅格化为 8-bit 灰度位图（免受画布缩放 DPI 损失）。
    static GlyphBitmap rasterize(
        const std::vector<OutlinedShape>& shapes,
        int target_size = 64,
        int padding = 4
    );
};

class OutlineClusterer {
public:
    /// 将多个独立矢量轮廓（如汉字多偏旁、带点字母 i/j）聚类为按阅读顺序排列的单字单元。
    static std::vector<GlyphCell> cluster(
        const std::vector<OutlinedShape>& shapes,
        const ClusterOptions& options = ClusterOptions{}
    );
};

} // namespace ct_aip
