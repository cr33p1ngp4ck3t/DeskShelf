import type { DiagnosticsState, ToastMessage } from "../types";
import { AlertIcon, CheckCircleIcon, CloseIcon, FileTextIcon, InfoIcon } from "./Icons";

interface ToastBannerProps {
  toast: ToastMessage | null;
  onDismiss: () => void;
  onOpenDiagnostics: (diag: DiagnosticsState) => void;
}

export function ToastBanner({ toast, onDismiss, onOpenDiagnostics }: ToastBannerProps) {
  if (!toast) return null;

  const palette =
    toast.kind === "success"
      ? { accent: "var(--adw-success)", bg: "var(--adw-popover-bg)" }
      : toast.kind === "error"
        ? { accent: "var(--adw-destructive)", bg: "var(--adw-popover-bg)" }
        : { accent: "var(--adw-accent)", bg: "var(--adw-popover-bg)" };

  return (
    <div className="pointer-events-none fixed bottom-4 left-1/2 z-40 w-full max-w-xl -translate-x-1/2 px-4">
      <div
        className="pointer-events-auto flex items-start gap-3 rounded-2xl border px-4 py-3 shadow-xl"
        style={{
          backgroundColor: palette.bg,
          borderColor: "var(--adw-border-strong)",
        }}
      >
        <span className="mt-0.5 shrink-0" style={{ color: palette.accent }}>
          {toast.kind === "success" && <CheckCircleIcon className="h-4.5 w-4.5" />}
          {toast.kind === "error" && <AlertIcon className="h-4.5 w-4.5" />}
          {toast.kind === "info" && <InfoIcon className="h-4.5 w-4.5" />}
        </span>

        <div className="min-w-0 flex-1">
          <div className="text-xs font-bold">{toast.title}</div>
          {toast.detail && (
            <div className="mt-0.5 text-[11px] leading-snug" style={{ color: "var(--adw-fg-muted)" }}>
              {toast.detail}
            </div>
          )}
        </div>

        {toast.diagnostics && (
          <button
            type="button"
            onClick={() => {
              if (toast.diagnostics) {
                onOpenDiagnostics(toast.diagnostics);
                onDismiss();
              }
            }}
            className="adw-btn-pill shrink-0 inline-flex items-center gap-1 rounded-full border px-2.5 py-1 text-[11px] font-semibold cursor-pointer"
            style={{
              backgroundColor: "var(--adw-inset-bg)",
              borderColor: "var(--adw-border-strong)",
            }}
          >
            <FileTextIcon className="h-3 w-3" />
            <span>Diagnostics</span>
          </button>
        )}

        <button
          type="button"
          onClick={onDismiss}
          className="shrink-0 rounded-full p-1 cursor-pointer"
          style={{ color: "var(--adw-fg-muted)" }}
        >
          <CloseIcon className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}
