import { useState } from "react";
import { resolveIconSrc } from "../api";
import type { InstalledApp } from "../types";
import {
  AlertIcon,
  EditIcon,
  FileTextIcon,
  PlayIcon,
  RefreshIcon,
  TerminalIcon,
  TrashIcon,
} from "./Icons";

interface AppCardProps {
  app: InstalledApp;
  isBusy: boolean;
  onLaunch: (slug: string) => void;
  onUpdateArchive: (slug: string) => void;
  onEditMetadata: (app: InstalledApp) => void;
  onViewLogs: (app: InstalledApp) => void;
  onUninstall: (slug: string) => void;
}

function formatDate(iso: string): string {
  if (!iso) return "";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return iso;
  return parsed.toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function AppCard({
  app,
  isBusy,
  onLaunch,
  onUpdateArchive,
  onEditMetadata,
  onViewLogs,
  onUninstall,
}: AppCardProps) {
  const [confirmingUninstall, setConfirmingUninstall] = useState(false);
  const iconSrc = resolveIconSrc(app.iconPreviewDataUrl, app.iconPath);

  return (
    <div className="adw-card rounded-xl p-4 transition-colors">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        {/* Left: Icon + Metadata */}
        <div className="flex min-w-0 items-start gap-3.5">
          <div
            className="flex h-13 w-13 shrink-0 items-center justify-center overflow-hidden rounded-xl border text-lg font-bold"
            style={{
              backgroundColor: "var(--adw-inset-bg)",
              borderColor: "var(--adw-border)",
              color: "var(--adw-accent)",
            }}
          >
            {iconSrc ? (
              <img
                src={iconSrc}
                alt={`${app.name} icon`}
                className="h-10 w-10 object-contain"
              />
            ) : (
              <span>{app.name.slice(0, 1).toUpperCase()}</span>
            )}
          </div>

          <div className="min-w-0 space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="truncate text-base font-bold leading-snug">{app.name}</h3>

              {!app.healthy && (
                <span
                  className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold"
                  style={{
                    backgroundColor: "var(--adw-destructive-soft)",
                    color: "var(--adw-destructive)",
                  }}
                >
                  <AlertIcon className="h-3 w-3" />
                  Missing file
                </span>
              )}

              {app.binSymlinkPath && (
                <span
                  className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-mono"
                  title={`CLI symlink: ${app.binSymlinkPath}`}
                  style={{
                    backgroundColor: "var(--adw-inset-bg)",
                    borderColor: "var(--adw-border)",
                    color: "var(--adw-fg-muted)",
                  }}
                >
                  <TerminalIcon className="h-3 w-3" />
                  {app.slug}
                </span>
              )}
            </div>

            {app.comment && (
              <p className="truncate text-xs" style={{ color: "var(--adw-fg-muted)" }}>
                {app.comment}
              </p>
            )}

            <div
              className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]"
              style={{ color: "var(--adw-fg-muted)" }}
            >
              <span className="font-mono" title="StartupWMClass">
                WMClass:{" "}
                <strong style={{ color: "var(--adw-fg)" }}>
                  {app.startupWmClass || "—"}
                </strong>
              </span>
              <span className="font-mono">{app.categories}</span>
              <span>Updated {formatDate(app.updatedAt)}</span>
            </div>
          </div>
        </div>

        {/* Right: Actions */}
        <div className="flex shrink-0 flex-wrap items-center gap-2">
          {confirmingUninstall ? (
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={isBusy}
                onClick={() => setConfirmingUninstall(false)}
                className="adw-btn-pill rounded-full border px-3 py-1.5 text-xs font-semibold cursor-pointer"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border-strong)",
                }}
              >
                Keep
              </button>
              <button
                type="button"
                disabled={isBusy}
                onClick={() => {
                  setConfirmingUninstall(false);
                  onUninstall(app.slug);
                }}
                className="adw-btn-pill rounded-full px-3.5 py-1.5 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
                style={{
                  backgroundColor: "var(--adw-destructive)",
                }}
              >
                Confirm Remove
              </button>
            </div>
          ) : (
            <>
              <button
                type="button"
                disabled={isBusy || !app.healthy}
                onClick={() => onLaunch(app.slug)}
                className="adw-btn-pill inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold cursor-pointer disabled:opacity-45"
                style={{
                  backgroundColor: "var(--adw-accent)",
                  color: "var(--adw-accent-fg)",
                }}
              >
                <PlayIcon className="h-3 w-3" />
                <span>Launch</span>
              </button>

              <button
                type="button"
                disabled={isBusy}
                onClick={() => onUpdateArchive(app.slug)}
                title="Extract a newer archive over this app while keeping its .desktop entry and StartupWMClass"
                className="adw-btn-pill inline-flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-semibold cursor-pointer disabled:opacity-45"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border-strong)",
                }}
              >
                <RefreshIcon className="h-3.5 w-3.5" />
                <span>Update</span>
              </button>

              <button
                type="button"
                disabled={isBusy}
                onClick={() => onEditMetadata(app)}
                title="Edit desktop entry, executable, icon, or StartupWMClass"
                className="adw-btn-pill inline-flex h-8 w-8 items-center justify-center rounded-full border cursor-pointer disabled:opacity-45"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border)",
                  color: "var(--adw-fg-muted)",
                }}
              >
                <EditIcon className="h-3.5 w-3.5" />
              </button>

              <button
                type="button"
                disabled={isBusy}
                onClick={() => onViewLogs(app)}
                title="View install/update diagnostics log"
                className="adw-btn-pill inline-flex items-center gap-1 rounded-full border px-2.5 py-1.5 text-xs font-semibold cursor-pointer disabled:opacity-45"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border)",
                  color: "var(--adw-fg-muted)",
                }}
              >
                <FileTextIcon className="h-3.5 w-3.5" />
                <span>Logs</span>
              </button>

              <button
                type="button"
                disabled={isBusy}
                onClick={() => setConfirmingUninstall(true)}
                title="Uninstall app and remove desktop entry"
                className="adw-btn-pill inline-flex h-8 w-8 items-center justify-center rounded-full border cursor-pointer disabled:opacity-45"
                style={{
                  backgroundColor: "var(--adw-destructive-soft)",
                  borderColor: "transparent",
                  color: "var(--adw-destructive)",
                }}
              >
                <TrashIcon className="h-3.5 w-3.5" />
              </button>
            </>
          )}
        </div>
      </div>

      {/* Subtle path details line */}
      <div
        className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 border-t pt-2.5 text-[11px] font-mono"
        style={{
          borderColor: "var(--adw-border)",
          color: "var(--adw-fg-muted)",
        }}
      >
        <span className="truncate max-w-full" title={app.execPath}>
          Exec: {app.execRelPath}
        </span>
        <span className="truncate max-w-full" title={app.desktopFilePath}>
          Desktop: {app.desktopFilePath.split("/").pop()}
        </span>
      </div>
    </div>
  );
}
