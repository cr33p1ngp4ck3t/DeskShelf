use crate::detector::{ensure_executable_permissions, is_appimage_file};
use crate::paths::DropShelfPaths;
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tar::{Archive, EntryType};
use walkdir::WalkDir;
use xz2::read::XzDecoder;
use zip::ZipArchive;

static STAGING_COUNTER: AtomicU64 = AtomicU64::new(1);
const MAX_ARCHIVE_ENTRIES: usize = 500_000;
const MAX_UNPACKED_BYTES: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveKind {
    TarGz,
    TarXz,
    Zip,
    AppImage,
    RawBinary,
}

impl ArchiveKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TarGz => "tar.gz",
            Self::TarXz => "tar.xz",
            Self::Zip => "zip",
            Self::AppImage => "appimage",
            Self::RawBinary => "binary",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StagedExtraction {
    pub staging_id: String,
    pub payload_dir: PathBuf,
    pub meta_dir: Option<PathBuf>,
    pub archive_kind: ArchiveKind,
    pub stripped_wrapper_dir: Option<String>,
    pub file_count: usize,
    pub total_size_bytes: u64,
    pub logs: Vec<String>,
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn create(prefix: &str) -> Result<Self, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let seq = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}-{ts}-{seq}"));
        fs::create_dir_all(&path).map_err(|e| {
            format!(
                "Failed to create temporary directory {}: {e}",
                path.display()
            )
        })?;
        Ok(Self { path })
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn detect_archive_kind(path: &Path) -> Result<ArchiveKind, String> {
    if !path.exists() {
        return Err(format!("Source file does not exist: {}", path.display()));
    }
    if !path.is_file() {
        return Err(format!("Source path is not a file: {}", path.display()));
    }

    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if filename.ends_with(".tar.gz") || filename.ends_with(".tgz") {
        return Ok(ArchiveKind::TarGz);
    }
    if filename.ends_with(".tar.xz") || filename.ends_with(".txz") {
        return Ok(ArchiveKind::TarXz);
    }
    if filename.ends_with(".zip") {
        return Ok(ArchiveKind::Zip);
    }
    if filename.ends_with(".appimage") {
        return Ok(ArchiveKind::AppImage);
    }

    let mut file =
        File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mut magic = [0u8; 16];
    let n = file
        .read(&mut magic)
        .map_err(|e| format!("Failed to inspect {}: {e}", path.display()))?;
    let slice = &magic[..n];

    if slice.starts_with(&[0x1F, 0x8B]) {
        return Ok(ArchiveKind::TarGz);
    }
    if slice.starts_with(&[0xFD, 0x37, 0x7A, 0x58, 0x5A, 0x00]) {
        return Ok(ArchiveKind::TarXz);
    }
    if slice.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
        return Ok(ArchiveKind::Zip);
    }
    // Type 2 AppImage embeds magic "AI\x02" at ELF e_ident[8..11].
    if slice.len() >= 11
        && slice.starts_with(&[0x7F, b'E', b'L', b'F'])
        && slice[8..11] == [0x41, 0x49, 0x02]
    {
        return Ok(ArchiveKind::AppImage);
    }
    if slice.starts_with(&[0x7F, b'E', b'L', b'F']) || slice.starts_with(b"#!") {
        return Ok(ArchiveKind::RawBinary);
    }

    if let Ok(meta) = fs::metadata(path) {
        if meta.permissions().mode() & 0o111 != 0 {
            return Ok(ArchiveKind::RawBinary);
        }
    }

    Err(format!(
        "Unsupported file type for '{}'. Drop a .tar.gz, .tgz, .tar.xz, .zip, .AppImage, or an ELF/script executable binary.",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("file")
    ))
}

pub fn stage_and_extract(
    source_path: &Path,
    paths: &DropShelfPaths,
) -> Result<StagedExtraction, String> {
    paths.ensure_base_dirs()?;
    cleanup_stale_staging(&paths.staging_dir);

    let archive_kind = detect_archive_kind(source_path)?;
    let mut logs = Vec::new();
    logs.push(format!(
        "[INFO] Inspecting source {} (detected format: {})",
        source_path.display(),
        archive_kind.as_str()
    ));

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    let staging_id = format!("stg-{ts}-{seq}");

    let staging_root = paths.staging_dir.join(&staging_id);
    let extract_dir = staging_root.join("extract");
    let payload_dir = staging_root.join("payload");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create staging directory: {e}"))?;

    let mut meta_dir: Option<PathBuf> = None;

    let result = match archive_kind {
        ArchiveKind::TarGz => {
            let file = File::open(source_path)
                .map_err(|e| format!("Failed to open archive {}: {e}", source_path.display()))?;
            let decoder = GzDecoder::new(BufReader::new(file));
            unpack_tar_safely(decoder, &extract_dir)
        }
        ArchiveKind::TarXz => {
            let file = File::open(source_path)
                .map_err(|e| format!("Failed to open archive {}: {e}", source_path.display()))?;
            let decoder = XzDecoder::new(BufReader::new(file));
            unpack_tar_safely(decoder, &extract_dir)
        }
        ArchiveKind::Zip => unpack_zip_safely(source_path, &extract_dir),
        ArchiveKind::RawBinary => stage_raw_binary(source_path, &extract_dir),
        ArchiveKind::AppImage => {
            let appimage_meta = staging_root.join("appimage_meta");
            let res = stage_appimage_with_extract(
                source_path,
                &extract_dir,
                &appimage_meta,
                &mut logs,
            );
            if appimage_meta.is_dir() {
                meta_dir = Some(appimage_meta);
            }
            res
        }
    };

    if let Err(err) = result {
        let _ = fs::remove_dir_all(&staging_root);
        return Err(err);
    }

    let stripped_wrapper_dir = if matches!(
        archive_kind,
        ArchiveKind::RawBinary | ArchiveKind::AppImage
    ) {
        fs::rename(&extract_dir, &payload_dir)
            .map_err(|e| format!("Failed to finalize staged payload: {e}"))?;
        None
    } else {
        let unwrapped = unwrap_top_level_dirs(&extract_dir, &payload_dir)?;
        if let Some(ref wrapper) = unwrapped {
            logs.push(format!(
                "[INFO] Stripped redundant top-level folder '{wrapper}/'"
            ));
        }
        unwrapped
    };

    normalize_owner_permissions(&payload_dir);

    let (file_count, total_size_bytes) = measure_tree(&payload_dir);
    if file_count == 0 {
        let _ = fs::remove_dir_all(&staging_root);
        return Err("Archive extracted zero files.".into());
    }

    Ok(StagedExtraction {
        staging_id,
        payload_dir,
        meta_dir,
        archive_kind,
        stripped_wrapper_dir,
        file_count,
        total_size_bytes,
        logs,
    })
}

pub fn discard_staging_dir(paths: &DropShelfPaths, staging_id: &str) -> Result<(), String> {
    validate_staging_id(staging_id)?;
    let target = paths.staging_dir.join(staging_id);
    if target.exists() {
        fs::remove_dir_all(&target)
            .map_err(|e| format!("Failed to remove staging directory {}: {e}", target.display()))?;
    }
    Ok(())
}

pub fn validate_staging_id(staging_id: &str) -> Result<(), String> {
    if staging_id.is_empty()
        || !staging_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err("Invalid staging identifier.".into());
    }
    Ok(())
}

fn stage_appimage_with_extract(
    source_path: &Path,
    extract_dir: &Path,
    appimage_meta_dir: &Path,
    logs: &mut Vec<String>,
) -> Result<(), String> {
    let filename = source_path
        .file_name()
        .ok_or_else(|| "Source AppImage has no filename.".to_string())?;
    let staged_appimage = extract_dir.join(filename);
    fs::copy(source_path, &staged_appimage)
        .map_err(|e| format!("Failed to copy AppImage {}: {e}", source_path.display()))?;
    ensure_executable_permissions(&staged_appimage)
        .map_err(|e| format!("Failed to mark AppImage executable: {e}"))?;

    fs::create_dir_all(appimage_meta_dir).map_err(|e| {
        format!(
            "Failed to create AppImage metadata directory {}: {e}",
            appimage_meta_dir.display()
        )
    })?;

    let tmp_guard = TempDirGuard::create("dropshelf-appimage")?;
    logs.push(format!(
        "[CMD] {} --appimage-extract (cwd: {})",
        staged_appimage.display(),
        tmp_guard.path.display()
    ));

    match Command::new(&staged_appimage)
        .arg("--appimage-extract")
        .current_dir(&tmp_guard.path)
        .output()
    {
        Ok(output) => {
            let status_str = output
                .status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".to_string());
            logs.push(format!(
                "[INFO] --appimage-extract exited with status {status_str}"
            ));
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if !stdout.is_empty() {
                let first_lines: Vec<&str> = stdout.lines().take(5).collect();
                logs.push(format!("[INFO] stdout: {}", first_lines.join(" | ")));
            }
            if !stderr.is_empty() {
                logs.push(format!("[WARN] stderr: {stderr}"));
            }

            let squashfs_root = tmp_guard.path.join("squashfs-root");
            if squashfs_root.is_dir() {
                harvest_appimage_metadata(&squashfs_root, appimage_meta_dir, logs);
            } else {
                logs.push(
                    "[WARN] squashfs-root directory was not produced by --appimage-extract; falling back to filename defaults."
                        .to_string(),
                );
            }
        }
        Err(err) => {
            logs.push(format!(
                "[WARN] Failed to run --appimage-extract: {err}. Continuing with AppImage defaults."
            ));
        }
    }

    let tmp_path_str = tmp_guard.path.display().to_string();
    drop(tmp_guard);
    logs.push(format!(
        "[INFO] Cleaned temporary AppImage extraction directory {tmp_path_str}"
    ));

    Ok(())
}

fn harvest_appimage_metadata(
    squashfs_root: &Path,
    dest_meta_dir: &Path,
    logs: &mut Vec<String>,
) {
    let mut copied_desktop = 0usize;
    let mut copied_icons = 0usize;
    let mut copied_pkg = 0usize;

    for entry in WalkDir::new(squashfs_root)
        .follow_links(true)
        .max_depth(6)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_str().unwrap_or_default();
            !matches!(name, "node_modules" | "__pycache__" | ".git" | "locales")
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(squashfs_root) else {
            continue;
        };
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let is_desktop = ext == "desktop";
        let is_dir_icon = filename.eq_ignore_ascii_case(".DirIcon");
        let is_pkg_json = filename == "package.json"
            && rel
                .components()
                .count()
                <= 4;
        let is_icon_asset = matches!(ext.as_str(), "svg" | "png")
            && fs::metadata(path).map(|m| m.len() <= 8 * 1024 * 1024).unwrap_or(false);

        if is_desktop || is_dir_icon || is_pkg_json || is_icon_asset {
            let target = dest_meta_dir.join(rel);
            if let Some(parent) = target.parent() {
                if fs::create_dir_all(parent).is_err() {
                    continue;
                }
            }
            if fs::copy(path, &target).is_ok() {
                if is_desktop {
                    copied_desktop += 1;
                } else if is_pkg_json {
                    copied_pkg += 1;
                } else {
                    copied_icons += 1;
                }
            }
        }
    }

    // If app.asar lives inside squashfs-root, materialize its plain-text header JSON
    // and packed package.json before temporary squashfs-root is cleaned up.
    for entry in WalkDir::new(squashfs_root)
        .follow_links(true)
        .max_depth(5)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_str().unwrap_or_default();
            !matches!(name, "node_modules" | "__pycache__" | ".git" | "locales")
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if entry.file_name().to_str() == Some("app.asar") {
            let asar_path = entry.path();
            if let Some(header_bytes) = crate::detector::extract_asar_header_json_bytes(asar_path) {
                let dest_hdr = dest_meta_dir.join("resources/app.asar.header.json");
                if !dest_hdr.exists() {
                    if let Some(parent) = dest_hdr.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let _ = fs::write(&dest_hdr, &header_bytes);
                }
            }
            let dest_pkg = dest_meta_dir.join("resources/app/package.json");
            if !dest_pkg.exists() {
                if let Some(bytes) = crate::detector::extract_asar_package_json_bytes(asar_path) {
                    if let Some(parent) = dest_pkg.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if fs::write(&dest_pkg, &bytes).is_ok() {
                        copied_pkg += 1;
                    }
                }
            }
            break;
        }
    }

    logs.push(format!(
        "[INFO] Harvested AppImage metadata: {copied_desktop} .desktop file(s), {copied_icons} icon candidate(s), {copied_pkg} package.json file(s)"
    ));
}

fn cleanup_stale_staging(staging_dir: &Path) {
    let Ok(entries) = fs::read_dir(staging_dir) else {
        return;
    };
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(24 * 3600))
        .unwrap_or(UNIX_EPOCH);

    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        if modified < cutoff {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn unpack_tar_safely<R: Read>(reader: R, extract_dir: &Path) -> Result<(), String> {
    let mut archive = Archive::new(reader);
    archive.set_preserve_permissions(true);
    archive.set_preserve_mtime(true);

    let entries = archive
        .entries()
        .map_err(|e| format!("Failed to read tar archive entries: {e}"))?;

    let mut entry_count = 0;
    let mut unpacked_bytes = 0u64;
    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| format!("Corrupted tar entry: {e}"))?;
        entry_count += 1;
        unpacked_bytes = unpacked_bytes.saturating_add(entry.size());
        check_archive_limits(entry_count, unpacked_bytes)?;
        let rel_path = {
            let raw_path = entry
                .path()
                .map_err(|e| format!("Invalid tar entry path: {e}"))?;
            sanitize_archive_rel_path(&raw_path)?
        };

        if rel_path.as_os_str().is_empty() || is_macos_junk(&rel_path) {
            continue;
        }

        let entry_type = entry.header().entry_type();
        if entry_type == EntryType::Symlink || entry_type == EntryType::Link {
            let link_target = entry
                .link_name()
                .map_err(|e| format!("Invalid tar link target: {e}"))?;
            if let Some(target) = link_target {
                if !is_safe_link_target(&rel_path, &target, entry_type == EntryType::Link) {
                    continue;
                }
            }
        }

        entry
            .unpack_in(extract_dir)
            .map_err(|e| format!("Failed to extract {}: {e}", rel_path.display()))?;
    }

    Ok(())
}

fn unpack_zip_safely(source_path: &Path, extract_dir: &Path) -> Result<(), String> {
    let file = File::open(source_path)
        .map_err(|e| format!("Failed to open zip archive {}: {e}", source_path.display()))?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .map_err(|e| format!("Invalid zip archive {}: {e}", source_path.display()))?;

    let mut unpacked_bytes = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry #{i}: {e}"))?;
        unpacked_bytes = unpacked_bytes.saturating_add(entry.size());
        check_archive_limits(i + 1, unpacked_bytes)?;

        let Some(rel_path) = entry.enclosed_name() else {
            continue;
        };

        if rel_path.as_os_str().is_empty() || is_macos_junk(&rel_path) {
            continue;
        }

        let out_path = extract_dir.join(&rel_path);
        let unix_mode = entry.unix_mode();

        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create dir {}: {e}", out_path.display()))?;
            if let Some(mode) = unix_mode {
                let safe_mode = (mode & 0o777) | 0o700;
                let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(safe_mode));
            }
            continue;
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent dir {}: {e}", parent.display()))?;
        }

        if entry.is_symlink() {
            let mut target_str = String::new();
            if entry.read_to_string(&mut target_str).is_ok() {
                let target_path = Path::new(target_str.trim());
                if is_safe_link_target(&rel_path, target_path, false) {
                    if out_path.symlink_metadata().is_ok() {
                        let _ = fs::remove_file(&out_path);
                    }
                    let _ = std::os::unix::fs::symlink(target_path, &out_path);
                }
            }
            continue;
        }

        let mut out_file = File::create(&out_path)
            .map_err(|e| format!("Failed to create file {}: {e}", out_path.display()))?;
        io::copy(&mut entry, &mut out_file)
            .map_err(|e| format!("Failed to write {}: {e}", out_path.display()))?;

        if let Some(mode) = unix_mode {
            let safe_mode = (mode & 0o777) | 0o600;
            let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(safe_mode));
        }
    }

    Ok(())
}

fn check_archive_limits(entry_count: usize, unpacked_bytes: u64) -> Result<(), String> {
    if entry_count > MAX_ARCHIVE_ENTRIES {
        return Err(format!(
            "Archive contains more than {MAX_ARCHIVE_ENTRIES} entries; refusing to extract it."
        ));
    }
    if unpacked_bytes > MAX_UNPACKED_BYTES {
        return Err(format!(
            "Archive expands beyond the 8 GiB safety limit; refusing to extract it."
        ));
    }
    Ok(())
}

fn stage_raw_binary(source_path: &Path, extract_dir: &Path) -> Result<(), String> {
    let filename = source_path
        .file_name()
        .ok_or_else(|| "Source binary has no filename.".to_string())?;
    let dest = extract_dir.join(filename);
    fs::copy(source_path, &dest)
        .map_err(|e| format!("Failed to copy binary {}: {e}", source_path.display()))?;
    ensure_executable_permissions(&dest)
        .map_err(|e| format!("Failed to mark binary executable: {e}"))?;
    Ok(())
}

fn sanitize_archive_rel_path(raw: &Path) -> Result<PathBuf, String> {
    let mut clean = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(part) => clean.push(part),
            Component::ParentDir => {
                return Err(format!(
                    "Blocked unsafe archive entry containing '..': {}",
                    raw.display()
                ));
            }
            Component::RootDir | Component::Prefix(_) => {}
        }
    }
    Ok(clean)
}

fn is_safe_link_target(entry_rel: &Path, target: &Path, is_hardlink: bool) -> bool {
    if target.is_absolute() {
        return false;
    }
    let start_depth: isize = if is_hardlink {
        0
    } else {
        entry_rel
            .parent()
            .map(|p| {
                p.components()
                    .filter(|c| matches!(c, Component::Normal(_)))
                    .count() as isize
            })
            .unwrap_or(0)
    };

    let mut depth = start_depth;
    for comp in target.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(_) => depth += 1,
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

fn is_macos_junk(rel: &Path) -> bool {
    rel.components().any(|c| {
        matches!(c, Component::Normal(part) if part == "__MACOSX" || part == ".DS_Store")
    })
}

fn unwrap_top_level_dirs(
    extract_dir: &Path,
    payload_dir: &Path,
) -> Result<Option<String>, String> {
    let mut current = extract_dir.to_path_buf();
    let mut stripped_names: Vec<String> = Vec::new();

    loop {
        let entries: Vec<PathBuf> = fs::read_dir(&current)
            .map_err(|e| format!("Failed to inspect extracted folder: {e}"))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|name| name != "__MACOSX" && name != ".DS_Store")
                    .unwrap_or(true)
            })
            .collect();

        if entries.len() == 1 {
            let only = &entries[0];
            if let Ok(meta) = fs::symlink_metadata(only) {
                if meta.is_dir() && !meta.file_type().is_symlink() {
                    if let Some(name) = only.file_name().and_then(|n| n.to_str()) {
                        stripped_names.push(name.to_string());
                    }
                    current = only.clone();
                    continue;
                }
            }
        }
        break;
    }

    if current == extract_dir {
        let macosx = extract_dir.join("__MACOSX");
        if macosx.exists() {
            let _ = fs::remove_dir_all(&macosx);
        }
        fs::rename(extract_dir, payload_dir)
            .map_err(|e| format!("Failed to move extracted payload: {e}"))?;
        Ok(None)
    } else {
        fs::rename(&current, payload_dir)
            .map_err(|e| format!("Failed to unwrap top-level folder: {e}"))?;
        let _ = fs::remove_dir_all(extract_dir);
        Ok(Some(stripped_names.join("/")))
    }
}

fn normalize_owner_permissions(root: &Path) {
    for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if entry.path_is_symlink() {
            continue;
        }
        if !meta.is_dir() && is_appimage_file(entry.path()) {
            let _ = ensure_executable_permissions(entry.path());
            continue;
        }
        let mode = meta.permissions().mode();
        let desired = if meta.is_dir() {
            mode | 0o700
        } else {
            mode | 0o600
        };
        if desired != mode {
            let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(desired));
        }
    }
}

fn measure_tree(root: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
        if entry.file_type().is_file() {
            count += 1;
            if let Ok(meta) = entry.metadata() {
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (count, bytes)
}

#[cfg(test)]
mod tests {
    use super::{check_archive_limits, MAX_ARCHIVE_ENTRIES, MAX_UNPACKED_BYTES};

    #[test]
    fn archive_limits_allow_android_sized_packages_and_reject_excess() {
        assert!(check_archive_limits(20_000, 3_751_997_440).is_ok());
        assert!(check_archive_limits(MAX_ARCHIVE_ENTRIES, MAX_UNPACKED_BYTES).is_ok());
        assert!(check_archive_limits(MAX_ARCHIVE_ENTRIES + 1, 0).is_err());
        assert!(check_archive_limits(1, MAX_UNPACKED_BYTES + 1).is_err());
    }
}
