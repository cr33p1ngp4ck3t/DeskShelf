use crate::desktop::is_reverse_dns_wm_class;
use crate::models::{ExecutableCandidate, IconCandidate, WmClassDetection};
use crate::paths::{
    encode_icon_data_url, has_icon_extension_mismatch, inspect_icon_file_bytes, slugify,
    strip_archive_suffix, DetectedIconFormat,
};
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub fn ensure_executable_permissions(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms)?;
    }
    Ok(())
}

pub fn is_appimage_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("appimage"))
        .unwrap_or(false)
}

/// Ensures `.AppImage` / `.appimage` files inside `payload_dir` are executable (`0o755`)
/// and returns relative paths sorted with AppImages first.
pub fn collect_executable_candidates(
    payload_dir: &Path,
    discovered_files: &[PathBuf],
) -> Vec<String> {
    let mut appimage_candidates: Vec<String> = Vec::new();
    let mut other_candidates: Vec<String> = Vec::new();

    for file_path in discovered_files {
        if !file_path.is_file() {
            continue;
        }

        let rel = match file_path.strip_prefix(payload_dir) {
            Ok(p) => p.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };

        if is_appimage_file(file_path) {
            let _ = ensure_executable_permissions(file_path);
            if !appimage_candidates.contains(&rel) {
                appimage_candidates.push(rel);
            }
        } else if !other_candidates.contains(&rel) {
            other_candidates.push(rel);
        }
    }

    appimage_candidates.extend(other_candidates);
    appimage_candidates
}

#[derive(Debug, Default)]
pub struct BundledDesktopMeta {
    pub name: Option<String>,
    pub comment: Option<String>,
    pub categories: Option<String>,
    pub startup_wm_class: Option<String>,
    pub desktop_filename_stem: Option<String>,
    pub exec_hint: Option<String>,
    pub icon_hint: Option<String>,
}

#[derive(Debug)]
pub struct PayloadAnalysis {
    pub executables: Vec<ExecutableCandidate>,
    pub selected_executable: Option<String>,
    pub icons: Vec<IconCandidate>,
    pub selected_icon: Option<String>,
    pub wm_class: WmClassDetection,
    pub desktop_meta: BundledDesktopMeta,
    pub logs: Vec<String>,
}

pub fn analyze_payload(
    payload_dir: &Path,
    meta_dir: Option<&Path>,
    source_filename: &str,
    suggested_slug: &str,
) -> PayloadAnalysis {
    let mut logs = Vec::new();
    let inspect_root = meta_dir.unwrap_or(payload_dir);

    let desktop_meta = inspect_bundled_desktop_files(inspect_root);
    let executables = detect_executables(
        payload_dir,
        source_filename,
        suggested_slug,
        desktop_meta.exec_hint.as_deref(),
    );
    let selected_executable = executables.first().map(|e| e.relative_path.clone());
    if let Some(ref exe) = selected_executable {
        logs.push(format!("[INFO] Auto-selected primary executable: {exe}"));
    }

    let icons = detect_icons(
        inspect_root,
        suggested_slug,
        desktop_meta.icon_hint.as_deref(),
    );
    let selected_icon = icons.first().map(|i| i.absolute_path.clone());
    if let Some(first_icon) = icons.first() {
        let dims = match (first_icon.width, first_icon.height) {
            (Some(w), Some(h)) => format!("{w}x{h} "),
            _ => String::new(),
        };
        if first_icon.extension_mismatch {
            logs.push(format!(
                "[WARN] Selected icon '{}' has mismatched filename/extension; byte header is {} ({}).",
                first_icon.relative_path,
                first_icon.format.to_ascii_uppercase(),
                dims.trim()
            ));
        } else {
            logs.push(format!(
                "[INFO] Auto-selected icon: {} ({}{})",
                first_icon.relative_path,
                dims,
                first_icon.format.to_ascii_uppercase()
            ));
        }
    }

    let wm_class = detect_startup_wm_class(
        inspect_root,
        &desktop_meta,
        selected_executable.as_deref(),
        suggested_slug,
    );
    logs.push(format!(
        "[INFO] Detected StartupWMClass '{}' from {}",
        wm_class.value, wm_class.source
    ));
    if is_reverse_dns_wm_class(&wm_class.value) {
        logs.push(format!(
            "[INFO] Reverse-DNS StartupWMClass detected; desktop entry will be named '{}.desktop'",
            wm_class.value
        ));
    }

    PayloadAnalysis {
        executables,
        selected_executable,
        icons,
        selected_icon,
        wm_class,
        desktop_meta,
        logs,
    }
}

pub fn detect_executables(
    payload_dir: &Path,
    source_filename: &str,
    suggested_slug: &str,
    desktop_exec_hint: Option<&str>,
) -> Vec<ExecutableCandidate> {
    let base_archive_slug = slugify(&strip_archive_suffix(source_filename));
    let discovered_files: Vec<PathBuf> = WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(6)
        .into_iter()
        .filter_entry(|e| !should_skip_scan_dir(e.path()))
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();

    let ordered_rel_paths = collect_executable_candidates(payload_dir, &discovered_files);
    let mut candidates = Vec::new();

    for rel_str in ordered_rel_paths {
        let path = payload_dir.join(&rel_str);
        let rel = Path::new(&rel_str);
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let is_appimage = is_appimage_file(&path);
        if filename.is_empty() || (!is_appimage && is_non_binary_extension(&filename)) {
            continue;
        }

        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        let mode = meta.permissions().mode();
        let is_executable_bit = (mode & 0o111) != 0 || is_appimage;

        let inspection = inspect_binary_magic(&path);
        let is_elf = inspection.is_elf_executable || is_appimage;
        let is_script = inspection.is_shebang_script;

        if !is_appimage {
            if !is_elf && !(is_script && is_executable_bit) && !is_executable_bit {
                continue;
            }
            if inspection.is_shared_library {
                continue;
            }
        }

        let depth = rel.components().count();
        let mut score = 0i32;
        let mut reasons = Vec::new();

        if is_appimage {
            score += 200;
            reasons.push("AppImage executable");
        } else if is_elf {
            score += 30;
            reasons.push("ELF binary");
        } else if is_script {
            score += 14;
            reasons.push("script");
        } else {
            score += 6;
            reasons.push("executable");
        }

        if is_executable_bit {
            score += 20;
        }

        if depth == 1 {
            score += 35;
            reasons.push("top-level");
        } else if depth == 2 && rel_str.starts_with("bin/") {
            score += 32;
            reasons.push("in bin/");
        } else if depth == 2 {
            score += 12;
        } else {
            score -= (depth as i32 - 2) * 8;
        }

        let file_slug = slugify(&filename);
        let stem_slug = slugify(&strip_archive_suffix(&filename));
        if file_slug == suggested_slug
            || stem_slug == suggested_slug
            || file_slug == base_archive_slug
        {
            score += 65;
            reasons.push("matches archive name");
        } else if !suggested_slug.is_empty()
            && (file_slug.starts_with(suggested_slug)
                || suggested_slug.starts_with(&file_slug)
                || file_slug.contains(suggested_slug))
        {
            score += 40;
            reasons.push("similar to archive name");
        }

        if let Some(hint) = desktop_exec_hint {
            let hint_bin = hint
                .split_whitespace()
                .next()
                .and_then(|s| Path::new(s).file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if !hint_bin.is_empty() && hint_bin == filename {
                score += 55;
                reasons.push("referenced in .desktop");
            }
        }

        let lower_name = filename.to_ascii_lowercase();
        let lower_rel = rel_str.to_ascii_lowercase();
        if !is_appimage && is_auxiliary_helper(&lower_name, &lower_rel) {
            score -= 50;
            reasons.push("auxiliary helper");
        }

        candidates.push(ExecutableCandidate {
            relative_path: rel_str,
            filename,
            is_elf,
            is_script,
            is_executable_bit,
            size_bytes: meta.len(),
            score,
            reason: reasons.join(", "),
        });
    }

    candidates.sort_by(|a, b| {
        let b_appimage = is_appimage_file(Path::new(&b.relative_path));
        let a_appimage = is_appimage_file(Path::new(&a.relative_path));
        b_appimage
            .cmp(&a_appimage)
            .then_with(|| b.score.cmp(&a.score))
            .then_with(|| a.relative_path.len().cmp(&b.relative_path.len()))
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });

    candidates
}

#[derive(Debug, Default)]
struct BinaryMagicInfo {
    is_elf_executable: bool,
    is_shared_library: bool,
    is_shebang_script: bool,
}

fn inspect_binary_magic(path: &Path) -> BinaryMagicInfo {
    let mut info = BinaryMagicInfo::default();
    let Ok(mut file) = File::open(path) else {
        return info;
    };

    let mut hdr = [0u8; 64];
    let Ok(n) = file.read(&mut hdr) else {
        return info;
    };
    if n < 2 {
        return info;
    }

    if hdr[..n].starts_with(b"#!") {
        info.is_shebang_script = true;
        return info;
    }

    if n < 20 || hdr[0..4] != [0x7F, b'E', b'L', b'F'] {
        return info;
    }

    let ei_class = hdr[4]; // 1 = 32-bit, 2 = 64-bit
    let ei_data = hdr[5]; // 1 = LE, 2 = BE
    let read_u16 = |b: &[u8]| -> u16 {
        if ei_data == 2 {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        }
    };
    let read_u32 = |b: &[u8]| -> u32 {
        if ei_data == 2 {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        }
    };
    let read_u64 = |b: &[u8]| -> u64 {
        if ei_data == 2 {
            u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        } else {
            u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        }
    };

    let e_type = read_u16(&hdr[16..18]);
    if e_type == 2 {
        // ET_EXEC
        info.is_elf_executable = true;
        return info;
    }

    if e_type == 3 {
        // ET_DYN can be either a PIE executable (has PT_INTERP) or a shared library.
        let has_interp = if ei_class == 2 && n >= 58 {
            let e_phoff = read_u64(&hdr[32..40]);
            let e_phentsize = read_u16(&hdr[54..56]) as usize;
            let e_phnum = read_u16(&hdr[56..58]) as usize;
            check_elf_pt_interp(&mut file, e_phoff, e_phentsize, e_phnum, &read_u32)
        } else if ei_class == 1 && n >= 46 {
            let e_phoff = read_u32(&hdr[28..32]) as u64;
            let e_phentsize = read_u16(&hdr[42..44]) as usize;
            let e_phnum = read_u16(&hdr[44..46]) as usize;
            check_elf_pt_interp(&mut file, e_phoff, e_phentsize, e_phnum, &read_u32)
        } else {
            false
        };

        if has_interp {
            info.is_elf_executable = true;
        } else {
            info.is_shared_library = true;
        }
    }

    info
}

fn check_elf_pt_interp(
    file: &mut File,
    phoff: u64,
    phentsize: usize,
    phnum: usize,
    read_u32: &dyn Fn(&[u8]) -> u32,
) -> bool {
    if phoff == 0 || phentsize < 4 || phnum == 0 || phnum > 64 || phentsize > 128 {
        return false;
    }
    if file.seek(SeekFrom::Start(phoff)).is_err() {
        return false;
    }
    let total = phentsize * phnum;
    let mut buf = vec![0u8; total];
    if file.read_exact(&mut buf).is_err() {
        return false;
    }
    for chunk in buf.chunks_exact(phentsize) {
        if read_u32(&chunk[0..4]) == 3 {
            // PT_INTERP == 3
            return true;
        }
    }
    false
}

fn should_skip_scan_dir(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    matches!(
        name,
        "__MACOSX" | "node_modules" | "__pycache__" | ".git" | "locales"
    )
}

fn is_non_binary_extension(filename: &str) -> bool {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".so") || lower.contains(".so.") {
        return true;
    }
    let non_exec_exts = [
        ".png", ".svg", ".jpg", ".jpeg", ".webp", ".gif", ".ico", ".icns", ".pak", ".dat",
        ".asar", ".json", ".txt", ".md", ".xml", ".html", ".css", ".js", ".mjs", ".cjs", ".ts",
        ".map", ".wasm", ".ttf", ".otf", ".woff", ".woff2", ".desktop", ".a", ".o", ".la",
        ".pc", ".cmake", ".h", ".hpp", ".c", ".cpp", ".rs", ".toml", ".yaml", ".yml", ".lock",
        ".license", ".qm", ".mo", ".po",
    ];
    non_exec_exts.iter().any(|ext| lower.ends_with(ext))
}

fn is_auxiliary_helper(lower_name: &str, lower_rel: &str) -> bool {
    let helper_names = [
        "chrome-sandbox",
        "chrome_crashpad_handler",
        "crashpad_handler",
        "nacl_helper",
        "nacl_helper_bootstrap",
        "xdg-open",
        "xdg-mime",
        "xdg-settings",
        "minidump_stackwalk",
        "libegl",
        "libglesv2",
        "libvulkan",
        "update",
        "uninstall",
    ];
    if helper_names.contains(&lower_name) {
        return true;
    }
    lower_rel.starts_with("lib/")
        || lower_rel.starts_with("lib64/")
        || lower_rel.contains("/swiftshader/")
        || lower_rel.contains("/crashpad")
        || lower_rel.contains("/extensions/")
        || lower_rel.contains("/resources/app/")
}

pub fn inspect_bundled_desktop_files(payload_dir: &Path) -> BundledDesktopMeta {
    let mut best = BundledDesktopMeta::default();
    let mut best_priority = -1i32;

    for entry in WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(5)
        .into_iter()
        .filter_entry(|e| !should_skip_scan_dir(e.path()))
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(content) = fs::read_to_string(path) else {
            continue;
        };
        let mut parsed = parse_desktop_entry(&content);
        parsed.desktop_filename_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let rel = path
            .strip_prefix(payload_dir)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let mut priority = 10;
        if parsed.startup_wm_class.is_some() {
            priority += 20;
        }
        if !rel.contains('/') || rel.contains("share/applications/") {
            priority += 10;
        }

        if priority > best_priority {
            best_priority = priority;
            best = parsed;
        }
    }

    best
}

fn parse_desktop_entry(content: &str) -> BundledDesktopMeta {
    let mut map: HashMap<String, String> = HashMap::new();
    let mut in_desktop_entry = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            let val = v.trim().to_string();
            if !val.is_empty() {
                map.entry(key).or_insert(val);
            }
        }
    }

    BundledDesktopMeta {
        name: map.remove("Name"),
        comment: map.remove("Comment"),
        categories: map.remove("Categories"),
        startup_wm_class: map.remove("StartupWMClass"),
        desktop_filename_stem: None,
        exec_hint: map.remove("Exec"),
        icon_hint: map.remove("Icon"),
    }
}

pub fn detect_startup_wm_class(
    payload_dir: &Path,
    desktop_meta: &BundledDesktopMeta,
    selected_exec_rel: Option<&str>,
    suggested_slug: &str,
) -> WmClassDetection {
    // 1. Bundled .desktop StartupWMClass takes top priority.
    if let Some(ref wm) = desktop_meta.startup_wm_class {
        if !wm.trim().is_empty() {
            return WmClassDetection {
                value: wm.trim().to_string(),
                source: "Bundled .desktop StartupWMClass".to_string(),
            };
        }
    }

    // 1b. Bundled .desktop reverse-DNS filename (e.g., bot.dusk.app.desktop).
    if let Some(ref stem) = desktop_meta.desktop_filename_stem {
        if is_reverse_dns_wm_class(stem) {
            return WmClassDetection {
                value: stem.trim().to_string(),
                source: "Bundled .desktop reverse-DNS filename".to_string(),
            };
        }
    }

    // 2 & 3. Electron / Chromium package.json and resources/app.asar header JSON,
    // prioritizing reverse-DNS IDs (e.g. bot.dusk.app) when present in either source.
    let pkg_candidate = inspect_electron_package_json(payload_dir);
    if let Some((val, source)) = pkg_candidate.as_ref() {
        if is_reverse_dns_wm_class(val) {
            return WmClassDetection {
                value: val.clone(),
                source: source.clone(),
            };
        }
    }

    let asar_candidate = inspect_asar_metadata(payload_dir);
    if let Some((val, source)) = asar_candidate.as_ref() {
        if is_reverse_dns_wm_class(val) {
            return WmClassDetection {
                value: val.clone(),
                source: source.clone(),
            };
        }
    }

    if let Some((val, source)) = pkg_candidate.or(asar_candidate) {
        return WmClassDetection { value: val, source };
    }

    // 3b. Non-reverse-DNS bundled .desktop filename (when StartupWMClass= is omitted).
    if let Some(ref stem) = desktop_meta.desktop_filename_stem {
        let lower = stem.to_ascii_lowercase();
        if !matches!(lower.as_str(), "application" | "default" | "app" | "launcher") {
            return WmClassDetection {
                value: stem.clone(),
                source: "Bundled .desktop filename".to_string(),
            };
        }
    }

    // 4. Chromium *.pak / locales heuristic + binary name.
    if has_chromium_runtime_files(payload_dir) {
        if let Some((val, source)) = inspect_pak_or_binary_for_chromium(payload_dir, selected_exec_rel)
        {
            return WmClassDetection { value: val, source };
        }
    }

    // 5. Fallback to normalized lowercase binary filename or app slug.
    let fallback = selected_exec_rel
        .and_then(|rel| Path::new(rel).file_name())
        .and_then(|n| n.to_str())
        .map(slugify)
        .filter(|s| !s.is_empty() && s != "app")
        .unwrap_or_else(|| suggested_slug.to_string());

    WmClassDetection {
        value: fallback,
        source: "Normalized executable / app slug".to_string(),
    }
}

fn inspect_electron_package_json(payload_dir: &Path) -> Option<(String, String)> {
    let priority_candidates = [
        payload_dir.join("resources/app/package.json"),
        payload_dir.join("resources/app.nw/package.json"),
        payload_dir.join("package.json"),
    ];

    for candidate in &priority_candidates {
        if let Some(res) = extract_wm_from_package_json(candidate) {
            return Some(res);
        }
    }

    for entry in WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(4)
        .into_iter()
        .filter_entry(|e| !should_skip_scan_dir(e.path()))
        .flatten()
    {
        if entry.file_type().is_file()
            && entry.file_name().to_str() == Some("package.json")
        {
            if let Some(res) = extract_wm_from_package_json(entry.path()) {
                return Some(res);
            }
        }
    }

    None
}

fn extract_wm_from_package_json(path: &Path) -> Option<(String, String)> {
    let text = fs::read_to_string(path).ok()?;
    let json: Value = serde_json::from_str(&text).ok()?;
    pick_wm_class_from_package_json(&json, "resources/app/package.json")
}

fn pick_wm_class_from_package_json(json: &Value, origin: &str) -> Option<(String, String)> {
    if let Some(desktop_name) = json.get("desktopName").and_then(|v| v.as_str()) {
        let cleaned = desktop_name.trim().trim_end_matches(".desktop");
        if !cleaned.is_empty() {
            return Some((
                normalize_wm_token(cleaned),
                format!("{origin} (desktopName)"),
            ));
        }
    }

    let app_id = json
        .get("appId")
        .and_then(|v| v.as_str())
        .or_else(|| {
            json.get("build")
                .and_then(|b| b.get("appId"))
                .and_then(|v| v.as_str())
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(id) = app_id {
        let normalized = normalize_wm_token(id);
        if !normalized.is_empty() {
            return Some((normalized, format!("{origin} (appId)")));
        }
    }

    let name = json
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let product_name = json
        .get("productName")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    // Prefer reverse-DNS identifiers first if present in name/productName.
    if let Some(n) = name {
        if is_reverse_dns_wm_class(n) {
            return Some((n.to_string(), format!("{origin} (name)")));
        }
    }
    if let Some(pn) = product_name {
        if is_reverse_dns_wm_class(pn) {
            return Some((pn.to_string(), format!("{origin} (productName)")));
        }
    }

    // Otherwise Electron on Linux Wayland/X11 derives appId/WMClass from package `name`
    // (normalized lowercase slug like `antigravity-ide`) or `productName`.
    if let Some(n) = name {
        let normalized = normalize_wm_token(n);
        if !normalized.is_empty() {
            return Some((normalized, format!("{origin} (name)")));
        }
    }

    if let Some(pn) = product_name {
        let normalized = normalize_wm_token(pn);
        if !normalized.is_empty() {
            return Some((normalized, format!("{origin} (productName)")));
        }
    }

    None
}

fn inspect_asar_metadata(payload_dir: &Path) -> Option<(String, String)> {
    // 1. Check materialized ASAR header JSON from AppImage extraction if present.
    let hdr_candidate = payload_dir.join("resources/app.asar.header.json");
    if hdr_candidate.is_file() {
        if let Ok(hdr_bytes) = fs::read(&hdr_candidate) {
            if let Some(res) = scan_asar_header_json_bytes(&hdr_bytes, "resources/app.asar header") {
                return Some(res);
            }
        }
    }

    // 2. Check direct app.asar locations first, then walk tree up to depth 5.
    let priority_asars = [
        payload_dir.join("resources/app.asar"),
        payload_dir.join("app.asar"),
    ];
    for asar_path in &priority_asars {
        if asar_path.is_file() {
            if let Some(res) = inspect_single_asar_file(asar_path) {
                return Some(res);
            }
        }
    }

    for entry in WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(5)
        .into_iter()
        .filter_entry(|e| !should_skip_scan_dir(e.path()))
        .flatten()
    {
        if entry.file_type().is_file() && entry.file_name().to_str() == Some("app.asar") {
            if let Some(res) = inspect_single_asar_file(entry.path()) {
                return Some(res);
            }
        }
    }

    None
}

fn inspect_single_asar_file(asar_path: &Path) -> Option<(String, String)> {
    // Check packed package.json inside app.asar first (contains appId/productName/name),
    // and also scan the plain-text ASAR header JSON index for "appId", "productName", or "name".
    if let Some(pkg_res) = read_package_json_from_asar(asar_path) {
        if is_reverse_dns_wm_class(&pkg_res.0) {
            return Some(pkg_res);
        }
        if let Some(hdr_bytes) = extract_asar_header_json_bytes(asar_path) {
            if let Some(hdr_res) = scan_asar_header_json_bytes(&hdr_bytes, "resources/app.asar header") {
                if is_reverse_dns_wm_class(&hdr_res.0) {
                    return Some(hdr_res);
                }
            }
        }
        return Some(pkg_res);
    }

    let hdr_bytes = extract_asar_header_json_bytes(asar_path)?;
    scan_asar_header_json_bytes(&hdr_bytes, "resources/app.asar header")
}

pub fn extract_asar_header_json_bytes(asar_path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(asar_path).ok()?;
    let mut header_prefix = [0u8; 16];
    file.read_exact(&mut header_prefix).ok()?;

    let size_payload_len = u32::from_le_bytes(header_prefix[0..4].try_into().ok()?);
    let json_len = u32::from_le_bytes(header_prefix[12..16].try_into().ok()?) as usize;

    if size_payload_len != 4 || json_len == 0 || json_len > 8 * 1024 * 1024 {
        return None;
    }

    let mut json_buf = vec![0u8; json_len];
    file.read_exact(&mut json_buf).ok()?;
    Some(json_buf)
}

fn scan_asar_header_json_bytes(json_buf: &[u8], origin: &str) -> Option<(String, String)> {
    if let Ok(index) = serde_json::from_slice::<Value>(json_buf) {
        if let Some(res) = find_wm_keys_in_json_tree(&index, origin) {
            return Some(res);
        }
    }

    // Fallback plain-text scan of ASAR header JSON for "appId", "productName", or "name".
    let text = String::from_utf8_lossy(json_buf);
    for key in ["appId", "productName", "name"] {
        let pattern = format!(r#""{key}"\s*:\s*"([^"]+)""#);
        if let Ok(re) = Regex::new(&pattern) {
            if let Some(caps) = re.captures(&text) {
                if let Some(m) = caps.get(1) {
                    let normalized = normalize_wm_token(m.as_str());
                    if !normalized.is_empty() {
                        return Some((normalized, format!("{origin} ({key})")));
                    }
                }
            }
        }
    }

    None
}

fn find_wm_keys_in_json_tree(val: &Value, origin: &str) -> Option<(String, String)> {
    let mut best_product_or_name: Option<(String, String)> = None;
    let mut stack = vec![val];

    while let Some(node) = stack.pop() {
        let Some(obj) = node.as_object() else {
            continue;
        };

        if let Some(id) = obj.get("appId").and_then(|v| v.as_str()) {
            let normalized = normalize_wm_token(id);
            if !normalized.is_empty() {
                return Some((normalized, format!("{origin} (appId)")));
            }
        }

        for key in ["productName", "name"] {
            if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
                let trimmed = s.trim();
                if is_reverse_dns_wm_class(trimmed) {
                    return Some((trimmed.to_string(), format!("{origin} ({key})")));
                }
                if best_product_or_name.is_none() {
                    let normalized = normalize_wm_token(trimmed);
                    if !normalized.is_empty() {
                        best_product_or_name =
                            Some((normalized, format!("{origin} ({key})")));
                    }
                }
            }
        }

        for child in obj.values() {
            if child.is_object() {
                stack.push(child);
            }
        }
    }

    best_product_or_name
}

pub fn extract_asar_package_json_bytes(asar_path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(asar_path).ok()?;
    let mut header_prefix = [0u8; 16];
    file.read_exact(&mut header_prefix).ok()?;

    let size_payload_len = u32::from_le_bytes(header_prefix[0..4].try_into().ok()?);
    let header_size = u32::from_le_bytes(header_prefix[4..8].try_into().ok()?);
    let json_len = u32::from_le_bytes(header_prefix[12..16].try_into().ok()?) as usize;

    if size_payload_len != 4 || json_len == 0 || json_len > 8 * 1024 * 1024 {
        return None;
    }

    let mut json_buf = vec![0u8; json_len];
    file.read_exact(&mut json_buf).ok()?;
    let index: Value = serde_json::from_slice(&json_buf).ok()?;

    let pkg_entry = index.get("files")?.get("package.json")?;
    let size = pkg_entry.get("size")?.as_u64()? as usize;
    if size == 0 || size > 1024 * 1024 {
        return None;
    }
    let offset_str = pkg_entry.get("offset")?.as_str()?;
    let rel_offset: u64 = offset_str.parse().ok()?;

    let data_base = 8u64 + header_size as u64;
    file.seek(SeekFrom::Start(data_base + rel_offset)).ok()?;
    let mut pkg_buf = vec![0u8; size];
    file.read_exact(&mut pkg_buf).ok()?;
    Some(pkg_buf)
}

fn read_package_json_from_asar(asar_path: &Path) -> Option<(String, String)> {
    let pkg_buf = extract_asar_package_json_bytes(asar_path)?;
    let pkg_json: Value = serde_json::from_slice(&pkg_buf).ok()?;
    pick_wm_class_from_package_json(&pkg_json, "resources/app.asar/package.json")
}

fn has_chromium_runtime_files(payload_dir: &Path) -> bool {
    let mut has_pak = false;
    let mut has_locales = false;

    for entry in WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(3)
        .into_iter()
        .flatten()
    {
        let name = entry.file_name().to_str().unwrap_or_default();
        if entry.file_type().is_dir() && name == "locales" {
            has_locales = true;
        }
        if entry.file_type().is_file() && name.ends_with(".pak") {
            has_pak = true;
        }
        if has_pak || has_locales {
            return true;
        }
    }
    false
}

fn inspect_pak_or_binary_for_chromium(
    payload_dir: &Path,
    selected_exec_rel: Option<&str>,
) -> Option<(String, String)> {
    // Check top-level *.pak names or localized strings if present, and primary binary slug.
    if let Some(exec_rel) = selected_exec_rel {
        if let Some(stem) = Path::new(exec_rel).file_stem().and_then(|s| s.to_str()) {
            let normalized = normalize_wm_token(stem);
            if !normalized.is_empty() && normalized != "chrome" && normalized != "electron" {
                return Some((
                    normalized,
                    "Chromium/Electron binary & .pak/locales".to_string(),
                ));
            }
        }
    }

    let desktop_id_re = Regex::new(r"([a-z0-9][a-z0-9._-]{2,64})\.desktop").ok()?;
    for entry in WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(2)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let name = entry.file_name().to_str().unwrap_or_default();
        if name.ends_with(".pak") {
            let stem = name.trim_end_matches(".pak");
            if !matches!(
                stem,
                "resources" | "chrome_100_percent" | "chrome_200_percent" | "content_shell"
            ) {
                return Some((normalize_wm_token(stem), format!("Chromium metadata ({name})")));
            }
            if let Ok(mut f) = File::open(entry.path()) {
                let mut buf = vec![0u8; 512 * 1024];
                if let Ok(n) = f.read(&mut buf) {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    if let Some(caps) = desktop_id_re.captures(&text) {
                        if let Some(m) = caps.get(1) {
                            let val = m.as_str();
                            if val != "xdg-open" {
                                return Some((
                                    val.to_string(),
                                    format!("Chromium .pak metadata ({name})"),
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

fn normalize_wm_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if is_reverse_dns_wm_class(trimmed) {
        return trimmed.to_string();
    }
    if trimmed.starts_with('@') {
        if let Some((_, tail)) = trimmed.split_once('/') {
            if is_reverse_dns_wm_class(tail) {
                return tail.to_string();
            }
            return slugify(tail);
        }
    }
    slugify(trimmed)
}

pub fn detect_icons(
    payload_dir: &Path,
    suggested_slug: &str,
    desktop_icon_hint: Option<&str>,
) -> Vec<IconCandidate> {
    let mut candidates = Vec::new();
    let hint_lower = desktop_icon_hint.map(|s| s.to_ascii_lowercase());

    for entry in WalkDir::new(payload_dir)
        .follow_links(false)
        .max_depth(7)
        .into_iter()
        .filter_entry(|e| !should_skip_scan_dir(e.path()))
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let is_dir_icon = filename.eq_ignore_ascii_case(".DirIcon");
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        if !is_dir_icon && ext != "svg" && ext != "png" {
            continue;
        }

        // Validate icon by actual magic bytes/SVG markup rather than trusting filename extension.
        let Some((detected_format, _bytes)) = inspect_icon_file_bytes(path) else {
            continue;
        };
        let actual_fmt = detected_format.format_label().to_string();
        let (width, height) = detected_format.dimensions();
        let extension_mismatch = has_icon_extension_mismatch(path, detected_format);

        let Ok(rel) = path.strip_prefix(payload_dir) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().to_string();
        let lower_rel = rel_str.to_ascii_lowercase();
        let filename_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let mut score = 0i32;

        match detected_format {
            DetectedIconFormat::Svg => {
                score += 180;
                if lower_rel.contains("hicolor/scalable/apps") || lower_rel.contains("share/icons")
                {
                    score += 60;
                }
            }
            DetectedIconFormat::Png { .. } => {
                if let (Some(w), Some(h)) = (width, height) {
                    if w < 24 || h < 24 {
                        continue;
                    }
                    let min_dim = w.min(h);
                    let max_dim = w.max(h);
                    if max_dim > min_dim.saturating_mul(2) {
                        // Skip wide banners / sprites.
                        continue;
                    }
                    let res_score = match min_dim {
                        512.. => 195,
                        256..=511 => 175,
                        128..=255 => 150,
                        64..=127 => 115,
                        48..=63 => 85,
                        _ => 45,
                    };
                    score += res_score;
                    if w == h {
                        score += 25;
                    }
                }
            }
        }

        if is_dir_icon {
            score += 55;
        }

        let depth = rel.components().count();
        if depth == 1 {
            score += 45;
        } else if depth <= 3 {
            score += 20;
        } else {
            score -= (depth as i32 - 3) * 8;
        }

        if filename_stem == suggested_slug
            || (!suggested_slug.is_empty() && filename_stem.contains(suggested_slug))
        {
            score += 55;
        }

        if matches!(
            filename_stem.as_str(),
            "icon" | "app" | "logo" | "appicon" | "application"
        ) || lower_rel.contains("/icons/")
            || lower_rel.contains("/hicolor/")
            || lower_rel.contains("resources/")
        {
            score += 35;
        }

        if let Some(ref hint) = hint_lower {
            if filename_stem == *hint || lower_rel.ends_with(hint) {
                score += 65;
            }
        }

        if is_generic_artwork_path(&lower_rel, &filename_stem) {
            continue;
        }

        if is_noisy_icon_path(&lower_rel, &filename_stem) {
            score -= 110;
        }

        candidates.push(IconCandidate {
            relative_path: rel_str,
            absolute_path: path.to_string_lossy().to_string(),
            format: actual_fmt,
            width,
            height,
            score,
            preview_data_url: None,
            extension_mismatch,
        });
    }

    candidates.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| {
                let area_b = b.width.unwrap_or(0) * b.height.unwrap_or(0);
                let area_a = a.width.unwrap_or(0) * a.height.unwrap_or(0);
                area_b.cmp(&area_a)
            })
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });

    candidates.truncate(16);
    for candidate in candidates.iter_mut().take(12) {
        candidate.preview_data_url = encode_icon_data_url(Path::new(&candidate.absolute_path));
    }

    candidates
}

fn is_noisy_icon_path(lower_rel: &str, stem: &str) -> bool {
    let bad_dirs = [
        "/extensions/",
        "/themes/",
        "/docs/",
        "/doc/",
        "/examples/",
        "/screenshots/",
        "/cursors/",
        "/emojis/",
    ];
    if bad_dirs.iter().any(|d| lower_rel.contains(d)) {
        return true;
    }
    let bad_stems = [
        "arrow", "chevron", "close", "spinner", "loading", "tray", "badge", "check", "warning",
        "error", "info", "cursor", "background", "splash", "banner",
    ];
    bad_stems.iter().any(|b| stem.contains(b))
}

fn is_generic_artwork_path(lower_rel: &str, stem: &str) -> bool {
    // Device mockups and emulator art are valid PNGs, but they are not application icons.
    let bad_dirs = [
        "/device-art-resources/",
        "/device-art/",
        "/deviceart/",
        "/mockups/",
        "/mockup/",
        "/emulator/",
    ];
    if bad_dirs.iter().any(|dir| lower_rel.contains(dir)) {
        return true;
    }

    let bad_stems = [
        "bezel", "device_bezel", "wearos_", "phone_", "tablet_", "watch_", "mockup",
    ];
    bad_stems.iter().any(|part| stem.contains(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_asar_header_json_for_reverse_dns_app_id() {
        let header_json = br#"{"files":{"package.json":{"size":42,"offset":"0"}},"appId":"bot.dusk.app","productName":"Dusk"}"#;
        let detected = scan_asar_header_json_bytes(header_json, "resources/app.asar header")
            .expect("wm class detected");
        assert_eq!(detected.0, "bot.dusk.app");
    }

    #[test]
    fn detects_reverse_dns_from_bundled_desktop_filename() {
        let base = std::env::temp_dir().join("dropshelf-detector-test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        fs::write(
            base.join("bot.dusk.app.desktop"),
            "[Desktop Entry]\nName=Dusk\nExec=dusk\n",
        )
        .unwrap();

        let meta = inspect_bundled_desktop_files(&base);
        let wm = detect_startup_wm_class(&base, &meta, Some("dusk"), "dusk");
        assert_eq!(wm.value, "bot.dusk.app");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn appimage_gets_0755_and_sorts_first_in_candidates() {
        let base = std::env::temp_dir().join("dropshelf-appimage-candidate-test");
        let payload = base.join("payload");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&payload).unwrap();

        let helper = payload.join("helper-tool");
        fs::write(&helper, b"#!/bin/sh\necho hi\n").unwrap();
        ensure_executable_permissions(&helper).unwrap();

        // Simulate a static-PIE ET_DYN AppImage copied with 0o644 permissions and no PT_INTERP.
        let appimage = payload.join("DuskBot.AppImage");
        let mut fake_pie_elf = vec![0u8; 64];
        fake_pie_elf[0..4].copy_from_slice(b"\x7fELF");
        fake_pie_elf[4] = 2; // 64-bit
        fake_pie_elf[5] = 1; // LE
        fake_pie_elf[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
        fs::write(&appimage, &fake_pie_elf).unwrap();
        fs::set_permissions(&appimage, fs::Permissions::from_mode(0o644)).unwrap();

        let ordered = collect_executable_candidates(&payload, &[helper.clone(), appimage.clone()]);
        assert_eq!(
            ordered,
            vec!["DuskBot.AppImage".to_string(), "helper-tool".to_string()]
        );

        let mode = fs::metadata(&appimage).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);

        let detected = detect_executables(&payload, "DuskBot.AppImage", "duskbot", None);
        assert!(!detected.is_empty());
        assert_eq!(detected[0].relative_path, "DuskBot.AppImage");
        assert!(detected[0].is_executable_bit);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn ignores_device_mockup_artwork_as_an_app_icon() {
        assert!(is_generic_artwork_path(
            "plugins/android/resources/device-art-resources/wearos_xl_round/device_bezel.png",
            "device_bezel"
        ));
        assert!(!is_generic_artwork_path(
            "bin/resources/icons/android-studio.png",
            "android-studio"
        ));
    }

    #[test]
    fn ranks_android_studio_icon_ahead_of_device_artwork() {
        let base = std::env::temp_dir().join("dropshelf-android-studio-icons-test");
        let _ = fs::remove_dir_all(&base);
        let studio_dir = base.join("bin");
        let device_dir = base.join("plugins/android/resources/device-art-resources/wearos_xl_round");
        fs::create_dir_all(&studio_dir).unwrap();
        fs::create_dir_all(&device_dir).unwrap();

        fs::write(
            studio_dir.join("studio.svg"),
            br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#,
        )
        .unwrap();
        let mut png = Vec::from(crate::paths::PNG_MAGIC);
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&512u32.to_be_bytes());
        png.extend_from_slice(&512u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        fs::write(studio_dir.join("studio.png"), &png).unwrap();
        fs::write(device_dir.join("device_bezel.png"), &png).unwrap();

        let icons = detect_icons(&base, "android-studio", None);
        assert!(matches!(
            icons.first().map(|icon| icon.relative_path.as_str()),
            Some("bin/studio.svg" | "bin/studio.png")
        ));
        assert!(icons
            .iter()
            .all(|icon| !icon.relative_path.contains("device-art-resources")));

        let _ = fs::remove_dir_all(&base);
    }
}
