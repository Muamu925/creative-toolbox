#include "HostContracts.hpp"

#include <algorithm>
#include <set>

#ifdef CT_AIP_WITH_SDK
#include "AIArt.h"
#include "AIFont.h"
#include "AIMatchingArt.h"
#include "AIMenu.h"
#include "AIPanel.h"
#include "AIPath.h"
#include "AIPathStyle.h"
#include "AITextFrame.h"
#include "AIUndo.h"
#endif

namespace ct_aip {

RecoveryExecutionSummary RecoveryOrchestrator::execute(
    IHostDocumentAdapter& host,
    const std::vector<OutlinedShape>& selected_outlines,
    const std::vector<CandidateGlyph>& font_candidates,
    const std::vector<std::string>& recognized_chars_per_cell,
    const ClusterOptions& cluster_opts
) {
    RecoveryExecutionSummary summary;
    if (selected_outlines.empty()) {
        summary.error_message = "未选中任何转曲轮廓对象";
        return summary;
    }

    const auto cells = OutlineClusterer::cluster(selected_outlines, cluster_opts);
    if (cells.empty()) {
        summary.error_message = "选区中不包含有效闭合路径";
        return summary;
    }
    summary.clustered_glyph_count = cells.size();

    if (!host.begin_undo_transaction("创作工具箱 · 还原转曲文字")) {
        summary.error_message = "无法启动宿主撤销事务";
        return summary;
    }

    std::vector<std::string> all_art_ids;
    for (const auto& cell : cells) {
        all_art_ids.insert(all_art_ids.end(), cell.art_ids.begin(), cell.art_ids.end());
    }
    if (!host.backup_outlines_to_hidden_layer(all_art_ids, "CT_Outlines_Backup")) {
        summary.error_message = "无法备份原始转曲轮廓至隐藏图层，已中止操作以保障文档安全";
        return summary;
    }
    summary.backed_up_art_count = all_art_ids.size();

    std::set<std::string> temp_activation_ids;
    std::vector<TextFrameSnapshot> recovered_frames;
    recovered_frames.reserve(cells.size());

    for (std::size_t i = 0; i < cells.size(); ++i) {
        const auto& cell = cells[i];
        const GlyphBitmap bmp = VectorGlyphRasterizer::rasterize(cell.shapes, 64, 4);
        const auto matches = GlyphMatchScorer::rank_candidates(bmp, font_candidates, 3);

        std::string family = "PingFang SC";
        std::string style = "Regular";
        if (!matches.empty()) {
            family = matches[0].family;
            style = matches[0].style;
            if (matches[0].requires_temp_activation) {
                temp_activation_ids.insert(matches[0].font_id);
            }
        }

        const std::string ch =
            (i < recognized_chars_per_cell.size() && !recognized_chars_per_cell[i].empty())
                ? recognized_chars_per_cell[i]
                : "?";
        const std::string fill_hex =
            !cell.shapes.empty() ? cell.shapes[0].fill_hex : std::string("#000000");

        TextFrameSnapshot snap;
        snap.frame_id = "cell-" + std::to_string(i);
        snap.left = cell.bounds.min_x;
        snap.top = cell.bounds.min_y;
        snap.right = cell.bounds.max_x;
        snap.bottom = cell.bounds.max_y;
        snap.baseline_y = cell.bounds.max_y;
        snap.text = ch;
        snap.style_runs.push_back(StyleRun{
            0,
            ch.size(),
            family,
            style,
            std::max(6.0, cell.bounds.height()),
            fill_hex,
        });
        recovered_frames.push_back(std::move(snap));
    }

    MergeOptions merge_opts;
    merge_opts.direction = (cluster_opts.direction == ClusterReadingDirection::VerticalRTL)
        ? WritingDirection::VerticalRTL
        : WritingDirection::HorizontalLTR;

    const MergedTextResult merged = TextMergeEngine::merge(recovered_frames, merge_opts);

    CreatedTextSpec spec;
    spec.text = merged.merged_text;
    spec.bounds = VectorGlyphRasterizer::compute_bounds(selected_outlines);
    spec.direction = merge_opts.direction;
    if (!merged.style_runs.empty()) {
        spec.font_family = merged.style_runs[0].font_family;
        spec.font_style = merged.style_runs[0].font_style;
        spec.font_size_pt = merged.style_runs[0].font_size_pt;
        spec.fill_hex = merged.style_runs[0].fill_hex;
    }

    if (!host.create_editable_text(spec)) {
        summary.error_message = "创建可编辑文本框失败";
        return summary;
    }

    host.commit_undo_transaction();
    summary.created_text_frames = 1;
    summary.requested_temp_activations.assign(temp_activation_ids.begin(), temp_activation_ids.end());
    summary.success = true;
    return summary;
}

} // namespace ct_aip
