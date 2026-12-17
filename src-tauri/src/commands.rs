use crate::archive::{
    detect_archive_kind, discard_staging_dir, stage_and_extract, validate_staging_id, ArchiveKind,
};
use crate::desktop::{
    normalize_categories, refresh_desktop_database, refresh_icon_cache, remove_bin_symlink,
    remove_hicolor_icons_for_slug, resolve_desktop_file_path, sync_bin_symlink,
    validate_and_install_hicolor_icon, write_desktop_file, DesktopEntrySpec,
};
use crate::detector::{
    analyze_payload, detect_executables, detect_icons, ensure_executable_permissions,
};
use crate::models::{
    EnvironmentInfo, IconCandidate, InspectionResult, InstallRequest, InstalledApp,
    InstalledAppView, OperationSummary, UpdateMetadataRequest,
};
use crate::paths::{
    derive_app_name, derive_clean_slug, encode_icon_data_url, is_flatpak_sandbox, path_is_within,
    resolve_data_home, slugify, utc_timestamp_iso, DropShelfPaths,
};
use crate::registry::{
    append_app_diagnostics_log, build_app_view, load_registry, read_app_diagnostics_log,
    save_registry,
};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[tauri::command]
pub fn get_environment_info() -> Result<EnvironmentInfo, String> {
    let paths = DropShelfPaths::resolve()?;
    Ok(EnvironmentInfo {
        home_dir: paths.home_dir.to_string_lossy().to_string(),
        apps_dir: paths.apps_dir.to_string_lossy().to_string(),
        themes_dir: resolve_data_home(&paths.home_dir)
            .join("themes")
            .to_string_lossy()
            .to_string(),
        applications_dir: paths.applications_dir.to_string_lossy().to_string(),
        icons_hicolor_dir: paths.icons_hicolor_dir.to_string_lossy().to_string(),
        local_bin_dir: paths.local_bin_dir.to_string_lossy().to_string(),
        logs_dir: paths.logs_dir.to_string_lossy().to_string(),
        registry_path: paths.registry_path.to_string_lossy().to_string(),
        is_flatpak_sandbox: is_flatpak_sandbox(),
        local_bin_in_path: paths.is_local_bin_in_path(),
    })
}

#[tauri::command]
pub async fn inspect_source(source_path: String) -> Result<InspectionResult, String> {
    tauri::async_runtime::spawn_blocking(move || inspect_source_sync(source_path))
        .await
        .map_err(|e| format!("Package inspection worker failed: {e}"))?
}

fn inspect_source_sync(source_path: String) -> Result<InspectionResult, String> {
    let paths = DropShelfPaths::resolve()?;
    let src = PathBuf::from(&source_path);
    let source_filename = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app")
        .to_string();

    let mut staged = stage_and_extract(&src, &paths)?;
    let suggested_slug = derive_clean_slug(&source_filename);
    let analysis = analyze_payload(
        &staged.payload_dir,
        staged.meta_dir.as_deref(),
        &source_filename,
        &suggested_slug,
    );

    staged.logs.extend(analysis.logs);

    let suggested_name = analysis
        .desktop_meta
        .name
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| derive_app_name(&source_filename));

    let suggested_comment = analysis.desktop_meta.comment.clone().unwrap_or_default();

    let suggested_categories = analysis
        .desktop_meta
        .categories
        .as_deref()
        .map(normalize_categories)
        .unwrap_or_else(|| "Utility;".to_string());

    Ok(InspectionResult {
        staging_id: staged.staging_id,
        staging_payload_dir: staged.payload_dir.to_string_lossy().to_string(),
        source_path,
        source_filename,
        archive_kind: staged.archive_kind.as_str().to_string(),
        stripped_wrapper_dir: staged.stripped_wrapper_dir,
        suggested_name,
        suggested_slug,
        suggested_comment,
        suggested_categories,
        executables: analysis.executables,
        selected_executable: analysis.selected_executable,
        icons: analysis.icons,
        selected_icon: analysis.selected_icon,
        wm_class: analysis.wm_class,
        file_count: staged.file_count,
        total_size_bytes: staged.total_size_bytes,
        inspection_logs: staged.logs,
    })
}

#[tauri::command]
pub fn discard_staging(staging_id: String) -> Result<(), String> {
    let paths = DropShelfPaths::resolve()?;
    discard_staging_dir(&paths, &staging_id)
}

#[tauri::command]
pub async fn install_archive(
    staging_id: String,
    destination_path: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || install_archive_sync(staging_id, destination_path))
        .await
        .map_err(|e| format!("Archive installation worker failed: {e}"))?
}

fn install_archive_sync(staging_id: String, destination_path: String) -> Result<String, String> {
    let paths = DropShelfPaths::resolve()?;
    validate_staging_id(&staging_id)?;

    let raw_destination = destination_path.trim();
    let destination = if raw_destination == "~" {
        paths.home_dir.clone()
    } else if let Some(relative_to_home) = raw_destination.strip_prefix("~/") {
        paths.home_dir.join(relative_to_home)
    } else {
        PathBuf::from(raw_destination)
    };
    if !destination.is_absolute()
        || destination
            .components()
            .any(|part| part == Component::ParentDir)
        || destination.file_name().is_none()
    {
        return Err("Choose an absolute destination path without '..'.".into());
    }

    let staging_root = paths.staging_dir.join(&staging_id);
    let staging_payload = staging_root.join("payload");
    if !staging_payload.is_dir() {
        return Err("Staged files are no longer available. Please drop the archive again.".into());
    }
    if destination.starts_with(&staging_root) {
        return Err("The destination cannot be inside DropShelf's staging folder.".into());
    }
    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            return Err(format!(
                "Destination already exists: {}",
                destination.display()
            ))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(format!("Cannot inspect destination: {err}")),
    }

    let Some(parent) = destination.parent() else {
        return Err("Choose a destination folder with a parent directory.".into());
    };
    fs::create_dir_all(parent).map_err(|e| {
        format!(
            "Failed to create destination parent {}: {e}",
            parent.display()
        )
    })?;
    let canonical_parent = fs::canonicalize(parent).map_err(|e| {
        format!(
            "Failed to resolve destination parent {}: {e}",
            parent.display()
        )
    })?;
    let canonical_staging = fs::canonicalize(&staging_root)
        .map_err(|e| format!("Failed to resolve staging directory: {e}"))?;
    if canonical_parent.starts_with(&canonical_staging) {
        return Err("The destination cannot be inside DropShelf's staging folder.".into());
    }

    if let Err(err) = fs::rename(&staging_payload, &destination) {
        // Linux reports a cross-filesystem rename as EXDEV (18).
        if err.raw_os_error() != Some(18) {
            return Err(format!(
                "Failed to install files to {}: {err}",
                destination.display()
            ));
        }
        if let Err(copy_err) = copy_staged_payload(&staging_payload, &destination) {
            let _ = fs::remove_dir_all(&destination);
            return Err(format!(
                "Failed to copy files to {}: {copy_err}",
                destination.display()
            ));
        }
        let _ = fs::remove_dir_all(&staging_payload);
    }
    let _ = fs::remove_dir_all(staging_root);
    Ok(destination.display().to_string())
}

fn copy_staged_payload(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir(destination)?;
    for entry in walkdir::WalkDir::new(source).follow_links(false) {
        let entry = entry.map_err(std::io::Error::other)?;
        let relative = entry
            .path()
            .strip_prefix(source)
            .map_err(std::io::Error::other)?;
        if relative.as_os_str().is_empty() {
            continue;
        }
        let target = destination.join(relative);
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_dir() {
            fs::create_dir(&target)?;
        } else if metadata.file_type().is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn inspect_icon_preview(path: String) -> Result<Option<String>, String> {
    let icon_path = Path::new(&path);
    if !icon_path.is_file() {
        return Err(format!("Selected icon file does not exist: {path}"));
    }
    Ok(encode_icon_data_url(icon_path))
}

#[tauri::command]
pub fn install_app(request: InstallRequest) -> Result<OperationSummary, String> {
    let paths = DropShelfPaths::resolve()?;
    paths.ensure_base_dirs()?;
    validate_staging_id(&request.staging_id)?;

    let app_name = request.app_name.trim().to_string();
    if app_name.is_empty() {
        return Err("Application name cannot be empty.".into());
    }

    let slug = slugify(&request.slug);
    let staging_root = paths.staging_dir.join(&request.staging_id);
    let staging_payload = staging_root.join("payload");
    if !staging_payload.is_dir() {
        return Err("Staged files are no longer available. Please drop the archive again.".into());
    }

    let mut registry = load_registry(&paths)?;
    if registry.apps.iter().any(|a| a.slug == slug) {
        return Err(format!(
            "An app with slug '{slug}' is already installed. Use Update on the Installed tab or choose a different slug."
        ));
    }

    let install_dir = paths.apps_dir.join(&slug);
    if install_dir.exists() {
        return Err(format!(
            "Target directory {} already exists. Remove it or choose a different slug.",
            install_dir.display()
        ));
    }

    let exec_rel = validate_relative_subpath(&request.exec_rel_path)?;
    let staged_exec = staging_payload.join(&exec_rel);
    if !staged_exec.is_file() {
        return Err(format!(
            "Selected executable '{}' was not found inside the extracted files.",
            exec_rel.display()
        ));
    }
    ensure_executable(&staged_exec)?;

    let mut logs = request.inspection_logs.clone();
    let is_appimage = is_staged_appimage(&staged_exec);

    // Validate icon bytes & install into ~/.local/share/icons/hicolor/... BEFORE cleaning staging.
    let mut icon_is_custom = false;
    let final_icon_path: Option<PathBuf> = if let Some(raw_icon) = request
        .icon_source_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let src_icon = PathBuf::from(raw_icon);
        icon_is_custom = !path_is_within(&src_icon, &staging_root);
        Some(validate_and_install_hicolor_icon(
            &src_icon,
            &paths.icons_hicolor_dir,
            &slug,
            &mut logs,
        )?)
    } else {
        logs.push("[INFO] No icon provided; desktop entry will omit Icon=.".to_string());
        None
    };

    // Move staged payload into ~/.local/share/dropshelf/apps/<slug>/
    if let Err(e) = fs::rename(&staging_payload, &install_dir) {
        if let Some(ref ic) = final_icon_path {
            let _ = fs::remove_file(ic);
        }
        return Err(format!(
            "Failed to install files to {}: {e}",
            install_dir.display()
        ));
    }
    let _ = fs::remove_dir_all(&staging_root);

    // For AppImages, normalize binary name to <slug>.AppImage per standard layout.
    let final_exec_rel = if is_appimage {
        let current_exec = install_dir.join(&exec_rel);
        let canonical_name = format!("{slug}.AppImage");
        let canonical_exec = install_dir.join(&canonical_name);
        if current_exec != canonical_exec {
            fs::rename(&current_exec, &canonical_exec).map_err(|e| {
                let _ = fs::remove_dir_all(&install_dir);
                format!("Failed to finalize AppImage name: {e}")
            })?;
        }
        ensure_executable(&canonical_exec)?;
        logs.push(format!(
            "[INFO] Installed AppImage to {} (chmod +x)",
            canonical_exec.display()
        ));
        PathBuf::from(canonical_name)
    } else {
        let ep = install_dir.join(&exec_rel);
        logs.push(format!(
            "[INFO] Installed executable at {}",
            ep.display()
        ));
        exec_rel.clone()
    };

    let exec_path = install_dir.join(&final_exec_rel);
    let exec_rel_str = final_exec_rel.to_string_lossy().to_string();
    let categories = normalize_categories(&request.categories);
    let wm_class = request.startup_wm_class.trim().to_string();
    let desktop_file_path =
        resolve_desktop_file_path(&paths.applications_dir, &slug, &wm_class);

    if let Err(err) = write_desktop_file(
        &desktop_file_path,
        &DesktopEntrySpec {
            name: &app_name,
            comment: &request.comment,
            exec_path: &exec_path,
            icon_path: final_icon_path.as_deref(),
            categories: &categories,
            startup_wm_class: &wm_class,
            terminal: false,
        },
    ) {
        let _ = fs::remove_dir_all(&install_dir);
        remove_hicolor_icons_for_slug(&paths.icons_hicolor_dir, &slug);
        return Err(err);
    }
    logs.push(format!(
        "[INFO] Wrote XDG desktop entry {} (StartupWMClass='{}', Icon='{}')",
        desktop_file_path.display(),
        wm_class,
        final_icon_path
            .as_deref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "none".to_string())
    ));

    let bin_symlink_path = match sync_bin_symlink(
        &paths.local_bin_dir,
        &slug,
        &exec_path,
        request.create_bin_symlink,
    ) {
        Ok(val) => {
            if let Some(ref sym) = val {
                logs.push(format!(
                    "[INFO] Created CLI symlink {sym} -> {}",
                    exec_path.display()
                ));
            }
            val
        }
        Err(err) => {
            let _ = fs::remove_file(&desktop_file_path);
            let _ = fs::remove_dir_all(&install_dir);
            remove_hicolor_icons_for_slug(&paths.icons_hicolor_dir, &slug);
            return Err(err);
        }
    };

    let desktop_db_status = refresh_desktop_database(&paths.applications_dir, &mut logs);
    let icon_cache_status = refresh_icon_cache(&paths.icons_hicolor_dir, &mut logs);
    let (log_path, combined_logs) =
        append_app_diagnostics_log(&paths, &slug, "INSTALL", &logs, &[])?;

    let now = utc_timestamp_iso();
    let source_filename = request
        .source_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            exec_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&slug)
                .to_string()
        });

    let installed = InstalledApp {
        slug,
        name: app_name,
        comment: request.comment.trim().to_string(),
        categories,
        install_dir: install_dir.to_string_lossy().to_string(),
        exec_rel_path: exec_rel_str,
        exec_path: exec_path.to_string_lossy().to_string(),
        icon_path: final_icon_path.map(|p| p.to_string_lossy().to_string()),
        icon_rel_path: None,
        icon_is_custom,
        startup_wm_class: wm_class,
        desktop_file_path: desktop_file_path.to_string_lossy().to_string(),
        bin_symlink_path,
        terminal: false,
        source_filename,
        installed_at: now.clone(),
        updated_at: now,
        diagnostics_log: combined_logs.clone(),
        log_file_path: Some(log_path.to_string_lossy().to_string()),
    };

    registry.apps.push(installed.clone());
    registry.apps.sort_by_key(|a| a.name.to_lowercase());
    save_registry(&paths, &registry)?;

    Ok(OperationSummary {
        app: build_app_view(installed),
        desktop_db_status,
        icon_cache_status,
        diagnostics_log: logs,
        log_file_path: log_path.to_string_lossy().to_string(),
        is_flatpak_sandbox: is_flatpak_sandbox(),
    })
}

#[tauri::command]
pub fn list_installed_apps() -> Result<Vec<InstalledAppView>, String> {
    let paths = DropShelfPaths::resolve()?;
    let registry = load_registry(&paths)?;
    Ok(registry
        .apps
        .into_iter()
        .map(|mut app| {
            let full_logs = read_app_diagnostics_log(&paths, &app);
            if !full_logs.is_empty() {
                app.diagnostics_log = full_logs;
            }
            build_app_view(app)
        })
        .collect())
}

#[tauri::command]
pub fn get_app_logs(slug: String) -> Result<Vec<String>, String> {
    let paths = DropShelfPaths::resolve()?;
    let registry = load_registry(&paths)?;
    let app = registry
        .apps
        .iter()
        .find(|a| a.slug == slug)
        .ok_or_else(|| format!("Installed app '{slug}' was not found."))?;
    Ok(read_app_diagnostics_log(&paths, app))
}

#[tauri::command]
pub fn list_app_icons(slug: String) -> Result<Vec<IconCandidate>, String> {
    let paths = DropShelfPaths::resolve()?;
    let registry = load_registry(&paths)?;
    let app = registry
        .apps
        .iter()
        .find(|a| a.slug == slug)
        .ok_or_else(|| format!("Installed app '{slug}' was not found."))?;
    let install_dir = Path::new(&app.install_dir);
    if !install_dir.is_dir() {
        return Ok(Vec::new());
    }
    Ok(detect_icons(install_dir, &app.slug, None))
}

#[tauri::command]
pub fn launch_app(slug: String) -> Result<(), String> {
    let paths = DropShelfPaths::resolve()?;
    let registry = load_registry(&paths)?;
    let app = registry
        .apps
        .iter()
        .find(|a| a.slug == slug)
        .ok_or_else(|| format!("Installed app '{slug}' was not found in registry."))?;

    let exec_path = Path::new(&app.exec_path);
    if !exec_path.is_file() {
        return Err(format!(
            "Executable '{}' is missing. Try updating or reinstalling the app.",
            exec_path.display()
        ));
    }
    ensure_executable(exec_path)?;

    Command::new(exec_path)
        .current_dir(&app.install_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", app.name))?;

    Ok(())
}

#[tauri::command]
pub async fn update_app_archive(
    slug: String,
    archive_path: String,
) -> Result<OperationSummary, String> {
    tauri::async_runtime::spawn_blocking(move || update_app_archive_sync(slug, archive_path))
        .await
        .map_err(|e| format!("Archive update worker failed: {e}"))?
}

fn update_app_archive_sync(slug: String, archive_path: String) -> Result<OperationSummary, String> {
    let paths = DropShelfPaths::resolve()?;
    paths.ensure_base_dirs()?;

    let mut registry = load_registry(&paths)?;
    let idx = registry
        .apps
        .iter()
        .position(|a| a.slug == slug)
        .ok_or_else(|| format!("Installed app '{slug}' was not found."))?;
    let existing = registry.apps[idx].clone();

    let src = PathBuf::from(&archive_path);
    let source_filename = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&existing.source_filename)
        .to_string();

    let staged = stage_and_extract(&src, &paths)?;
    let staging_root = paths.staging_dir.join(&staged.staging_id);
    let mut logs = staged.logs.clone();

    let is_appimage = staged.archive_kind == ArchiveKind::AppImage;
    let existing_exec_candidate = staged.payload_dir.join(&existing.exec_rel_path);
    let new_exec_rel = if !is_appimage && existing_exec_candidate.is_file() {
        existing.exec_rel_path.clone()
    } else {
        let detected = detect_executables(&staged.payload_dir, &source_filename, &slug, None);
        let Some(first) = detected.first() else {
            let _ = fs::remove_dir_all(&staging_root);
            return Err("No executable binary was detected inside the update archive.".into());
        };
        first.relative_path.clone()
    };

    let staged_exec = staged.payload_dir.join(&new_exec_rel);
    if let Err(err) = ensure_executable(&staged_exec) {
        let _ = fs::remove_dir_all(&staging_root);
        return Err(err);
    }

    // Preserve user's custom hicolor icon if it exists; otherwise detect and validate the new icon.
    let mut final_icon_path: Option<PathBuf> = None;
    let mut icon_is_custom = existing.icon_is_custom;
    if existing.icon_is_custom {
        if let Some(ref existing_icon_str) = existing.icon_path {
            let existing_icon = Path::new(existing_icon_str);
            if existing_icon.is_file() {
                logs.push(format!(
                    "[INFO] Preserved custom icon {}",
                    existing_icon.display()
                ));
                final_icon_path = Some(existing_icon.to_path_buf());
            }
        }
    }

    if final_icon_path.is_none() {
        let inspect_root = staged.meta_dir.as_deref().unwrap_or(&staged.payload_dir);
        let icons = detect_icons(inspect_root, &slug, None);
        if let Some(best) = icons.first() {
            match validate_and_install_hicolor_icon(
                Path::new(&best.absolute_path),
                &paths.icons_hicolor_dir,
                &slug,
                &mut logs,
            ) {
                Ok(dest) => {
                    final_icon_path = Some(dest);
                    icon_is_custom = false;
                }
                Err(e) => {
                    logs.push(format!("[WARN] Failed to validate updated icon: {e}"));
                }
            }
        } else if let Some(ref old_icon_str) = existing.icon_path {
            let old_icon = Path::new(old_icon_str);
            if old_icon.is_file() {
                logs.push(format!(
                    "[INFO] Kept existing icon {} (no icon found in update package)",
                    old_icon.display()
                ));
                final_icon_path = Some(old_icon.to_path_buf());
            }
        }
    }

    let install_dir = PathBuf::from(&existing.install_dir);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let backup_dir = paths.apps_dir.join(format!(".{slug}.bak-{ts}"));

    if install_dir.exists() {
        if let Err(e) = fs::rename(&install_dir, &backup_dir) {
            let _ = fs::remove_dir_all(&staging_root);
            return Err(format!("Failed to prepare existing directory for update: {e}"));
        }
    }

    if let Err(e) = fs::rename(&staged.payload_dir, &install_dir) {
        if backup_dir.exists() {
            let _ = fs::rename(&backup_dir, &install_dir);
        }
        let _ = fs::remove_dir_all(&staging_root);
        return Err(format!(
            "Failed to swap updated files into {}: {e}",
            install_dir.display()
        ));
    }

    let _ = fs::remove_dir_all(&staging_root);
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }

    let final_exec_rel = if is_appimage {
        let current_exec = install_dir.join(&new_exec_rel);
        let canonical_name = format!("{slug}.AppImage");
        let canonical_exec = install_dir.join(&canonical_name);
        if current_exec != canonical_exec {
            fs::rename(&current_exec, &canonical_exec)
                .map_err(|e| format!("Failed to rename updated AppImage: {e}"))?;
        }
        ensure_executable(&canonical_exec)?;
        canonical_name
    } else {
        new_exec_rel
    };

    let exec_path = install_dir.join(&final_exec_rel);
    let desktop_path = PathBuf::from(&existing.desktop_file_path);

    write_desktop_file(
        &desktop_path,
        &DesktopEntrySpec {
            name: &existing.name,
            comment: &existing.comment,
            exec_path: &exec_path,
            icon_path: final_icon_path.as_deref(),
            categories: &existing.categories,
            startup_wm_class: &existing.startup_wm_class,
            terminal: existing.terminal,
        },
    )?;
    logs.push(format!(
        "[INFO] Updated desktop entry {} (preserved StartupWMClass='{}')",
        desktop_path.display(),
        existing.startup_wm_class
    ));

    let bin_symlink_path = sync_bin_symlink(
        &paths.local_bin_dir,
        &slug,
        &exec_path,
        existing.bin_symlink_path.is_some(),
    )?;

    let desktop_db_status = refresh_desktop_database(&paths.applications_dir, &mut logs);
    let icon_cache_status = refresh_icon_cache(&paths.icons_hicolor_dir, &mut logs);
    let (log_path, combined_logs) = append_app_diagnostics_log(
        &paths,
        &slug,
        "UPDATE",
        &logs,
        &existing.diagnostics_log,
    )?;

    let updated = InstalledApp {
        exec_rel_path: final_exec_rel,
        exec_path: exec_path.to_string_lossy().to_string(),
        icon_path: final_icon_path.map(|p| p.to_string_lossy().to_string()),
        icon_rel_path: None,
        icon_is_custom,
        bin_symlink_path,
        source_filename,
        updated_at: utc_timestamp_iso(),
        diagnostics_log: combined_logs,
        log_file_path: Some(log_path.to_string_lossy().to_string()),
        ..existing
    };

    registry.apps[idx] = updated.clone();
    save_registry(&paths, &registry)?;

    Ok(OperationSummary {
        app: build_app_view(updated),
        desktop_db_status,
        icon_cache_status,
        diagnostics_log: logs,
        log_file_path: log_path.to_string_lossy().to_string(),
        is_flatpak_sandbox: is_flatpak_sandbox(),
    })
}

#[tauri::command]
pub fn update_app_metadata(request: UpdateMetadataRequest) -> Result<OperationSummary, String> {
    let paths = DropShelfPaths::resolve()?;
    let mut registry = load_registry(&paths)?;
    let idx = registry
        .apps
        .iter()
        .position(|a| a.slug == request.slug)
        .ok_or_else(|| format!("Installed app '{}' was not found.", request.slug))?;
    let existing = registry.apps[idx].clone();

    let app_name = request.app_name.trim().to_string();
    if app_name.is_empty() {
        return Err("Application name cannot be empty.".into());
    }

    let install_dir = PathBuf::from(&existing.install_dir);
    let exec_rel = validate_relative_subpath(&request.exec_rel_path)?;
    let exec_path = install_dir.join(&exec_rel);
    if !exec_path.is_file() {
        return Err(format!(
            "Selected executable '{}' does not exist.",
            exec_path.display()
        ));
    }
    ensure_executable(&exec_path)?;

    let mut logs = Vec::new();
    let mut icon_is_custom = existing.icon_is_custom;
    let final_icon_path: Option<PathBuf> = match request
        .icon_source_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => {
            let src = PathBuf::from(raw);
            if existing.icon_path.as_deref() == Some(raw) && src.is_file() {
                logs.push(format!("[INFO] Kept icon {}", src.display()));
                Some(src)
            } else {
                icon_is_custom = !path_is_within(&src, &install_dir);
                Some(validate_and_install_hicolor_icon(
                    &src,
                    &paths.icons_hicolor_dir,
                    &existing.slug,
                    &mut logs,
                )?)
            }
        }
        None => {
            remove_hicolor_icons_for_slug(&paths.icons_hicolor_dir, &existing.slug);
            icon_is_custom = false;
            logs.push("[INFO] Cleared application icon.".to_string());
            None
        }
    };

    let categories = normalize_categories(&request.categories);
    let wm_class = request.startup_wm_class.trim().to_string();
    let old_desktop_path = PathBuf::from(&existing.desktop_file_path);
    let desktop_path =
        resolve_desktop_file_path(&paths.applications_dir, &existing.slug, &wm_class);

    write_desktop_file(
        &desktop_path,
        &DesktopEntrySpec {
            name: &app_name,
            comment: &request.comment,
            exec_path: &exec_path,
            icon_path: final_icon_path.as_deref(),
            categories: &categories,
            startup_wm_class: &wm_class,
            terminal: existing.terminal,
        },
    )?;
    if desktop_path != old_desktop_path && old_desktop_path.exists() {
        let _ = fs::remove_file(&old_desktop_path);
        logs.push(format!(
            "[INFO] Renamed desktop entry {} -> {}",
            old_desktop_path.display(),
            desktop_path.display()
        ));
    }
    logs.push(format!(
        "[INFO] Updated {} (Name='{}', StartupWMClass='{}')",
        desktop_path.display(),
        app_name,
        wm_class
    ));

    let bin_symlink_path = sync_bin_symlink(
        &paths.local_bin_dir,
        &existing.slug,
        &exec_path,
        request.create_bin_symlink,
    )?;

    let desktop_db_status = refresh_desktop_database(&paths.applications_dir, &mut logs);
    let icon_cache_status = refresh_icon_cache(&paths.icons_hicolor_dir, &mut logs);
    let (log_path, combined_logs) = append_app_diagnostics_log(
        &paths,
        &existing.slug,
        "EDIT_METADATA",
        &logs,
        &existing.diagnostics_log,
    )?;

    let updated = InstalledApp {
        name: app_name,
        comment: request.comment.trim().to_string(),
        categories,
        exec_rel_path: exec_rel.to_string_lossy().to_string(),
        exec_path: exec_path.to_string_lossy().to_string(),
        icon_path: final_icon_path.map(|p| p.to_string_lossy().to_string()),
        icon_rel_path: None,
        icon_is_custom,
        startup_wm_class: wm_class,
        desktop_file_path: desktop_path.to_string_lossy().to_string(),
        bin_symlink_path,
        updated_at: utc_timestamp_iso(),
        diagnostics_log: combined_logs,
        log_file_path: Some(log_path.to_string_lossy().to_string()),
        ..existing
    };

    registry.apps[idx] = updated.clone();
    registry.apps.sort_by_key(|a| a.name.to_lowercase());
    save_registry(&paths, &registry)?;

    Ok(OperationSummary {
        app: build_app_view(updated),
        desktop_db_status,
        icon_cache_status,
        diagnostics_log: logs,
        log_file_path: log_path.to_string_lossy().to_string(),
        is_flatpak_sandbox: is_flatpak_sandbox(),
    })
}

#[tauri::command]
pub fn uninstall_app(slug: String) -> Result<String, String> {
    let paths = DropShelfPaths::resolve()?;
    let mut registry = load_registry(&paths)?;
    let idx = registry
        .apps
        .iter()
        .position(|a| a.slug == slug)
        .ok_or_else(|| format!("Installed app '{slug}' was not found."))?;
    let app = registry.apps.remove(idx);

    let install_dir = PathBuf::from(&app.install_dir);
    if install_dir.exists() && path_is_within(&install_dir, &paths.apps_dir) {
        fs::remove_dir_all(&install_dir)
            .map_err(|e| format!("Failed to remove {}: {e}", install_dir.display()))?;
    }

    let desktop_path = Path::new(&app.desktop_file_path);
    if desktop_path.exists() {
        fs::remove_file(desktop_path)
            .map_err(|e| format!("Failed to remove {}: {e}", desktop_path.display()))?;
    }

    remove_hicolor_icons_for_slug(&paths.icons_hicolor_dir, &app.slug);
    if let Some(ref icon_path_str) = app.icon_path {
        let p = Path::new(icon_path_str);
        if p.exists() && path_is_within(p, &paths.icons_hicolor_dir) {
            let _ = fs::remove_file(p);
        }
    }

    if let Some(ref symlink_path) = app.bin_symlink_path {
        remove_bin_symlink(symlink_path)?;
    } else {
        let default_link = paths.local_bin_dir.join(&app.slug);
        if let Ok(meta) = fs::symlink_metadata(&default_link) {
            if meta.file_type().is_symlink() {
                let _ = fs::remove_file(&default_link);
            }
        }
    }

    let log_file = paths.logs_dir.join(format!("{}.log", app.slug));
    if log_file.exists() {
        let _ = fs::remove_file(&log_file);
    }

    save_registry(&paths, &registry)?;
    let mut logs = Vec::new();
    let db_status = refresh_desktop_database(&paths.applications_dir, &mut logs);
    let icon_status = refresh_icon_cache(&paths.icons_hicolor_dir, &mut logs);
    Ok(format!("{db_status} {icon_status}"))
}

fn validate_relative_subpath(raw: &str) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(p) => clean.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Invalid relative binary path: {raw}"));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err("Executable path cannot be empty.".into());
    }
    Ok(clean)
}

fn ensure_executable(path: &Path) -> Result<(), String> {
    ensure_executable_permissions(path)
        .map_err(|e| format!("Failed to chmod 0755 {}: {e}", path.display()))
}

fn is_staged_appimage(path: &Path) -> bool {
    matches!(detect_archive_kind(path), Ok(ArchiveKind::AppImage))
}

#[cfg(test)]
mod tests {
    use super::copy_staged_payload;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn copies_archive_payload_and_preserves_symlinks() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("dropshelf-copy-{}-{suffix}", std::process::id()));
        let source = root.join("source");
        let destination = root.join("destination");
        fs::create_dir_all(source.join("nested")).unwrap();
        fs::write(source.join("nested/file.txt"), b"payload").unwrap();
        symlink("nested/file.txt", source.join("file-link")).unwrap();

        copy_staged_payload(&source, &destination).unwrap();

        assert_eq!(
            fs::read(destination.join("nested/file.txt")).unwrap(),
            b"payload"
        );
        assert_eq!(
            fs::read_link(destination.join("file-link")).unwrap(),
            PathBuf::from("nested/file.txt")
        );
        fs::remove_dir_all(root).unwrap();
    }
}
