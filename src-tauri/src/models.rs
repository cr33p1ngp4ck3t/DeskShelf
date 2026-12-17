use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutableCandidate {
    pub relative_path: String,
    pub filename: String,
    pub is_elf: bool,
    pub is_script: bool,
    pub is_executable_bit: bool,
    pub size_bytes: u64,
    pub score: i32,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IconCandidate {
    pub relative_path: String,
    pub absolute_path: String,
    pub format: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub score: i32,
    pub preview_data_url: Option<String>,
    #[serde(default)]
    pub extension_mismatch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WmClassDetection {
    pub value: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectionResult {
    pub staging_id: String,
    pub staging_payload_dir: String,
    pub source_path: String,
    pub source_filename: String,
    pub archive_kind: String,
    pub stripped_wrapper_dir: Option<String>,
    pub suggested_name: String,
    pub suggested_slug: String,
    pub suggested_comment: String,
    pub suggested_categories: String,
    pub executables: Vec<ExecutableCandidate>,
    pub selected_executable: Option<String>,
    pub icons: Vec<IconCandidate>,
    pub selected_icon: Option<String>,
    pub wm_class: WmClassDetection,
    pub file_count: usize,
    pub total_size_bytes: u64,
    #[serde(default)]
    pub inspection_logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRequest {
    pub staging_id: String,
    pub source_filename: Option<String>,
    pub app_name: String,
    pub slug: String,
    pub comment: String,
    pub categories: String,
    pub exec_rel_path: String,
    pub icon_source_path: Option<String>,
    pub startup_wm_class: String,
    pub create_bin_symlink: bool,
    #[serde(default)]
    pub inspection_logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMetadataRequest {
    pub slug: String,
    pub app_name: String,
    pub comment: String,
    pub categories: String,
    pub exec_rel_path: String,
    pub icon_source_path: Option<String>,
    pub startup_wm_class: String,
    pub create_bin_symlink: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub slug: String,
    pub name: String,
    pub comment: String,
    pub categories: String,
    pub install_dir: String,
    pub exec_rel_path: String,
    pub exec_path: String,
    pub icon_path: Option<String>,
    pub icon_rel_path: Option<String>,
    pub icon_is_custom: bool,
    pub startup_wm_class: String,
    pub desktop_file_path: String,
    pub bin_symlink_path: Option<String>,
    pub terminal: bool,
    pub source_filename: String,
    pub installed_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub diagnostics_log: Vec<String>,
    #[serde(default)]
    pub log_file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppView {
    #[serde(flatten)]
    pub app: InstalledApp,
    pub healthy: bool,
    pub icon_preview_data_url: Option<String>,
    pub executables: Vec<ExecutableCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryData {
    pub version: u32,
    pub apps: Vec<InstalledApp>,
}

impl Default for RegistryData {
    fn default() -> Self {
        Self {
            version: 1,
            apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationSummary {
    pub app: InstalledAppView,
    pub desktop_db_status: String,
    pub icon_cache_status: String,
    pub diagnostics_log: Vec<String>,
    pub log_file_path: String,
    pub is_flatpak_sandbox: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    pub home_dir: String,
    pub apps_dir: String,
    pub themes_dir: String,
    pub applications_dir: String,
    pub icons_hicolor_dir: String,
    pub local_bin_dir: String,
    pub logs_dir: String,
    pub registry_path: String,
    pub is_flatpak_sandbox: bool,
    pub local_bin_in_path: bool,
}
