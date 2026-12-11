import { useEffect, useState } from "react";
import { inspectIconPreview, listAppIcons, pickCustomIcon, resolveIconSrc } from "../api";
import type { EnvironmentInfo, IconCandidate, InstalledApp, UpdateMetadataRequest } from "../types";
import { CloseIcon, ImageIcon } from "./Icons";

interface EditAppModalProps {
  app: InstalledApp;
  envInfo: EnvironmentInfo | null;
  isSaving: boolean;
  onClose: () => void;
  onSave: (request: UpdateMetadataRequest) => void;
}

export function EditAppModal({
  app,
  envInfo,
  isSaving,
  onClose,
  onSave,
}: EditAppModalProps) {
  const [appName, setAppName] = useState(app.name);
  const [comment, setComment] = useState(app.comment);
  const [categories, setCategories] = useState(app.categories);
  const [execRelPath, setExecRelPath] = useState(app.execRelPath);
  const [startupWmClass, setStartupWmClass] = useState(app.startupWmClass);
  const [iconSourcePath, setIconSourcePath] = useState<string | null>(app.iconPath);
  const [iconPreview, setIconPreview] = useState<string | null>(app.iconPreviewDataUrl);
  const [createBinSymlink, setCreateBinSymlink] = useState(Boolean(app.binSymlinkPath));
  const [detectedIcons, setDetectedIcons] = useState<IconCandidate[]>([]);

  useEffect(() => {
    let active = true;
    listAppIcons(app.slug)
      .then((icons) => {
        if (active) setDetectedIcons(icons);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [app.slug]);

  const handleBrowseIcon = async () => {
    const picked = await pickCustomIcon();
    if (!picked) return;
    setIconSourcePath(picked);
    try {
      const url = await inspectIconPreview(picked);
      setIconPreview(url);
    } catch {
      setIconPreview(null);
    }
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    onSave({
      slug: app.slug,
      appName: appName.trim(),
      comment: comment.trim(),
      categories: categories.trim() || "Utility;",
      execRelPath: execRelPath.trim(),
      iconSourcePath,
      startupWmClass: startupWmClass.trim(),
      createBinSymlink,
    });
  };

  const previewSrc = iconSourcePath ? resolveIconSrc(iconPreview, iconSourcePath) : null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 p-4 backdrop-blur-[2px]">
      <div
        className="adw-card w-full max-w-lg overflow-hidden rounded-2xl border shadow-2xl"
        style={{
          backgroundColor: "var(--adw-window-bg)",
          borderColor: "var(--adw-border-strong)",
        }}
      >
        {/* Modal HeaderBar */}
        <div
          className="flex items-center justify-between border-b px-4 py-3"
          style={{
            backgroundColor: "var(--adw-header-bg)",
            borderColor: "var(--adw-border)",
          }}
        >
          <span className="text-sm font-bold">Edit {app.name}</span>
          <button
            type="button"
            onClick={onClose}
            className="flex h-7 w-7 items-center justify-center rounded-full cursor-pointer"
            style={{ color: "var(--adw-fg-muted)" }}
          >
            <CloseIcon className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="max-h-[78vh] space-y-4 overflow-y-auto p-4">
          {/* Icon Picker */}
          <div
            className="adw-card flex items-center justify-between gap-3 rounded-xl p-3.5"
          >
            <div className="flex items-center gap-3 min-w-0">
              <div
                className="flex h-12 w-12 shrink-0 items-center justify-center overflow-hidden rounded-xl border"
                style={{
                  backgroundColor: "var(--adw-inset-bg)",
                  borderColor: "var(--adw-border)",
                }}
              >
                {previewSrc ? (
                  <img src={previewSrc} alt="" className="h-9 w-9 object-contain" />
                ) : (
                  <ImageIcon className="h-6 w-6" style={{ color: "var(--adw-fg-muted)" }} />
                )}
              </div>
              <div className="min-w-0">
                <div className="text-xs font-semibold">Application Icon</div>
                <div className="truncate text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
                  {iconSourcePath ? iconSourcePath.split("/").pop() : "No icon set"}
                </div>
              </div>
            </div>
            <button
              type="button"
              onClick={handleBrowseIcon}
              className="adw-btn-pill shrink-0 rounded-lg border px-3 py-1.5 text-xs font-semibold cursor-pointer"
              style={{
                backgroundColor: "var(--adw-inset-bg)",
                borderColor: "var(--adw-border-strong)",
              }}
            >
              Custom Icon…
            </button>
          </div>

          {detectedIcons.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {detectedIcons.slice(0, 6).map((ic) => (
                <button
                  key={ic.absolutePath}
                  type="button"
                  onClick={() => {
                    setIconSourcePath(ic.absolutePath);
                    setIconPreview(ic.previewDataUrl);
                  }}
                  className="flex items-center gap-1 rounded-lg border px-2 py-1 text-[11px] cursor-pointer"
                  style={{
                    backgroundColor:
                      iconSourcePath === ic.absolutePath
                        ? "var(--adw-accent-soft)"
                        : "var(--adw-card-bg)",
                    borderColor:
                      iconSourcePath === ic.absolutePath
                        ? "var(--adw-accent)"
                        : "var(--adw-border)",
                  }}
                >
                  {ic.previewDataUrl && (
                    <img src={ic.previewDataUrl} alt="" className="h-3.5 w-3.5 object-contain" />
                  )}
                  <span className="font-mono">
                    {ic.width && ic.height ? `${ic.width}×${ic.height}` : ic.format.toUpperCase()}
                  </span>
                </button>
              ))}
            </div>
          )}

          {/* Fields */}
          <div className="adw-card space-y-3 rounded-xl p-4">
            <div>
              <label className="mb-1 block text-xs font-semibold">Application Name</label>
              <input
                type="text"
                required
                value={appName}
                onChange={(e) => setAppName(e.target.value)}
                className="adw-input w-full rounded-lg px-3 py-2 text-sm"
              />
            </div>

            <div>
              <label className="mb-1 block text-xs font-semibold">Description</label>
              <input
                type="text"
                value={comment}
                onChange={(e) => setComment(e.target.value)}
                className="adw-input w-full rounded-lg px-3 py-2 text-sm"
              />
            </div>

            <div>
              <label className="mb-1 block text-xs font-semibold">Primary Executable</label>
              {app.executables.length > 0 ? (
                <select
                  value={execRelPath}
                  onChange={(e) => setExecRelPath(e.target.value)}
                  className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
                >
                  {app.executables.map((exe) => (
                    <option key={exe.relativePath} value={exe.relativePath}>
                      {exe.relativePath}
                    </option>
                  ))}
                  {!app.executables.some((e) => e.relativePath === execRelPath) && (
                    <option value={execRelPath}>{execRelPath}</option>
                  )}
                </select>
              ) : (
                <input
                  type="text"
                  required
                  value={execRelPath}
                  onChange={(e) => setExecRelPath(e.target.value)}
                  className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
                />
              )}
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-semibold">
                  Window Class (StartupWMClass)
                </label>
                <input
                  type="text"
                  value={startupWmClass}
                  onChange={(e) => setStartupWmClass(e.target.value)}
                  className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-semibold">Categories</label>
                <input
                  type="text"
                  value={categories}
                  onChange={(e) => setCategories(e.target.value)}
                  className="adw-input w-full rounded-lg px-3 py-2 text-sm font-mono"
                />
              </div>
            </div>

            <label className="flex items-center justify-between pt-1 cursor-pointer">
              <span className="text-xs font-semibold">
                Symlink{" "}
                <code className="font-mono">
                  {envInfo?.localBinDir ?? "~/.local/bin"}/{app.slug}
                </code>
              </span>
              <input
                type="checkbox"
                checked={createBinSymlink}
                onChange={(e) => setCreateBinSymlink(e.target.checked)}
                className="h-4 w-4 accent-[#3584e4]"
              />
            </label>
          </div>

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={onClose}
              className="adw-btn-pill rounded-full border px-4 py-1.5 text-xs font-semibold cursor-pointer"
              style={{
                backgroundColor: "var(--adw-card-bg)",
                borderColor: "var(--adw-border-strong)",
              }}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isSaving || !appName.trim() || !execRelPath.trim()}
              className="adw-btn-pill rounded-full px-4 py-1.5 text-xs font-semibold text-white cursor-pointer disabled:opacity-50"
              style={{ backgroundColor: "var(--adw-accent)" }}
            >
              {isSaving ? "Saving…" : "Save Changes"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
