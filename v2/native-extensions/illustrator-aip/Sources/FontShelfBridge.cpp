#include "FontShelfBridge.hpp"

#include <cctype>
#include <fstream>
#include <sstream>

namespace ct_aip {
namespace {

class MiniJsonCursor {
public:
    explicit MiniJsonCursor(const std::string& s) : text_(s) {}

    void skip_ws() {
        while (pos_ < text_.size() && std::isspace(static_cast<unsigned char>(text_[pos_]))) {
            ++pos_;
        }
    }

    bool consume(char ch) {
        skip_ws();
        if (pos_ < text_.size() && text_[pos_] == ch) {
            ++pos_;
            return true;
        }
        return false;
    }

    char peek() {
        skip_ws();
        return pos_ < text_.size() ? text_[pos_] : '\0';
    }

    bool parse_string(std::string& out) {
        skip_ws();
        if (pos_ >= text_.size() || text_[pos_] != '"') {
            return false;
        }
        ++pos_;
        out.clear();
        while (pos_ < text_.size()) {
            const char c = text_[pos_++];
            if (c == '"') {
                return true;
            }
            if (c == '\\') {
                if (pos_ >= text_.size()) return false;
                const char esc = text_[pos_++];
                switch (esc) {
                    case '"': out.push_back('"'); break;
                    case '\\': out.push_back('\\'); break;
                    case '/': out.push_back('/'); break;
                    case 'b': out.push_back('\b'); break;
                    case 'f': out.push_back('\f'); break;
                    case 'n': out.push_back('\n'); break;
                    case 'r': out.push_back('\r'); break;
                    case 't': out.push_back('\t'); break;
                    case 'u': {
                        if (pos_ + 4 > text_.size()) return false;
                        // Keep BMP ASCII escapes cleanly; skip non-ASCII surrogate details safely
                        const std::string hex_str = text_.substr(pos_, 4);
                        pos_ += 4;
                        unsigned int code = 0;
                        std::istringstream iss(hex_str);
                        iss >> std::hex >> code;
                        if (code < 0x80) {
                            out.push_back(static_cast<char>(code));
                        } else if (code < 0x800) {
                            out.push_back(static_cast<char>(0xC0 | (code >> 6)));
                            out.push_back(static_cast<char>(0x80 | (code & 0x3F)));
                        } else {
                            out.push_back(static_cast<char>(0xE0 | (code >> 12)));
                            out.push_back(static_cast<char>(0x80 | ((code >> 6) & 0x3F)));
                            out.push_back(static_cast<char>(0x80 | (code & 0x3F)));
                        }
                        break;
                    }
                    default:
                        out.push_back(esc);
                        break;
                }
            } else {
                out.push_back(c);
            }
        }
        return false;
    }

    bool parse_uint(std::uint32_t& out) {
        skip_ws();
        if (pos_ >= text_.size() || !std::isdigit(static_cast<unsigned char>(text_[pos_]))) {
            return false;
        }
        std::uint64_t acc = 0;
        while (pos_ < text_.size() && std::isdigit(static_cast<unsigned char>(text_[pos_]))) {
            acc = acc * 10 + static_cast<std::uint64_t>(text_[pos_++] - '0');
            if (acc > 0xFFFFFFFFULL) return false;
        }
        out = static_cast<std::uint32_t>(acc);
        return true;
    }

    bool parse_bool(bool& out) {
        skip_ws();
        if (text_.compare(pos_, 4, "true") == 0) {
            pos_ += 4;
            out = true;
            return true;
        }
        if (text_.compare(pos_, 5, "false") == 0) {
            pos_ += 5;
            out = false;
            return true;
        }
        return false;
    }

    bool skip_value(int depth = 0) {
        if (depth > 32) return false;
        const char c = peek();
        if (c == '"') {
            std::string tmp;
            return parse_string(tmp);
        }
        if (c == '{') {
            consume('{');
            if (consume('}')) return true;
            while (true) {
                std::string k;
                if (!parse_string(k) || !consume(':') || !skip_value(depth + 1)) return false;
                if (consume('}')) return true;
                if (!consume(',')) return false;
            }
        }
        if (c == '[') {
            consume('[');
            if (consume(']')) return true;
            while (true) {
                if (!skip_value(depth + 1)) return false;
                if (consume(']')) return true;
                if (!consume(',')) return false;
            }
        }
        if (c == 't') { bool b = false; return parse_bool(b); }
        if (c == 'f') { bool b = false; return parse_bool(b); }
        if (text_.compare(pos_, 4, "null") == 0) {
            pos_ += 4;
            return true;
        }
        if (c == '-' || std::isdigit(static_cast<unsigned char>(c))) {
            ++pos_;
            while (pos_ < text_.size() && (std::isdigit(static_cast<unsigned char>(text_[pos_])) ||
                   text_[pos_] == '.' || text_[pos_] == 'e' || text_[pos_] == 'E' ||
                   text_[pos_] == '+' || text_[pos_] == '-')) {
                ++pos_;
            }
            return true;
        }
        return false;
    }

private:
    const std::string& text_;
    std::size_t pos_ = 0;
};

bool parse_font_entry(MiniJsonCursor& cur, BridgedFontEntry& entry) {
    if (!cur.consume('{')) return false;
    if (cur.consume('}')) return true;
    while (true) {
        std::string key;
        if (!cur.parse_string(key) || !cur.consume(':')) return false;
        if (key == "font_id") {
            if (!cur.parse_string(entry.font_id)) return false;
        } else if (key == "family") {
            if (!cur.parse_string(entry.family)) return false;
        } else if (key == "style") {
            if (!cur.parse_string(entry.style)) return false;
        } else if (key == "postscript_name") {
            if (!cur.parse_string(entry.postscript_name)) return false;
        } else if (key == "weight") {
            std::uint32_t w = 400;
            if (!cur.parse_uint(w)) return false;
            entry.weight = static_cast<std::uint16_t>(w);
        } else if (key == "path") {
            if (!cur.parse_string(entry.path)) return false;
        } else if (key == "source") {
            if (!cur.parse_string(entry.source)) return false;
        } else if (key == "activated") {
            if (!cur.parse_bool(entry.activated)) return false;
        } else if (key == "license_tag") {
            if (!cur.parse_string(entry.license_tag)) return false;
        } else {
            if (!cur.skip_value()) return false;
        }
        if (cur.consume('}')) return true;
        if (!cur.consume(',')) return false;
    }
}

std::string json_escape(const std::string& input) {
    std::string out;
    out.reserve(input.size() + 8);
    for (const char c : input) {
        switch (c) {
            case '"': out.append("\\\""); break;
            case '\\': out.append("\\\\"); break;
            case '\n': out.append("\\n"); break;
            case '\r': out.append("\\r"); break;
            case '\t': out.append("\\t"); break;
            default: out.push_back(c); break;
        }
    }
    return out;
}

} // namespace

BridgedFontIndex FontShelfBridge::parse_index_json(const std::string& json_text) {
    BridgedFontIndex idx;
    MiniJsonCursor cur(json_text);
    if (!cur.consume('{')) {
        return idx;
    }
    if (cur.consume('}')) {
        idx.valid = true;
        return idx;
    }
    while (true) {
        std::string key;
        if (!cur.parse_string(key) || !cur.consume(':')) {
            return BridgedFontIndex{};
        }
        if (key == "schema_version") {
            if (!cur.parse_uint(idx.schema_version)) return BridgedFontIndex{};
        } else if (key == "generated_at") {
            if (!cur.parse_string(idx.generated_at)) return BridgedFontIndex{};
        } else if (key == "fonts") {
            if (!cur.consume('[')) return BridgedFontIndex{};
            if (!cur.consume(']')) {
                while (true) {
                    BridgedFontEntry entry;
                    if (!parse_font_entry(cur, entry)) return BridgedFontIndex{};
                    idx.fonts.push_back(std::move(entry));
                    if (cur.consume(']')) break;
                    if (!cur.consume(',')) return BridgedFontIndex{};
                }
            }
        } else {
            if (!cur.skip_value()) return BridgedFontIndex{};
        }
        if (cur.consume('}')) {
            idx.valid = (idx.schema_version == 1);
            return idx;
        }
        if (!cur.consume(',')) {
            return BridgedFontIndex{};
        }
    }
}

BridgedFontIndex FontShelfBridge::load_index_file(const std::string& file_path) {
    std::ifstream ifs(file_path, std::ios::binary);
    if (!ifs.is_open()) {
        return BridgedFontIndex{};
    }
    std::ostringstream oss;
    oss << ifs.rdbuf();
    return parse_index_json(oss.str());
}

std::vector<BridgedFontEntry> FontShelfBridge::filter_fonts(
    const BridgedFontIndex& index,
    bool include_uninstalled_local
) {
    std::vector<BridgedFontEntry> out;
    if (!index.valid) return out;
    out.reserve(index.fonts.size());
    for (const auto& f : index.fonts) {
        if (!include_uninstalled_local && f.requires_temp_activation()) {
            continue;
        }
        out.push_back(f);
    }
    return out;
}

std::string FontShelfBridge::serialize_recovery_plan_json(const RecoveryPlan& plan) {
    std::ostringstream oss;
    oss << "{\"backup_layer_name\":\"" << json_escape(plan.backup_layer_name) << "\","
        << "\"temp_activation_font_ids\":[";
    for (std::size_t i = 0; i < plan.temp_activation_font_ids.size(); ++i) {
        if (i > 0) oss << ",";
        oss << "\"" << json_escape(plan.temp_activation_font_ids[i]) << "\"";
    }
    oss << "],\"items\":[";
    for (std::size_t i = 0; i < plan.items.size(); ++i) {
        const auto& it = plan.items[i];
        if (i > 0) oss << ",";
        oss << "{\"recognized_text\":\"" << json_escape(it.recognized_text) << "\","
            << "\"matched_font_id\":\"" << json_escape(it.matched_font_id) << "\","
            << "\"matched_family\":\"" << json_escape(it.matched_family) << "\","
            << "\"matched_style\":\"" << json_escape(it.matched_style) << "\","
            << "\"confidence_score\":" << it.confidence_score << ","
            << "\"requires_temp_activation\":" << (it.requires_temp_activation ? "true" : "false") << ","
            << "\"ambiguous\":" << (it.ambiguous ? "true" : "false") << "}";
    }
    oss << "]}";
    return oss.str();
}

} // namespace ct_aip
