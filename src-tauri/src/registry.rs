use crate::detector::detect_executables;
use crate::models::{InstalledApp, InstalledAppView, RegistryData};
use crate::paths::{encode_icon_data_url, utc_timestamp_iso, DropShelfPaths};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_REGISTRY_LOG_LINES: usize = 300;

pub fn load_registry(paths: &DropShelfPaths) -> Result<RegistryData, String> {
    if !paths.registry_path.exists() {
        return Ok(RegistryData::default());
    }
    let content = fs::read_to_string(&paths.registry_path).map_err(|e| {
        format!(
            "Failed to read registry {}: {e}",
            paths.registry_path.display()
        )
    })?;
    if content.trim().is_empty() {
        return Ok(RegistryData::default());
    }
    serde_json::from_str(&content).map_err(|e| {
        format!(
            "Registry file {} is invalid JSON: {e}",
            paths.registry_path.display()
        )
    })
}

pub fn save_registry(paths: &DropShelfPaths, data: &RegistryData) -> Result<(), String> {
    paths.ensure_base_dirs()?;
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Failed to serialize registry: {e}"))?;

    let tmp_path = paths.dropshelf_dir.join("registry.json.tmp");
    {
        let mut file = File::create(&tmp_path)
            .map_err(|e| format!("Failed to create {}: {e}", tmp_path.display()))?;
        file.write_all(json.as_bytes())
            .map_err(|e| format!("Failed to write {}: {e}", tmp_path.display()))?;
        file.sync_all()
            .map_err(|e| format!("Failed to sync {}: {e}", tmp_path.display()))?;
    }

    fs::rename(&tmp_path, &paths.registry_path).map_err(|e| {
        format!(
            "Failed to finalize registry {}: {e}",
            paths.registry_path.display()
        )
    })?;
    Ok(())
}

pub fn append_app_diagnostics_log(
    paths: &DropShelfPaths,
    slug: &str,
    operation: &str,
    session_lines: &[String],
    previous_lines: &[String],
) -> Result<(PathBuf, Vec<String>), String> {
    paths.ensure_base_dirs()?;
    let log_path = paths.logs_dir.join(format!("{slug}.log"));
    let timestamp = utc_timestamp_iso();

    let mut block = Vec::with_capacity(session_lines.len() + 2);
    block.push(format!("=== [{timestamp}] {operation} ({slug}) ==="));
    block.extend(session_lines.iter().cloned());

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("Failed to open log file {}: {e}", log_path.display()))?;

    for line in &block {
        writeln!(file, "{line}")
            .map_err(|e| format!("Failed to write log file {}: {e}", log_path.display()))?;
    }
    writeln!(file)
        .map_err(|e| format!("Failed to write log file {}: {e}", log_path.display()))?;

    let mut combined = previous_lines.to_vec();
    combined.extend(block);
    if combined.len() > MAX_REGISTRY_LOG_LINES {
        let drop_count = combined.len() - MAX_REGISTRY_LOG_LINES;
        combined.drain(0..drop_count);
    }

    Ok((log_path, combined))
}

pub fn read_app_diagnostics_log(paths: &DropShelfPaths, app: &InstalledApp) -> Vec<String> {
    let candidate = app
        .log_file_path
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| paths.logs_dir.join(format!("{}.log", app.slug)));

    if let Ok(text) = fs::read_to_string(&candidate) {
        let lines: Vec<String> = text
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        if !lines.is_empty() {
            return lines;
        }
    }
    app.diagnostics_log.clone()
}

pub fn build_app_view(app: InstalledApp) -> InstalledAppView {
    let exec_exists = Path::new(&app.exec_path).is_file();
    let desktop_exists = Path::new(&app.desktop_file_path).is_file();
    let healthy = exec_exists && desktop_exists;

    let icon_preview_data_url = app
        .icon_path
        .as_deref()
        .and_then(|p| encode_icon_data_url(Path::new(p)));

    let install_path = Path::new(&app.install_dir);
    let executables = if install_path.is_dir() {
        detect_executables(install_path, &app.source_filename, &app.slug, None)
    } else {
        Vec::new()
    };

    InstalledAppView {
        app,
        healthy,
        icon_preview_data_url,
        executables,
    }
}
