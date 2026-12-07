#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace ct_aip {

/**
 * Matches Rust `core_fonts::GlyphIndexEntry` exported to `<data_dir>/bridges/font-glyph-index.json`.
 */
struct BridgedFontEntry {
    std::string font_id;
    std::string family;
    std::string style;
    std::string postscript_name;
    std::uint16_t weight = 400;
    std::string path;
    std::string source; // "system" | "local_folder"
    bool activated = false;
    std::string license_tag; // "free_commercial" | "commercial_owned" | "personal_only" | "unknown"

    bool requires_temp_activation() const {
        return source == "local_folder" && !activated;
    }
};

struct BridgedFontIndex {
    std::uint32_t schema_version = 0;
    std::string generated_at;
    std::vector<BridgedFontEntry> fonts;
    bool valid = false;
};

struct RecoveryPlanItem {
    std::string recognized_text;
    std::string matched_font_id;
    std::string matched_family;
    std::string matched_style;
    double confidence_score = 0.0;
    bool requires_temp_activation = false;
    bool ambiguous = false;
};

struct RecoveryPlan {
    std::string backup_layer_name = "CT_Outlines_Backup";
    std::vector<RecoveryPlanItem> items;
    std::vector<std::string> temp_activation_font_ids;
};

class FontShelfBridge {
public:
    static BridgedFontIndex parse_index_json(const std::string& json_text);
    static BridgedFontIndex load_index_file(const std::string& file_path);

    /// Filter fonts for matching, optionally prioritizing or excluding uninstalled local fonts.
    static std::vector<BridgedFontEntry> filter_fonts(
        const BridgedFontIndex& index,
        bool include_uninstalled_local = true
    );

    /// Serialize recovery plan & temp-activation requests as JSON for desktop companion exchange.
    static std::string serialize_recovery_plan_json(const RecoveryPlan& plan);
};

} // namespace ct_aip
