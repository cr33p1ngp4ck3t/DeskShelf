import { useState } from "react";
import { inspectIconPreview, pickCustomIcon, resolveIconSrc } from "../api";
import type { EnvironmentInfo, InspectionResult, InstallRequest } from "../types";
import { CheckCircleIcon, ImageIcon, TerminalIcon } from "./Icons";

interface InspectPanelProps {
  inspection: InspectionResult;
  envInfo: EnvironmentInfo | null;
  isInstalling: boolean;
  onCancel: () => void;
  onInstall: (req: InstallRequest) => void;
  onInstallArchive: (stagingId: string, destinationPath: string) => void;
}

const CATEGORY_PRESETS = [
  "Utility;",
  "Development;",
  "Development;IDE;",
  "Graphics;",
  "Network;",
  "AudioVideo;",
  "Office;",
  "System;",
  "Game;",
];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function toSlug(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "") || "app";
}

function isReverseDnsWmClass(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed || /\s|[\/\\]|\.\./.test(trimmed)) return false;
  const parts = trimmed.split(".");
  return parts.length >= 3 && parts.every((seg) => /^[A-Za-z0-9_-]+$/.test(seg));
}

export function InspectPanel({
  inspection,
  envInfo,
  isInstalling,
  onCancel,
  onInstall,
  onInstallArchive,
}: InspectPanelProps) {
  const [appName, setAppName] = useState(inspection.suggestedName);
  const [slug, setSlug] = useState(inspection.suggestedSlug);
  const [slugEditedManually, setSlugEditedManually] = useState(false);
  const [comment, setComment] = useState(inspection.suggestedComment);
  const [categories, setCategories] = useState(inspection.suggestedCategories);
  const [execRelPath, setExecRelPath] = useState(
    inspection.selectedExecutable ?? inspection.executables[0]?.relativePath ?? "",
  );
  const [selectedIconPath, setSelectedIconPath] = useState<string | null>(
    inspection.selectedIcon,
  );
  const [customIconPreview, setCustomIconPreview] = useState<string | null>(null);
  const [startupWmClass, setStartupWmClass] = useState(inspection.wmClass.value);
  const [createBinSymlink, setCreateBinSymlink] = useState(true);
  const [showPreInstallLogs, setShowPreInstallLogs] = useState(false);
  const [destinationPath, setDestinationPath] = useState("");
  const [installAsApp, setInstallAsApp] = useState(false);

  const selectedIconCandidate = inspection.icons.find(
    (icon) => icon.absolutePath === selectedIconPath,
  );
  const previewSrc = selectedIconPath
    ? resolveIconSrc(
        selectedIconCandidate?.previewDataUrl ?? customIconPreview,
        selectedIconPath,
      )
    : null;

  const handleNameChange = (value: string) => {
    setAppName(value);
    if (!slugEditedManually) {
      setSlug(toSlug(value));
    }
  };

  const handlePickCustomIcon = async () => {
    const picked = await pickCustomIcon();
    if (!picked) return;
    setSelectedIconPath(picked);
    try {
      const dataUrl = await inspectIconPreview(picked);
      setCustomIconPreview(dataUrl);
    } catch {
      setCustomIconPreview(null);
    }
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!execRelPath.trim()) return;
    onInstall({
      stagingId: inspection.stagingId,
      sourceFilename: inspection.sourceFilename,
      appName: appName.trim(),
      slug: toSlug(slug),
      comment: comment.trim(),
      categories: categories.trim() || "Utility;",
      execRelPath,
      iconSourcePath: selectedIconPath,
      startupWmClass: startupWmClass.trim(),
      createBinSymlink,
      inspectionLogs: inspection.inspectionLogs,
    });
  };

  const normalizedSlug = toSlug(slug);
  const trimmedWm = startupWmClass.trim();
  const desktopFilename = isReverseDnsWmClass(trimmedWm)
    ? `${trimmedWm}.desktop`
    : `dropshelf-${normalizedSlug}.desktop`;

  if (inspection.executables.length === 0 && !installAsApp) {
    const folderName =
      inspection.strippedWrapperDir?.split("/").at(-1) || inspection.suggestedName;
    const suggestedDestination = envInfo
      ? `${envInfo.themesDir}/${folderName}`
      : `~/.local/share/themes/${folderName}`;

    return (
      <form
        onSubmit={(event) => {
          event.preventDefault();
          onInstallArchive(inspection.stagingId, destinationPath.trim());
        }}
        className="mx-auto flex w-full max-w-2xl flex-col gap-4 pb-8"
      >
        <div className="adw-card rounded-xl p-5">
          <div className="flex items-center gap-2">
            <span
              className="rounded-md px-2 py-0.5 text-[11px] font-bold uppercase"
              style={{
                backgroundColor: "var(--adw-accent-soft)",
                color: "var(--adw-accent)",
              }}
            >
              {inspection.archiveKind}
            </span>
            <h2 className="truncate text-sm font-semibold">{inspection.sourceFilename}</h2>
          </div>
          <p className="mt-1 text-xs" style={{ color: "var(--adw-fg-muted)" }}>
            {inspection.fileCount} {inspection.fileCount === 1 ? "file" : "files"} · {formatBytes(inspection.totalSizeBytes)}
          </p>
          <p className="mt-3 text-sm" style={{ color: "var(--adw-fg-muted)" }}>
            No app executable was found. Choose where these files should be installed. For GNOME themes, a per-user location is suggested.
          </p>
          <label
            className="mt-4 block text-xs font-semibold"
            htmlFor="archive-destination"
          >
            Destination folder
          </label>
          <input
            id="archive-destination"
            type="text"
            required
            disabled={isInstalling}
            value={destinationPath}
            onChange={(event) => setDestinationPath(event.target.value)}
            placeholder={suggestedDestination}
            className="adw-input mt-1 w-full rounded-lg px-3 py-2 text-sm font-mono"
          />
          <p className="mt-1 text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
            Enter the full path. Parent folders are created; the destination folder must not already exist.
          </p>
          <div className="mt-5 flex justify-end gap-2.5">
            <button
              type="button"
              disabled={isInstalling}
              onClick={() => setInstallAsApp(true)}
              className="adw-btn-pill rounded-full px-3 py-2 text-xs font-semibold cursor-pointer disabled:opacity-50"
              style={{ color: "var(--adw-fg-muted)" }}
            >
              Set up as a desktop app
            </button>
            <button
              type="button"
              disabled={isInstalling}
              onClick={onCancel}
              className="adw-btn-pill rounded-full border px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-50"
              style={{
                backgroundColor: "var(--adw-card-bg)",
                borderColor: "var(--adw-border-strong)",
              }}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isInstalling || !destinationPath.trim()}
              className="adw-btn-pill rounded-full px-5 py-2 text-sm font-semibold shadow-sm cursor-pointer disabled:opacity-50"
              style={{
                backgroundColor: "var(--adw-accent)",
                color: "var(--adw-accent-fg)",
              }}
            >
              {isInstalling ? "Installing…" : "Install files"}
            </button>
          </div>
        </div>
      </form>
    );
  }

  return (
    <form onSubmit={handleSubmit} className="mx-auto flex w-full max-w-2xl flex-col gap-4 pb-8">
      {/* Inspection summary banner */}
      <div
        className="adw-card flex flex-wrap items-center justify-between gap-3 rounded-xl px-4 py-3"
      >
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <span
              className="rounded-md px-2 py-0.5 text-[11px] font-bold uppercase"
              style={{
                backgroundColor: "var(--adw-accent-soft)",
                color: "var(--adw-accent)",
              }}
            >
              {inspection.archiveKind}
            </span>
            <span className="truncate text-sm font-semibold">
              {inspection.sourceFilename}
            </span>
          </div>
          <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs" style={{ color: "var(--adw-fg-muted)" }}>
            <span>
              {inspection.fileCount} {inspection.fileCount === 1 ? "file" : "files"} ·{" "}
              {formatBytes(inspection.totalSizeBytes)}
            </span>
            {inspection.strippedWrapperDir && (
              <span className="inline-flex items-center gap-1" style={{ color: "var(--adw-success)" }}>
                <CheckCircleIcon className="h-3.5 w-3.5" />
                Stripped wrapper folder{" "}
                <code className="font-mono">{inspection.strippedWrapperDir}/</code>
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Group 1: Application Identity & Icon */}
      <section className="space-y-2">
        <h2 className="px-1 text-xs font-bold uppercase tracking-wider" style={{ color: "var(--adw-fg-muted)" }}>
          Application Identity & Icon
        </h2>
        <div className="adw-card divide-y rounded-xl" style={{ borderColor: "var(--adw-border)" }}>
          {/* Icon row */}
          <div className="flex flex-col gap-3 p-4 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex items-center gap-3.5">
              <div
                className="flex h-16 w-16 shrink-0 items-center justify-center overflow-hidden rounded-2xl border"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border)",
                }}
              >
                {previewSrc ? (
                  <img
                    src={previewSrc}
                    alt="App icon preview"
                    className="h-12 w-12 object-contain"
                  />
                ) : (
                  <ImageIcon className="h-7 w-7" style={{ color: "var(--adw-fg-muted)" }} />
                )}
              </div>
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="text-sm font-semibold">Desktop Icon</span>
                  {selectedIconCandidate?.extensionMismatch && (
                    <span
                      className="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                      style={{
                        backgroundColor: "var(--adw-warning-soft)",
                        color: "var(--adw-warning)",
                      }}
                    >
                      Header validated → .{selectedIconCandidate.format}
                    </span>
                  )}
                </div>
                <div className="truncate text-xs" style={{ color: "var(--adw-fg-muted)" }}>
                  {selectedIconCandidate
                    ? `${selectedIconCandidate.relativePath} (${
                        selectedIconCandidate.width && selectedIconCandidate.height
                          ? `${selectedIconCandidate.width}×${selectedIconCandidate.height} PNG`
                          : "SVG Vector"
                      })`
                    : selectedIconPath
                      ? `Custom: ${selectedIconPath.split("/").pop()}`
                      : "No icon selected"}
                </div>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={handlePickCustomIcon}
                className="adw-btn-pill rounded-lg border px-3 py-1.5 text-xs font-semibold cursor-pointer"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border-strong)",
                }}
              >
                Choose Custom Icon…
              </button>
              {selectedIconPath && (
                <button
                  type="button"
                  onClick={() => {
                    setSelectedIconPath(null);
                    setCustomIconPreview(null);
                  }}
                  className="adw-btn-pill rounded-lg px-2.5 py-1.5 text-xs font-medium cursor-pointer"
                  style={{ color: "var(--adw-fg-muted)" }}
                >
                  Clear
                </button>
              )}
            </div>
          </div>

          {/* Detected icon candidates strip */}
          {inspection.icons.length > 1 && (
            <div className="px-4 py-3">
              <div className="mb-2 text-[11px] font-semibold" style={{ color: "var(--adw-fg-muted)" }}>
                Detected icons inside package ({inspection.icons.length})
              </div>
              <div className="flex flex-wrap gap-2">
                {inspection.icons.slice(0, 8).map((icon) => {
                  const isSelected = icon.absolutePath === selectedIconPath;
                  const src = resolveIconSrc(icon.previewDataUrl, icon.absolutePath);
                  return (
                    <button
                      key={icon.absolutePath}
                      type="button"
                      onClick={() => {
                        setSelectedIconPath(icon.absolutePath);
                        setCustomIconPreview(null);
                      }}
                      title={icon.relativePath}
                      className="flex items-center gap-1.5 rounded-lg border px-2 py-1 text-[11px] cursor-pointer transition-colors"
                      style={{
                        backgroundColor: isSelected
                          ? "var(--adw-accent-soft)"
                          : "var(--adw-inset-bg)",
                        borderColor: isSelected ? "var(--adw-accent)" : "var(--adw-border)",
                      }}
                    >
                      {src && (
                        <img src={src} alt="" className="h-4 w-4 object-contain" />
                      )}
                      <span className="font-mono">
                        {icon.width && icon.height
                          ? `${icon.width}×${icon.height}`
                          : icon.format.toUpperCase()}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* Name & Slug */}
          <div className="grid gap-3 p-4 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-semibold">Application Name</label>
              <input
                type="text"
                required
                value={appName}
                onChange={(e) => handleNameChange(e.target.value)}
                placeholder="e.g. Antigravity IDE"
                className="adw-input w-full rounded-lg px-3 py-2 text-sm"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-semibold">
                App Slug
                <span className="ml-1 font-normal" style={{ color: "var(--adw-fg-muted)" }}>
                  (folder &amp; desktop ID)
                </span>
              </label>
              <input
                type="text"
                required
                value={slug}
                onChange={(e) => {
                  setSlugEditedManually(true);
                  setSlug(e.target.value);
                }}
                placeholder="antigravity-ide"
                className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
              />
              <div className="mt-1 truncate text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
                {envInfo?.applicationsDir ?? "~/.local/share/applications"}/{desktopFilename}
              </div>
            </div>
          </div>

          {/* Comment */}
          <div className="p-4">
            <label className="mb-1 block text-xs font-semibold">
              Description{" "}
              <span className="font-normal" style={{ color: "var(--adw-fg-muted)" }}>
                (optional)
              </span>
            </label>
            <input
              type="text"
              value={comment}
              onChange={(e) => setComment(e.target.value)}
              placeholder="Short description shown in GNOME App Grid"
              className="adw-input w-full rounded-lg px-3 py-2 text-sm"
            />
          </div>
        </div>
      </section>

      {/* Group 2: Executable & GNOME Integration */}
      <section className="space-y-2">
        <h2 className="px-1 text-xs font-bold uppercase tracking-wider" style={{ color: "var(--adw-fg-muted)" }}>
          Executable &amp; GNOME Integration
        </h2>
        <div className="adw-card divide-y rounded-xl" style={{ borderColor: "var(--adw-border)" }}>
          {/* Primary Binary Picker */}
          <div className="p-4">
            <div className="mb-1.5 flex items-center justify-between">
              <label className="text-xs font-semibold">Primary Executable</label>
              <span className="text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
                {inspection.executables.length} candidate
                {inspection.executables.length === 1 ? "" : "s"} detected
              </span>
            </div>

            {inspection.executables.length > 0 ? (
              <select
                value={execRelPath}
                onChange={(e) => setExecRelPath(e.target.value)}
                className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
              >
                {inspection.executables.map((exe) => (
                  <option key={exe.relativePath} value={exe.relativePath}>
                    {exe.relativePath} ({exe.isElf ? "ELF" : exe.isScript ? "Script" : "Exec"} ·{" "}
                    {formatBytes(exe.sizeBytes)} — {exe.reason})
                  </option>
                ))}
              </select>
            ) : (
              <div
                className="rounded-lg border px-3 py-2.5 text-xs"
                style={{
                  backgroundColor: "var(--adw-destructive-soft)",
                  borderColor: "var(--adw-destructive)",
                  color: "var(--adw-destructive)",
                }}
              >
                No ELF or executable script was detected automatically. Enter a relative path inside
                the extracted folder if needed:
                <input
                  type="text"
                  required
                  value={execRelPath}
                  onChange={(e) => setExecRelPath(e.target.value)}
                  placeholder="bin/my-app"
                  className="adw-input mt-2 w-full rounded-lg px-2.5 py-1.5 text-xs font-mono"
                />
              </div>
            )}
          </div>

          {/* StartupWMClass & Categories */}
          <div className="grid gap-3 p-4 sm:grid-cols-2">
            <div>
              <div className="mb-1 flex items-center justify-between gap-2">
                <label className="text-xs font-semibold">Window Class (StartupWMClass)</label>
                <span
                  className="truncate rounded-full px-2 py-0.5 text-[10px] font-medium"
                  title={inspection.wmClass.source}
                  style={{
                    backgroundColor: "var(--adw-accent-soft)",
                    color: "var(--adw-accent)",
                  }}
                >
                  {inspection.wmClass.source}
                </span>
              </div>
              <input
                type="text"
                value={startupWmClass}
                onChange={(e) => setStartupWmClass(e.target.value)}
                placeholder="e.g. antigravity-ide"
                className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
              />
              <p className="mt-1 text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
                Matches the running GNOME Wayland / X11 window to its dock icon.
              </p>
            </div>

            <div>
              <label className="mb-1 block text-xs font-semibold">Desktop Categories</label>
              <input
                type="text"
                list="dropshelf-category-presets"
                value={categories}
                onChange={(e) => setCategories(e.target.value)}
                placeholder="Utility;"
                className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
              />
              <datalist id="dropshelf-category-presets">
                {CATEGORY_PRESETS.map((cat) => (
                  <option key={cat} value={cat} />
                ))}
              </datalist>
              <div className="mt-1.5 flex flex-wrap gap-1">
                {["Utility;", "Development;IDE;", "Graphics;", "Network;"].map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setCategories(preset)}
                    className="rounded px-1.5 py-0.5 text-[10px] font-mono cursor-pointer border"
                    style={{
                      backgroundColor:
                        categories === preset ? "var(--adw-accent-soft)" : "var(--adw-inset-bg)",
                      borderColor:
                        categories === preset ? "var(--adw-accent)" : "var(--adw-border)",
                      color: categories === preset ? "var(--adw-accent)" : "var(--adw-fg-muted)",
                    }}
                  >
                    {preset}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* CLI Symlink Switch */}
          <label className="flex items-center justify-between gap-4 p-4 cursor-pointer">
            <div className="flex items-start gap-3">
              <TerminalIcon className="mt-0.5 h-5 w-5 shrink-0" style={{ color: "var(--adw-fg-muted)" }} />
              <div>
                <div className="text-sm font-semibold">
                  Symlink command into{" "}
                  <code className="font-mono text-xs">
                    {envInfo?.localBinDir ?? "~/.local/bin"}/{normalizedSlug}
                  </code>
                </div>
                <div className="text-xs" style={{ color: "var(--adw-fg-muted)" }}>
                  Launch the app directly from Terminal by typing{" "}
                  <code className="font-mono">{normalizedSlug}</code>.
                </div>
              </div>
            </div>

            <button
              type="button"
              role="switch"
              aria-checked={createBinSymlink}
              onClick={() => setCreateBinSymlink((v) => !v)}
              className="relative inline-flex h-6.5 w-11 shrink-0 items-center rounded-full transition-colors cursor-pointer"
              style={{
                backgroundColor: createBinSymlink ? "var(--adw-accent)" : "var(--adw-border-strong)",
              }}
            >
              <span
                className="inline-block h-5 w-5 rounded-full bg-white shadow transition-transform"
                style={{
                  transform: createBinSymlink ? "translateX(22px)" : "translateX(2px)",
                }}
              />
            </button>
          </label>
        </div>
      </section>

      {/* Collapsible Inspection Diagnostics preview */}
      {inspection.inspectionLogs.length > 0 && (
        <div className="adw-card overflow-hidden rounded-xl">
          <button
            type="button"
            onClick={() => setShowPreInstallLogs((v) => !v)}
            className="flex w-full items-center justify-between px-4 py-2.5 text-xs font-semibold cursor-pointer"
            style={{ color: "var(--adw-fg-muted)" }}
          >
            <span>Inspection Diagnostics ({inspection.inspectionLogs.length} entries)</span>
            <span>{showPreInstallLogs ? "Hide" : "Show"}</span>
          </button>
          {showPreInstallLogs && (
            <pre
              className="max-h-40 overflow-auto border-t p-3 text-[11px] font-mono whitespace-pre-wrap break-words"
              style={{
                backgroundColor: "var(--adw-inset-bg)",
                borderColor: "var(--adw-border)",
              }}
            >
              {inspection.inspectionLogs.join("\n")}
            </pre>
          )}
        </div>
      )}

      {/* Bottom Action Bar */}
      <div className="flex items-center justify-end gap-2.5 pt-1">
        <button
          type="button"
          disabled={isInstalling}
          onClick={onCancel}
          className="adw-btn-pill rounded-full border px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-50"
          style={{
            backgroundColor: "var(--adw-card-bg)",
            borderColor: "var(--adw-border-strong)",
          }}
        >
          Cancel
        </button>

        <button
          type="submit"
          disabled={isInstalling || !execRelPath.trim() || !appName.trim()}
          className="adw-btn-pill inline-flex items-center gap-2 rounded-full px-5 py-2 text-sm font-semibold shadow-sm cursor-pointer disabled:opacity-50"
          style={{
            backgroundColor: "var(--adw-accent)",
            color: "var(--adw-accent-fg)",
          }}
        >
          {isInstalling && (
            <div className="h-4 w-4 animate-spin rounded-full border-2 border-current border-t-transparent" />
          )}
          <span>{isInstalling ? "Installing…" : "Install to Desktop"}</span>
        </button>
      </div>
    </form>
  );
}
