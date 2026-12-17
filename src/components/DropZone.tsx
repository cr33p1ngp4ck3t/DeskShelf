import type { EnvironmentInfo } from "../types";
import { PackageDropIcon, UploadArrowIcon } from "./Icons";

interface DropZoneProps {
  isDraggingOver: boolean;
  isBusy: boolean;
  onBrowseFile: () => void;
  envInfo: EnvironmentInfo | null;
}

const SUPPORTED_FORMATS = [".tar.gz", ".tgz", ".tar.xz", ".zip", ".AppImage", "ELF / Script"];

export function DropZone({
  isDraggingOver,
  isBusy,
  onBrowseFile,
  envInfo,
}: DropZoneProps) {
  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-5 py-6">
      <div
        className="adw-card relative flex flex-col items-center justify-center rounded-2xl border-2 border-dashed px-8 py-14 text-center transition-all duration-150"
        style={{
          borderColor: isDraggingOver ? "var(--adw-accent)" : "var(--adw-border-strong)",
          backgroundColor: isDraggingOver ? "var(--adw-accent-soft)" : "var(--adw-card-bg)",
          transform: isDraggingOver ? "scale(1.01)" : "scale(1)",
        }}
      >
        <div
          className="mb-5 flex h-16 w-16 items-center justify-center rounded-2xl transition-colors"
          style={{
            backgroundColor: isDraggingOver ? "var(--adw-accent)" : "var(--adw-accent-soft)",
            color: isDraggingOver ? "#ffffff" : "var(--adw-accent)",
          }}
        >
          {isBusy ? (
            <div className="h-7 w-7 animate-spin rounded-full border-3 border-current border-t-transparent" />
          ) : isDraggingOver ? (
            <UploadArrowIcon className="h-8 w-8" />
          ) : (
            <PackageDropIcon className="h-8 w-8" />
          )}
        </div>

        <h1 className="text-xl font-bold tracking-tight">
          {isBusy
            ? "Inspecting package contents… Large archives may take a few minutes."
            : isDraggingOver
              ? "Release to inspect archive, AppImage, or binary"
              : "Drop a portable archive, AppImage, or binary"}
        </h1>

        <p
          className="mt-2 max-w-md text-sm leading-relaxed"
          style={{ color: "var(--adw-fg-muted)" }}
        >
          DeskShelf extracts app archives into{" "}
          <code className="rounded px-1 py-0.5 text-xs font-mono" style={{ backgroundColor: "var(--adw-inset-bg)" }}>
            {envInfo?.appsDir ?? "~/.local/share/dropshelf/apps"}
          </code>
          , detects the primary executable, icon, and{" "}
          <code className="rounded px-1 py-0.5 text-xs font-mono" style={{ backgroundColor: "var(--adw-inset-bg)" }}>
            StartupWMClass
          </code>
          , and integrates cleanly with GNOME. Archives without an app executable can be installed to a folder you choose.
        </p>

        <div className="mt-6 flex flex-wrap items-center justify-center gap-2">
          <button
            type="button"
            disabled={isBusy}
            onClick={onBrowseFile}
            className="adw-btn-pill inline-flex items-center gap-2 rounded-full px-5 py-2.5 text-sm font-semibold shadow-sm cursor-pointer disabled:opacity-50"
            style={{
              backgroundColor: "var(--adw-accent)",
              color: "var(--adw-accent-fg)",
            }}
          >
            <UploadArrowIcon className="h-4 w-4" />
            <span>Choose Archive or Binary…</span>
          </button>
        </div>

        <div className="mt-7 flex flex-wrap items-center justify-center gap-1.5">
          {SUPPORTED_FORMATS.map((fmt) => (
            <span
              key={fmt}
              className="rounded-full border px-2.5 py-0.5 text-[11px] font-medium font-mono"
              style={{
                backgroundColor: "var(--adw-inset-bg)",
                borderColor: "var(--adw-border)",
                color: "var(--adw-fg-muted)",
              }}
            >
              {fmt}
            </span>
          ))}
        </div>
      </div>

      {/* Subtle environment footer */}
      {envInfo && (
        <div
          className="flex flex-wrap items-center justify-between gap-2 rounded-xl border px-4 py-2.5 text-xs"
          style={{
            backgroundColor: "var(--adw-card-bg)",
            borderColor: "var(--adw-border)",
            color: "var(--adw-fg-muted)",
          }}
        >
          <span className="truncate">
            Desktop files:{" "}
            <code className="font-mono text-[11px]" style={{ color: "var(--adw-fg)" }}>
              {envInfo.applicationsDir}
            </code>
          </span>
          <span className="flex items-center gap-2">
            {!envInfo.localBinInPath && (
              <span style={{ color: "var(--adw-warning)" }}>
                {envInfo.localBinDir} is not on current PATH
              </span>
            )}
            {envInfo.isFlatpakSandbox && (
              <span
                className="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                style={{
                  backgroundColor: "var(--adw-warning-soft)",
                  color: "var(--adw-warning)",
                }}
              >
                Flatpak Mode (inotify refresh)
              </span>
            )}
          </span>
        </div>
      )}
    </div>
  );
}
