#pragma once

#include "FontShelfBridge.hpp"
#include "GlyphMatchScorer.hpp"
#include "TextMergeEngine.hpp"
#include "VectorGlyphRasterizer.hpp"

#include <string>
#include <vector>

namespace ct_aip {

/**
 * Host abstraction separating Adobe Illustrator SDK suites (AIArtSuite, AIPathSuite,
 * AITextFrameSuite, AIUndoSuite, AILayerSuite) from pure C++17 recovery orchestration.
 */
struct CreatedTextSpec {
    std::string text;
    std::string font_family;
    std::string font_style;
    double font_size_pt = 12.0;
    std::string fill_hex = "#000000";
    BoundingBox bounds;
    WritingDirection direction = WritingDirection::HorizontalLTR;
};

class IHostDocumentAdapter {
public:
    virtual ~IHostDocumentAdapter() = default;

    /// Begin a single atomic host undo transaction (maps to AIUndoSuite::SetUndoText).
    virtual bool begin_undo_transaction(const std::string& label) = 0;
    virtual void commit_undo_transaction() = 0;

    /// Non-destructively copy original outlined art handles onto a hidden backup layer before replacement.
    virtual bool backup_outlines_to_hidden_layer(
        const std::vector<std::string>& art_ids,
        const std::string& backup_layer_name
    ) = 0;

    /// Create editable Illustrator point/area text frame matching geometry and typography.
    virtual bool create_editable_text(const CreatedTextSpec& spec) = 0;
};

struct RecoveryExecutionSummary {
    bool success = false;
    std::size_t clustered_glyph_count = 0;
    std::size_t created_text_frames = 0;
    std::size_t backed_up_art_count = 0;
    std::vector<std::string> requested_temp_activations;
    std::string error_message;
};

class RecoveryOrchestrator {
public:
    /// Execute end-to-end non-destructive outlined-text recovery inside a single undo transaction.
    static RecoveryExecutionSummary execute(
        IHostDocumentAdapter& host,
        const std::vector<OutlinedShape>& selected_outlines,
        const std::vector<CandidateGlyph>& font_candidates,
        const std::vector<std::string>& recognized_chars_per_cell,
        const ClusterOptions& cluster_opts = ClusterOptions{}
    );
};

} // namespace ct_aip
