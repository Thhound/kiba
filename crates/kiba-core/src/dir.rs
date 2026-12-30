use crate::model::{FileEntry, SortColumn, VisibleRow, classify_file};
use ahash::{AHashMap, AHashSet};
use std::cmp::Ordering;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

/// Zero-alloc ASCII case-insensitive comparison with Unicode fallback.
#[inline]
pub fn cmp_ci(a: &str, b: &str) -> Ordering {
    if a.is_ascii() && b.is_ascii() {
        for (ab, bb) in a.bytes().zip(b.bytes()) {
            let al = ab.to_ascii_lowercase();
            let bl = bb.to_ascii_lowercase();
            if al != bl {
                return al.cmp(&bl);
            }
        }
        return a.len().cmp(&b.len());
    }
    a.to_lowercase().cmp(&b.to_lowercase())
}

/// Zero-alloc natural sort (Dolphin-style: `nota-2.txt` before `nota-10.txt`),
/// case-insensitive on ASCII with clean numeric segment comparison.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut i = 0;
    let mut j = 0;
    while i < ab.len() && j < bb.len() {
        let ca = ab[i];
        let cb = bb[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            // Skip leading zeros for numeric value comparison
            let start_a = i;
            let start_b = j;
            while i < ab.len() && ab[i] == b'0' {
                i += 1;
            }
            while j < bb.len() && bb[j] == b'0' {
                j += 1;
            }
            let nz_a = i;
            let nz_b = j;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let len_a = i - nz_a;
            let len_b = j - nz_b;
            if len_a != len_b {
                return len_a.cmp(&len_b);
            }
            let ord = ab[nz_a..i].cmp(&bb[nz_b..j]);
            if ord != Ordering::Equal {
                return ord;
            }
            // Same numeric value: fewer leading zeros first (or original len tiebreak)
            let lead_a = nz_a - start_a;
            let lead_b = nz_b - start_b;
            if lead_a != lead_b {
                return lead_a.cmp(&lead_b);
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            if la != lb {
                return la.cmp(&lb);
            }
            i += 1;
            j += 1;
        }
    }
    ab.len().cmp(&bb.len())
}

/// Zero-alloc ASCII substring match (`needle_lower` must already be lowercased).
#[inline]
pub fn contains_ci(haystack: &str, needle_lower: &str, needle_is_ascii: bool) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_is_ascii && haystack.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.len() > h.len() {
            return false;
        }
        let first = n[0];
        let limit = h.len() - n.len();
        let mut i = 0;
        while i <= limit {
            if h[i].to_ascii_lowercase() == first {
                let mut matched = true;
                let mut k = 1;
                while k < n.len() {
                    if h[i + k].to_ascii_lowercase() != n[k] {
                        matched = false;
                        break;
                    }
                    k += 1;
                }
                if matched {
                    return true;
                }
            }
            i += 1;
        }
        return false;
    }
    haystack.to_lowercase().contains(needle_lower)
}

pub fn stat_entry(path: &Path) -> Option<FileEntry> {
    let lmeta = fs::symlink_metadata(path).ok()?;
    let is_symlink = lmeta.file_type().is_symlink();
    let meta = if is_symlink {
        fs::metadata(path).unwrap_or(lmeta)
    } else {
        lmeta
    };
    let is_dir = meta.is_dir();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let is_hidden = name.starts_with('.');
    let mode = meta.mode();
    let (icon, kind_label) = classify_file(&name, is_dir, is_symlink, mode);
    let extension = if is_dir {
        String::new()
    } else {
        name.rsplit_once('.')
            .and_then(|(s, e)| {
                if s.is_empty() {
                    None
                } else {
                    Some(e.to_ascii_lowercase())
                }
            })
            .unwrap_or_default()
    };

    Some(FileEntry {
        path: path.to_path_buf(),
        name,
        is_dir,
        is_symlink,
        is_hidden,
        size: if is_dir { 0 } else { meta.len() },
        modified: meta.mtime(),
        mode,
        icon,
        kind_label,
        extension,
    })
}

pub fn read_dir_entries(dir: &Path, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    let rd =
        fs::read_dir(dir).map_err(|e| format!("Não foi possível abrir {}: {e}", dir.display()))?;
    let mut entries = Vec::with_capacity(64);
    for item in rd.flatten() {
        let os_name = item.file_name();
        let is_hidden = os_name.as_encoded_bytes().starts_with(b".");
        if !show_hidden && is_hidden {
            continue;
        }
        let path = item.path();
        let Ok(lmeta) = item.metadata() else {
            continue;
        };
        let is_symlink = lmeta.file_type().is_symlink();
        let meta = if is_symlink {
            fs::metadata(&path).unwrap_or(lmeta)
        } else {
            lmeta
        };
        let is_dir = meta.is_dir();
        let name = os_name.to_string_lossy().into_owned();
        let mode = meta.mode();
        let (icon, kind_label) = classify_file(&name, is_dir, is_symlink, mode);
        let extension = if is_dir {
            String::new()
        } else {
            name.rsplit_once('.')
                .and_then(|(s, e)| {
                    if s.is_empty() {
                        None
                    } else {
                        Some(e.to_ascii_lowercase())
                    }
                })
                .unwrap_or_default()
        };
        entries.push(FileEntry {
            path,
            name,
            is_dir,
            is_symlink,
            is_hidden,
            size: if is_dir { 0 } else { meta.len() },
            modified: meta.mtime(),
            mode,
            icon,
            kind_label,
            extension,
        });
    }
    Ok(entries)
}

pub fn sort_entries(
    entries: &mut [FileEntry],
    col: SortColumn,
    desc: bool,
    folders_first: bool,
    dir_sizes: &AHashMap<PathBuf, u64>,
) {
    entries.sort_unstable_by(|a, b| {
        if folders_first && a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }
        let ord = match col {
            SortColumn::Name => natural_cmp(&a.name, &b.name),
            SortColumn::Kind => {
                cmp_ci(a.kind_label, b.kind_label).then_with(|| natural_cmp(&a.name, &b.name))
            }
            SortColumn::Size => {
                let sa = if a.is_dir {
                    dir_sizes.get(&a.path).copied().unwrap_or(0)
                } else {
                    a.size
                };
                let sb = if b.is_dir {
                    dir_sizes.get(&b.path).copied().unwrap_or(0)
                } else {
                    b.size
                };
                sa.cmp(&sb).then_with(|| natural_cmp(&a.name, &b.name))
            }
            SortColumn::Modified => a
                .modified
                .cmp(&b.modified)
                .then_with(|| natural_cmp(&a.name, &b.name)),
        };
        if desc { ord.reverse() } else { ord }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn build_tree_rows(
    root: &Path,
    expanded: &AHashSet<PathBuf>,
    show_hidden: bool,
    sort_col: SortColumn,
    sort_desc: bool,
    folders_first: bool,
    filter: &str,
    dir_sizes: &AHashMap<PathBuf, u64>,
) -> Result<Vec<VisibleRow>, String> {
    let filter_trim = filter.trim();
    let filter_lower = filter_trim.to_lowercase();
    let filter_ascii = filter_lower.is_ascii();

    let mut out = Vec::with_capacity(128);
    let mut visited = AHashSet::new();
    if let Ok(meta) = fs::metadata(root) {
        visited.insert((meta.dev(), meta.ino()));
    }

    #[allow(clippy::too_many_arguments)]
    fn push_dir(
        dir: &Path,
        depth: u16,
        expanded: &AHashSet<PathBuf>,
        show_hidden: bool,
        sort_col: SortColumn,
        sort_desc: bool,
        folders_first: bool,
        filter_lower: &str,
        filter_ascii: bool,
        dir_sizes: &AHashMap<PathBuf, u64>,
        visited: &mut AHashSet<(u64, u64)>,
        out: &mut Vec<VisibleRow>,
    ) -> Result<(), String> {
        let mut entries = read_dir_entries(dir, show_hidden)?;
        if !filter_lower.is_empty() {
            entries.retain(|e| {
                contains_ci(&e.name, filter_lower, filter_ascii)
                    || (e.is_dir && expanded.contains(&e.path))
            });
        }
        sort_entries(&mut entries, sort_col, sort_desc, folders_first, dir_sizes);

        for entry in entries {
            let is_dir = entry.is_dir;
            let path = entry.path.clone();
            let is_exp = is_dir && depth < 12 && expanded.contains(&path);
            out.push(VisibleRow {
                entry,
                depth,
                is_expanded: is_exp,
                parent_dir: dir.to_path_buf(),
            });
            if is_exp {
                if let Ok(m) = fs::metadata(&path) {
                    if visited.insert((m.dev(), m.ino())) {
                        let _ = push_dir(
                            &path,
                            depth + 1,
                            expanded,
                            show_hidden,
                            sort_col,
                            sort_desc,
                            folders_first,
                            filter_lower,
                            filter_ascii,
                            dir_sizes,
                            visited,
                            out,
                        );
                    }
                }
            }
        }
        Ok(())
    }

    push_dir(
        root,
        0,
        expanded,
        show_hidden,
        sort_col,
        sort_desc,
        folders_first,
        &filter_lower,
        filter_ascii,
        dir_sizes,
        &mut visited,
        &mut out,
    )?;

    Ok(out)
}

/// Fast bounded recursive directory size calculation with cancellation.
pub fn compute_dir_size_fast(
    dir: &Path,
    max_entries: usize,
    cancel: &AtomicBool,
) -> Option<(u64, u64)> {
    let mut total_bytes = 0u64;
    let mut total_items = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = AHashSet::new();

    while let Some(cur) = stack.pop() {
        if cancel.load(AtomicOrdering::Relaxed) {
            return None;
        }
        let Ok(rd) = fs::read_dir(&cur) else {
            continue;
        };
        for item in rd.flatten() {
            total_items += 1;
            if total_items as usize > max_entries {
                return Some((total_bytes, total_items));
            }
            if total_items & 63 == 0 && cancel.load(AtomicOrdering::Relaxed) {
                return None;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if seen.insert((meta.dev(), meta.ino())) {
                    stack.push(item.path());
                }
            } else {
                total_bytes = total_bytes.saturating_add(meta.len());
            }
        }
    }
    Some((total_bytes, total_items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_orders_numbers_correctly() {
        let mut names = vec![
            "nota-10.txt",
            "nota-2.txt",
            "nota-1.txt",
            "Nota-20.txt",
            "a.txt",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec![
                "a.txt",
                "nota-1.txt",
                "nota-2.txt",
                "nota-10.txt",
                "Nota-20.txt"
            ]
        );
    }

    #[test]
    fn zero_alloc_contains_ci_works() {
        assert!(contains_ci("Relatorio_Final.PDF", "final", true));
        assert!(!contains_ci("Relatorio_Final.PDF", "draft", true));
        assert!(contains_ci("Ação_Rápida.txt", "ação", false));
    }
}
