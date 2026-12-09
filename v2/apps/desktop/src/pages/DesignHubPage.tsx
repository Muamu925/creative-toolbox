import { lazy, Suspense } from "react";
import { SegmentedTabs } from "../components/SegmentedTabs";
import type { FontAsset, FontLicenseTag } from "../features/fonts/model";
import type { AutosaveDocumentView, AutosaveSnapshot } from "../lib/autosave";
import {
  mapBackendFontAsset,
  type AipBridgeStatus,
  type FontShelfSnapshot,
} from "../lib/fonts";
import type { DesignSubTab } from "../types/plugin";

const AutosaveGuardView = lazy(() =>
  import("../features/autosave/AutosaveGuardView").then((m) => ({
    default: m.AutosaveGuardView,
  }))
);
const FontShelfView = lazy(() =>
  import("../features/fonts/FontShelfView").then((m) => ({
    default: m.FontShelfView,
  }))
);
const IllustratorRecoveryView = lazy(() =>
  import("../features/recovery/IllustratorRecoveryView").then((m) => ({
    default: m.IllustratorRecoveryView,
  }))
);
const UtilityToolkitView = lazy(() =>
  import("../features/toolkit/UtilityToolkitView").then((m) => ({
    default: m.UtilityToolkitView,
  }))
);

interface DesignHubPageProps {
  platform?: string;
  subTab: DesignSubTab;
  onChangeSubTab: (next: DesignSubTab) => void;
  autosaveSnapshot: AutosaveSnapshot | null;
  autosaveLoading: boolean;
  onRefreshAutosave: () => void;
  onToggleAutosaveVerify: (doc: AutosaveDocumentView, verified: boolean) => void;
  onSaveAutosaveGuardConfig: (
    enabled: boolean,
    intervalMinutes: number,
    onlySavedDocuments: boolean
  ) => void;
  fontShelf: FontShelfSnapshot | null;
  onAddFontFolder: () => void;
  onRemoveFontFolder: (folder: string) => void;
  onCreateFontGroup: (name: string) => void;
  onUpdateFontLicenseTag: (font: FontAsset, tag: FontLicenseTag) => void;
  onToggleFontTempActivation: (fontId: string, active: boolean) => void;
  onExportGlyphIndex: () => void;
  onRefreshAipBridge: () => void;
  aipBridgeStatus: AipBridgeStatus | null;
  syncingGlyphIndex: boolean;
  onSendFilesToRunner: (files: string[], preferredPluginId?: string) => void;
  onNotify: (msg: string) => void;
}

export function DesignHubPage({
  platform,
  subTab,
  onChangeSubTab,
  autosaveSnapshot,
  autosaveLoading,
  onRefreshAutosave,
  onToggleAutosaveVerify,
  onSaveAutosaveGuardConfig,
  fontShelf,
  onAddFontFolder,
  onRemoveFontFolder,
  onCreateFontGroup,
  onUpdateFontLicenseTag,
  onToggleFontTempActivation,
  onExportGlyphIndex,
  onRefreshAipBridge,
  aipBridgeStatus,
  syncingGlyphIndex,
  onSendFilesToRunner,
  onNotify,
}: DesignHubPageProps) {
  const mappedFonts: FontAsset[] = (fontShelf?.fonts ?? []).map(
    mapBackendFontAsset
  );

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedTabs
          id="design-hub-tabs"
          value={subTab}
          onChange={(v) => onChangeSubTab(v as DesignSubTab)}
          options={[
            { id: "autosave", label: "自动保存" },
            { id: "fonts", label: "字体管理" },
            { id: "recovery", label: "转曲还原" },
            { id: "toolkit", label: "效率百宝箱" },
          ]}
        />
      </div>

      <Suspense
        fallback={
          <div className="apple-group-padded p-6 text-center text-[12.5px] text-[var(--ink-muted)]">
            正在载入设计工具模块…
          </div>
        }
      >
        {subTab === "autosave" && (
          <AutosaveGuardView
            platform={platform}
            snapshot={autosaveSnapshot}
            loading={autosaveLoading}
            onRefresh={onRefreshAutosave}
            onToggleVerify={onToggleAutosaveVerify}
            onSaveGuardConfig={onSaveAutosaveGuardConfig}
          />
        )}

        {subTab === "fonts" && (
          <FontShelfView
            fonts={mappedFonts}
            groups={fontShelf?.groups ?? []}
            localFolders={fontShelf?.local_folders ?? []}
            onAddLocalFontFolder={onAddFontFolder}
            onRemoveLocalFontFolder={onRemoveFontFolder}
            onCreateGroup={onCreateFontGroup}
            onUpdateLicenseTag={onUpdateFontLicenseTag}
            onToggleTempActivation={onToggleFontTempActivation}
            onExportGlyphIndex={onExportGlyphIndex}
          />
        )}

        {subTab === "recovery" && platform === "windows" && (
          <section className="apple-group-padded space-y-2 p-5">
            <h2 className="text-sm font-semibold">Illustrator 原生转曲还原</h2>
            <p className="text-[13px] text-[var(--ink-secondary)]">
              CTTextRecovery.aip 当前提供 macOS 版。Windows 可使用字体管理与离线 OCR。
            </p>
            <button
              type="button"
              onClick={() => onChangeSubTab("fonts")}
              className="apple-btn apple-btn-secondary h-8 px-3 text-[12px]"
            >
              打开字体管理
            </button>
          </section>
        )}
        {subTab === "recovery" && platform !== "windows" && (
          <IllustratorRecoveryView
            status={aipBridgeStatus}
            syncing={syncingGlyphIndex}
            onSyncGlyphIndex={onExportGlyphIndex}
            onRefreshBridge={onRefreshAipBridge}
            onActivateFont={(fontId) => onToggleFontTempActivation(fontId, true)}
            onGoToFonts={() => onChangeSubTab("fonts")}
            onNotify={onNotify}
          />
        )}

        {subTab === "toolkit" && (
          <UtilityToolkitView
            platform={platform}
            onSendFilesToRunner={onSendFilesToRunner}
            onNotify={onNotify}
          />
        )}
      </Suspense>
    </div>
  );
}
