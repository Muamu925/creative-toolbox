#include "../Sources/FontShelfBridge.hpp"
#include "../Sources/GlyphMatchScorer.hpp"
#include "../Sources/HostContracts.hpp"
#include "../Sources/TextMergeEngine.hpp"
#include "../Sources/VectorGlyphRasterizer.hpp"

#include "../HostMac/AutosaveBridge.hpp"
#include <cassert>
#include <filesystem>
#include <fstream>
#include <cstdlib>
#include <unistd.h>
#include <cmath>
#include <iostream>
#include <vector>

using namespace ct_aip;

namespace {

VectorSubpath make_rect_subpath(double x0, double y0, double x1, double y1) {
    VectorSubpath sp;
    sp.closed = true;
    auto line = [](Point2D a, Point2D b) {
        return CubicSegment{
            a,
            Point2D{a.x + (b.x - a.x) / 3.0, a.y + (b.y - a.y) / 3.0},
            Point2D{a.x + 2.0 * (b.x - a.x) / 3.0, a.y + 2.0 * (b.y - a.y) / 3.0},
            b,
        };
    };
    sp.segments.push_back(line({x0, y0}, {x1, y0}));
    sp.segments.push_back(line({x1, y0}, {x1, y1}));
    sp.segments.push_back(line({x1, y1}, {x0, y1}));
    sp.segments.push_back(line({x0, y1}, {x0, y0}));
    return sp;
}

GlyphBitmap make_letter_h(int size, int pad, int stroke) {
    GlyphBitmap bmp;
    bmp.width = size;
    bmp.height = size;
    bmp.pixels.assign(static_cast<std::size_t>(size * size), 0);

    const int x0 = pad;
    const int x1 = size - pad - stroke;
    const int y0 = pad;
    const int y1 = size - pad;
    const int mid_y = size / 2 - stroke / 2;

    for (int y = y0; y < y1; ++y) {
        for (int x = x0; x < x0 + stroke; ++x) {
            bmp.pixels[static_cast<std::size_t>(y * size + x)] = 255;
        }
        for (int x = x1; x < x1 + stroke; ++x) {
            bmp.pixels[static_cast<std::size_t>(y * size + x)] = 255;
        }
    }
    for (int y = mid_y; y < mid_y + stroke; ++y) {
        for (int x = x0; x < x1 + stroke; ++x) {
            bmp.pixels[static_cast<std::size_t>(y * size + x)] = 255;
        }
    }
    return bmp;
}

GlyphBitmap make_letter_o(int size, int pad, int stroke) {
    GlyphBitmap bmp;
    bmp.width = size;
    bmp.height = size;
    bmp.pixels.assign(static_cast<std::size_t>(size * size), 0);

    const int x0 = pad;
    const int x1 = size - pad;
    const int y0 = pad;
    const int y1 = size - pad;

    for (int y = y0; y < y1; ++y) {
        for (int x = x0; x < x1; ++x) {
            const bool border = (x < x0 + stroke) || (x >= x1 - stroke) ||
                                (y < y0 + stroke) || (y >= y1 - stroke);
            if (border) {
                bmp.pixels[static_cast<std::size_t>(y * size + x)] = 255;
            }
        }
    }
    return bmp;
}

void test_merge_single_line_and_multiline_with_styles() {
    TextFrameSnapshot f1;
    f1.frame_id = "f-right";
    f1.left = 80.0;
    f1.top = 10.0;
    f1.right = 140.0;
    f1.bottom = 30.0;
    f1.baseline_y = 26.0;
    f1.text = "World";
    f1.style_runs.push_back(StyleRun{0, 5, "Helvetica", "Bold", 18.0, "#245CDB"});

    TextFrameSnapshot f2;
    f2.frame_id = "f-left";
    f2.left = 10.0;
    f2.top = 11.0;
    f2.right = 68.0;
    f2.bottom = 31.0;
    f2.baseline_y = 27.0;
    f2.text = "Hello";
    f2.style_runs.push_back(StyleRun{0, 5, "Helvetica", "Regular", 18.0, "#1A202C"});

    TextFrameSnapshot f3;
    f3.frame_id = "f-line2";
    f3.left = 10.0;
    f3.top = 42.0;
    f3.right = 120.0;
    f3.bottom = 62.0;
    f3.baseline_y = 58.0;
    f3.text = "第二行中文";
    f3.style_runs.push_back(StyleRun{0, f3.text.size(), "PingFang SC", "Medium", 18.0, "#1A202C"});

    const MergedTextResult merged = TextMergeEngine::merge({f3, f1, f2});
    assert(merged.logical_line_count == 2);
    assert(merged.merged_text == "Hello World\n第二行中文");
    assert(merged.source_frame_order.size() == 3);
    assert(merged.source_frame_order[0] == "f-left");
    assert(merged.source_frame_order[1] == "f-right");
    assert(merged.source_frame_order[2] == "f-line2");
    assert(merged.style_runs.size() == 3);
    assert(merged.style_runs[0].font_style == "Regular");
    assert(merged.style_runs[1].font_style == "Bold");
    assert(merged.style_runs[2].font_family == "PingFang SC");
}

void test_merge_paragraph_gap_vertical_rtl_and_rotation() {
    const MergedTextResult empty = TextMergeEngine::merge({});
    assert(empty.merged_text.empty());
    assert(empty.logical_line_count == 0);

    TextFrameSnapshot p1{"p1", 0, 0, 100, 20, 16, 0, "第一段", {}};
    TextFrameSnapshot p2{"p2", 0, 70, 100, 90, 86, 0, "第二段", {}};
    const MergedTextResult merged = TextMergeEngine::merge({p2, p1});
    assert(merged.merged_text == "第一段\n\n第二段");

    // 竖排古籍/海报右起列合并测试
    TextFrameSnapshot v_col1_top{"c1-1", 100, 10, 120, 30, 30, 0, "山", {}};
    TextFrameSnapshot v_col1_bot{"c1-2", 100, 34, 120, 54, 54, 0, "水", {}};
    TextFrameSnapshot v_col2_top{"c2-1", 70, 10, 90, 30, 30, 0, "画", {}};
    MergeOptions vopts;
    vopts.direction = WritingDirection::VerticalRTL;
    const MergedTextResult vres = TextMergeEngine::merge({v_col2_top, v_col1_bot, v_col1_top}, vopts);
    assert(vres.logical_line_count == 2);
    assert(vres.merged_text == "山水\n画");
}

void test_glyph_match_scorer_v2_and_ambiguity() {
    const GlyphBitmap outlined = make_letter_h(64, 12, 8);

    CandidateGlyph match_uninstalled;
    match_uninstalled.font_id = "local-h-font";
    match_uninstalled.family = "Custom Grotesque";
    match_uninstalled.style = "Bold";
    match_uninstalled.requires_temp_activation = true;
    match_uninstalled.bitmap = make_letter_h(48, 9, 6);

    CandidateGlyph mismatch_o;
    mismatch_o.font_id = "sys-o-font";
    mismatch_o.family = "Other Serif";
    mismatch_o.style = "Regular";
    mismatch_o.requires_temp_activation = false;
    mismatch_o.bitmap = make_letter_o(48, 4, 6);

    CandidateGlyph empty_cand;
    empty_cand.font_id = "empty-font";
    empty_cand.bitmap = GlyphBitmap{16, 16, std::vector<std::uint8_t>(256, 0)};

    const auto ranked = GlyphMatchScorer::rank_candidates(
        outlined,
        {mismatch_o, empty_cand, match_uninstalled},
        5
    );
    assert(ranked.size() == 2);
    assert(ranked[0].font_id == "local-h-font");
    assert(ranked[0].requires_temp_activation == true);
    assert(ranked[0].confidence == ConfidenceLevel::High);
    assert(ranked[0].ambiguous_top2 == false);
    assert(ranked[0].score > 0.90);
    assert(ranked[0].score > ranked[1].score + 0.15);

    // 高度相似候选应触发 ambiguous_top2 歧义告警
    CandidateGlyph twin = match_uninstalled;
    twin.font_id = "local-h-twin";
    const auto amb = GlyphMatchScorer::rank_candidates(outlined, {match_uninstalled, twin}, 5);
    assert(amb.size() == 2);
    assert(amb[0].ambiguous_top2 == true);
    assert(amb[1].ambiguous_top2 == true);
}

void test_vector_rasterizer_hollow_counter_and_cjk_clusterer() {
    // 1. 测试偶奇规则镂空（外框 + 内孔 = 口 / O）
    OutlinedShape hollow_o;
    hollow_o.art_id = "shape-o";
    hollow_o.subpaths.push_back(make_rect_subpath(0, 0, 100, 100));
    hollow_o.subpaths.push_back(make_rect_subpath(25, 25, 75, 75));

    const GlyphBitmap bmp = VectorGlyphRasterizer::rasterize({hollow_o}, 64, 4);
    assert(bmp.valid());
    // 中心点 (32, 32) 应为镂空背景 (0)，边框点 (10, 32) 应为前景 (255)
    assert(bmp.pixels[static_cast<std::size_t>(32 * 64 + 32)] == 0);
    assert(bmp.pixels[static_cast<std::size_t>(32 * 64 + 10)] == 255);

    // 2. 测试多笔画汉字「三」（3 个分离横画）+ 独立右邻字「口」聚类为 2 个字形单元
    OutlinedShape san_top{"san-1", {make_rect_subpath(10, 10, 46, 16)}, "#111111"};
    OutlinedShape san_mid{"san-2", {make_rect_subpath(14, 24, 42, 30)}, "#111111"};
    OutlinedShape san_bot{"san-3", {make_rect_subpath(8, 38, 48, 46)}, "#111111"};

    OutlinedShape kou{"kou-1", {make_rect_subpath(72, 10, 110, 46), make_rect_subpath(80, 18, 102, 38)}, "#111111"};

    const auto cells = OutlineClusterer::cluster({kou, san_bot, san_top, san_mid});
    assert(cells.size() == 2);
    assert(cells[0].shapes.size() == 3); // 「三」合并为第一字
    assert(cells[1].shapes.size() == 1); // 「口」为第二字
}

void test_font_shelf_bridge_json_roundtrip() {
    // 使用与 Rust `core_fonts::export_glyph_index` 完全一致的 JSON 格式
    const std::string rust_exported_json = R"({
      "schema_version": 1,
      "generated_at": "2026-12-07T01:30:00Z",
      "fonts": [
        {
          "font_id": "abc123",
          "family": "BrandSans",
          "style": "Bold",
          "postscript_name": "BrandSans-Bold",
          "weight": 700,
          "path": "/Users/demo/Fonts/BrandSans-Bold.otf",
          "source": "local_folder",
          "activated": false,
          "license_tag": "free_commercial"
        },
        {
          "font_id": "sys999",
          "family": "PingFang SC",
          "style": "Regular",
          "postscript_name": "PingFangSC-Regular",
          "weight": 400,
          "path": "/System/Library/Fonts/PingFang.ttc",
          "source": "system",
          "activated": true,
          "license_tag": "unknown"
        }
      ]
    })";

    const BridgedFontIndex parsed = FontShelfBridge::parse_index_json(rust_exported_json);
    assert(parsed.valid);
    assert(parsed.schema_version == 1);
    assert(parsed.fonts.size() == 2);
    assert(parsed.fonts[0].requires_temp_activation() == true);
    assert(parsed.fonts[1].requires_temp_activation() == false);

    const auto installed_only = FontShelfBridge::filter_fonts(parsed, false);
    assert(installed_only.size() == 1);
    assert(installed_only[0].font_id == "sys999");

    RecoveryPlan plan;
    plan.temp_activation_font_ids.push_back("abc123");
    plan.items.push_back(RecoveryPlanItem{"设计", "abc123", "BrandSans", "Bold", 0.94, true, false});
    const std::string serialized = FontShelfBridge::serialize_recovery_plan_json(plan);
    assert(serialized.find("\"CT_Outlines_Backup\"") != std::string::npos);
    assert(serialized.find("\"abc123\"") != std::string::npos);
}

class MockHostAdapter final : public IHostDocumentAdapter {
public:
    bool allow_backup = true;
    bool undo_started = false;
    bool undo_committed = false;
    std::string backup_layer;
    std::vector<std::string> backed_up_ids;
    std::vector<CreatedTextSpec> created_specs;

    bool begin_undo_transaction(const std::string& label) override {
        undo_started = !label.empty();
        return undo_started;
    }
    void commit_undo_transaction() override {
        undo_committed = true;
    }
    bool backup_outlines_to_hidden_layer(
        const std::vector<std::string>& art_ids,
        const std::string& backup_layer_name
    ) override {
        if (!allow_backup) return false;
        backup_layer = backup_layer_name;
        backed_up_ids = art_ids;
        return true;
    }
    bool create_editable_text(const CreatedTextSpec& spec) override {
        created_specs.push_back(spec);
        return true;
    }
};

void test_recovery_orchestrator_nondestructive_transaction() {
    OutlinedShape hollow_o{"o-1", {make_rect_subpath(0, 0, 40, 40), make_rect_subpath(10, 10, 30, 30)}, "#2244CC"};
    CandidateGlyph cand_o;
    cand_o.font_id = "local-o-font";
    cand_o.family = "BrandSans";
    cand_o.style = "Bold";
    cand_o.requires_temp_activation = true;
    cand_o.bitmap = make_letter_o(48, 6, 8);

    // 1. 正常执行：备份原轮廓 + 生成可编辑文本 + 记录临时激活需求 + 提交单次撤销事务
    MockHostAdapter host;
    const auto summary = RecoveryOrchestrator::execute(host, {hollow_o}, {cand_o}, {"口"});
    assert(summary.success);
    assert(host.undo_started && host.undo_committed);
    assert(host.backup_layer == "CT_Outlines_Backup");
    assert(summary.backed_up_art_count == 1);
    assert(summary.created_text_frames == 1);
    assert(host.created_specs[0].text == "口");
    assert(host.created_specs[0].font_family == "BrandSans");
    assert(summary.requested_temp_activations.size() == 1);
    assert(summary.requested_temp_activations[0] == "local-o-font");

    // 2. 备份失败安全中止：绝不创建替换文本破坏原稿
    MockHostAdapter unsafe_host;
    unsafe_host.allow_backup = false;
    const auto aborted = RecoveryOrchestrator::execute(unsafe_host, {hollow_o}, {cand_o}, {"口"});
    assert(!aborted.success);
    assert(unsafe_host.created_specs.empty());
}

void test_autosave_bridge() {
    char pattern[] = "/tmp/ct-aip-autosave-XXXXXX";
    const char* tmp = mkdtemp(pattern);
    assert(tmp);
    std::string path = std::string(tmp) + "/history.json";
    assert(atomic_text_write(path, R"({"schema":1,"metadata":{"owner":"retained"},"documents":[{"path":"a}b\\c.ai","hostApp":"keep-me","recordedAt":1,"status":"seen"},{"path":"other.ai","recordedAt":2,"status":"seen"}]})"));
    HistoryEntry entry{"a}b\\c.ai","updated",12,13,"a}b\\c.ai",14};
    assert(update_history_file(path, entry));
    auto read = [&]() {
        std::ifstream stream(path);
        return std::string(std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>());
    };
    auto saved = read();
    for (const auto marker : {"retained","keep-me","other.ai","updated"}) assert(saved.find(marker) != std::string::npos);
    assert(atomic_text_write(path, "{broken"));
    assert(!update_history_file(path, entry) && read() == "{broken");
    bool enabled = false, only_saved = false;
    int interval = 0;
    assert(atomic_text_write(path, R"({"enabled":true,"interval_minutes":15,"only_saved_documents":true})"));
    assert(read_guard_config(path, enabled, interval, only_saved) && enabled && only_saved && interval == 15);
    assert(atomic_text_write(path, R"({"enabled":"true","interval_minutes":2.5,"only_saved_documents":true})"));
    assert(!read_guard_config(path, enabled, interval, only_saved) && interval == 15);
    bool running = false;
    std::time_t stamp = 0;
    { AutosavePass pass(running, stamp); assert(running); }
    assert(!running && stamp != 0);
    assert(!disk_write_observed(true, true, 10, true, 10));
    assert(!disk_write_observed(false, true, 10, true, 11));
    assert(disk_write_observed(true, true, 10, true, 11));
    std::filesystem::remove_all(tmp);
}

} // namespace

int main() {
    test_merge_single_line_and_multiline_with_styles();
    test_merge_paragraph_gap_vertical_rtl_and_rotation();
    test_glyph_match_scorer_v2_and_ambiguity();
    test_vector_rasterizer_hollow_counter_and_cjk_clusterer();
    test_font_shelf_bridge_json_roundtrip();
    test_recovery_orchestrator_nondestructive_transaction();
    test_autosave_bridge();
    std::cout << "PASS: all illustrator-aip C++17 unit tests succeeded (7 suites)\n";
    return 0;
}
