import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  EnvironmentInfo,
  IconCandidate,
  InspectionResult,
  InstallRequest,
  InstalledApp,
  OperationSummary,
  UpdateMetadataRequest,
} from "./types";

export async function getEnvironmentInfo(): Promise<EnvironmentInfo> {
  return invoke<EnvironmentInfo>("get_environment_info");
}

export async function inspectSource(sourcePath: string): Promise<InspectionResult> {
  return invoke<InspectionResult>("inspect_source", { sourcePath });
}

export async function discardStaging(stagingId: string): Promise<void> {
  return invoke<void>("discard_staging", { stagingId });
}

export async function inspectIconPreview(path: string): Promise<string | null> {
  return invoke<string | null>("inspect_icon_preview", { path });
}

export async function installApp(request: InstallRequest): Promise<OperationSummary> {
  return invoke<OperationSummary>("install_app", { request });
}

export async function installArchive(
  stagingId: string,
  destinationPath: string,
): Promise<string> {
  return invoke<string>("install_archive", { stagingId, destinationPath });
}

export async function listInstalledApps(): Promise<InstalledApp[]> {
  return invoke<InstalledApp[]>("list_installed_apps");
}

export async function getAppLogs(slug: string): Promise<string[]> {
  return invoke<string[]>("get_app_logs", { slug });
}

export async function listAppIcons(slug: string): Promise<IconCandidate[]> {
  return invoke<IconCandidate[]>("list_app_icons", { slug });
}

export async function launchApp(slug: string): Promise<void> {
  return invoke<void>("launch_app", { slug });
}

export async function updateAppArchive(
  slug: string,
  archivePath: string,
): Promise<OperationSummary> {
  return invoke<OperationSummary>("update_app_archive", { slug, archivePath });
}

export async function updateAppMetadata(
  request: UpdateMetadataRequest,
): Promise<OperationSummary> {
  return invoke<OperationSummary>("update_app_metadata", { request });
}

export async function uninstallApp(slug: string): Promise<string> {
  return invoke<string>("uninstall_app", { slug });
}

export async function pickArchiveOrBinary(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Select Archive, AppImage, or Executable Binary",
    filters: [
      {
        name: "Supported Archives, AppImages & Executables",
        extensions: [
          "tar.gz",
          "tgz",
          "tar.xz",
          "txz",
          "gz",
          "xz",
          "zip",
          "AppImage",
          "appimage",
          "bin",
          "sh",
        ],
      },
      {
        name: "All Files (including extensionless ELF binaries)",
        extensions: ["*"],
      },
    ],
  });
  if (typeof selected === "string") {
    return selected;
  }
  return null;
}

export async function pickCustomIcon(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Choose Custom Application Icon",
    filters: [
      {
        name: "SVG or PNG Icons",
        extensions: ["svg", "png"],
      },
    ],
  });
  if (typeof selected === "string") {
    return selected;
  }
  return null;
}

export function resolveIconSrc(
  previewDataUrl: string | null | undefined,
  filePath: string | null | undefined,
): string | null {
  if (previewDataUrl) {
    return previewDataUrl;
  }
  if (filePath) {
    try {
      return convertFileSrc(filePath);
    } catch {
      return null;
    }
  }
  return null;
}
