import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  discardStaging,
  getAppLogs,
  getEnvironmentInfo,
  installArchive,
  inspectSource,
  installApp,
  launchApp,
  listInstalledApps,
  pickArchiveOrBinary,
  uninstallApp,
  updateAppArchive,
  updateAppMetadata,
} from "./api";
import { DiagnosticsDrawer } from "./components/DiagnosticsDrawer";
import { HeaderBar } from "./components/HeaderBar";
import { InstalledView } from "./components/InstalledView";
import { InstallView } from "./components/InstallView";
import { ToastBanner } from "./components/ToastBanner";
import type {
  ActiveTab,
  DiagnosticsState,
  EnvironmentInfo,
  InspectionResult,
  InstallRequest,
  InstalledApp,
  OperationSummary,
  ThemeMode,
  ToastMessage,
  UpdateMetadataRequest,
} from "./types";

function formatError(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

export function App() {
  const [activeTab, setActiveTab] = useState<ActiveTab>("install");
  const [themeMode, setThemeMode] = useState<ThemeMode>("system");
  const [envInfo, setEnvInfo] = useState<EnvironmentInfo | null>(null);
  const [installedApps, setInstalledApps] = useState<InstalledApp[]>([]);
  const [inspection, setInspection] = useState<InspectionResult | null>(null);
  const [isDraggingOver, setIsDraggingOver] = useState(false);
  const [isInspecting, setIsInspecting] = useState(false);
  const [isInstalling, setIsInstalling] = useState(false);
  const [busySlug, setBusySlug] = useState<string | null>(null);
  const [toast, setToast] = useState<ToastMessage | null>(null);
  const [lastSummary, setLastSummary] = useState<OperationSummary | null>(null);
  const [diagnostics, setDiagnostics] = useState<DiagnosticsState | null>(null);

  const toastTimerRef = useRef<number | null>(null);
  const stagingIdRef = useRef<string | null>(null);
  const busyInspectingRef = useRef(false);
  stagingIdRef.current = inspection?.stagingId ?? null;
  busyInspectingRef.current = isInspecting || isInstalling;

  const showToast = useCallback(
    (
      kind: ToastMessage["kind"],
      title: string,
      detail?: string,
      toastDiagnostics?: DiagnosticsState,
    ) => {
      if (toastTimerRef.current) {
        window.clearTimeout(toastTimerRef.current);
      }
      setToast({ id: Date.now(), kind, title, detail, diagnostics: toastDiagnostics });
      toastTimerRef.current = window.setTimeout(() => {
        setToast(null);
      }, 7500);
    },
    [],
  );

  const refreshInstalled = useCallback(async () => {
    try {
      const apps = await listInstalledApps();
      setInstalledApps(apps);
    } catch (err) {
      showToast("error", "Failed to load installed apps", formatError(err));
    }
  }, [showToast]);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", themeMode);
  }, [themeMode]);

  useEffect(() => {
    getEnvironmentInfo()
      .then(setEnvInfo)
      .catch(() => {});
    refreshInstalled();
  }, [refreshInstalled]);

  const handleInspectPath = useCallback(
    async (filePath: string) => {
      if (busyInspectingRef.current) return;
      const previousStaging = stagingIdRef.current;
      setActiveTab("install");
      setInspection(null);
      setIsInspecting(true);
      busyInspectingRef.current = true;
      try {
        if (previousStaging) {
          discardStaging(previousStaging).catch(() => {});
        }
        const result = await inspectSource(filePath);
        setInspection(result);
      } catch (err) {
        showToast("error", "Could not inspect package", formatError(err));
      } finally {
        setIsInspecting(false);
        busyInspectingRef.current = false;
      }
    },
    [showToast],
  );

  // Subscribe to native Tauri v2 window drag-and-drop events (tauri://drag-drop).
  useEffect(() => {
    let unlistenFn: (() => void) | undefined;
    let cancelled = false;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (cancelled) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          setIsDraggingOver(true);
        } else if (payload.type === "leave") {
          setIsDraggingOver(false);
        } else if (payload.type === "drop") {
          setIsDraggingOver(false);
          const firstPath = payload.paths?.[0];
          if (firstPath) {
            void handleInspectPath(firstPath);
          }
        }
      })
      .then((unlisten) => {
        if (cancelled) {
          unlisten();
        } else {
          unlistenFn = unlisten;
        }
      })
      .catch((err) => {
        console.error("Failed to attach Tauri drag-drop listener:", err);
      });

    return () => {
      cancelled = true;
      if (unlistenFn) unlistenFn();
    };
  }, [handleInspectPath]);

  const handleBrowseFile = async () => {
    try {
      const picked = await pickArchiveOrBinary();
      if (picked) {
        await handleInspectPath(picked);
      }
    } catch (err) {
      showToast("error", "File dialog failed", formatError(err));
    }
  };

  const handleCancelInspection = async () => {
    const id = inspection?.stagingId;
    setInspection(null);
    if (id) {
      discardStaging(id).catch(() => {});
    }
  };

  const handleInstall = async (request: InstallRequest) => {
    setIsInstalling(true);
    busyInspectingRef.current = true;
    try {
      const summary = await installApp(request);
      setInspection(null);
      setLastSummary(summary);
      await refreshInstalled();
      setActiveTab("installed");
      showToast(
        "success",
        `Installed ${summary.app.name}`,
        `${summary.desktopDbStatus} ${summary.iconCacheStatus}`,
        {
          title: `${summary.app.name} — Diagnostics Log`,
          subtitle: "Install, icon validation, and GNOME cache update output",
          logPath: summary.logFilePath,
          lines: summary.diagnosticsLog,
        },
      );
    } catch (err) {
      showToast("error", "Installation failed", formatError(err));
    } finally {
      setIsInstalling(false);
      busyInspectingRef.current = false;
    }
  };

  const handleInstallArchive = async (stagingId: string, destinationPath: string) => {
    setIsInstalling(true);
    busyInspectingRef.current = true;
    try {
      const installedTo = await installArchive(stagingId, destinationPath);
      setInspection(null);
      showToast("success", "Archive extracted", installedTo);
    } catch (err) {
      showToast("error", "Could not install archive", formatError(err));
    } finally {
      setIsInstalling(false);
      busyInspectingRef.current = false;
    }
  };

  const handleLaunch = async (slug: string) => {
    setBusySlug(slug);
    try {
      await launchApp(slug);
      const target = installedApps.find((a) => a.slug === slug);
      showToast("info", `Launched ${target?.name ?? slug}`);
    } catch (err) {
      showToast("error", "Failed to launch app", formatError(err));
    } finally {
      setBusySlug(null);
    }
  };

  const handleUpdateArchive = async (slug: string) => {
    try {
      const picked = await pickArchiveOrBinary();
      if (!picked) return;
      setBusySlug(slug);
      const summary = await updateAppArchive(slug, picked);
      setLastSummary(summary);
      await refreshInstalled();
      showToast(
        "success",
        `Updated ${summary.app.name}`,
        `Preserved desktop entry and StartupWMClass (${summary.app.startupWmClass || "none"}).`,
        {
          title: `${summary.app.name} — Update Diagnostics`,
          subtitle: "Update extraction, icon validation, and GNOME cache output",
          logPath: summary.logFilePath,
          lines: summary.diagnosticsLog,
        },
      );
    } catch (err) {
      showToast("error", "Update failed", formatError(err));
    } finally {
      setBusySlug(null);
    }
  };

  const handleSaveMetadata = async (request: UpdateMetadataRequest) => {
    setBusySlug(request.slug);
    try {
      const summary = await updateAppMetadata(request);
      setLastSummary(summary);
      await refreshInstalled();
      showToast(
        "success",
        `Saved ${summary.app.name}`,
        `${summary.desktopDbStatus} ${summary.iconCacheStatus}`,
        {
          title: `${summary.app.name} — Metadata Update Log`,
          subtitle: "Desktop entry, StartupWMClass, and icon cache output",
          logPath: summary.logFilePath,
          lines: summary.diagnosticsLog,
        },
      );
    } catch (err) {
      showToast("error", "Failed to update desktop entry", formatError(err));
      throw err;
    } finally {
      setBusySlug(null);
    }
  };

  const handleViewLogs = async (app: InstalledApp) => {
    try {
      const lines = await getAppLogs(app.slug);
      setDiagnostics({
        title: `${app.name} — Diagnostics Log`,
        subtitle: `Recorded install, update, and cache commands for ${app.slug}`,
        logPath: app.logFilePath,
        lines: lines.length > 0 ? lines : app.diagnosticsLog,
      });
    } catch {
      setDiagnostics({
        title: `${app.name} — Diagnostics Log`,
        subtitle: `Cached diagnostics for ${app.slug}`,
        logPath: app.logFilePath,
        lines: app.diagnosticsLog,
      });
    }
  };

  const handleUninstall = async (slug: string) => {
    setBusySlug(slug);
    try {
      const targetName = installedApps.find((a) => a.slug === slug)?.name ?? slug;
      const dbStatus = await uninstallApp(slug);
      if (lastSummary?.app.slug === slug) {
        setLastSummary(null);
      }
      if (diagnostics?.title.startsWith(`${targetName} —`)) {
        setDiagnostics(null);
      }
      await refreshInstalled();
      showToast("success", `Removed ${targetName}`, dbStatus);
    } catch (err) {
      showToast("error", "Uninstall failed", formatError(err));
    } finally {
      setBusySlug(null);
    }
  };

  const handleCycleTheme = () => {
    setThemeMode((prev) =>
      prev === "system" ? "light" : prev === "light" ? "dark" : "system",
    );
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <HeaderBar
        activeTab={activeTab}
        onTabChange={setActiveTab}
        installedCount={installedApps.length}
        themeMode={themeMode}
        onCycleTheme={handleCycleTheme}
        envInfo={envInfo}
      />

      <main className="flex-1 overflow-y-auto px-5 py-5">
        {activeTab === "install" ? (
          <InstallView
            inspection={inspection}
            isDraggingOver={isDraggingOver}
            isInspecting={isInspecting}
            isInstalling={isInstalling}
            envInfo={envInfo}
            onBrowseFile={handleBrowseFile}
            onCancelInspection={handleCancelInspection}
            onInstall={handleInstall}
            onInstallArchive={handleInstallArchive}
          />
        ) : (
          <InstalledView
            apps={installedApps}
            envInfo={envInfo}
            busySlug={busySlug}
            lastSummary={lastSummary}
            onDismissSummary={() => setLastSummary(null)}
            onOpenDiagnostics={setDiagnostics}
            onGoToInstall={() => setActiveTab("install")}
            onLaunch={handleLaunch}
            onUpdateArchive={handleUpdateArchive}
            onSaveMetadata={handleSaveMetadata}
            onViewLogs={handleViewLogs}
            onUninstall={handleUninstall}
          />
        )}
      </main>

      <ToastBanner
        toast={toast}
        onDismiss={() => setToast(null)}
        onOpenDiagnostics={(diag) => setDiagnostics(diag)}
      />

      {diagnostics && (
        <DiagnosticsDrawer
          diagnostics={diagnostics}
          onClose={() => setDiagnostics(null)}
        />
      )}
    </div>
  );
}

export default App;
