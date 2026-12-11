import { useState } from "react";
import type { DiagnosticsState } from "../types";
import { CheckCircleIcon, ChevronDownIcon, CloseIcon, CopyIcon, FileTextIcon } from "./Icons";

interface DiagnosticsDrawerProps {
  diagnostics: DiagnosticsState;
  onClose: () => void;
}

async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    try {
      const textarea = document.createElement("textarea");
      textarea.value = text;
      textarea.style.position = "fixed";
      textarea.style.opacity = "0";
      document.body.appendChild(textarea);
      textarea.focus();
      textarea.select();
      const ok = document.execCommand("copy");
      document.body.removeChild(textarea);
      return ok;
    } catch {
      return false;
    }
  }
}

function lineColor(line: string): string {
  if (line.startsWith("[ERR]")) return "var(--adw-destructive)";
  if (line.startsWith("[WARN]")) return "var(--adw-warning)";
  if (line.startsWith("[CMD]")) return "var(--adw-accent)";
  if (line.startsWith("===")) return "var(--adw-success)";
  return "var(--adw-fg)";
}

export function DiagnosticsDrawer({ diagnostics, onClose }: DiagnosticsDrawerProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [copied, setCopied] = useState(false);

  const rawText = diagnostics.lines.join("\n");

  const handleCopy = async () => {
    const ok = await copyTextToClipboard(rawText);
    if (ok) {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    }
  };

  return (
    <div className="fixed inset-x-0 bottom-0 z-50 flex justify-center p-3 sm:p-4 pointer-events-none">
      <div
        className="pointer-events-auto adw-card flex w-full max-w-3xl flex-col overflow-hidden rounded-2xl border shadow-2xl"
        style={{
          backgroundColor: "var(--adw-window-bg)",
          borderColor: "var(--adw-border-strong)",
        }}
      >
        {/* Header */}
        <div
          className="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2.5"
          style={{
            backgroundColor: "var(--adw-header-bg)",
            borderColor: "var(--adw-border)",
          }}
        >
          <div className="flex min-w-0 items-center gap-2">
            <FileTextIcon className="h-4 w-4 shrink-0" style={{ color: "var(--adw-accent)" }} />
            <div className="min-w-0">
              <div className="truncate text-xs font-bold">{diagnostics.title}</div>
              {diagnostics.logPath && (
                <div className="truncate font-mono text-[10px]" style={{ color: "var(--adw-fg-muted)" }}>
                  {diagnostics.logPath}
                </div>
              )}
            </div>
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={handleCopy}
              className="adw-btn-pill inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-[11px] font-semibold cursor-pointer"
              style={{
                backgroundColor: copied ? "var(--adw-success-soft)" : "var(--adw-card-bg)",
                borderColor: copied ? "var(--adw-success)" : "var(--adw-border-strong)",
                color: copied ? "var(--adw-success)" : "var(--adw-fg)",
              }}
            >
              {copied ? (
                <>
                  <CheckCircleIcon className="h-3.5 w-3.5" />
                  <span>Copied</span>
                </>
              ) : (
                <>
                  <CopyIcon className="h-3.5 w-3.5" />
                  <span>Copy Logs</span>
                </>
              )}
            </button>

            <button
              type="button"
              onClick={() => setCollapsed((v) => !v)}
              title={collapsed ? "Expand diagnostics log" : "Collapse diagnostics log"}
              className="adw-btn-pill inline-flex h-7 w-7 items-center justify-center rounded-full border cursor-pointer"
              style={{
                backgroundColor: "var(--adw-card-bg)",
                borderColor: "var(--adw-border)",
                color: "var(--adw-fg-muted)",
              }}
            >
              <ChevronDownIcon
                className="h-3.5 w-3.5 transition-transform"
                style={{ transform: collapsed ? "rotate(180deg)" : "rotate(0deg)" }}
              />
            </button>

            <button
              type="button"
              onClick={onClose}
              title="Close diagnostics log"
              className="adw-btn-pill inline-flex h-7 w-7 items-center justify-center rounded-full cursor-pointer"
              style={{ color: "var(--adw-fg-muted)" }}
            >
              <CloseIcon className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {!collapsed && (
          <div className="p-3">
            {diagnostics.subtitle && (
              <div className="mb-2 text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
                {diagnostics.subtitle}
              </div>
            )}
            <pre
              className="max-h-64 overflow-auto rounded-xl border p-3 text-[11px] leading-relaxed font-mono whitespace-pre-wrap break-words"
              style={{
                backgroundColor: "var(--adw-inset-bg)",
                borderColor: "var(--adw-border)",
              }}
            >
              {diagnostics.lines.length > 0 ? (
                diagnostics.lines.map((line, i) => (
                  <div key={`${i}-${line.slice(0, 12)}`} style={{ color: lineColor(line) }}>
                    {line}
                  </div>
                ))
              ) : (
                <span style={{ color: "var(--adw-fg-muted)" }}>
                  No diagnostic log lines recorded yet.
                </span>
              )}
            </pre>
          </div>
        )}
      </div>
    </div>
  );
}
