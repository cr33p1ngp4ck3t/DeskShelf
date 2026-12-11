use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedIconFormat {
    Svg,
    Png {
        width: Option<u32>,
        height: Option<u32>,
    },
}

impl DetectedIconFormat {
    pub fn format_label(&self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png { .. } => "png",
        }
    }

    pub fn dimensions(&self) -> (Option<u32>, Option<u32>) {
        match self {
            Self::Svg => (None, None),
            Self::Png { width, height } => (*width, *height),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DropShelfPaths {
    pub home_dir: PathBuf,
    pub dropshelf_dir: PathBuf,
    pub apps_dir: PathBuf,
    pub staging_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub registry_path: PathBuf,
    pub applications_dir: PathBuf,
    pub icons_hicolor_dir: PathBuf,
    pub local_bin_dir: PathBuf,
}

impl DropShelfPaths {
    pub fn resolve() -> Result<Self, String> {
        let home_dir = resolve_home_dir()?;
        let local_share = resolve_data_home(&home_dir);
        let dropshelf_dir = local_share.join("dropshelf");
        Ok(Self {
            apps_dir: dropshelf_dir.join("apps"),
            staging_dir: dropshelf_dir.join("staging"),
            logs_dir: dropshelf_dir.join("logs"),
            registry_path: dropshelf_dir.join("registry.json"),
            applications_dir: local_share.join("applications"),
            icons_hicolor_dir: local_share.join("icons").join("hicolor"),
            local_bin_dir: home_dir.join(".local").join("bin"),
            dropshelf_dir,
            home_dir,
        })
    }

    pub fn ensure_base_dirs(&self) -> Result<(), String> {
        for dir in [
            &self.dropshelf_dir,
            &self.apps_dir,
            &self.staging_dir,
            &self.logs_dir,
            &self.applications_dir,
            &self.icons_hicolor_dir,
            &self.local_bin_dir,
        ] {
            fs::create_dir_all(dir)
                .map_err(|e| format!("Failed to create directory {}: {e}", dir.display()))?;
        }
        Ok(())
    }

    pub fn is_local_bin_in_path(&self) -> bool {
        let Some(path_var) = std::env::var_os("PATH") else {
            return false;
        };
        let target_canonical = fs::canonicalize(&self.local_bin_dir).ok();
        for entry in std::env::split_paths(&path_var) {
            if entry == self.local_bin_dir {
                return true;
            }
            if let (Some(ref target), Ok(canon)) = (&target_canonical, fs::canonicalize(&entry)) {
                if &canon == target {
                    return true;
                }
            }
        }
        false
    }
}

pub fn resolve_data_home(home_dir: &Path) -> PathBuf {
    // Inside Flatpak, $XDG_DATA_HOME points to ~/.var/app/<id>/data which GNOME Shell
    // does not scan for host desktop entries, so always target $HOME/.local/share there.
    if !is_flatpak_sandbox() {
        if let Some(xdg_data) = std::env::var_os("XDG_DATA_HOME") {
            let path = PathBuf::from(xdg_data);
            if path.is_absolute() && !path.as_os_str().is_empty() {
                return path;
            }
        }
    }
    home_dir.join(".local").join("share")
}

pub fn path_is_within(child: &Path, parent: &Path) -> bool {
    if child.starts_with(parent) {
        return true;
    }
    if let (Ok(c_child), Ok(c_parent)) = (fs::canonicalize(child), fs::canonicalize(parent)) {
        return c_child.starts_with(c_parent);
    }
    false
}

pub fn resolve_home_dir() -> Result<PathBuf, String> {
    if let Some(home) = std::env::var_os("HOME") {
        let path = PathBuf::from(home);
        if path.is_absolute() && !path.as_os_str().is_empty() {
            return Ok(path);
        }
    }
    if let Some(home) = dirs::home_dir() {
        if !home.as_os_str().is_empty() {
            return Ok(home);
        }
    }
    Err("Could not determine the user's home directory from $HOME or system user database.".into())
}

pub fn is_flatpak_sandbox() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Inspect actual file magic/contents (ignoring filename extensions) to detect PNG vs SVG.
pub fn detect_icon_bytes(bytes: &[u8]) -> Option<DetectedIconFormat> {
    if bytes.starts_with(PNG_MAGIC) {
        let (width, height) = parse_png_ihdr_dimensions(bytes);
        return Some(DetectedIconFormat::Png { width, height });
    }

    if is_svg_markup(bytes) {
        return Some(DetectedIconFormat::Svg);
    }

    None
}

pub fn inspect_icon_file_bytes(path: &Path) -> Option<(DetectedIconFormat, Vec<u8>)> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 16 * 1024 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let format = detect_icon_bytes(&bytes)?;
    Some((format, bytes))
}

pub fn parse_png_ihdr_dimensions(bytes: &[u8]) -> (Option<u32>, Option<u32>) {
    if bytes.len() < 24 || &bytes[0..8] != PNG_MAGIC || &bytes[12..16] != b"IHDR" {
        return (None, None);
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (Some(width), Some(height))
}

pub fn is_svg_markup(bytes: &[u8]) -> bool {
    // Strip UTF-8 BOM if present, then inspect leading text.
    let without_bom = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let head_len = without_bom.len().min(4096);
    let head_str = String::from_utf8_lossy(&without_bom[..head_len]);
    let trimmed = head_str.trim_start();
    let lower = trimmed.to_ascii_lowercase();

    if lower.starts_with("<svg") {
        let next = lower.as_bytes().get(4).copied();
        return matches!(next, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>' | b'/'));
    }

    if lower.starts_with("<?xml") || lower.starts_with("<!doctype svg") || lower.starts_with("<!--")
    {
        return lower.contains("<svg");
    }

    false
}

pub fn has_icon_extension_mismatch(path: &Path, detected: DetectedIconFormat) -> bool {
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if filename.eq_ignore_ascii_case(".DirIcon") {
        return true;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    !matches!(
        (detected, ext.as_deref()),
        (DetectedIconFormat::Svg, Some("svg")) | (DetectedIconFormat::Png { .. }, Some("png"))
    )
}

pub fn strip_archive_suffix(filename: &str) -> String {
    let lower = filename.to_ascii_lowercase();
    let suffixes = [
        ".tar.gz",
        ".tar.xz",
        ".tgz",
        ".txz",
        ".zip",
        ".appimage",
        ".bin",
        ".run",
        ".sh",
    ];
    for suffix in suffixes {
        if lower.ends_with(suffix) && filename.len() > suffix.len() {
            return filename[..filename.len() - suffix.len()].to_string();
        }
    }
    filename.to_string()
}

pub fn slugify(input: &str) -> String {
    let stripped = strip_archive_suffix(input);
    let mut slug = String::with_capacity(stripped.len());
    let mut prev_dash = false;

    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() {
        "app".to_string()
    } else {
        slug
    }
}

pub fn derive_app_name(filename: &str) -> String {
    let base = strip_archive_suffix(filename);
    let noise_re = Regex::new(
        r"(?i)(?:[-_.](?:linux|gnu|musl|x86_64|x64|amd64|arm64|aarch64|portable|release|desktop|bin|v?\d+(?:\.\d+)+[a-z0-9._-]*))+$",
    )
    .expect("valid regex");
    let cleaned = noise_re.replace(&base, "");
    let words: Vec<String> = cleaned
        .split(['-', '_', '.'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let upper = part.to_ascii_uppercase();
            if matches!(upper.as_str(), "IDE" | "CLI" | "UI" | "GUI" | "SDK" | "API") {
                upper
            } else {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => {
                        let mut s = first.to_uppercase().collect::<String>();
                        s.push_str(chars.as_str());
                        s
                    }
                    None => String::new(),
                }
            }
        })
        .collect();

    if words.is_empty() {
        "Standalone App".to_string()
    } else {
        words.join(" ")
    }
}

pub fn derive_clean_slug(filename: &str) -> String {
    let base = strip_archive_suffix(filename);
    let noise_re = Regex::new(
        r"(?i)(?:[-_.](?:linux|gnu|musl|x86_64|x64|amd64|arm64|aarch64|portable|release|bin|v?\d+(?:\.\d+)+[a-z0-9._-]*))+$",
    )
    .expect("valid regex");
    let cleaned = noise_re.replace(&base, "");
    let slug = slugify(&cleaned);
    if slug == "app" {
        slugify(&base)
    } else {
        slug
    }
}

pub fn utc_timestamp_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_utc(secs)
}

fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    // Howard Hinnant's civil-from-days algorithm (UTC).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn encode_icon_data_url(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let detected = detect_icon_bytes(&bytes)?;
    let mime = match detected {
        DetectedIconFormat::Svg => "image/svg+xml",
        DetectedIconFormat::Png { .. } => "image/png",
    };

    Some(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dynamic_home_without_hardcoding() {
        let home = resolve_home_dir().expect("home dir resolves");
        assert!(home.is_absolute());
        let paths = DropShelfPaths::resolve().expect("paths resolve");
        assert!(paths.local_bin_dir.starts_with(&home));
        assert!(paths.apps_dir.ends_with("dropshelf/apps"));
        assert!(paths.applications_dir.ends_with("applications"));
        assert!(paths.icons_hicolor_dir.ends_with("icons/hicolor"));
    }

    #[test]
    fn detects_svg_inside_diricon_or_misnamed_png() {
        let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        assert_eq!(detect_icon_bytes(svg), Some(DetectedIconFormat::Svg));
        assert!(has_icon_extension_mismatch(
            Path::new("/tmp/.DirIcon"),
            DetectedIconFormat::Svg
        ));
        assert!(has_icon_extension_mismatch(
            Path::new("/tmp/app.png"),
            DetectedIconFormat::Svg
        ));
        assert!(!has_icon_extension_mismatch(
            Path::new("/tmp/app.svg"),
            DetectedIconFormat::Svg
        ));
    }

    #[test]
    fn detects_png_magic_and_ihdr_dimensions() {
        let mut png = Vec::new();
        png.extend_from_slice(PNG_MAGIC);
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&512u32.to_be_bytes());
        png.extend_from_slice(&512u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        assert_eq!(
            detect_icon_bytes(&png),
            Some(DetectedIconFormat::Png {
                width: Some(512),
                height: Some(512)
            })
        );
    }
}
