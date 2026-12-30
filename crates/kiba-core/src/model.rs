use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortColumn {
    #[default]
    Name,
    Kind,
    Size,
    Modified,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Details,
    Compact,
    Grid,
    Gallery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaneLocation {
    Dir(PathBuf),
    Devices,
    Trash,
    Recent,
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub is_hidden: bool,
    pub size: u64,
    pub modified: i64,
    pub mode: u32,
    pub icon: &'static str,
    pub kind_label: &'static str,
    pub extension: String,
}

#[derive(Clone, Debug)]
pub struct VisibleRow {
    pub entry: FileEntry,
    pub depth: u16,
    pub is_expanded: bool,
    pub parent_dir: PathBuf,
}

#[derive(Clone, Debug)]
pub struct TrashEntry {
    pub trash_name: String,
    pub original_path: PathBuf,
    pub display_name: String,
    pub deletion_date: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct RecentEntry {
    pub path: PathBuf,
    pub name: String,
    pub parent_display: String,
    pub modified: i64,
    pub is_dir: bool,
    pub size: u64,
    pub icon: &'static str,
}

#[derive(Clone, Debug)]
pub struct FileProperties {
    pub path: PathBuf,
    pub name: String,
    pub kind: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub symlink_target: Option<String>,
    pub size: u64,
    pub item_count: Option<u64>,
    pub mode: u32,
    pub permissions: String,
    pub uid: u32,
    pub gid: u32,
    pub modified: i64,
    pub accessed: i64,
    pub fnv1a_hex: Option<String>,
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MIB {
        format!("{:.1} KiB", b / KIB)
    } else if b < GIB {
        format!("{:.1} MiB", b / MIB)
    } else if b < TIB {
        format!("{:.2} GiB", b / GIB)
    } else {
        format!("{:.2} TiB", b / TIB)
    }
}

pub fn format_eta(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.5 {
        return "<1s".into();
    }
    let total = secs.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

pub fn format_timestamp(secs: i64) -> String {
    if secs <= 0 {
        return "—".into();
    }
    match Timestamp::from_second(secs) {
        Ok(ts) => {
            let zdt = ts.to_zoned(jiff::tz::TimeZone::system());
            zdt.strftime("%Y-%m-%d %H:%M").to_string()
        }
        Err(_) => "—".into(),
    }
}

pub fn format_permissions(mode: u32, is_dir: bool, is_symlink: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if is_symlink {
        'l'
    } else if is_dir {
        'd'
    } else {
        '-'
    });
    for shift in [6u32, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

pub fn shorten_home(path: &Path, home: &str) -> String {
    let s = path.to_string_lossy();
    if !home.is_empty() && s.starts_with(home) {
        let rest = &s[home.len()..];
        if rest.is_empty() {
            return "~".into();
        }
        if rest.starts_with('/') {
            return format!("~{rest}");
        }
    }
    s.into_owned()
}

/// Fast zero-allocation classification using stack buffer for ASCII extensions.
pub fn classify_file(
    name: &str,
    is_dir: bool,
    is_symlink: bool,
    mode: u32,
) -> (&'static str, &'static str) {
    if is_dir {
        return if is_symlink {
            ("󰉒", "Link pasta")
        } else {
            ("󰉋", "Pasta")
        };
    }

    let ext_raw = name
        .rsplit_once('.')
        .and_then(|(stem, ext)| if stem.is_empty() { None } else { Some(ext) })
        .unwrap_or("");

    let mut buf = [0u8; 16];
    let ext: &str = if ext_raw.len() <= buf.len() && ext_raw.is_ascii() {
        for (i, b) in ext_raw.bytes().enumerate() {
            buf[i] = b.to_ascii_lowercase();
        }
        // SAFETY: input was verified ASCII
        unsafe { std::str::from_utf8_unchecked(&buf[..ext_raw.len()]) }
    } else {
        ""
    };

    let (icon, kind) = match ext {
        "rs" => ("", "Rust"),
        "py" => ("", "Python"),
        "js" | "mjs" | "cjs" => ("", "JavaScript"),
        "ts" | "tsx" => ("", "TypeScript"),
        "jsx" => ("", "JSX"),
        "c" | "h" => ("", "C"),
        "cpp" | "cc" | "hpp" => ("", "C++"),
        "go" => ("", "Go"),
        "lua" => ("", "Lua"),
        "sh" | "bash" | "zsh" | "fish" => ("", "Script"),
        "json" | "jsonc" => ("", "JSON"),
        "toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" => ("", "Config"),
        "md" | "markdown" => ("", "Markdown"),
        "txt" | "log" | "csv" => ("󰈙", "Texto"),
        "html" | "htm" => ("", "HTML"),
        "css" | "scss" => ("", "CSS"),
        "xml" | "svg" => ("󰗀", "XML/SVG"),
        "pdf" => ("󰈦", "PDF"),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "avif" | "jxl" => ("󰋩", "Imagem"),
        "mp4" | "mkv" | "webm" | "mov" | "avi" => ("󰕧", "Vídeo"),
        "mp3" | "flac" | "ogg" | "wav" | "opus" | "m4a" => ("󰝚", "Áudio"),
        "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tgz" => ("󰀼", "Arquivo"),
        "iso" | "img" => ("󰗮", "Imagem disco"),
        "deb" | "rpm" | "pkg" | "appimage" => ("󰏗", "Pacote"),
        "exe" | "msi" | "dll" => ("󰖳", "Windows"),
        "ttf" | "otf" | "woff" | "woff2" => ("󰛖", "Fonte"),
        "sql" | "db" | "sqlite" => ("󰆼", "Banco"),
        "lock" => ("󰌾", "Lockfile"),
        _ => {
            if is_symlink {
                ("󰌹", "Link")
            } else if mode & 0o111 != 0 {
                ("󰆍", "Executável")
            } else {
                ("󰈔", "Arquivo")
            }
        }
    };
    (icon, kind)
}
