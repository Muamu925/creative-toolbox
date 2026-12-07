#pragma once

#include "CTTextRecoveryID.h"
#include "CTTextRecoverySuites.h"
#include "AIMenuGroups.h"
#include "AITimer.h"
#include "Plugin.hpp"
#include "SDKDef.h"

#include <cstdint>
#include <ctime>
#include <string>

Plugin* AllocatePlugin(SPPluginRef pluginRef);
void FixupReload(Plugin* plugin);

class CTTextRecoveryPlugin : public Plugin {
public:
    explicit CTTextRecoveryPlugin(SPPluginRef pluginRef);
    virtual ~CTTextRecoveryPlugin() = default;

    FIXUP_VTABLE_EX(CTTextRecoveryPlugin, Plugin);

protected:
    virtual ASErr Message(char* caller, char* selector, void* message) override;
    virtual ASErr StartupPlugin(SPInterfaceMessage* message) override;
    virtual ASErr ShutdownPlugin(SPInterfaceMessage* message) override;
    virtual ASErr GoMenuItem(AIMenuMessage* message) override;
    virtual ASErr GoTimer(AITimerMessage* message) override;

private:
    AIMenuItemHandle fMergeFramesMenu;
    AIMenuItemHandle fAnalyzeOutlinesMenu;
    AIMenuItemHandle fToggleAutosaveMenu;
    AIMenuItemHandle fSafeSaveNowMenu;
    AIMenuItemHandle fBridgeStatusMenu;
    AITimerHandle fAutosaveTimer;

    bool fAutosaveEnabled;
    int fAutosaveIntervalMinutes;
    bool fOnlySavedDocuments;
    bool fAutosaveInProgress = false;
    timespec fConfigLastMtime;
    std::time_t fLastAutosaveRunTs;
    std::time_t fLastHeartbeatTs;
    std::time_t fLastSavedTs;
    std::string fLastSavedFile;
    std::string fLastSaveStatus;
    std::uint64_t fSaveCount;

    ASErr AddMenus(SPInterfaceMessage* message);
    ASErr HandleMergeSelectedTextFrames();
    ASErr HandleAnalyzeSelectedOutlines();
    ASErr HandleToggleAutosaveGuard();
    ASErr HandleSafeSaveNow();
    ASErr HandleShowBridgeStatus();

    void ReloadAutosaveConfigIfChanged(bool force = false);
    void PersistAutosaveConfig();
    void WriteAutosaveHeartbeat();
    ASErr RunSafeAutosavePass(bool manual);
};
