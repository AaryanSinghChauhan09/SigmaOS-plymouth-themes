//! Real Plymouth theme files (`.plymouth`) — ini-style format used by
//! `plymouth-set-default-theme` and `plymouthd`.
//!
//! Structure:
//!
//! ```ini
//! [Plymouth Theme]
//! Name=Mint Logo
//! Description=...
//! ModuleName=two-step
//!
//! [two-step]
//! Font=Cantarell 12
//! ImageDir=/usr/share/plymouth/themes/mint-logo
//! BackgroundStartColor=0x000000
//! ...
//!
//! [boot-up]
//! UseEndAnimation=false
//! ```
//!
//! The section named by `ModuleName` holds the plugin's settings; other
//! sections (`boot-up`, `shutdown`, `reboot`, `updates`,
//! `system-upgrade`, `firmware-upgrade`) tune behavior per phase.
//! Plymouth modules include: `two-step`, `script`, `details`, `text`,
//! `spinner`, `tribar`, `bgrt`, `fade-in`, `glow`, `solar`, `ubuntu-text`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Errors parsing .plymouth theme files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeError {
    /// IO error reading file/dir
    Io(String),
    /// Missing `[Plymouth Theme]` section
    NoThemeSection,
    /// Missing Name or ModuleName in [Plymouth Theme]
    MissingField(&'static str),
    /// Malformed line (not section, key=value, or comment)
    BadLine(usize, String),
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(m) => write!(f, "i/o: {m}"),
            Self::NoThemeSection => write!(f, "missing [Plymouth Theme] section"),
            Self::MissingField(k) => write!(f, "[Plymouth Theme] missing '{k}'"),
            Self::BadLine(n, l) => write!(f, "line {n}: {l:?}"),
        }
    }
}

impl std::error::Error for ThemeError {}

/// Parsed `.plymouth` theme file.
#[derive(Debug, Clone, PartialEq)]
pub struct PlymouthThemeFile {
    /// Theme display name (Name=).
    pub name: String,
    /// One-line description.
    pub description: String,
    /// Plugin module (two-step, script, details, ...).
    pub module: String,
    /// `[Plymouth Theme]` extra keys.
    pub theme_keys: BTreeMap<String, String>,
    /// Module section key/values.
    pub module_keys: BTreeMap<String, String>,
    /// Phase sections: boot-up, shutdown, reboot, updates,
    /// system-upgrade, firmware-upgrade.
    pub phases: BTreeMap<String, BTreeMap<String, String>>,
    /// Source file path.
    pub path: PathBuf,
}

/// Known Plymouth plugin modules.
pub const MODULES: &[&str] = &[
    "two-step",
    "script",
    "details",
    "text",
    "spinner",
    "tribar",
    "bgrt",
    "fade-in",
    "glow",
    "solar",
    "ubuntu-text",
    "password",
    "script-prompt",
];

fn strip_comment(line: &str) -> &str {
    // ';' starts comments in .plymouth files when at line start or after ws
    match line.find(';') {
        Some(i) if i == 0 || line.as_bytes()[i - 1].is_ascii_whitespace() => &line[..i],
        _ => line,
    }
}

/// Parse a `.plymouth` file.
pub fn parse_file(path: &Path) -> Result<PlymouthThemeFile, ThemeError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| ThemeError::Io(format!("{}: {e}", path.display())))?;
    parse_text(&text, path)
}

/// Parse from a string.
pub fn parse_str(text: &str) -> Result<PlymouthThemeFile, ThemeError> {
    parse_text(text, Path::new("<memory>"))
}

fn parse_text(text: &str, path: &Path) -> Result<PlymouthThemeFile, ThemeError> {
    let mut theme = PlymouthThemeFile {
        name: String::new(),
        description: String::new(),
        module: String::new(),
        theme_keys: BTreeMap::new(),
        module_keys: BTreeMap::new(),
        phases: BTreeMap::new(),
        path: path.to_path_buf(),
    };
    let mut section = String::new();
    let mut in_theme = false;
    let mut module_name = String::new();

    for (idx, raw) in text.lines().enumerate() {
        let lineno = idx + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            if let Some(end) = line.find(']') {
                section = line[1..end].trim().to_string();
                in_theme = section.eq_ignore_ascii_case("plymouth theme");
            } else {
                return Err(ThemeError::BadLine(lineno, line.to_string()));
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(ThemeError::BadLine(lineno, line.to_string()));
        };
        let key = k.trim().to_string();
        let val = v.trim().to_string();
        if in_theme {
            match key.as_str() {
                "Name" => theme.name = val,
                "Description" => theme.description = val,
                "ModuleName" => {
                    theme.module = val.clone();
                    module_name = val;
                }
                _ => {
                    theme.theme_keys.insert(key, val);
                }
            }
        } else if !section.is_empty() {
            if !module_name.is_empty() && section == module_name {
                theme.module_keys.insert(key, val);
            } else {
                theme
                    .phases
                    .entry(section.clone())
                    .or_default()
                    .insert(key, val);
            }
        }
    }
    if theme.name.is_empty() && theme.module.is_empty() && theme.theme_keys.is_empty() {
        // distinguish "no [Plymouth Theme]" from "empty theme"
        if !text.contains("[Plymouth Theme]") {
            return Err(ThemeError::NoThemeSection);
        }
    }
    if theme.name.is_empty() {
        return Err(ThemeError::MissingField("Name"));
    }
    if theme.module.is_empty() {
        return Err(ThemeError::MissingField("ModuleName"));
    }
    Ok(theme)
}

/// A theme found on disk plus its asset inventory.
#[derive(Debug, Clone)]
pub struct ThemeEntry {
    pub file: PlymouthThemeFile,
    /// Total size in bytes of files in the theme directory.
    pub dir_bytes: u64,
    /// Count of image assets (png/jpg/svg/etc).
    pub image_count: usize,
}

/// Scan a themes directory (e.g. /usr/share/plymouth/themes) for
/// `.plymouth` files, including the top-level `default.plymouth` link.
pub fn scan_dir(dir: &Path) -> Vec<ThemeEntry> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let mut candidates: Vec<PathBuf> = Vec::new();
        if p.extension().map(|x| x == "plymouth").unwrap_or(false) {
            candidates.push(p.clone());
        } else if p.is_dir() {
            // look for <dirname>/<dirname>.plymouth
            candidates.push(p.join(format!(
                "{}.plymouth",
                p.file_name().unwrap_or_default().to_string_lossy()
            )));
        }
        for candidate in candidates {
            // dedup by canonical path — default.plymouth is usually a
            // symlink into a theme dir already scanned
            let canon = std::fs::canonicalize(&candidate).unwrap_or(candidate.clone());
            if !seen.insert(canon.clone()) {
                continue;
            }
            // stats/parse via canonical path so symlinked default.plymouth
            // reports the real theme dir's assets
            if let Ok(f) = parse_file(&canon) {
                let (bytes, images) = dir_stats(canon.parent().unwrap_or(Path::new("/")));
                out.push(ThemeEntry {
                    file: f,
                    dir_bytes: bytes,
                    image_count: images,
                });
            }
        }
    }
    out.sort_by(|a, b| a.file.name.cmp(&b.file.name));
    out
}

fn dir_stats(dir: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut images = 0usize;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                if let Ok(m) = p.metadata() {
                    bytes += m.len();
                }
                if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
                    if matches!(
                        ext.to_ascii_lowercase().as_str(),
                        "png" | "jpg" | "jpeg" | "svg" | "gif" | "bmp"
                    ) {
                        images += 1;
                    }
                }
            }
        }
    }
    (bytes, images)
}

/// Resolve the currently-default theme path: reads
/// `/etc/plymouth/plymouthd.conf` `Theme=` or falls back to
/// `/usr/share/plymouth/themes/default.plymouth` symlink target.
pub fn default_theme(themes_dir: &Path) -> Option<PathBuf> {
    // plymouthd.conf Theme=name refers to themes/<name>/<name>.plymouth
    if let Ok(conf) = std::fs::read_to_string("/etc/plymouth/plymouthd.conf") {
        for line in conf.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("Theme=") {
                let name = v.trim();
                let p = themes_dir.join(name).join(format!("{name}.plymouth"));
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let d = themes_dir.join("default.plymouth");
    std::fs::canonicalize(&d).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[Plymouth Theme]
Name=Test Theme
Description=A test
ModuleName=two-step

[two-step]
Font=Cantarell 12
ImageDir=/usr/share/plymouth/themes/test
BackgroundStartColor=0x000000
BackgroundEndColor=0x000000

[boot-up]
UseEndAnimation=false

[updates]
Title=Installing Updates...
UseProgressBar=true
"#;

    #[test]
    fn parses_real_format() {
        let t = parse_str(SAMPLE).unwrap();
        assert_eq!(t.name, "Test Theme");
        assert_eq!(t.module, "two-step");
        assert_eq!(t.module_keys.get("Font").unwrap(), "Cantarell 12");
        assert_eq!(t.phases["boot-up"].get("UseEndAnimation").unwrap(), "false");
        assert_eq!(
            t.phases["updates"].get("Title").unwrap(),
            "Installing Updates..."
        );
    }

    #[test]
    fn rejects_missing_fields() {
        assert!(parse_str("[Plymouth Theme]\nModuleName=two-step\n").is_err());
        assert!(parse_str("[Plymouth Theme]\nName=X\n").is_err());
        assert!(parse_str("garbage\n").is_err());
    }

    #[test]
    fn module_must_match_section() {
        // module section keys go to module_keys, others to phases
        let t = parse_str(SAMPLE).unwrap();
        assert!(t.module_keys.contains_key("ImageDir"));
        assert!(!t.module_keys.contains_key("UseEndAnimation"));
        assert!(!MODULES.is_empty());
    }
}
