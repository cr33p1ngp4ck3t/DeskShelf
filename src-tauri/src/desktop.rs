use crate::paths::{
    has_icon_extension_mismatch, inspect_icon_file_bytes, is_flatpak_sandbox, path_is_within,
    DetectedIconFormat, DropShelfPaths,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct DesktopEntrySpec<'a> {
    pub name: &'a str,
    pub comment: &'a str,
    pub exec_path: &'a Path,
    pub icon_path: Option<&'a Path>,
    pub categories: &'a str,
    pub startup_wm_class: &'a str,
    pub terminal: bool,
}

const HICOLOR_BUCKETS: &[u32] = &[16, 22, 24, 32, 48, 64, 96, 128, 256, 512];

pub fn is_reverse_dns_wm_class(wm_class: &str) -> bool {
    let trimmed = wm_class.trim();
    if trimmed.is_empty()
        || trimmed.contains(char::is_whitespace)
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return false;
    }
    trimmed.matches('.').count() >= 2
        && trimmed.split('.').all(|seg| {
            !seg.is_empty()
                && seg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

pub fn resolve_desktop_file_path(
    applications_dir: &Path,
    slug: &str,
    startup_wm_class: &str,
) -> PathBuf {
    let trimmed = startup_wm_class.trim();
    if is_reverse_dns_wm_class(trimmed) {
        applications_dir.join(format!("{trimmed}.desktop"))
    } else {
        applications_dir.join(format!("dropshelf-{slug}.desktop"))
    }
}

pub fn normalize_categories(raw: &str) -> String {
    let parts: Vec<&str> = raw
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        "Utility;".to_string()
    } else {
        format!("{};", parts.join(";"))
    }
}

pub fn pick_hicolor_png_size_dir(width: Option<u32>, height: Option<u32>) -> String {
    match (width, height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => {
            let max_dim = w.max(h);
            if w == h && HICOLOR_BUCKETS.contains(&w) {
                return format!("{w}x{h}");
            }
            if max_dim >= 384 {
                return "512x512".to_string();
            }
            for &bucket in HICOLOR_BUCKETS {
                if bucket >= max_dim {
                    return format!("{bucket}x{bucket}");
                }
            }
            "512x512".to_string()
        }
        _ => "512x512".to_string(),
    }
}

pub fn remove_hicolor_icons_for_slug(icons_hicolor_dir: &Path, slug: &str) {
    let mut dirs = vec!["scalable".to_string()];
    for &b in HICOLOR_BUCKETS {
        dirs.push(format!("{b}x{b}"));
    }
    for size_dir in dirs {
        for ext in ["svg", "png"] {
            let candidate = icons_hicolor_dir
                .join(&size_dir)
                .join("apps")
                .join(format!("{slug}.{ext}"));
            if candidate.exists() {
                let _ = fs::remove_file(&candidate);
            }
        }
    }
}

pub fn validate_and_install_hicolor_icon(
    source_icon: &Path,
    icons_hicolor_dir: &Path,
    slug: &str,
    logs: &mut Vec<String>,
) -> Result<PathBuf, String> {
    let (detected_format, bytes) = inspect_icon_file_bytes(source_icon).ok_or_else(|| {
        format!(
            "Selected icon '{}' is neither a valid PNG (89 50 4E 47 0D 0A 1A 0A) nor SVG markup (<svg).",
            source_icon.display()
        )
    })?;

    let dest_path = match detected_format {
        DetectedIconFormat::Svg => icons_hicolor_dir
            .join("scalable")
            .join("apps")
            .join(format!("{slug}.svg")),
        DetectedIconFormat::Png { width, height } => {
            let size_dir = pick_hicolor_png_size_dir(width, height);
            icons_hicolor_dir
                .join(size_dir)
                .join("apps")
                .join(format!("{slug}.png"))
        }
    };

    if has_icon_extension_mismatch(source_icon, detected_format) {
        let src_name = source_icon
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("icon");
        logs.push(format!(
            "[WARN] Icon '{src_name}' content ({}) did not match its filename/extension; saving validated {} icon to {}",
            detected_format.format_label().to_ascii_uppercase(),
            detected_format.format_label().to_ascii_uppercase(),
            dest_path.display()
        ));
    }

    // Remove older DropShelf hicolor icons for this slug unless overwriting the exact same path.
    if source_icon != dest_path {
        remove_hicolor_icons_for_slug(icons_hicolor_dir, slug);
    }

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Failed to create icon theme directory {}: {e}",
                parent.display()
            )
        })?;
    }

    fs::write(&dest_path, &bytes).map_err(|e| {
        format!(
            "Failed to write validated icon {}: {e}",
            dest_path.display()
        )
    })?;

    logs.push(format!(
        "[INFO] Installed validated {} icon to {}",
        detected_format.format_label().to_ascii_uppercase(),
        dest_path.display()
    ));

    Ok(dest_path)
}

pub fn write_desktop_file(desktop_path: &Path, spec: &DesktopEntrySpec<'_>) -> Result<(), String> {
    if let Some(parent) = desktop_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Failed to create applications directory {}: {e}",
                parent.display()
            )
        })?;
    }

    let mut lines = Vec::new();
    lines.push("[Desktop Entry]".to_string());
    lines.push("Type=Application".to_string());
    lines.push(format!("Name={}", escape_desktop_string(spec.name)));

    let comment = spec.comment.trim();
    if !comment.is_empty() {
        lines.push(format!("Comment={}", escape_desktop_string(comment)));
    }

    let exec_str = escape_desktop_exec(&spec.exec_path.to_string_lossy());
    lines.push(format!("Exec={exec_str}"));

    if let Some(icon) = spec.icon_path {
        lines.push(format!(
            "Icon={}",
            escape_desktop_string(&icon.to_string_lossy())
        ));
    }

    lines.push(format!(
        "Terminal={}",
        if spec.terminal { "true" } else { "false" }
    ));
    lines.push(format!(
        "Categories={}",
        normalize_categories(spec.categories)
    ));
    lines.push("StartupNotify=true".to_string());

    let wm_class = spec.startup_wm_class.trim();
    if !wm_class.is_empty() {
        lines.push(format!(
            "StartupWMClass={}",
            escape_desktop_string(wm_class)
        ));
    }

    let content = format!("{}\n", lines.join("\n"));
    fs::write(desktop_path, content).map_err(|e| {
        format!(
            "Failed to write desktop file {}: {e}",
            desktop_path.display()
        )
    })?;

    Ok(())
}

pub fn refresh_desktop_database(applications_dir: &Path, logs: &mut Vec<String>) -> String {
    if is_flatpak_sandbox() {
        let msg = "Running inside Flatpak sandbox (/.flatpak-info present); skipped update-desktop-database so GNOME's inotify watcher refreshes cleanly.".to_string();
        logs.push(format!("[INFO] {msg}"));
        return msg;
    }

    let dir_str = applications_dir.display().to_string();
    logs.push(format!("[CMD] update-desktop-database {dir_str}"));

    match Command::new("update-desktop-database")
        .arg(applications_dir)
        .output()
    {
        Ok(output) => {
            let code_str = output
                .status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".to_string());
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

            if !stdout.is_empty() {
                logs.push(format!("[INFO] update-desktop-database stdout: {stdout}"));
            }
            if !stderr.is_empty() {
                logs.push(format!("[WARN] update-desktop-database stderr: {stderr}"));
            }

            if output.status.success() {
                logs.push(format!(
                    "[INFO] update-desktop-database exited with status {code_str}"
                ));
                "Refreshed GNOME desktop entry database via update-desktop-database.".to_string()
            } else {
                logs.push(format!(
                    "[WARN] update-desktop-database exited with status {code_str}"
                ));
                format!(
                    "update-desktop-database exited with status {code_str}; GNOME inotify will still pick up changes."
                )
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let msg = "update-desktop-database binary not found; GNOME's inotify watcher handles refresh automatically.".to_string();
            logs.push(format!("[WARN] {msg}"));
            msg
        }
        Err(err) => {
            let msg = format!("Could not invoke update-desktop-database: {err}");
            logs.push(format!("[ERR] {msg}"));
            msg
        }
    }
}

pub fn refresh_icon_cache(icons_hicolor_dir: &Path, logs: &mut Vec<String>) -> String {
    if is_flatpak_sandbox() {
        let msg = "Running inside Flatpak sandbox (/.flatpak-info present); skipped gtk-update-icon-cache so GNOME's inotify watcher refreshes cleanly.".to_string();
        logs.push(format!("[INFO] {msg}"));
        return msg;
    }

    if let Err(e) = fs::create_dir_all(icons_hicolor_dir) {
        let msg = format!(
            "Failed to ensure hicolor icon directory {}: {e}",
            icons_hicolor_dir.display()
        );
        logs.push(format!("[WARN] {msg}"));
        return msg;
    }

    // Ensure hicolor index.theme exists when possible so GNOME Shell discovers local icons cleanly.
    let local_index = icons_hicolor_dir.join("index.theme");
    if !local_index.exists() {
        if let Some(sys_index) = find_system_hicolor_index_theme() {
            if fs::copy(&sys_index, &local_index).is_ok() {
                logs.push(format!(
                    "[INFO] Copied hicolor index.theme from {} to {}",
                    sys_index.display(),
                    local_index.display()
                ));
            }
        }
    }

    let dir_str = icons_hicolor_dir.display().to_string();
    logs.push(format!("[CMD] gtk-update-icon-cache -f -t {dir_str}"));

    match Command::new("gtk-update-icon-cache")
        .args(["-f", "-t"])
        .arg(icons_hicolor_dir)
        .output()
    {
        Ok(output) => {
            let code_str = output
                .status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".to_string());
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

            if !stdout.is_empty() {
                logs.push(format!("[INFO] gtk-update-icon-cache stdout: {stdout}"));
            }
            if !stderr.is_empty() {
                logs.push(format!("[WARN] gtk-update-icon-cache stderr: {stderr}"));
            }

            if output.status.success() {
                logs.push(format!(
                    "[INFO] gtk-update-icon-cache exited with status {code_str}"
                ));
                "Refreshed hicolor icon theme cache via gtk-update-icon-cache.".to_string()
            } else {
                logs.push(format!(
                    "[WARN] gtk-update-icon-cache exited with status {code_str}"
                ));
                format!("gtk-update-icon-cache exited with status {code_str}.")
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let msg = "gtk-update-icon-cache binary not found; icon files written directly to hicolor theme.".to_string();
            logs.push(format!("[WARN] {msg}"));
            msg
        }
        Err(err) => {
            let msg = format!("Could not invoke gtk-update-icon-cache: {err}");
            logs.push(format!("[ERR] {msg}"));
            msg
        }
    }
}

fn find_system_hicolor_index_theme() -> Option<PathBuf> {
    if let Some(xdg_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        for base in std::env::split_paths(&xdg_dirs) {
            let candidate = base.join("icons").join("hicolor").join("index.theme");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for fallback in ["/usr/local/share", "/usr/share"] {
        let candidate = Path::new(fallback)
            .join("icons")
            .join("hicolor")
            .join("index.theme");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn system_desktop_entry_exists(app_id: &str, user_apps_dir: &Path) -> bool {
    let filename = format!("{app_id}.desktop");
    if let Some(xdg_dirs) = std::env::var_os("XDG_DATA_DIRS") {
        for base in std::env::split_paths(&xdg_dirs) {
            let apps = base.join("applications");
            if path_is_within(&apps, user_apps_dir) {
                continue;
            }
            if apps.join(&filename).is_file() {
                return true;
            }
        }
    }
    for fallback in ["/usr/local/share/applications", "/usr/share/applications"] {
        if Path::new(fallback).join(&filename).is_file() {
            return true;
        }
    }
    false
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    if let Ok(existing) = fs::read(path) {
        if existing == bytes {
            return Ok(false);
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(true)
}

/// Registers DropShelf's own `.desktop` entry and hicolor icons when running unbundled
/// (e.g., `tauri dev` or a standalone binary) outside Flatpak so GNOME Wayland/X11 shows
/// DropShelf's icon on the dock immediately.
pub fn ensure_self_desktop_integration(app_id: &str, svg_bytes: &[u8], png_256_bytes: &[u8]) {
    if is_flatpak_sandbox() {
        return;
    }
    let Ok(paths) = DropShelfPaths::resolve() else {
        return;
    };
    if system_desktop_entry_exists(app_id, &paths.applications_dir) {
        return;
    }
    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };

    let svg_dest = paths
        .icons_hicolor_dir
        .join("scalable")
        .join("apps")
        .join(format!("{app_id}.svg"));
    let png_dest = paths
        .icons_hicolor_dir
        .join("256x256")
        .join("apps")
        .join(format!("{app_id}.png"));

    let mut changed = false;
    if let Ok(c) = write_if_changed(&svg_dest, svg_bytes) {
        changed |= c;
    }
    if let Ok(c) = write_if_changed(&png_dest, png_256_bytes) {
        changed |= c;
    }

    let desktop_path = paths.applications_dir.join(format!("{app_id}.desktop"));
    let existing_desktop = fs::read_to_string(&desktop_path).ok();
    let expected_exec = format!("Exec={}", escape_desktop_exec(&exe_path.to_string_lossy()));
    let expected_icon = format!("Icon={}", svg_dest.display());
    let needs_desktop_write = existing_desktop
        .as_deref()
        .map(|content| !content.contains(&expected_exec) || !content.contains(&expected_icon))
        .unwrap_or(true);

    if needs_desktop_write {
        let spec = DesktopEntrySpec {
            name: "DropShelf",
            comment: "Install standalone archives, AppImages, and binaries onto Linux desktops with GNOME integration",
            exec_path: &exe_path,
            icon_path: Some(&svg_dest),
            categories: "Utility;System;",
            startup_wm_class: app_id,
            terminal: false,
        };
        if write_desktop_file(&desktop_path, &spec).is_ok() {
            changed = true;
        }
    }

    if changed {
        let mut logs = Vec::new();
        let _ = refresh_desktop_database(&paths.applications_dir, &mut logs);
        let _ = refresh_icon_cache(&paths.icons_hicolor_dir, &mut logs);
    }
}

pub fn sync_bin_symlink(
    local_bin_dir: &Path,
    slug: &str,
    exec_path: &Path,
    enabled: bool,
) -> Result<Option<String>, String> {
    let link_path = local_bin_dir.join(slug);

    if !enabled {
        if let Ok(meta) = fs::symlink_metadata(&link_path) {
            if meta.file_type().is_symlink() {
                fs::remove_file(&link_path).map_err(|e| {
                    format!("Failed to remove symlink {}: {e}", link_path.display())
                })?;
            }
        }
        return Ok(None);
    }

    fs::create_dir_all(local_bin_dir).map_err(|e| {
        format!(
            "Failed to create local bin directory {}: {e}",
            local_bin_dir.display()
        )
    })?;

    if let Ok(meta) = fs::symlink_metadata(&link_path) {
        if meta.file_type().is_symlink() {
            fs::remove_file(&link_path).map_err(|e| {
                format!("Failed to replace symlink {}: {e}", link_path.display())
            })?;
        } else {
            return Err(format!(
                "Cannot create CLI symlink at {}: an existing file is already there.",
                link_path.display()
            ));
        }
    }

    std::os::unix::fs::symlink(exec_path, &link_path).map_err(|e| {
        format!(
            "Failed to create symlink {} -> {}: {e}",
            link_path.display(),
            exec_path.display()
        )
    })?;

    Ok(Some(link_path.to_string_lossy().to_string()))
}

pub fn remove_bin_symlink(link_path_str: &str) -> Result<(), String> {
    let path = Path::new(link_path_str);
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            fs::remove_file(path)
                .map_err(|e| format!("Failed to remove CLI symlink {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

fn escape_desktop_string(value: &str) -> String {
    value
        .replace('\r', "")
        .replace('\n', " ")
        .trim()
        .to_string()
}

fn escape_desktop_exec(raw_path: &str) -> String {
    let needs_quoting = raw_path.chars().any(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | '\\' | '$' | '`' | '>' | '<' | '~' | '|' | '&' | ';' | '*' | '?' | '#'
                    | '(' | ')'
            )
    });

    if !needs_quoting {
        return raw_path.to_string();
    }

    let mut out = String::with_capacity(raw_path.len() + 4);
    out.push('"');
    for ch in raw_path.chars() {
        if matches!(ch, '"' | '\\' | '$' | '`') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::PNG_MAGIC;

    #[test]
    fn reverse_dns_desktop_filename_uses_wm_class() {
        let apps = Path::new("/tmp/apps");
        assert!(is_reverse_dns_wm_class("bot.dusk.app"));
        assert!(!is_reverse_dns_wm_class("antigravity-ide"));
        assert_eq!(
            resolve_desktop_file_path(apps, "dusk", "bot.dusk.app"),
            PathBuf::from("/tmp/apps/bot.dusk.app.desktop")
        );
        assert_eq!(
            resolve_desktop_file_path(apps, "antigravity-ide", "antigravity-ide"),
            PathBuf::from("/tmp/apps/dropshelf-antigravity-ide.desktop")
        );
    }

    #[test]
    fn validates_misnamed_svg_and_png_into_hicolor() {
        let base = std::env::temp_dir().join("dropshelf-desktop-test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let hicolor = base.join("hicolor");

        let diricon = base.join(".DirIcon");
        fs::write(&diricon, b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
        let mut logs = Vec::new();
        let out_svg = validate_and_install_hicolor_icon(&diricon, &hicolor, "dusk", &mut logs)
            .expect("svg validated");
        assert_eq!(out_svg, hicolor.join("scalable/apps/dusk.svg"));
        assert!(logs.iter().any(|l| l.starts_with("[WARN]")));

        let misnamed_png = base.join("icon.bin");
        let mut png = Vec::new();
        png.extend_from_slice(PNG_MAGIC);
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&256u32.to_be_bytes());
        png.extend_from_slice(&256u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        fs::write(&misnamed_png, &png).unwrap();

        let out_png =
            validate_and_install_hicolor_icon(&misnamed_png, &hicolor, "dusk", &mut logs)
                .expect("png validated");
        assert_eq!(out_png, hicolor.join("256x256/apps/dusk.png"));
        assert!(!out_svg.exists());

        let _ = fs::remove_dir_all(&base);
    }
}
