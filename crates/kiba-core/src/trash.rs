use crate::model::TrashEntry;
use crate::ops::{PartialError, TransferProgress, move_new, remove_path_any, unique_dest_path};
use jiff::Zoned;
use std::fs;
use std::path::{Path, PathBuf};

pub fn trash_root() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("Trash");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".local/share/Trash")
}

fn ensure_trash_dirs() -> Result<(PathBuf, PathBuf), String> {
    let root = trash_root();
    let files = root.join("files");
    let info = root.join("info");
    fs::create_dir_all(&files).map_err(|e| format!("Criar Trash/files falhou: {e}"))?;
    fs::create_dir_all(&info).map_err(|e| format!("Criar Trash/info falhou: {e}"))?;
    Ok((files, info))
}

pub fn url_encode_path(path: &Path) -> String {
    let bytes = path.as_os_str().as_encoded_bytes();
    let mut out = String::with_capacity(bytes.len() + 16);
    for &b in bytes {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

pub fn url_decode_string(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn trash_count() -> usize {
    let files = trash_root().join("files");
    fs::read_dir(files).map(|rd| rd.count()).unwrap_or(0)
}

pub fn move_to_trash_tracked(paths: &[PathBuf]) -> Result<Vec<String>, PartialError<String>> {
    let (files_dir, info_dir) = ensure_trash_dirs().map_err(|m| PartialError {
        pending: vec![],
        completed: vec![],
        message: m,
    })?;
    let progress = TransferProgress::new("Lixeira");
    let now_iso = Zoned::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
    let mut trashed = Vec::new();

    for src in paths {
        let Some(base) = src.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        let dst = unique_dest_path(&files_dir, &base);
        let trash_name = dst
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let info_path = info_dir.join(format!("{trash_name}.trashinfo"));
        let parent = src
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let canonical = fs::canonicalize(parent)
            .map(|p| p.join(src.file_name().unwrap_or_default()))
            .unwrap_or_else(|_| src.clone());
        let info_body = format!(
            "[Trash Info]\nPath={}\nDeletionDate={now_iso}\n",
            url_encode_path(&canonical)
        );
        if let Err(e) = fs::write(&info_path, info_body) {
            return Err(PartialError {
                pending: vec![],
                completed: trashed,
                message: format!("Erro gravando .trashinfo: {e}"),
            });
        }
        if let Err(e) = move_new(src, &dst, &progress) {
            if matches!(e, crate::ops::MoveError::BeforePublish(_)) {
                let _ = fs::remove_file(&info_path);
            }
            return Err(PartialError {
                pending: vec![],
                completed: trashed,
                message: e.to_string(),
            });
        }
        trashed.push(trash_name);
    }
    Ok(trashed)
}

pub fn list_trash_entries() -> Vec<TrashEntry> {
    let root = trash_root();
    let files_dir = root.join("files");
    let info_dir = root.join("info");
    let Ok(rd) = fs::read_dir(&files_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in rd.flatten() {
        let trash_name = item.file_name().to_string_lossy().into_owned();
        let file_path = item.path();
        let meta = fs::symlink_metadata(&file_path).ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size = meta
            .as_ref()
            .map(|m| if m.is_dir() { 0 } else { m.len() })
            .unwrap_or(0);

        let info_path = info_dir.join(format!("{trash_name}.trashinfo"));
        let mut original_path = PathBuf::from(&trash_name);
        let mut deletion_date = String::from("—");
        if let Ok(content) = fs::read_to_string(&info_path) {
            for line in content.lines() {
                if let Some(v) = line.strip_prefix("Path=") {
                    original_path = PathBuf::from(url_decode_string(v.trim()));
                } else if let Some(v) = line.strip_prefix("DeletionDate=") {
                    deletion_date = v.trim().replace('T', " ");
                }
            }
        }
        let display_name = original_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| trash_name.clone());

        out.push(TrashEntry {
            trash_name,
            original_path,
            display_name,
            deletion_date,
            is_dir,
            size,
        });
    }
    out.sort_by(|a, b| b.deletion_date.cmp(&a.deletion_date));
    out
}

pub fn restore_from_trash(trash_names: &[String]) -> Result<usize, PartialError<String>> {
    let root = trash_root();
    let files_dir = root.join("files");
    let info_dir = root.join("info");
    let progress = TransferProgress::new("Restaurando");
    let mut completed = vec![];
    let mut pending = vec![];
    let mut first = None;

    for name in trash_names {
        let result = (|| -> Result<(), String> {
            if name.is_empty() || name.contains('/') || name == "." || name == ".." {
                return Err("Nome inválido".into());
            }
            let src = files_dir.join(name);
            let info_path = info_dir.join(format!("{name}.trashinfo"));
            let content = fs::read_to_string(&info_path)
                .map_err(|e| format!("Sem .trashinfo para {name}: {e}"))?;
            let orig = content
                .lines()
                .find_map(|l| l.strip_prefix("Path="))
                .map(|v| PathBuf::from(url_decode_string(v.trim())))
                .ok_or_else(|| format!("Caminho ausente em {name}.trashinfo"))?;
            if let Some(parent) = orig.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Criar pasta destino falhou: {e}"))?;
            }
            let dst = if fs::symlink_metadata(&orig).is_ok() {
                let parent = orig.parent().unwrap_or_else(|| Path::new("/"));
                let fname = orig
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| name.clone());
                unique_dest_path(parent, &fname)
            } else {
                orig
            };
            move_new(&src, &dst, &progress).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&info_path);
            Ok(())
        })();
        match result {
            Ok(()) => completed.push(name.clone()),
            Err(e) => {
                pending.push(name.clone());
                first.get_or_insert(e);
            }
        }
    }
    if let Some(reason) = first {
        Err(PartialError {
            message: format!(
                "{} restaurados, {} falharam: {reason}",
                completed.len(),
                pending.len()
            ),
            pending,
            completed,
        })
    } else {
        Ok(completed.len())
    }
}

pub fn delete_from_trash(trash_names: &[String]) -> Result<usize, String> {
    let root = trash_root();
    let files_dir = root.join("files");
    let info_dir = root.join("info");
    let mut removed = 0usize;
    let mut first_err: Option<String> = None;
    for name in trash_names {
        if name.is_empty() || name.contains('/') || name == "." || name == ".." {
            continue;
        }
        let target = files_dir.join(name);
        match remove_path_any(&target) {
            Ok(()) => {
                let _ = fs::remove_file(info_dir.join(format!("{name}.trashinfo")));
                removed += 1;
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    if let Some(err) = first_err {
        return Err(format!("{removed} removidos: {err}"));
    }
    Ok(removed)
}

pub fn empty_trash() -> Result<usize, String> {
    let entries = list_trash_entries();
    let names: Vec<String> = entries.into_iter().map(|e| e.trash_name).collect();
    delete_from_trash(&names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_from_trash_rejects_traversal_names() {
        let removed = delete_from_trash(&["../escape".into(), "..".into(), ".".into()]).unwrap();
        assert_eq!(removed, 0);
    }
}
