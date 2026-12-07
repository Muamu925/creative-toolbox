#include "IllustratorSDK.h"
#include "CTTextRecoveryPlugin.h"
#include "AutosaveBridge.hpp"
#include "AIATEPaint.h"
#include "AIPathStyle.h"

#include "AIArt.h"
#include "AIDocument.h"
#include "AIDocumentList.h"
#include "AIFont.h"
#include "AILayer.h"
#include "AIMatchingArt.h"
#include "AIMdMemory.h"
#include "AIPath.h"
#include "AITextFrame.h"
#include "AIUndo.h"
#include "ATESuites.h"
#include "IAIFilePath.hpp"

#include "CTMacVisionEngine.h"

#include "../Sources/FontShelfBridge.hpp"
#include "../Sources/GlyphMatchScorer.hpp"
#include "../Sources/TextMergeEngine.hpp"
#include "../Sources/VectorGlyphRasterizer.hpp"

#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <iomanip>
#include <sstream>
#include <string>
#include <sys/stat.h>
#include <vector>

namespace {

template <typename T>
class ScopedSuite {
public:
    ScopedSuite(const char* name, ai::int32 version) : name_(name), version_(version) {
        if (sSPBasic != nullptr) {
            const void* raw = nullptr;
            if (sSPBasic->AcquireSuite(name_, version_, &raw) == kNoErr && raw != nullptr) {
                ptr_ = static_cast<const T*>(raw);
            }
        }
    }
    ~ScopedSuite() {
        if (ptr_ != nullptr && sSPBasic != nullptr) {
            sSPBasic->ReleaseSuite(name_, version_);
        }
    }
    ScopedSuite(const ScopedSuite&) = delete;
    ScopedSuite& operator=(const ScopedSuite&) = delete;

    const T* get() const { return ptr_; }
    const T* operator->() const { return ptr_; }
    explicit operator bool() const { return ptr_ != nullptr; }

private:
    const char* name_;
    ai::int32 version_;
    const T* ptr_ = nullptr;
};

std::string resolve_bridge_dir() {
    if (const char* dir = std::getenv("CT_V2_DATA_DIR"); dir && *dir) return std::string(dir) + "/bridges";
    if (const char* env_dir = std::getenv("CREATIVE_TOOLBOX_V2_DATA_DIR")) {
        if (env_dir[0] != '\0') {
            return std::string(env_dir) + "/bridges";
        }
    }
    if (const char* home = std::getenv("HOME")) {
        if (home[0] != '\0') {
            return std::string(home) + "/Library/Application Support/CreativeToolboxV2/bridges";
        }
    }
    return "/tmp";
}

std::string resolve_glyph_index_path() {
    return resolve_bridge_dir() + "/font-glyph-index.json";
}

std::string resolve_autosave_config_path() {
    return resolve_bridge_dir() + "/autosave-config.json";
}

std::string resolve_autosave_heartbeat_path() {
    return resolve_bridge_dir() + "/aip-autosave-heartbeat.json";
}

std::string resolve_autosave_index_path() {
    if (const char* override_path = std::getenv("CT_AUTOSAVE_INDEX_PATH")) {
        if (override_path[0] != '\0') {
            return std::string(override_path);
        }
    }
    if (const char* home = std::getenv("HOME")) {
        if (home[0] != '\0') {
            return std::string(home) + "/Library/Application Support/AutosaveLite/DocumentHistory/index.json";
        }
    }
    return "/tmp/ct-autosave-index.json";
}

double get_file_mtime_sec(const std::string& path, bool* exists_out = nullptr) {
    struct stat st{};
    if (stat(path.c_str(), &st) == 0 && S_ISREG(st.st_mode)) {
        if (exists_out != nullptr) *exists_out = true;
        return static_cast<double>(st.st_mtimespec.tv_sec) +
               static_cast<double>(st.st_mtimespec.tv_nsec) * 1e-9;
    }
    if (exists_out != nullptr) *exists_out = false;
    return 0.0;
}

void show_alert(const std::string& utf8_message) {
    if (sAIUser != nullptr) {
        sAIUser->MessageAlert(ai::UnicodeString::FromUTF8(utf8_message));
    }
}

ASErr ensure_hidden_backup_layer(
    const AILayerSuite* layer_suite,
    const std::string& layer_name,
    AILayerHandle* out_layer
) {
    if (out_layer == nullptr || layer_suite == nullptr) {
        return kBadParameterErr;
    }
    *out_layer = nullptr;
    const ai::UnicodeString title = ai::UnicodeString::FromUTF8(layer_name);
    ASErr err = layer_suite->GetLayerByTitle(out_layer, title);
    if (err == kNoErr && *out_layer != nullptr) {
        layer_suite->SetLayerVisible(*out_layer, false);
        return kNoErr;
    }
    err = layer_suite->InsertLayer(nullptr, kPlaceBelowAll, out_layer);
    if (err != kNoErr || *out_layer == nullptr) {
        return err != kNoErr ? err : kCantHappenErr;
    }
    layer_suite->SetLayerTitle(*out_layer, title);
    layer_suite->SetLayerVisible(*out_layer, false);
    return kNoErr;
}

ASErr backup_handles_to_layer(
    const AIArtSuite* art_suite,
    const AILayerSuite* layer_suite,
    const std::vector<AIArtHandle>& handles,
    const std::string& layer_name
) {
    if (handles.empty()) {
        return kNoErr;
    }
    AILayerHandle backup_layer = nullptr;
    ASErr err = ensure_hidden_backup_layer(layer_suite, layer_name, &backup_layer);
    if (err != kNoErr || backup_layer == nullptr) {
        return err != kNoErr ? err : kCantHappenErr;
    }
    AIArtHandle layer_group = nullptr;
    err = art_suite->GetFirstArtOfLayer(backup_layer, &layer_group);
    if (err != kNoErr || layer_group == nullptr) {
        return err != kNoErr ? err : kCantHappenErr;
    }
    for (AIArtHandle art : handles) {
        AIArtHandle dup = nullptr;
        err = art_suite->DuplicateArt(art, kPlaceInsideOnTop, layer_group, &dup);
        if (err != kNoErr) {
            return err;
        }
    }
    return kNoErr;
}

bool collect_outlined_paths_recursive(
    const AIArtSuite* art_suite,
    const AIPathSuite* path_suite,
    AIArtHandle art,
    std::vector<ct_aip::OutlinedShape>& out_shapes,
    std::size_t& counter, AIArtHandle& first_path
) {
    if (art == nullptr || art_suite == nullptr || path_suite == nullptr) {
        return false;
    }
    short type = kUnknownArt;
    if (art_suite->GetArtType(art, &type) != kNoErr) {
        return false;
    }

    if (type == kPathArt) {
        ai::int16 seg_count = 0;
        if (path_suite->GetPathSegmentCount(art, &seg_count) != kNoErr || seg_count < 2) {
            return false;
        }
        std::vector<AIPathSegment> segs(static_cast<std::size_t>(seg_count));
        if (path_suite->GetPathSegments(art, 0, seg_count, segs.data()) != kNoErr) {
            return false;
        }
        AIBoolean closed = false;
        path_suite->GetPathClosed(art, &closed);

        ct_aip::VectorSubpath sp;
        sp.closed = (closed != 0);
        const std::size_t n = segs.size();
        const std::size_t limit = sp.closed ? n : (n - 1);
        for (std::size_t i = 0; i < limit; ++i) {
            const auto& a = segs[i];
            const auto& b = segs[(i + 1) % n];
            ct_aip::CubicSegment c;
            c.p0 = ct_aip::Point2D{static_cast<double>(a.p.h), -static_cast<double>(a.p.v)};
            c.c1 = ct_aip::Point2D{static_cast<double>(a.out.h), -static_cast<double>(a.out.v)};
            c.c2 = ct_aip::Point2D{static_cast<double>(b.in.h), -static_cast<double>(b.in.v)};
            c.p3 = ct_aip::Point2D{static_cast<double>(b.p.h), -static_cast<double>(b.p.v)};
            sp.segments.push_back(c);
        }
        if (!sp.segments.empty()) {
            ct_aip::OutlinedShape shape;
            shape.art_id = "path-" + std::to_string(++counter);
            shape.subpaths.push_back(std::move(sp));
            if (!first_path) first_path = art;
            out_shapes.push_back(std::move(shape));
            return true;
        }
        return false;
    }

    if (type == kCompoundPathArt) {
        ct_aip::OutlinedShape compound_shape;
        compound_shape.art_id = "compound-" + std::to_string(++counter);
        AIArtHandle child = nullptr;
        if (art_suite->GetArtFirstChild(art, &child) == kNoErr) {
            while (child != nullptr) {
                std::vector<ct_aip::OutlinedShape> child_shapes;
                if (!collect_outlined_paths_recursive(art_suite, path_suite, child, child_shapes, counter, first_path)) return false;
                for (auto& cs : child_shapes) {
                    for (auto& sp : cs.subpaths) {
                        compound_shape.subpaths.push_back(std::move(sp));
                    }
                }
                AIArtHandle next = nullptr;
                if (art_suite->GetArtSibling(child, &next) != kNoErr) {
                    return false;
                }
                child = next;
            }
        }
        if (!compound_shape.subpaths.empty()) {
            out_shapes.push_back(std::move(compound_shape));
            return true;
        }
        return false;
    }

    if (type == kGroupArt) {
        AIArtHandle child = nullptr;
        if (art_suite->GetArtFirstChild(art, &child) == kNoErr && child) {
            while (child != nullptr) {
                if (!collect_outlined_paths_recursive(art_suite, path_suite, child, out_shapes, counter, first_path)) return false;
                AIArtHandle next = nullptr;
                if (art_suite->GetArtSibling(child, &next) != kNoErr) {
                    return false;
                }
                child = next;
            }
            return true;
        }
    }
    return false;
}

std::string read_text_frame_utf8(
    const AITextFrameSuite* tf_suite,
    const ATE::TextRangeSuite* tr_suite,
    AIArtHandle frame
) {
    if (tf_suite == nullptr || tr_suite == nullptr) {
        return {};
    }
    TextRangeRef range_ref = nullptr;
    if (tf_suite->GetATETextRange(frame, &range_ref) != kNoErr || range_ref == nullptr) {
        return {};
    }
    std::string result;
    ATETextDOM::Int32 len = 0;
    if (tr_suite->GetSize(range_ref, &len) == 0 && len > 0) {
        std::vector<ATETextDOM::Unicode> buf(static_cast<std::size_t>(len) + 1, 0);
        ATETextDOM::Int32 written = 0;
        if (tr_suite->GetContents_AsUnicode(range_ref, buf.data(), len, &written) == 0 && written > 0) {
            ai::UnicodeString us(
                reinterpret_cast<const ASUnicode*>(buf.data()),
                static_cast<ai::UnicodeString::size_type>(written)
            );
            result = us.as_UTF8();
        }
    }
    tr_suite->Release(range_ref);
    return result;
}

std::string json_escape(const std::string& input) {
    std::string out;
    out.reserve(input.size() + 16);
    for (unsigned char c : input) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\b': out += "\\b"; break;
            case '\f': out += "\\f"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    char buf[8];
                    std::snprintf(buf, sizeof(buf), "\\u%04x", static_cast<unsigned int>(c));
                    out += buf;
                } else {
                    out.push_back(static_cast<char>(c));
                }
                break;
        }
    }
    return out;
}

const char* confidence_to_cstr(ct_aip::ConfidenceLevel level) {
    switch (level) {
        case ct_aip::ConfidenceLevel::High: return "high";
        case ct_aip::ConfidenceLevel::Medium: return "medium";
        case ct_aip::ConfidenceLevel::Low: return "low";
    }
    return "low";
}

bool try_find_illustrator_font(
    const AIFontSuite* font_suite,
    const std::string& postscript_name,
    FontRef* out_ate_font
) {
    if (font_suite == nullptr || postscript_name.empty() || out_ate_font == nullptr) {
        return false;
    }
    *out_ate_font = nullptr;
    const AIFaceScript scripts[] = {
        kSimplifiedChineseAIScript,
        kRomanAIScript,
        kNativeAIScript,
        kTraditionalChineseAIScript,
        kJapaneseAIScript
    };
    for (AIFaceScript sc : scripts) {
        AIFontKey key = nullptr;
        if (font_suite->FindFont(postscript_name.c_str(), kAIAnyFontTechnology, sc, false, &key) == kNoErr &&
            key != nullptr) {
            FontRef ate_font = nullptr;
            if (font_suite->FontFromFontKey(key, &ate_font) == kNoErr && ate_font != nullptr) {
                *out_ate_font = ate_font;
                return true;
            }
        }
    }
    return false;
}

} // namespace

Plugin* AllocatePlugin(SPPluginRef pluginRef) {
    return new CTTextRecoveryPlugin(pluginRef);
}

void FixupReload(Plugin* plugin) {
    CTTextRecoveryPlugin::FixupVTable(static_cast<CTTextRecoveryPlugin*>(plugin));
}

CTTextRecoveryPlugin::CTTextRecoveryPlugin(SPPluginRef pluginRef)
    : Plugin(pluginRef),
      fMergeFramesMenu(nullptr),
      fAnalyzeOutlinesMenu(nullptr),
      fToggleAutosaveMenu(nullptr),
      fSafeSaveNowMenu(nullptr),
      fBridgeStatusMenu(nullptr),
      fAutosaveTimer(nullptr),
      fAutosaveEnabled(true),
      fAutosaveIntervalMinutes(5),
      fOnlySavedDocuments(true),
      fConfigLastMtime{},
      fLastAutosaveRunTs(std::time(nullptr)),
      fLastHeartbeatTs(0),
      fLastSavedTs(0),
      fLastSaveStatus("idle"),
      fSaveCount(0) {
    std::strncpy(fPluginName, kCTTextRecoveryPluginName, kMaxStringLength);
}

ASErr CTTextRecoveryPlugin::Message(char* caller, char* selector, void* message) {
    ASErr error = kNoErr;
    try {
        error = Plugin::Message(caller, selector, message);
    } catch (ai::Error& ex) {
        error = ex;
    } catch (...) {
        error = kCantHappenErr;
    }
    if (error == kUnhandledMsgErr) {
        error = kNoErr;
    }
    return error;
}

ASErr CTTextRecoveryPlugin::StartupPlugin(SPInterfaceMessage* message) {
    ASErr error = Plugin::StartupPlugin(message);
    if (error == kNoErr) {
        error = AddMenus(message);
    }
    if (error == kNoErr) {
        ReloadAutosaveConfigIfChanged(true);
        ScopedSuite<AITimerSuite> timer_suite(kAITimerSuite, kAITimerVersion);
        if (timer_suite) {
            // 15-second lightweight heartbeat to hot-reload desktop config & trigger autosave when due
            if (timer_suite->AddTimer(
                    message->d.self,
                    "CTAutosaveGuardTimer",
                    15 * kTicksPerSecond,
                    &fAutosaveTimer
                ) == kNoErr &&
                fAutosaveTimer != nullptr) {
                timer_suite->SetTimerActive(fAutosaveTimer, true);
            }
        }
        WriteAutosaveHeartbeat();
    }
    try {
        const std::string dir = resolve_bridge_dir();
        std::ostringstream out;
        out << "{\"plugin\":\"CTTextRecovery\",\"version\":\"2.0.0\",\"startup_err\":"
            << error << ",\"timestamp\":" << static_cast<long long>(std::time(nullptr)) << "}";
        ct_aip::atomic_text_write(dir + "/aip-startup.json", out.str());
    } catch (...) {
    }
    return error;
}

ASErr CTTextRecoveryPlugin::ShutdownPlugin(SPInterfaceMessage* message) {
    if (fAutosaveTimer != nullptr) {
        ScopedSuite<AITimerSuite> timer_suite(kAITimerSuite, kAITimerVersion);
        if (timer_suite) {
            timer_suite->SetTimerActive(fAutosaveTimer, false);
        }
        fAutosaveTimer = nullptr;
    }
    return Plugin::ShutdownPlugin(message);
}

ASErr CTTextRecoveryPlugin::AddMenus(SPInterfaceMessage* message) {
    ASErr error = kNoErr;

    AIPlatformAddMenuItemDataUS root_data;
    root_data.groupName = "Window Utilities";
    root_data.itemText = ai::UnicodeString::FromUTF8("创作工具箱");
    AIMenuItemHandle root_item = nullptr;
    error = sAIMenu->AddMenuItem(
        message->d.self,
        kCTToolboxMenuGroup,
        &root_data,
        0,
        &root_item
    );
    if (error != kNoErr) {
        return error;
    }

    AIMenuGroup sub_group = nullptr;
    error = sAIMenu->AddMenuGroupAsSubMenu(kCTToolboxMenuGroup, 0, root_item, &sub_group);
    if (error != kNoErr) {
        return error;
    }

    AIPlatformAddMenuItemDataUS item_data;
    item_data.groupName = kCTToolboxMenuGroup;
    item_data.itemText = ai::UnicodeString::FromUTF8("合并选中文本框（保留样式与原稿备份）");
    error = sAIMenu->AddMenuItem(
        message->d.self,
        "CTMergeSelectedTextFrames",
        &item_data,
        0,
        &fMergeFramesMenu
    );
    if (error != kNoErr) {
        return error;
    }

    item_data.itemText = ai::UnicodeString::FromUTF8("一键还原选中转曲文字（保留原稿备份）");
    error = sAIMenu->AddMenuItem(
        message->d.self,
        "CTAnalyzeSelectedOutlines",
        &item_data,
        0,
        &fAnalyzeOutlinesMenu
    );
    if (error != kNoErr) {
        return error;
    }

    AIMenuItemHandle sep1 = nullptr;
    item_data.itemText = ai::UnicodeString::FromUTF8("-");
    sAIMenu->AddMenuItem(message->d.self, "CTSepAutosave", &item_data, kMenuItemIsSeparator, &sep1);

    item_data.itemText = ai::UnicodeString::FromUTF8("切换自动保存守护（开启 / 暂停）");
    error = sAIMenu->AddMenuItem(
        message->d.self,
        "CTToggleAutosaveGuard",
        &item_data,
        0,
        &fToggleAutosaveMenu
    );
    if (error != kNoErr) {
        return error;
    }

    item_data.itemText = ai::UnicodeString::FromUTF8("立即安全保存当前文档");
    error = sAIMenu->AddMenuItem(
        message->d.self,
        "CTSafeSaveNow",
        &item_data,
        0,
        &fSafeSaveNowMenu
    );
    if (error != kNoErr) {
        return error;
    }

    AIMenuItemHandle sep2 = nullptr;
    item_data.itemText = ai::UnicodeString::FromUTF8("-");
    sAIMenu->AddMenuItem(message->d.self, "CTSepStatus", &item_data, kMenuItemIsSeparator, &sep2);

    item_data.itemText = ai::UnicodeString::FromUTF8("查看字体索引与识别桥接状态");
    error = sAIMenu->AddMenuItem(
        message->d.self,
        "CTShowBridgeStatus",
        &item_data,
        0,
        &fBridgeStatusMenu
    );
    return error;
}

ASErr CTTextRecoveryPlugin::GoMenuItem(AIMenuMessage* message) {
    if (message->menuItem == fMergeFramesMenu) {
        return HandleMergeSelectedTextFrames();
    }
    if (message->menuItem == fAnalyzeOutlinesMenu) {
        return HandleAnalyzeSelectedOutlines();
    }
    if (message->menuItem == fToggleAutosaveMenu) {
        return HandleToggleAutosaveGuard();
    }
    if (message->menuItem == fSafeSaveNowMenu) {
        return HandleSafeSaveNow();
    }
    if (message->menuItem == fBridgeStatusMenu) {
        return HandleShowBridgeStatus();
    }
    return kNoErr;
}

ASErr CTTextRecoveryPlugin::GoTimer(AITimerMessage* message) {
    if (message == nullptr || message->timer != fAutosaveTimer) {
        return kNoErr;
    }
    try {
        ReloadAutosaveConfigIfChanged(false);
        const std::time_t now = std::time(nullptr);
        const long long interval_sec = static_cast<long long>(std::clamp(fAutosaveIntervalMinutes, 1, 120)) * 60LL;
        if (fAutosaveEnabled && (now - fLastAutosaveRunTs) >= interval_sec) {
            RunSafeAutosavePass(false);
        }
        if ((now - fLastHeartbeatTs) >= 60) {
            WriteAutosaveHeartbeat();
        }
    } catch (...) {
    }
    return kNoErr;
}

void CTTextRecoveryPlugin::ReloadAutosaveConfigIfChanged(bool force) {
    const std::string cfg_path = resolve_autosave_config_path();
    struct stat st{};
    if (stat(cfg_path.c_str(), &st) != 0) {
        if (force && errno == ENOENT) {
            PersistAutosaveConfig();
        }
        return;
    }
    if (!S_ISREG(st.st_mode)) return;
    if (!force && st.st_mtimespec.tv_sec == fConfigLastMtime.tv_sec && st.st_mtimespec.tv_nsec == fConfigLastMtime.tv_nsec) {
        return;
    }
    if (ct_aip::read_guard_config(cfg_path, fAutosaveEnabled, fAutosaveIntervalMinutes, fOnlySavedDocuments)) {
        fConfigLastMtime = st.st_mtimespec;
    }
}

void CTTextRecoveryPlugin::PersistAutosaveConfig() {
    const std::string cfg_path = resolve_autosave_config_path();
    std::ostringstream out;
    out << "{\"schema_version\":1"
        << ",\"enabled\":" << (fAutosaveEnabled ? "true" : "false")
        << ",\"interval_minutes\":" << fAutosaveIntervalMinutes
        << ",\"only_saved_documents\":" << (fOnlySavedDocuments ? "true" : "false")
        << ",\"updated_by\":\"illustrator_plugin\""
        << ",\"updated_at\":" << static_cast<long long>(std::time(nullptr))
        << "}";
    if (ct_aip::atomic_text_write(cfg_path, out.str())) {
        struct stat st{};
        if (stat(cfg_path.c_str(), &st) == 0) {
            fConfigLastMtime = st.st_mtimespec;
        }
    }
}

void CTTextRecoveryPlugin::WriteAutosaveHeartbeat() {
    const std::time_t now = std::time(nullptr);
    fLastHeartbeatTs = now;
    std::ostringstream out;
    out << "{\"enabled\":" << (fAutosaveEnabled ? "true" : "false")
        << ",\"interval_minutes\":" << fAutosaveIntervalMinutes
        << ",\"only_saved_documents\":" << (fOnlySavedDocuments ? "true" : "false")
        << ",\"last_tick_ts\":" << static_cast<long long>(now)
        << ",\"last_save_ts\":" << static_cast<long long>(fLastSavedTs)
        << ",\"last_saved_file\":\"" << json_escape(fLastSavedFile) << "\""
        << ",\"last_status\":\"" << json_escape(fLastSaveStatus) << "\""
        << ",\"save_count\":" << fSaveCount
        << "}";
    ct_aip::atomic_text_write(resolve_autosave_heartbeat_path(), out.str());
}

ASErr CTTextRecoveryPlugin::RunSafeAutosavePass(bool manual) {
    if (fAutosaveInProgress) return kNoErr;
    ct_aip::AutosavePass pass(fAutosaveInProgress, fLastAutosaveRunTs);
    ScopedSuite<AIDocumentListSuite> doc_list(kAIDocumentListSuite, kAIDocumentListVersion);
    ScopedSuite<AIDocumentSuite> doc_suite(kAIDocumentSuite, kAIDocumentVersion);
    if (!doc_list || !doc_suite) {
        if (manual) {
            show_alert("当前宿主未提供文档保存接口套件。");
        }
        return kNoErr;
    }

    ai::int32 open_count = 0;
    if (doc_list->Count(&open_count) != kNoErr || open_count <= 0) {
        if (manual) {
            show_alert("当前没有已打开的文档。");
        }
        return kNoErr;
    }

    AIDocumentHandle active_doc = nullptr;
    if (doc_suite->GetDocument(&active_doc) != kNoErr || active_doc == nullptr) {
        if (manual) {
            show_alert("未能获取当前活动文档句柄。");
        }
        return kNoErr;
    }

    ai::FilePath ai_path;
    if (doc_suite->GetDocumentFileSpecification(ai_path) != kNoErr || ai_path.IsEmpty()) {
        if (manual) {
            show_alert("当前文档为未命名草稿，请先手动保存一次至磁盘后再启用静默自动保存。");
        }
        return kNoErr;
    }

    const std::string utf8_path = ai_path.GetFullPath().as_UTF8();
    bool exists_on_disk = false;
    const double pre_mtime = get_file_mtime_sec(utf8_path, &exists_on_disk);
    if (fOnlySavedDocuments && !exists_on_disk) {
        if (manual) {
            show_alert("当前文档尚未落地至磁盘文件，已跳过静默自动保存以避免弹窗打断。");
        }
        return kNoErr;
    }

    AIBoolean modified = false;
    doc_suite->GetDocumentModified(&modified);
    if (!manual && !modified) {
        return kNoErr;
    }

    const double req_ts = static_cast<double>(std::time(nullptr));
    const ASErr save_err = doc_list->Save(active_doc);
    bool post_exists = false;
    const double post_mtime = get_file_mtime_sec(utf8_path, &post_exists);
    const double done_ts = static_cast<double>(std::time(nullptr));

    std::string status = "unconfirmed";
    if (ct_aip::disk_write_observed(save_err == kNoErr, exists_on_disk, pre_mtime, post_exists, post_mtime)) {
        status = "updated";
    }

    ct_aip::HistoryEntry rec;
    rec.path = utf8_path;
    rec.status = status;
    rec.file_modified_at = post_exists ? post_mtime : pre_mtime;
    rec.requested_at = req_ts;
    rec.written_path = utf8_path;
    rec.recorded_at = done_ts;
    const bool indexed = ct_aip::update_history_file(resolve_autosave_index_path(), rec);

    fLastSavedTs = static_cast<std::time_t>(done_ts);
    fLastSavedFile = utf8_path;
    fLastSaveStatus = status;
    if (status == "updated") {
        ++fSaveCount;
    }
    WriteAutosaveHeartbeat();

    if (manual) {
        std::ostringstream oss;
        oss << (status == "updated" ? "已观察到当前文档的磁盘修改时间变化。\n\n"
                                    : "已触发保存请求，但磁盘状态待确认。\n\n")
            << "• 文档路径：" << utf8_path << "\n"
            << "• 自动保存守护：" << (fAutosaveEnabled ? "运行中" : "已暂停")
            << "（每 " << fAutosaveIntervalMinutes << " 分钟）";
        if (!indexed) oss << "\n保存历史未能写入，已有索引已保留。";
        show_alert(oss.str());
    }
    return kNoErr;
}

ASErr CTTextRecoveryPlugin::HandleToggleAutosaveGuard() {
    ReloadAutosaveConfigIfChanged(false);
    fAutosaveEnabled = !fAutosaveEnabled;
    fLastAutosaveRunTs = std::time(nullptr);
    PersistAutosaveConfig();
    WriteAutosaveHeartbeat();

    std::ostringstream oss;
    oss << "Illustrator 原生自动保存守护已" << (fAutosaveEnabled ? "开启" : "暂停") << "\n\n"
        << "• 检查周期：每 " << fAutosaveIntervalMinutes << " 分钟\n"
        << "• 安全策略：仅对已在磁盘保存且有修改的文档静默保存，不打断未命名草稿。\n"
        << "• 提示：在「创作工具箱 → 设计辅助 → 自动保存」修改周期后，15 秒内自动热生效，无需重启 Illustrator。";
    show_alert(oss.str());
    return kNoErr;
}

ASErr CTTextRecoveryPlugin::HandleSafeSaveNow() {
    ReloadAutosaveConfigIfChanged(false);
    return RunSafeAutosavePass(true);
}

ASErr CTTextRecoveryPlugin::HandleMergeSelectedTextFrames() {
    ScopedSuite<AIMatchingArtSuite> matching_art(kAIMatchingArtSuite, kAIMatchingArtVersion);
    ScopedSuite<AIMdMemorySuite> md_memory(kAIMdMemorySuite, kAIMdMemorySuiteVersion);
    ScopedSuite<AIArtSuite> art_suite(kAIArtSuite, kAIArtSuiteVersion);
    ScopedSuite<AILayerSuite> layer_suite(kAILayerSuite, kAILayerSuiteVersion);
    ScopedSuite<AITextFrameSuite> tf_suite(kAITextFrameSuite, kAITextFrameVersion);
    ScopedSuite<ATE::TextRangeSuite> tr_suite(kTextRangeSuite, kTextRangeSuiteVersion);
    ScopedSuite<ATE::CharFeaturesSuite> cf_suite(kCharFeaturesSuite, kCharFeaturesSuiteVersion);
    ScopedSuite<ATE::ParaFeaturesSuite> pf_suite(kParaFeaturesSuite, kParaFeaturesSuiteVersion);
    ScopedSuite<AIUndoSuite> undo_suite(kAIUndoSuite, kAIUndoVersion);

    if (!matching_art || !md_memory || !art_suite || !layer_suite || !tf_suite || !tr_suite) {
        show_alert("当前宿主未提供所需的文本处理接口套件，无法执行合并。");
        return kNoErr;
    }

    AIArtHandle** matches = nullptr;
    ai::int32 count = 0;
    ASErr err = matching_art->GetSelectedArt(&matches, &count);
    if (err != kNoErr || matches == nullptr || count <= 0) {
        show_alert("请先在画板中选中至少 2 个可编辑文本框。");
        return kNoErr;
    }

    std::vector<AIArtHandle> text_handles;
    std::vector<ct_aip::TextFrameSnapshot> snapshots;
    AIReal anchor_left = 0.0;
    AIReal anchor_top_ai = 0.0;
    bool has_anchor = false;

    for (ai::int32 i = 0; i < count; ++i) {
        AIArtHandle art = (*matches)[i];
        short type = kUnknownArt;
        if (art_suite->GetArtType(art, &type) != kNoErr || type != kTextFrameArt) {
            continue;
        }
        AIRealRect bounds{};
        if (art_suite->GetArtBounds(art, &bounds) != kNoErr) {
            continue;
        }
        const std::string text = read_text_frame_utf8(tf_suite.get(), tr_suite.get(), art);
        if (text.empty()) {
            continue;
        }

        if (!has_anchor) {
            anchor_left = bounds.left;
            anchor_top_ai = bounds.top;
            has_anchor = true;
        } else {
            if (bounds.left < anchor_left) anchor_left = bounds.left;
            if (bounds.top > anchor_top_ai) anchor_top_ai = bounds.top;
        }

        ct_aip::TextFrameSnapshot snap;
        snap.frame_id = "tf-" + std::to_string(i);
        snap.left = static_cast<double>(bounds.left);
        snap.right = static_cast<double>(bounds.right);
        snap.top = -static_cast<double>(bounds.top);
        snap.bottom = -static_cast<double>(bounds.bottom);
        snap.baseline_y = snap.bottom;
        snap.text = text;
        snapshots.push_back(std::move(snap));
        text_handles.push_back(art);
    }

    md_memory->MdMemoryDisposeHandle(reinterpret_cast<AIMdMemoryHandle>(matches));

    if (snapshots.size() < 2) {
        show_alert("当前选区中不足 2 个非空文本框，未执行合并。");
        return kNoErr;
    }

    if (undo_suite) {
        undo_suite->SetUndoTextUS(
            ai::UnicodeString::FromUTF8("撤销合并文本框"),
            ai::UnicodeString::FromUTF8("重做合并文本框")
        );
    }

    err = backup_handles_to_layer(art_suite.get(), layer_suite.get(), text_handles, "CT_Outlines_Backup");
    if (err != kNoErr) {
        show_alert("备份原文本框至隐藏图层失败，已安全中止操作。");
        return err;
    }

    const ct_aip::MergedTextResult merged = ct_aip::TextMergeEngine::merge(snapshots);

    // Capture character & paragraph formatting from the top-leftmost source text frame before disposal
    AIArtHandle primary_frame = text_handles.front();
    double best_sort_key = snapshots.front().top * 10000.0 + snapshots.front().left;
    double primary_height = snapshots.front().bottom - snapshots.front().top;
    for (std::size_t idx = 1; idx < snapshots.size(); ++idx) {
        const double key = snapshots[idx].top * 10000.0 + snapshots[idx].left;
        if (key < best_sort_key) {
            best_sort_key = key;
            primary_frame = text_handles[idx];
            primary_height = snapshots[idx].bottom - snapshots[idx].top;
        }
    }

    ATE::CharFeaturesRef captured_cf = nullptr;
    ATE::ParaFeaturesRef captured_pf = nullptr;
    double baseline_offset = std::max(8.0, primary_height * 0.82);
    {
        TextRangeRef src_range = nullptr;
        if (tf_suite->GetATETextRange(primary_frame, &src_range) == kNoErr && src_range != nullptr) {
            if (cf_suite) {
                if (tr_suite->GetUniqueLocalCharFeatures(src_range, &captured_cf) == 0 && captured_cf != nullptr) {
                    ATE::ATEBool8 assigned = false;
                    ATETextDOM::Float pt = 0.0;
                    if (cf_suite->GetFontSize(captured_cf, &assigned, &pt) == 0 && assigned && pt > 1.0) {
                        baseline_offset = static_cast<double>(pt) * 0.85;
                    }
                }
            }
            if (pf_suite) {
                tr_suite->GetUniqueLocalParaFeatures(src_range, &captured_pf);
            }
            tr_suite->Release(src_range);
        }
    }

    AIArtHandle art_group = nullptr;
    err = art_suite->GetFirstArtOfLayer(nullptr, &art_group);
    if (err != kNoErr) {
        if (captured_cf != nullptr && cf_suite) cf_suite->Release(captured_cf);
        if (captured_pf != nullptr && pf_suite) pf_suite->Release(captured_pf);
        return err;
    }

    AIRealPoint anchor{anchor_left, static_cast<AIReal>(anchor_top_ai - baseline_offset)};
    AIArtHandle new_frame = nullptr;
    err = tf_suite->NewPointText(
        kPlaceAboveAll,
        art_group,
        kHorizontalTextOrientation,
        anchor,
        &new_frame
    );
    if (err != kNoErr || new_frame == nullptr) {
        if (captured_cf != nullptr && cf_suite) cf_suite->Release(captured_cf);
        if (captured_pf != nullptr && pf_suite) pf_suite->Release(captured_pf);
        return err;
    }

    bool text_inserted = false;
    bool style_preserved = false;
    TextRangeRef range_ref = nullptr;
    err = tf_suite->GetATETextRange(new_frame, &range_ref);
    if (err == kNoErr && range_ref != nullptr) {
        tr_suite->Remove(range_ref);
        const auto as_uni = ai::UnicodeString::FromUTF8(merged.merged_text).as_ASUnicode();
        text_inserted = tr_suite->InsertAfter_AsUnicode(
            range_ref,
            reinterpret_cast<const ATETextDOM::Unicode*>(as_uni.c_str()),
            static_cast<ATETextDOM::Int32>(as_uni.size())
        ) == 0;
        if (captured_cf != nullptr && cf_suite) {
            if (tr_suite->SetLocalCharFeatures(range_ref, captured_cf) == 0) {
                style_preserved = true;
            }
        }
        if (captured_pf != nullptr && pf_suite) {
            tr_suite->SetLocalParaFeatures(range_ref, captured_pf);
        }
        tr_suite->Release(range_ref);
    }

    if (captured_cf != nullptr && cf_suite) cf_suite->Release(captured_cf);
    if (captured_pf != nullptr && pf_suite) pf_suite->Release(captured_pf);

    if (!text_inserted) {
        art_suite->DisposeArt(new_frame);
        show_alert("合并文本写入失败，原文本框已保留。");
        return kNoErr;
    }
    for (AIArtHandle old_art : text_handles) {
        art_suite->DisposeArt(old_art);
    }
    art_suite->SetArtUserAttr(new_frame, kArtSelected, kArtSelected);

    std::ostringstream oss;
    oss << "已将 " << snapshots.size() << " 个文本框合并为 " << merged.logical_line_count
        << " 个逻辑行" << (style_preserved ? "（已保留主字符与段落样式）" : "")
        << "。\n原始对象已备份至隐藏图层「CT_Outlines_Backup」，可使用 ⌘Z 一键撤销。";
    show_alert(oss.str());
    return kNoErr;
}

ASErr CTTextRecoveryPlugin::HandleAnalyzeSelectedOutlines() {
    ScopedSuite<AIMatchingArtSuite> matching_art(kAIMatchingArtSuite, kAIMatchingArtVersion);
    ScopedSuite<AIMdMemorySuite> md_memory(kAIMdMemorySuite, kAIMdMemorySuiteVersion);
    ScopedSuite<AIArtSuite> art_suite(kAIArtSuite, kAIArtSuiteVersion);
    ScopedSuite<AIPathSuite> path_suite(kAIPathSuite, kAIPathVersion);
    ScopedSuite<AILayerSuite> layer_suite(kAILayerSuite, kAILayerSuiteVersion);
    ScopedSuite<AITextFrameSuite> tf_suite(kAITextFrameSuite, kAITextFrameVersion);
    ScopedSuite<ATE::TextRangeSuite> tr_suite(kTextRangeSuite, kTextRangeSuiteVersion);
    ScopedSuite<ATE::CharFeaturesSuite> cf_suite(kCharFeaturesSuite, kCharFeaturesSuiteVersion);
    ScopedSuite<AIFontSuite> font_suite(kAIFontSuite, kAIFontVersion);
    ScopedSuite<AIUndoSuite> undo_suite(kAIUndoSuite, kAIUndoVersion);

    if (!matching_art || !md_memory || !art_suite || !path_suite || !layer_suite) {
        show_alert("当前宿主未提供所需的矢量路径接口套件。");
        return kNoErr;
    }

    AIArtHandle** matches = nullptr;
    ai::int32 count = 0;
    ASErr err = matching_art->GetSelectedArt(&matches, &count);
    if (err != kNoErr || matches == nullptr || count <= 0) {
        show_alert("请先在画板中选中已转曲的矢量文字轮廓。");
        return kNoErr;
    }

    std::vector<AIArtHandle> selected_handles;
    std::vector<ct_aip::OutlinedShape> shapes;
    AIRealRect sel_bounds{};
    bool has_sel_bounds = false;
    AIArtHandle first_path = nullptr;
    bool all_outlines = true;
    std::size_t counter = 0;
    for (ai::int32 i = 0; i < count; ++i) {
        AIArtHandle art = (*matches)[i];
        // Illustrator can report both a group and its selected descendants.
        AIArtHandle ancestor = nullptr;
        bool covered = false;
        for (AIArtHandle node = art; node;) {
            if (art_suite->GetArtParent(node, &ancestor) != kNoErr) { all_outlines = false; break; }
            if (!ancestor) break;
            if (std::find(*matches, *matches + count, ancestor) != *matches + count) { covered = true; break; }
            node = ancestor;
        }
        if (covered) continue;
        selected_handles.push_back(art);
        AIRealRect b{};
        if (art_suite->GetArtBounds(art, &b) == kNoErr) {
            if (!has_sel_bounds) {
                sel_bounds = b;
                has_sel_bounds = true;
            } else {
                if (b.left < sel_bounds.left) sel_bounds.left = b.left;
                if (b.right > sel_bounds.right) sel_bounds.right = b.right;
                if (b.top > sel_bounds.top) sel_bounds.top = b.top;
                if (b.bottom < sel_bounds.bottom) sel_bounds.bottom = b.bottom;
            }
        }
        if (!collect_outlined_paths_recursive(art_suite.get(), path_suite.get(), art, shapes, counter, first_path)) all_outlines = false;
    }
    md_memory->MdMemoryDisposeHandle(reinterpret_cast<AIMdMemoryHandle>(matches));

    if (!all_outlines) {
        show_alert("选区含非轮廓对象或路径无法完整读取，请仅选择待还原的转曲轮廓。");
        return kNoErr;
    }
    if (shapes.empty()) {
        show_alert("选区中未检测到有效矢量轮廓路径。");
        return kNoErr;
    }

    if (undo_suite) {
        undo_suite->SetUndoTextUS(
            ai::UnicodeString::FromUTF8("撤销转曲文字还原"),
            ai::UnicodeString::FromUTF8("重做转曲文字还原")
        );
    }

    // 1. Offline Apple Vision OCR directly on vector Bezier outlines
    const ct_aip::VisionOcrResult ocr = ct_aip::MacVisionFontEngine::recognize_outlines(shapes);

    // 2. Cluster outlines into glyph cells & rank candidate fonts via CoreText + GlyphMatchScorer v2
    const auto cells = ct_aip::OutlineClusterer::cluster(shapes);
    std::size_t valid_rasters = 0;
    for (const auto& cell : cells) {
        const auto bmp = ct_aip::VectorGlyphRasterizer::rasterize(cell.shapes, 64, 4);
        if (bmp.valid()) {
            ++valid_rasters;
        }
    }

    const std::string idx_path = resolve_glyph_index_path();
    const ct_aip::BridgedFontIndex font_idx = ct_aip::FontShelfBridge::load_index_file(idx_path);
    const ct_aip::FontMatchSummary match_summary =
        ocr.ok ? ct_aip::MacVisionFontEngine::match_fonts(cells, ocr.text, font_idx, 5)
               : ct_aip::FontMatchSummary{};

    AIPathStyle path_style{};
    AIBoolean advanced_fill = false;
    ScopedSuite<AIPathStyleSuite> styles(kAIPathStyleSuite, kAIPathStyleSuiteVersion);
    const bool solid_fill = first_path && styles && styles->GetPathStyle(first_path, &path_style, &advanced_fill) == kNoErr
        && !advanced_fill && path_style.fillPaint && (path_style.fill.color.kind == kGrayColor
            || path_style.fill.color.kind == kThreeColor || path_style.fill.color.kind == kFourColor);

    // 3. Always back up original vector outlines to hidden layer before any modification
    err = backup_handles_to_layer(art_suite.get(), layer_suite.get(), selected_handles, "CT_Outlines_Backup");
    if (err != kNoErr) {
        show_alert("无法创建隐藏备份图层「CT_Outlines_Backup」，已安全中止操作。");
        return err;
    }

    // 4. Write editable AITextFrame in place when Vision OCR succeeded
    bool written_back = false;
    bool matched_font_applied = false;
    std::string applied_font_label;

    if (ocr.ok && !ocr.text.empty() && has_sel_bounds && tf_suite && tr_suite) {
        AIArtHandle art_group = nullptr;
        if (art_suite->GetFirstArtOfLayer(nullptr, &art_group) == kNoErr && art_group != nullptr) {
            const double pt_size = std::clamp(match_summary.estimated_font_size_pt, 4.0, 720.0);
            const AIReal baseline_y = static_cast<AIReal>(sel_bounds.top - pt_size * 0.85);
            AIRealPoint anchor{sel_bounds.left, baseline_y};
            AIArtHandle new_frame = nullptr;
            if (tf_suite->NewPointText(
                    kPlaceAboveAll,
                    art_group,
                    kHorizontalTextOrientation,
                    anchor,
                    &new_frame
                ) == kNoErr &&
                new_frame != nullptr) {
                TextRangeRef range_ref = nullptr;
                if (tf_suite->GetATETextRange(new_frame, &range_ref) == kNoErr && range_ref != nullptr) {
                    const auto as_uni = ai::UnicodeString::FromUTF8(ocr.text).as_ASUnicode();
                    written_back = tr_suite->Remove(range_ref) == 0 && tr_suite->InsertAfter_AsUnicode(
                        range_ref, reinterpret_cast<const ATETextDOM::Unicode*>(as_uni.c_str()),
                        static_cast<ATETextDOM::Int32>(as_uni.size())) == 0;

                    if (cf_suite) {
                        ATE::CharFeaturesRef cf = nullptr;
                        if (tr_suite->GetUniqueLocalCharFeatures(range_ref, &cf) == 0 && cf != nullptr) {
                            cf_suite->SetFontSize(cf, static_cast<ATETextDOM::Float>(pt_size));
                            if (solid_fill) {
                                ScopedSuite<AIATEPaintSuite> converter(kAIATEPaintSuite, kAIATEPaintVersion);
                                ScopedSuite<ATE::ApplicationPaintSuite> paints(kApplicationPaintSuite, kApplicationPaintSuiteVersion);
                                ATE::ApplicationPaintRef paint = nullptr;
                                if (converter && paints && converter->CreateATEApplicationPaint(&path_style.fill.color, &paint) == kNoErr && paint) {
                                    cf_suite->SetFillColor(cf, paint);
                                    cf_suite->SetFill(cf, true);
                                    paints->Release(paint);
                                }
                            }
                            if (font_suite) {
                                for (const auto& cand : match_summary.candidates) {
                                    FontRef ate_font = nullptr;
                                    if (try_find_illustrator_font(font_suite.get(), cand.postscript_name, &ate_font)) {
                                        if (cf_suite->SetFont(cf, ate_font) == 0) {
                                            matched_font_applied = true;
                                            applied_font_label = cand.family + " " + cand.style;
                                            break;
                                        }
                                    }
                                }
                            }
                            tr_suite->SetLocalCharFeatures(range_ref, cf);
                            cf_suite->Release(cf);
                        }
                    }
                    tr_suite->Release(range_ref);
                }

                if (written_back) {
                    for (AIArtHandle old_art : selected_handles) {
                        art_suite->DisposeArt(old_art);
                    }
                    art_suite->SetArtUserAttr(new_frame, kArtSelected, kArtSelected);
                } else { art_suite->DisposeArt(new_frame); }
            }
        }
    }

    // 5. Persist detailed scan report for Creative Toolbox v2 live UI bridge
    const std::string report_dir = resolve_bridge_dir();
    std::error_code dir_ec;
    std::filesystem::create_directories(report_dir, dir_ec);
    const std::string report_path = report_dir + "/last-illustrator-scan.json";
    std::ostringstream ofs;
    {
        ofs << std::fixed << std::setprecision(4);
        ofs << "{"
            << "\"timestamp\":" << static_cast<long long>(std::time(nullptr))
            << ",\"selected_paths\":" << shapes.size()
            << ",\"clustered_glyph_cells\":" << cells.size()
            << ",\"rasterized_glyphs\":" << valid_rasters
            << ",\"indexed_fonts\":" << font_idx.fonts.size()
            << ",\"evaluated_fonts\":" << match_summary.evaluated_fonts
            << ",\"ocr_ok\":" << (ocr.ok ? "true" : "false")
            << ",\"recognized_text\":\"" << json_escape(ocr.text) << "\""
            << ",\"ocr_confidence\":" << ocr.confidence
            << ",\"estimated_font_size_pt\":" << match_summary.estimated_font_size_pt
            << ",\"written_back\":" << (written_back ? "true" : "false")
            << ",\"applied_font\":\"" << json_escape(applied_font_label) << "\""
            << ",\"backup_layer\":\"CT_Outlines_Backup\""
            << ",\"candidates\":[";
        for (std::size_t i = 0; i < match_summary.candidates.size(); ++i) {
            const auto& c = match_summary.candidates[i];
            if (i > 0) ofs << ",";
            ofs << "{"
                << "\"font_id\":\"" << json_escape(c.font_id) << "\""
                << ",\"family\":\"" << json_escape(c.family) << "\""
                << ",\"style\":\"" << json_escape(c.style) << "\""
                << ",\"postscript_name\":\"" << json_escape(c.postscript_name) << "\""
                << ",\"score\":" << c.score
                << ",\"confidence\":\"" << confidence_to_cstr(c.confidence) << "\""
                << ",\"requires_temp_activation\":" << (c.requires_temp_activation ? "true" : "false")
                << ",\"ambiguous_top2\":" << (c.ambiguous_top2 ? "true" : "false")
                << "}";
        }
        ofs << "]}";
        ct_aip::atomic_text_write(report_path, ofs.str());
    }

    // 6. Concise formal Chinese feedback dialog
    std::ostringstream oss;
    if (written_back) {
        oss << "转曲文字已还原为可编辑文本框\n\n";
    } else if (ocr.ok) {
        oss << "转曲文字识别完成（原稿已备份）\n\n";
    } else {
        oss << "转曲轮廓解析完成，未识别出明确文字内容\n\n";
    }

    if (ocr.ok) {
        std::string preview = ocr.text;
        if (preview.size() > 96) {
            preview = preview.substr(0, 96) + "...";
        }
        oss << "• 识别文本：" << preview
            << "（置信度 " << static_cast<int>(std::round(ocr.confidence * 100.0)) << "%）\n";
        oss << "• 推算字号：" << std::fixed << std::setprecision(1) << match_summary.estimated_font_size_pt << " pt"
            << "（已比对 " << match_summary.evaluated_fonts << " 款字体）\n";
        if (!match_summary.candidates.empty()) {
            oss << "• 候选字体：\n";
            const std::size_t show_n = std::min<std::size_t>(3, match_summary.candidates.size());
            for (std::size_t i = 0; i < show_n; ++i) {
                const auto& c = match_summary.candidates[i];
                oss << "  " << (i + 1) << ". " << c.family << " " << c.style
                    << "（匹配度 " << static_cast<int>(std::round(c.score * 100.0)) << "%";
                if (c.requires_temp_activation) {
                    oss << " · 未安装，可在创作工具箱临时激活";
                }
                oss << "）\n";
            }
        }
        if (matched_font_applied) {
            oss << "• 已自动应用字体：" << applied_font_label << "\n";
        } else if (!match_summary.candidates.empty() && match_summary.candidates[0].requires_temp_activation) {
            oss << "• 提示：最匹配字体尚未激活，已使用当前默认字体回写；请在创作工具箱临时激活后刷新字体。\n";
        }
    } else {
        oss << "• 矢量路径数：" << shapes.size() << "，聚类字形单元：" << cells.size() << " 个\n"
            << "• Vision 返回：" << (ocr.error.empty() ? "无文本结果" : ocr.error) << "\n";
    }
    oss << "• 原始轮廓已备份至隐藏图层「CT_Outlines_Backup」，可使用 ⌘Z 一键撤销。";
    show_alert(oss.str());
    return kNoErr;
}

ASErr CTTextRecoveryPlugin::HandleShowBridgeStatus() {
    const std::string idx_path = resolve_glyph_index_path();
    const ct_aip::BridgedFontIndex font_idx = ct_aip::FontShelfBridge::load_index_file(idx_path);
    std::ostringstream oss;
    oss << "创作工具箱 · Illustrator 原生插件（CTTextRecovery.aip）\n\n";
    if (font_idx.valid) {
        std::size_t local_uninstalled = 0;
        for (const auto& f : font_idx.fonts) {
            if (f.requires_temp_activation()) {
                ++local_uninstalled;
            }
        }
        oss << "字形共享索引状态：已就绪\n"
            << "已同步字体数：" << font_idx.fonts.size() << " 款\n"
            << "未安装本地字体：" << local_uninstalled << " 款\n"
            << "索引生成时间：" << font_idx.generated_at << "\n";
    } else {
        oss << "字形共享索引状态：未检测到索引文件\n"
            << "请在「创作工具箱 → 设计辅助 → 转曲还原」中点击「同步字体索引」。\n";
    }
    oss << "索引路径：" << idx_path;
    show_alert(oss.str());
    return kNoErr;
}
