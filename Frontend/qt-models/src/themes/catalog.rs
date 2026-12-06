use super::{kind_of, url_in, valid_id};
use crate::zip_extract::{extract_zip_atomic, ExtractOptions};
use emusen_esde::check as esde;
use serde_json::Value;
use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Live ES-DE community theme catalog JSON URL.
pub const CATALOG_URL: &str = "https://raw.githubusercontent.com/RedQuE3n/emusen-themes/main/themes.json";
pub const MAX_THEME_ARCHIVE_ENTRIES: usize = 25_000;
pub const MAX_THEME_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

static EXTRACT_SEQ: AtomicU64 = AtomicU64::new(0);

/// Static survey metadata for the planned ES-DE Theme Catalog browser.
#[derive(Clone, Copy, Debug)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub author: &'static str,
    pub licence: &'static str,
    pub compat: &'static str,
    pub variant: &'static str,
    pub scheme: &'static str,
    pub survey: &'static str,
    pub accent: &'static str,
}

pub const CATALOG_ENTRIES: [CatalogEntry; 8] = [
    CatalogEntry { id: "iconic-esde", name: "Iconic (ES-DE)", author: "Samael", licence: "CC BY-NC-SA", compat: "Verified", variant: "Carousel", scheme: "Obsidian", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#60A5FA" },
    CatalogEntry { id: "linear-esde", name: "Linear (ES-DE)", author: "anthonycaccese", licence: "MIT", compat: "Verified", variant: "Horizontal Belt", scheme: "Amber", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#E8B34B" },
    CatalogEntry { id: "canvas-esde", name: "Canvas (ES-DE)", author: "anthonycaccese", licence: "MIT", compat: "Verified", variant: "Editorial", scheme: "Emerald", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#45C49E" },
    CatalogEntry { id: "slate-esde", name: "Slate (ES-DE)", author: "anthonycaccese", licence: "MIT", compat: "Verified", variant: "Tiles", scheme: "Violet", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#A78BFA" },
    CatalogEntry { id: "artflix-esde", name: "Artflix Reimagined", author: "Luka", licence: "CC BY-NC-SA", compat: "Compatible", variant: "Rows", scheme: "Crimson", survey: "Compatible · Minor Layout Notes", accent: "#EE4E66" },
    CatalogEntry { id: "nordic-esde", name: "Nordic Clean", author: "nord-esde", licence: "CC0", compat: "Verified", variant: "Grid", scheme: "Frost", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#7DD3FC" },
    CatalogEntry { id: "catppuccin-esde", name: "Catppuccin Mocha", author: "cat-esde", licence: "MIT", compat: "Verified", variant: "Tiles", scheme: "Mocha", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#CBA6F7" },
    CatalogEntry { id: "alekfull-esde", name: "Alekfull NX", author: "fagnerpc", licence: "CC BY-NC-SA", compat: "Experimental", variant: "NX Carousel", scheme: "Switch", survey: "Experimental · Partial View Support", accent: "#F87171" },
];

/// One screenshot entry in the ES-DE catalog or a local theme's preview set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogScreenshot {
    pub image: String,
    pub caption: String,
}

/// Parsed entry from the ES-DE community theme catalog (`themes.json`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogTheme {
    pub id: String,
    pub name: String,
    pub author: String,
    pub url: String,
    pub branch: String,
    pub commit: String,
    pub licence: String,
    pub rating: String,
    pub compat: String,
    pub notes: String,
    pub missing: Vec<String>,
    pub variants: Vec<String>,
    pub color_schemes: Vec<String>,
    pub aspect_ratios: Vec<String>,
    pub font_sizes: Vec<String>,
    pub transitions: Vec<String>,
    pub languages: Vec<String>,
    pub screenshots: Vec<CatalogScreenshot>,
    pub accent: String,
}

const CATALOG_ACCENTS: [&str; 8] = [
    "#60A5FA", "#E8B34B", "#45C49E", "#A78BFA", "#EE4E66", "#7DD3FC", "#CBA6F7", "#F87171",
];

fn accent_for_id(id: &str) -> String {
    let mut h: u32 = 2166136261;
    for b in id.as_bytes() {
        h ^= u32::from(*b);
        h = h.wrapping_mul(16777619);
    }
    CATALOG_ACCENTS[(h as usize) % CATALOG_ACCENTS.len()].to_owned()
}

/// Maps a survey `emusen.rating` string into a workbench compatibility bucket.
pub fn compat_from_rating(rating: &str) -> &'static str {
    match rating.trim().to_ascii_lowercase().as_str() {
        "full" | "minor" | "verified" => "Verified",
        "fails" | "experimental" => "Experimental",
        _ => "Compatible",
    }
}

/// Human-readable rating badge label for a catalog theme's survey status.
pub fn rating_badge(rating: &str) -> &'static str {
    match rating.trim().to_ascii_lowercase().as_str() {
        "full" => "Verified Full",
        "minor" => "Verified Clean",
        "major" => "Compatible",
        "fails" => "Experimental",
        "verified" => "Verified Clean",
        "compatible" => "Compatible",
        _ => "Surveyed",
    }
}

fn string_array(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub fn slugify_id(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_owned()
}

/// Matches a theme id against catalog entries by exact id, `-es-de`-stripped id, or normalized name slug.
pub fn find_catalog_entry<'a>(catalog: &'a [CatalogTheme], id: &str) -> Option<&'a CatalogTheme> {
    let raw = id.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(c) = catalog.iter().find(|c| c.id.eq_ignore_ascii_case(raw)) {
        return Some(c);
    }
    let lower = raw.to_ascii_lowercase();
    let norm = lower.trim_end_matches("-es-de");
    if !norm.is_empty() {
        if let Some(c) = catalog.iter().find(|c| c.id.to_ascii_lowercase().trim_end_matches("-es-de") == norm) {
            return Some(c);
        }
    }
    let slug = slugify_id(norm);
    if !slug.is_empty() {
        if let Some(c) = catalog.iter().find(|c| {
            let name_slug = slugify_id(&c.name);
            name_slug == slug || name_slug.trim_end_matches("-es-de") == slug
        }) {
            return Some(c);
        }
    }
    None
}

/// Whether `url` targets a local loopback test server (`http://127.0.0.1:<port>/...` or `http://localhost:<port>/...`).
pub fn is_loopback_url(url: &str) -> bool {
    let t = url.trim();
    if t.is_empty() || t.bytes().any(|b| b <= 0x20 || b == 0x7f) || t.contains(['\\', '@']) || t.contains("..") {
        return false;
    }
    let Some(rest) = t.strip_prefix("http://127.0.0.1:").or_else(|| t.strip_prefix("http://localhost:")) else {
        return false;
    };
    let port_end = rest.find('/').unwrap_or(rest.len());
    let port = &rest[..port_end];
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
}

fn valid_repo_segment(seg: &str) -> bool {
    !seg.is_empty() && seg != "." && seg != ".." && seg.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Validates a remote screenshot URL against the allowed hosts (GitLab/GitHub, plus loopback only when enabled).
pub fn is_allowed_screenshot_url(url: &str, allow_loopback: bool) -> bool {
    let t = url.trim();
    if t.is_empty() || t.bytes().any(|b| b <= 0x20 || b == 0x7f) || t.contains(['\\', '@', '?', '#']) || t.contains("..") {
        return false;
    }
    let rest = if let Some(r) = t
        .strip_prefix("https://gitlab.com/")
        .or_else(|| t.strip_prefix("https://github.com/"))
        .or_else(|| t.strip_prefix("https://raw.githubusercontent.com/"))
    {
        r
    } else if allow_loopback && is_loopback_url(t) {
        let Some((_, path)) = t.trim_start_matches("http://").split_once('/') else { return false };
        path
    } else {
        return false;
    };
    let segments: Vec<&str> = rest.split('/').collect();
    !segments.is_empty() && segments.iter().all(|s| !s.is_empty() && *s != "." && *s != "..")
}

/// Parses `themes.json` into catalog entries, validating each theme id and screenshot URL list.
pub fn parse_catalog_json(raw: &str) -> Result<Vec<CatalogTheme>, String> {
    parse_catalog_json_for(raw, false)
}

/// Parses `themes.json` with optional loopback screenshot allowance for local loopback test servers.
pub fn parse_catalog_json_for(raw: &str, allow_loopback: bool) -> Result<Vec<CatalogTheme>, String> {
    let root: Value = serde_json::from_str(raw).map_err(|e| format!("invalid catalog JSON: {e}"))?;
    let items = root
        .get("themes")
        .and_then(Value::as_array)
        .or_else(|| root.as_array())
        .ok_or_else(|| "catalog JSON missing themes array".to_owned())?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else { continue };
        let name = obj.get("name").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        if name.is_empty() {
            continue;
        }
        let folder = obj.get("folder").and_then(Value::as_str).map(str::trim).unwrap_or_default();
        let stripped = folder.strip_prefix("upstream/").unwrap_or(folder).trim_matches('/');
        let id = if valid_id(stripped) { stripped.to_owned() } else { slugify_id(&name) };
        if !valid_id(&id) {
            continue;
        }
        let author = obj
            .get("author")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Community")
            .to_owned();
        let url = obj.get("url").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        let branch = obj.get("branch").and_then(Value::as_str).map(str::trim).unwrap_or("main").to_owned();
        let commit = obj.get("commit").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        let licence = obj
            .get("licence")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Unspecified")
            .to_owned();
        let emusen = obj.get("emusen").unwrap_or(&Value::Null);
        let rating = emusen.get("rating").and_then(Value::as_str).map(str::trim).unwrap_or("major").to_owned();
        let compat = compat_from_rating(&rating).to_owned();
        let notes = emusen.get("notes").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        let missing = string_array(emusen, "missing");
        let screenshots = obj
            .get("screenshots")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| {
                        let image = s.get("image").and_then(Value::as_str)?.trim();
                        if !is_allowed_screenshot_url(image, allow_loopback) {
                            return None;
                        }
                        let caption = s.get("caption").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
                        Some(CatalogScreenshot { image: image.to_owned(), caption })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let accent = accent_for_id(&id);
        out.push(CatalogTheme {
            id,
            name,
            author,
            url,
            branch,
            commit,
            licence,
            rating,
            compat,
            notes,
            missing,
            variants: string_array(item, "variants"),
            color_schemes: string_array(item, "colorSchemes"),
            aspect_ratios: string_array(item, "aspectRatios"),
            font_sizes: string_array(item, "fontSizes"),
            transitions: string_array(item, "transitions"),
            languages: string_array(item, "languages"),
            screenshots,
            accent,
        });
    }
    if out.is_empty() {
        return Err("catalog JSON contained no valid themes".to_owned());
    }
    Ok(out)
}

/// Instant offline fallback catalog converted from the built-in survey table.
pub fn fallback_catalog() -> Vec<CatalogTheme> {
    CATALOG_ENTRIES
        .iter()
        .map(|c| CatalogTheme {
            id: c.id.to_owned(),
            name: c.name.to_owned(),
            author: c.author.to_owned(),
            url: String::new(),
            branch: "main".to_owned(),
            commit: String::new(),
            licence: c.licence.to_owned(),
            rating: match c.compat {
                "Verified" => "minor".to_owned(),
                "Experimental" => "fails".to_owned(),
                _ => "major".to_owned(),
            },
            compat: c.compat.to_owned(),
            notes: c.survey.to_owned(),
            missing: Vec::new(),
            variants: vec![c.variant.to_owned()],
            color_schemes: vec![c.scheme.to_owned()],
            aspect_ratios: vec!["16:10".to_owned(), "16:9".to_owned(), "4:3".to_owned()],
            font_sizes: vec!["Medium".to_owned(), "Large".to_owned()],
            transitions: vec!["Slide".to_owned(), "Fade".to_owned(), "Instant".to_owned()],
            languages: vec!["en_US".to_owned()],
            screenshots: Vec::new(),
            accent: c.accent.to_owned(),
        })
        .collect()
}

/// Builds the GitHub or GitLab zip archive URL for a catalog theme repository and revision.
pub fn archive_url_for(repo_url: &str, commit: &str, branch: &str, allow_loopback: bool) -> Result<String, String> {
    let trimmed = repo_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("theme has no repository URL".to_owned());
    }
    if allow_loopback && is_loopback_url(trimmed) && !trimmed.contains(['?', '#']) && trimmed.ends_with(".zip") {
        return Ok(trimmed.to_owned());
    }
    let clean = trimmed.strip_suffix(".git").unwrap_or(trimmed).trim_end_matches('/');
    let rev = if !commit.trim().is_empty() {
        commit.trim()
    } else if !branch.trim().is_empty() {
        branch.trim()
    } else {
        "main"
    };
    if !valid_repo_segment(rev) {
        return Err(format!("unsafe archive revision: {rev}"));
    }
    if let Some(rest) = clean.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() != 2 || !parts.iter().all(|s| valid_repo_segment(s)) {
            return Err(format!("unsupported GitHub repository URL: {repo_url}"));
        }
        return Ok(format!("https://github.com/{}/{}/archive/{rev}.zip", parts[0], parts[1]));
    }
    if let Some(rest) = clean.strip_prefix("https://gitlab.com/") {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() < 2 || !parts.iter().all(|s| valid_repo_segment(s)) {
            return Err(format!("unsupported GitLab repository URL: {repo_url}"));
        }
        let repo = parts[parts.len() - 1];
        let joined = parts.join("/");
        return Ok(format!("https://gitlab.com/{joined}/-/archive/{rev}/{repo}-{rev}.zip"));
    }
    Err(format!("unsupported theme repository host: {repo_url}"))
}

/// Base cache directory for EmuSen (`$XDG_CACHE_HOME/emusen` or `~/.cache/emusen`).
pub fn user_cache_root() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let t = xdg.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join("emusen");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let t = home.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join(".cache").join("emusen");
        }
    }
    std::env::temp_dir().join("emusen-cache")
}

/// Cache root for theme catalog and preview assets (sandbox temp store when testing, else user cache dir).
pub fn cache_root_for(store: Option<&Path>) -> PathBuf {
    let tmp = std::env::temp_dir();
    if let Some(dir) = store.filter(|d| d.is_absolute() && d.starts_with(&tmp)) {
        if let Some(parent) = dir.parent() {
            return parent.join("cache");
        }
    }
    user_cache_root()
}

/// Path to the cached ES-DE catalog JSON (sandbox temp store when testing, else user cache dir).
pub fn catalog_cache_path(store: Option<&Path>) -> PathBuf {
    cache_root_for(store).join("themes-catalog.json")
}

/// Directory holding cached screenshot previews for a theme id under the active cache root.
pub fn preview_cache_dir(store: Option<&Path>, id: &str) -> PathBuf {
    let safe = if valid_id(id) { id } else { "unknown" };
    cache_root_for(store).join("theme-previews").join(safe)
}

/// Local cache file path for a theme screenshot index and remote image URL.
pub fn preview_cache_file(store: Option<&Path>, id: &str, index: usize, image_url: &str) -> PathBuf {
    let ext = image_url
        .split('?')
        .next()
        .and_then(|p| p.rsplit('.').next())
        .map(str::to_ascii_lowercase)
        .filter(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp"))
        .unwrap_or_else(|| "jpg".to_owned());
    preview_cache_dir(store, id).join(format!("shot_{index:02}.{ext}"))
}

/// Writes `bytes` atomically via a unique sibling `.part` file and rename.
pub fn write_file_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let seq = EXTRACT_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("tmp");
    let part = dest.with_file_name(format!(".{name}.part-{}-{seq}", std::process::id()));
    fs::write(&part, bytes)?;
    fs::rename(&part, dest)
}

fn is_image_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

/// Detects local screenshot/preview images inside an installed ES-DE theme folder.
pub fn local_esde_previews(folder: &Path) -> Vec<CatalogScreenshot> {
    let root = esde::theme_root(folder);
    let mut dirs = vec![root.clone()];
    for sub in ["screenshots", "previews"] {
        let p = root.join(sub);
        if p.is_dir() {
            dirs.push(p);
        }
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| is_image_file(p)).collect();
        files.sort();
        for f in files {
            let fname = f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            let in_sub = dir != root;
            if in_sub || fname.contains("preview") || fname.contains("screenshot") || fname.contains("thumb") {
                found.push(f);
            }
        }
    }
    found
        .into_iter()
        .take(12)
        .map(|p| {
            let caption = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Preview").replace(['_', '-'], " ");
            CatalogScreenshot { image: crate::game_model::cover_url(&p.to_string_lossy()), caption }
        })
        .collect()
}

/// Reads all declared preview images from an EmuSen theme manifest.
pub fn package_previews(manifest: &str, folder: &str) -> Vec<CatalogScreenshot> {
    let Ok((m, _)) = emusen_theme_manifest::parse(manifest) else { return Vec::new() };
    m.previews
        .iter()
        .map(|p| {
            let caption = Path::new(&p.path).file_stem().and_then(|s| s.to_str()).unwrap_or("Preview").replace(['_', '-'], " ");
            CatalogScreenshot { image: url_in(folder, &p.path), caption }
        })
        .collect()
}

/// Validates and extracts a theme zip archive into `dest_dir` with Zip-Slip guards and atomic swap.
pub fn extract_theme_zip(bytes: &[u8], dest_dir: &Path) -> Result<usize, String> {
    let opts = ExtractOptions { label: "theme archive", max_entries: MAX_THEME_ARCHIVE_ENTRIES, max_bytes: MAX_THEME_ARCHIVE_BYTES };
    let summary = extract_zip_atomic(bytes, dest_dir, &opts, |staged| {
        kind_of(staged).map(|_| ()).ok_or_else(|| "archive does not contain a valid ES-DE or EmuSen theme".to_owned())
    })?;
    Ok(summary.files)
}

/// Packs `entries` into an in-memory ZIP archive (for theme archive tests).
pub fn pack_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            let _ = zw.start_file(*name, opts);
            let _ = zw.write_all(data);
        }
        let _ = zw.finish();
    }
    buf.into_inner()
}
