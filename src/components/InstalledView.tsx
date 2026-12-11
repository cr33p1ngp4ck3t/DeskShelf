import { useMemo, useState } from "react";
import type {
  DiagnosticsState,
  EnvironmentInfo,
  InstalledApp,
  OperationSummary,
  UpdateMetadataRequest,
} from "../types";
import { AppCard } from "./AppCard";
import { EditAppModal } from "./EditAppModal";
import {
  AppsGridIcon,
  CheckCircleIcon,
  CloseIcon,
  FileTextIcon,
  SearchIcon,
  UploadArrowIcon,
} from "./Icons";

interface InstalledViewProps {
  apps: InstalledApp[];
  envInfo: EnvironmentInfo | null;
  busySlug: string | null;
  lastSummary: OperationSummary | null;
  onDismissSummary: () => void;
  onOpenDiagnostics: (diag: DiagnosticsState) => void;
  onGoToInstall: () => void;
  onLaunch: (slug: string) => void;
  onUpdateArchive: (slug: string) => void;
  onSaveMetadata: (request: UpdateMetadataRequest) => Promise<void>;
  onViewLogs: (app: InstalledApp) => void;
  onUninstall: (slug: string) => void;
}

export function InstalledView({
  apps,
  envInfo,
  busySlug,
  lastSummary,
  onDismissSummary,
  onOpenDiagnostics,
  onGoToInstall,
  onLaunch,
  onUpdateArchive,
  onSaveMetadata,
  onViewLogs,
  onUninstall,
}: InstalledViewProps) {
  const [query, setQuery] = useState("");
  const [editingApp, setEditingApp] = useState<InstalledApp | null>(null);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return apps;
    return apps.filter(
      (a) =>
        a.name.toLowerCase().includes(q) ||
        a.slug.toLowerCase().includes(q) ||
        a.startupWmClass.toLowerCase().includes(q) ||
        a.categories.toLowerCase().includes(q),
    );
  }, [apps, query]);

  if (apps.length === 0) {
    return (
      <div className="mx-auto flex max-w-md flex-col items-center justify-center py-16 text-center">
        <div
          className="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl"
          style={{
            backgroundColor: "var(--adw-inset-bg)",
            color: "var(--adw-fg-muted)",
          }}
        >
          <AppsGridIcon className="h-7 w-7" />
        </div>
        <h2 className="text-lg font-bold">No Apps Installed Yet</h2>
        <p className="mt-1.5 text-sm" style={{ color: "var(--adw-fg-muted)" }}>
          Drop a portable archive, AppImage, or binary on the Install tab to integrate it with
          GNOME and track it here.
        </p>
        <button
          type="button"
          onClick={onGoToInstall}
          className="adw-btn-pill mt-5 inline-flex items-center gap-2 rounded-full px-4 py-2 text-sm font-semibold text-white cursor-pointer"
          style={{ backgroundColor: "var(--adw-accent)" }}
        >
          <UploadArrowIcon className="h-4 w-4" />
          <span>Install an App</span>
        </button>
      </div>
    );
  }

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 pb-8">
      {/* Install / Update Result Banner */}
      {lastSummary && (
        <div
          className="adw-card flex flex-wrap items-center justify-between gap-3 rounded-xl px-4 py-3"
          style={{
            borderColor: "var(--adw-success)",
            backgroundColor: "var(--adw-card-bg)",
          }}
        >
          <div className="flex min-w-0 items-start gap-2.5">
            <CheckCircleIcon
              className="mt-0.5 h-4.5 w-4.5 shrink-0"
              style={{ color: "var(--adw-success)" }}
            />
            <div className="min-w-0">
              <div className="text-xs font-bold">
                {lastSummary.app.name} desktop integration completed
              </div>
              <div className="mt-0.5 text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
                {lastSummary.desktopDbStatus} {lastSummary.iconCacheStatus}
              </div>
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={() =>
                onOpenDiagnostics({
                  title: `${lastSummary.app.name} — Diagnostics Log`,
                  subtitle: `Desktop & icon cache results (${lastSummary.isFlatpakSandbox ? "Flatpak Sandbox" : "Native Host"})`,
                  logPath: lastSummary.logFilePath,
                  lines: lastSummary.diagnosticsLog,
                })
              }
              className="adw-btn-pill inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-semibold cursor-pointer"
              style={{
                backgroundColor: "var(--adw-inset-bg)",
                borderColor: "var(--adw-border-strong)",
              }}
            >
              <FileTextIcon className="h-3.5 w-3.5" />
              <span>Diagnostics Log</span>
            </button>
            <button
              type="button"
              onClick={onDismissSummary}
              title="Dismiss banner"
              className="rounded-full p-1 cursor-pointer"
              style={{ color: "var(--adw-fg-muted)" }}
            >
              <CloseIcon className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Search bar */}
      <div className="relative">
        <SearchIcon
          className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2"
          style={{ color: "var(--adw-fg-muted)" }}
        />
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={`Filter ${apps.length} installed app${apps.length === 1 ? "" : "s"} by name, slug, or WMClass…`}
          className="adw-input w-full rounded-xl py-2.5 pl-10 pr-4 text-sm"
        />
      </div>

      {/* App Cards */}
      {filtered.length === 0 ? (
        <div className="py-12 text-center text-sm" style={{ color: "var(--adw-fg-muted)" }}>
          No installed apps match “{query}”.
        </div>
      ) : (
        <div className="space-y-3">
          {filtered.map((app) => (
            <AppCard
              key={app.slug}
              app={app}
              isBusy={busySlug === app.slug}
              onLaunch={onLaunch}
              onUpdateArchive={onUpdateArchive}
              onEditMetadata={setEditingApp}
              onViewLogs={onViewLogs}
              onUninstall={onUninstall}
            />
          ))}
        </div>
      )}

      {editingApp && (
        <EditAppModal
          app={editingApp}
          envInfo={envInfo}
          isSaving={busySlug === editingApp.slug}
          onClose={() => setEditingApp(null)}
          onSave={async (req) => {
            await onSaveMetadata(req);
            setEditingApp(null);
          }}
        />
      )}
    </div>
  );
}
