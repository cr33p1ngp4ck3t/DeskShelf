import { useState } from "react";
import deskShelfLogo from "../assets/dropshelf-logo.svg";
import type { ActiveTab, EnvironmentInfo, ThemeMode } from "../types";
import {
  AppsGridIcon,
  InfoIcon,
  MonitorIcon,
  MoonIcon,
  SunIcon,
  UploadArrowIcon,
} from "./Icons";

interface HeaderBarProps {
  activeTab: ActiveTab;
  onTabChange: (tab: ActiveTab) => void;
  installedCount: number;
  themeMode: ThemeMode;
  onCycleTheme: () => void;
  envInfo: EnvironmentInfo | null;
}

export function HeaderBar({
  activeTab,
  onTabChange,
  installedCount,
  themeMode,
  onCycleTheme,
  envInfo,
}: HeaderBarProps) {
  const [showEnvPopover, setShowEnvPopover] = useState(false);

  const themeLabel =
    themeMode === "system" ? "System Theme" : themeMode === "light" ? "Light Mode" : "Dark Mode";

  return (
    <header
      className="relative z-20 flex h-13 shrink-0 items-center justify-between border-b px-4 select-none"
      style={{
        backgroundColor: "var(--adw-header-bg)",
        borderColor: "var(--adw-border)",
      }}
    >
      {/* Left: App Brand */}
      <div className="flex min-w-0 items-center gap-2.5">
        <img
          src={deskShelfLogo}
          alt="DeskShelf logo"
          className="h-8 w-8 shrink-0"
        />
        <div className="flex flex-col leading-tight">
          <span className="text-sm font-bold tracking-tight">DeskShelf</span>
          <span className="text-[11px]" style={{ color: "var(--adw-fg-muted)" }}>
            Desktop App Installer
          </span>
        </div>
      </div>

      {/* Center: Adwaita ViewSwitcher */}
      <nav
        aria-label="Primary sections"
        className="flex items-center gap-1 rounded-full border p-0.5"
        style={{
          backgroundColor: "var(--adw-inset-bg)",
          borderColor: "var(--adw-border)",
        }}
      >
        <button
          type="button"
          onClick={() => onTabChange("install")}
          className="adw-btn-pill flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold cursor-pointer"
          style={
            activeTab === "install"
              ? {
                  backgroundColor: "var(--adw-card-bg)",
                  color: "var(--adw-fg)",
                  boxShadow: "var(--adw-shadow)",
                }
              : {
                  color: "var(--adw-fg-muted)",
                }
          }
        >
          <UploadArrowIcon className="h-3.5 w-3.5" />
          <span>Install</span>
        </button>

        <button
          type="button"
          onClick={() => onTabChange("installed")}
          className="adw-btn-pill flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-semibold cursor-pointer"
          style={
            activeTab === "installed"
              ? {
                  backgroundColor: "var(--adw-card-bg)",
                  color: "var(--adw-fg)",
                  boxShadow: "var(--adw-shadow)",
                }
              : {
                  color: "var(--adw-fg-muted)",
                }
          }
        >
          <AppsGridIcon className="h-3.5 w-3.5" />
          <span>Installed</span>
          <span
            className="ml-0.5 inline-flex min-w-4.5 items-center justify-center rounded-full px-1.5 py-0.2 text-[11px] font-bold"
            style={{
              backgroundColor:
                activeTab === "installed" ? "var(--adw-accent-soft)" : "var(--adw-border)",
              color: activeTab === "installed" ? "var(--adw-accent)" : "var(--adw-fg-muted)",
            }}
          >
            {installedCount}
          </span>
        </button>
      </nav>

      {/* Right: Environment Popover & Theme Switcher */}
      <div className="flex items-center gap-1.5">
        <div className="relative">
          <button
            type="button"
            title="Resolved desktop paths & sandbox status"
            onClick={() => setShowEnvPopover((prev) => !prev)}
            className="adw-btn-pill flex h-8 w-8 items-center justify-center rounded-lg border cursor-pointer"
            style={{
              backgroundColor: showEnvPopover ? "var(--adw-accent-soft)" : "var(--adw-card-bg)",
              borderColor: showEnvPopover ? "var(--adw-accent)" : "var(--adw-border)",
              color: showEnvPopover ? "var(--adw-accent)" : "var(--adw-fg-muted)",
            }}
          >
            <InfoIcon className="h-4 w-4" />
          </button>

          {showEnvPopover && envInfo && (
            <>
              <div
                className="fixed inset-0 z-30"
                onClick={() => setShowEnvPopover(false)}
              />
              <div
                className="absolute right-0 top-10 z-40 w-80 rounded-xl border p-3.5 text-xs shadow-xl"
                style={{
                  backgroundColor: "var(--adw-popover-bg)",
                  borderColor: "var(--adw-border-strong)",
                }}
              >
                <div className="mb-2 flex items-center justify-between">
                  <span className="font-bold">Desktop Environment</span>
                  <span
                    className="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                    style={{
                      backgroundColor: envInfo.isFlatpakSandbox
                        ? "var(--adw-warning-soft)"
                        : "var(--adw-success-soft)",
                      color: envInfo.isFlatpakSandbox
                        ? "var(--adw-warning)"
                        : "var(--adw-success)",
                    }}
                  >
                    {envInfo.isFlatpakSandbox ? "Flatpak Sandbox" : "Native Host"}
                  </span>
                </div>
                <dl className="space-y-1.5 text-[11px]">
                  <div>
                    <dt style={{ color: "var(--adw-fg-muted)" }}>Home Directory</dt>
                    <dd className="truncate font-mono">{envInfo.homeDir}</dd>
                  </div>
                  <div>
                    <dt style={{ color: "var(--adw-fg-muted)" }}>Installed Apps</dt>
                    <dd className="truncate font-mono">{envInfo.appsDir}</dd>
                  </div>
                  <div>
                    <dt style={{ color: "var(--adw-fg-muted)" }}>Desktop Entries</dt>
                    <dd className="truncate font-mono">{envInfo.applicationsDir}</dd>
                  </div>
                  <div>
                    <dt style={{ color: "var(--adw-fg-muted)" }}>Hicolor Icons</dt>
                    <dd className="truncate font-mono">{envInfo.iconsHicolorDir}</dd>
                  </div>
                  <div>
                    <dt style={{ color: "var(--adw-fg-muted)" }}>Diagnostics Logs</dt>
                    <dd className="truncate font-mono">{envInfo.logsDir}</dd>
                  </div>
                  <div>
                    <dt style={{ color: "var(--adw-fg-muted)" }}>CLI Symlinks</dt>
                    <dd className="truncate font-mono">
                      {envInfo.localBinDir}{" "}
                      <span
                        style={{
                          color: envInfo.localBinInPath
                            ? "var(--adw-success)"
                            : "var(--adw-warning)",
                        }}
                      >
                        ({envInfo.localBinInPath ? "in PATH" : "not in PATH"})
                      </span>
                    </dd>
                  </div>
                </dl>
              </div>
            </>
          )}
        </div>

        <button
          type="button"
          title={`${themeLabel} (click to switch)`}
          onClick={onCycleTheme}
          className="adw-btn-pill flex h-8 items-center gap-1.5 rounded-lg border px-2.5 text-xs font-medium cursor-pointer"
          style={{
            backgroundColor: "var(--adw-card-bg)",
            borderColor: "var(--adw-border)",
            color: "var(--adw-fg-muted)",
          }}
        >
          {themeMode === "system" && <MonitorIcon className="h-3.5 w-3.5" />}
          {themeMode === "light" && <SunIcon className="h-3.5 w-3.5" />}
          {themeMode === "dark" && <MoonIcon className="h-3.5 w-3.5" />}
          <span className="hidden sm:inline capitalize">{themeMode}</span>
        </button>
      </div>
    </header>
  );
}
