//! FreeDesktop `~/.local/share/recently-used.xbel` reader & recorder.

use crate::model::{RecentEntry, classify_file, shorten_home};
use crate::trash::{url_decode_string, url_encode_path};
use ahash::AHashSet;
use jiff::Timestamp;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

fn xbel_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("recently-used.xbel");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".local/share/recently-used.xbel")
}

fn extract_xml_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    let needle = format!("{attr}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

pub fn list_recent_entries(extra_recent: &[(PathBuf, i64)], home: &str) -> Vec<RecentEntry> {
    let mut seen = AHashSet::new();
    let mut raw: Vec<(PathBuf, i64)> = Vec::new();

    for (p, ts) in extra_recent {
        if seen.insert(p.clone()) {
            raw.push((p.clone(), *ts));
        }
    }

    if let Ok(xml) = fs::read_to_string(xbel_path()) {
        for chunk in xml.split("<bookmark ") {
            let Some(end) = chunk.find('>') else {
                continue;
            };
            let tag = &chunk[..end];
            let Some(href) = extract_xml_attr(tag, "href") else {
                continue;
            };
            let Some(file_part) = href.strip_prefix("file://") else {
                continue;
            };
            let path = PathBuf::from(url_decode_string(file_part));
            if !path.exists() || !seen.insert(path.clone()) {
                continue;
            }
            let ts = extract_xml_attr(tag, "visited")
                .or_else(|| extract_xml_attr(tag, "modified"))
                .and_then(|s| s.parse::<Timestamp>().ok())
                .map(|t| t.as_second())
                .unwrap_or_else(|| fs::metadata(&path).map(|m| m.mtime()).unwrap_or(0));
            raw.push((path, ts));
        }
    }

    raw.sort_by(|a, b| b.1.cmp(&a.1));
    raw.truncate(120);

    raw.into_iter()
        .filter_map(|(path, ts)| {
            let meta = fs::metadata(&path).ok()?;
            let is_dir = meta.is_dir();
            let name = path.file_name()?.to_string_lossy().into_owned();
            let parent_display = path
                .parent()
                .map(|p| shorten_home(p, home))
                .unwrap_or_else(|| "/".into());
            let (icon, _) = classify_file(&name, is_dir, false, meta.mode());
            Some(RecentEntry {
                path,
                name,
                parent_display,
                modified: ts,
                is_dir,
                size: if is_dir { 0 } else { meta.len() },
                icon,
            })
        })
        .collect()
}

pub fn record_recent_xbel(path: &Path) {
    let xbel = xbel_path();
    let uri = format!("file://{}", url_encode_path(path));
    let now = Timestamp::now().to_string();
    let existing = fs::read_to_string(&xbel).unwrap_or_else(|_| {
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\" xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\" xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\">\n</xbel>\n".into()
    });
    if existing.contains(&uri) {
        return;
    }
    let entry = format!(
        "  <bookmark href=\"{uri}\" added=\"{now}\" modified=\"{now}\" visited=\"{now}\">\n    <info><metadata owner=\"http://freedesktop.org\"><mime:mime-type type=\"application/octet-stream\"/><bookmark:applications><bookmark:application name=\"kiba\" exec=\"&apos;kiba %u&apos;\" modified=\"{now}\" count=\"1\"/></bookmark:applications></metadata></info>\n  </bookmark>\n"
    );
    if let Some(pos) = existing.rfind("</xbel>") {
        let mut updated = String::with_capacity(existing.len() + entry.len());
        updated.push_str(&existing[..pos]);
        updated.push_str(&entry);
        updated.push_str(&existing[pos..]);
        if let Some(parent) = xbel.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = xbel.with_extension(format!("tmp-{}", std::process::id()));
        if fs::write(&tmp, updated).is_ok() {
            let _ = fs::rename(&tmp, &xbel);
        }
    }
}

pub fn clear_recent_xbel() -> Result<(), String> {
    let xbel = xbel_path();
    let empty = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\">\n</xbel>\n";
    fs::write(&xbel, empty).map_err(|e| format!("Falha limpando recentes: {e}"))
}
