#pragma once
#include <ctime>
#include <string>

namespace ct_aip {
struct HistoryEntry {
    std::string path, status;
    double file_modified_at, requested_at;
    std::string written_path;
    double recorded_at;
};

// The caller checks the flag before entering. Illustrator timer/menu callbacks run on its main thread.
struct AutosavePass {
    bool& running;
    std::time_t& last_run;
    AutosavePass(bool& flag, std::time_t& timestamp) : running(flag), last_run(timestamp) { running = true; }
    ~AutosavePass() { last_run = std::time(nullptr); running = false; }
    AutosavePass(const AutosavePass&) = delete;
};
bool disk_write_observed(bool save_ok, bool existed, double before, bool exists, double after);
bool update_history_file(const std::string& file, const HistoryEntry& entry);
bool atomic_text_write(const std::string& file, const std::string& text);
bool read_guard_config(const std::string& file, bool& enabled, int& minutes, bool& only_saved);
}
