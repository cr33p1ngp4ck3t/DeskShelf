export interface ExecutableCandidate {
  relativePath: string;
  filename: string;
  isElf: boolean;
  isScript: boolean;
  isExecutableBit: boolean;
  sizeBytes: number;
  score: number;
  reason: string;
}

export interface IconCandidate {
  relativePath: string;
  absolutePath: string;
  format: string;
  width: number | null;
  height: number | null;
  score: number;
  previewDataUrl: string | null;
  extensionMismatch?: boolean;
}

export interface WmClassDetection {
  value: string;
  source: string;
}

export interface InspectionResult {
  stagingId: string;
  stagingPayloadDir: string;
  sourcePath: string;
  sourceFilename: string;
  archiveKind: string;
  strippedWrapperDir: string | null;
  suggestedName: string;
  suggestedSlug: string;
  suggestedComment: string;
  suggestedCategories: string;
  executables: ExecutableCandidate[];
  selectedExecutable: string | null;
  icons: IconCandidate[];
  selectedIcon: string | null;
  wmClass: WmClassDetection;
  fileCount: number;
  totalSizeBytes: number;
  inspectionLogs: string[];
}

export interface InstallRequest {
  stagingId: string;
  sourceFilename?: string | null;
  appName: string;
  slug: string;
  comment: string;
  categories: string;
  execRelPath: string;
  iconSourcePath: string | null;
  startupWmClass: string;
  createBinSymlink: boolean;
  inspectionLogs: string[];
}

export interface UpdateMetadataRequest {
  slug: string;
  appName: string;
  comment: string;
  categories: string;
  execRelPath: string;
  iconSourcePath: string | null;
  startupWmClass: string;
  createBinSymlink: boolean;
}

export interface InstalledApp {
  slug: string;
  name: string;
  comment: string;
  categories: string;
  installDir: string;
  execRelPath: string;
  execPath: string;
  iconPath: string | null;
  iconRelPath: string | null;
  iconIsCustom: boolean;
  startupWmClass: string;
  desktopFilePath: string;
  binSymlinkPath: string | null;
  terminal: boolean;
  sourceFilename: string;
  installedAt: string;
  updatedAt: string;
  healthy: boolean;
  iconPreviewDataUrl: string | null;
  executables: ExecutableCandidate[];
  diagnosticsLog: string[];
  logFilePath: string | null;
}

export interface OperationSummary {
  app: InstalledApp;
  desktopDbStatus: string;
  iconCacheStatus: string;
  diagnosticsLog: string[];
  logFilePath: string;
  isFlatpakSandbox: boolean;
}

export interface EnvironmentInfo {
  homeDir: string;
  appsDir: string;
  themesDir: string;
  applicationsDir: string;
  iconsHicolorDir: string;
  localBinDir: string;
  logsDir: string;
  registryPath: string;
  isFlatpakSandbox: boolean;
  localBinInPath: boolean;
}

export type ThemeMode = "system" | "light" | "dark";
export type ActiveTab = "install" | "installed";

export interface DiagnosticsState {
  title: string;
  subtitle?: string;
  logPath?: string | null;
  lines: string[];
}

export interface ToastMessage {
  id: number;
  kind: "success" | "error" | "info";
  title: string;
  detail?: string;
  diagnostics?: DiagnosticsState;
}
