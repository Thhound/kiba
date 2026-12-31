//! Thunar-class Bulk Rename engine with regex support, numbering, prefix/suffix,
//! case conversion, collision detection, two-phase atomic execution, and undo.

use ahash::AHashSet;
use regex::RegexBuilder;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BatchRenameMode {
    #[default]
    FindReplace,
    PrefixSuffix,
    Numbering,
    CaseTransform,
}

impl BatchRenameMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::FindReplace => "Buscar & Trocar",
            Self::PrefixSuffix => "Prefixo / Sufixo",
            Self::Numbering => "Numeração",
            Self::CaseTransform => "Maiúsculas/Minúsculas",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaseMode {
    #[default]
    Lowercase,
    Uppercase,
    TitleCase,
    SnakeCase,
    KebabCase,
}

impl CaseMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lowercase => "minúsculas",
            Self::Uppercase => "MAIÚSCULAS",
            Self::TitleCase => "Título",
            Self::SnakeCase => "snake_case",
            Self::KebabCase => "kebab-case",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Lowercase => Self::Uppercase,
            Self::Uppercase => Self::TitleCase,
            Self::TitleCase => Self::SnakeCase,
            Self::SnakeCase => Self::KebabCase,
            Self::KebabCase => Self::Lowercase,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BatchRenameForm {
    pub paths: Vec<PathBuf>,
    pub mode: BatchRenameMode,
    pub find: String,
    pub replace: String,
    pub use_regex: bool,
    pub case_sensitive: bool,
    pub prefix: String,
    pub suffix: String,
    pub num_start: usize,
    pub num_step: usize,
    pub num_pad: usize,
    pub num_separator: String,
    pub num_keep_name: bool,
    pub case_mode: CaseMode,
    pub stem_only: bool,
}

impl BatchRenameForm {
    pub fn new(paths: Vec<PathBuf>) -> Self {
        Self {
            paths,
            mode: BatchRenameMode::FindReplace,
            find: String::new(),
            replace: String::new(),
            use_regex: false,
            case_sensitive: false,
            prefix: String::new(),
            suffix: String::new(),
            num_start: 1,
            num_step: 1,
            num_pad: 3,
            num_separator: "_".into(),
            num_keep_name: true,
            case_mode: CaseMode::Lowercase,
            stem_only: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BatchPreviewRow {
    pub src: PathBuf,
    pub old_name: String,
    pub new_name: String,
    pub changed: bool,
    pub conflict: Option<String>,
}

fn split_stem_ext(name: &str, is_dir: bool) -> (&str, &str) {
    if is_dir {
        return (name, "");
    }
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, ext),
        _ => (name, ""),
    }
}

fn join_stem_ext(stem: &str, ext: &str) -> String {
    if ext.is_empty() {
        stem.to_string()
    } else {
        format!("{stem}.{ext}")
    }
}

fn apply_case(s: &str, mode: CaseMode) -> String {
    match mode {
        CaseMode::Lowercase => s.to_lowercase(),
        CaseMode::Uppercase => s.to_uppercase(),
        CaseMode::TitleCase => {
            let mut out = String::with_capacity(s.len());
            let mut new_word = true;
            for ch in s.chars() {
                if ch.is_alphanumeric() {
                    if new_word {
                        for uc in ch.to_uppercase() {
                            out.push(uc);
                        }
                        new_word = false;
                    } else {
                        for lc in ch.to_lowercase() {
                            out.push(lc);
                        }
                    }
                } else {
                    out.push(ch);
                    new_word = true;
                }
            }
            out
        }
        CaseMode::SnakeCase => normalize_sep(s, '_'),
        CaseMode::KebabCase => normalize_sep(s, '-'),
    }
}

fn normalize_sep(s: &str, sep: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_sep = true;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            last_sep = false;
        } else if !last_sep {
            out.push(sep);
            last_sep = true;
        }
    }
    while out.ends_with(sep) {
        out.pop();
    }
    out
}

pub fn preview_batch_rename(form: &BatchRenameForm) -> Result<Vec<BatchPreviewRow>, String> {
    let compiled_re =
        if form.mode == BatchRenameMode::FindReplace && form.use_regex && !form.find.is_empty() {
            Some(
                RegexBuilder::new(&form.find)
                    .case_insensitive(!form.case_sensitive)
                    .build()
                    .map_err(|e| format!("Regex inválida: {e}"))?,
            )
        } else {
            None
        };

    let source_set: AHashSet<&Path> = form.paths.iter().map(|p| p.as_path()).collect();
    let mut seen_targets: AHashSet<PathBuf> = AHashSet::new();
    let mut rows = Vec::with_capacity(form.paths.len());

    for (idx, src) in form.paths.iter().enumerate() {
        let old_name = src
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_dir = fs::symlink_metadata(src).is_ok_and(|m| m.is_dir());
        let (stem, ext) = if form.stem_only {
            split_stem_ext(&old_name, is_dir)
        } else {
            (old_name.as_str(), "")
        };

        let new_stem = match form.mode {
            BatchRenameMode::FindReplace => {
                if form.find.is_empty() {
                    stem.to_string()
                } else if let Some(ref re) = compiled_re {
                    re.replace_all(stem, form.replace.as_str()).into_owned()
                } else if form.case_sensitive {
                    stem.replace(&form.find, &form.replace)
                } else {
                    replace_ci(stem, &form.find, &form.replace)
                }
            }
            BatchRenameMode::PrefixSuffix => format!("{}{}{}", form.prefix, stem, form.suffix),
            BatchRenameMode::Numbering => {
                let n = form.num_start + idx * form.num_step.max(1);
                let num_str = format!("{n:0width$}", width = form.num_pad.clamp(1, 8));
                if form.num_keep_name {
                    format!("{}{}{}", num_str, form.num_separator, stem)
                } else if form.prefix.is_empty() {
                    num_str
                } else {
                    format!("{}{}{}", form.prefix, form.num_separator, num_str)
                }
            }
            BatchRenameMode::CaseTransform => apply_case(stem, form.case_mode),
        };

        let new_name = join_stem_ext(&new_stem, ext);
        let changed = new_name != old_name;
        let parent = src.parent().unwrap_or_else(|| Path::new("/"));
        let dst = parent.join(&new_name);

        let conflict = if new_name.trim().is_empty()
            || new_name.contains(['/', '\0'])
            || src.ancestors().skip(1).any(|a| source_set.contains(a))
            || new_name == "."
            || new_name == ".."
        {
            Some("Nome inválido".into())
        } else if !seen_targets.insert(dst.clone()) {
            Some("Duplicado no lote".into())
        } else if changed
            && !source_set.contains(dst.as_path())
            && (dst.exists() || fs::symlink_metadata(&dst).is_ok())
        {
            Some("Já existe no disco".into())
        } else {
            None
        };

        rows.push(BatchPreviewRow {
            src: src.clone(),
            old_name,
            new_name,
            changed,
            conflict,
        });
    }

    Ok(rows)
}

fn replace_ci(input: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return input.to_string();
    }
    let re = RegexBuilder::new(&regex::escape(needle))
        .case_insensitive(true)
        .build();
    match re {
        Ok(r) => r
            .replace_all(input, regex::NoExpand(replacement))
            .into_owned(),
        Err(_) => input.to_string(),
    }
}

/// Two-phase atomic batch rename: `src -> temp` then `temp -> dst`.
/// Prevents clobbering during cyclic or overlapping renames (`a->b`, `b->a`)
/// and rolls back automatically on any error.
pub fn execute_batch_rename(rows: &[BatchPreviewRow]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if let Some(c) = rows.iter().find(|r| r.conflict.is_some()) {
        return Err(format!(
            "Conflito em '{}': {}",
            c.old_name,
            c.conflict.as_deref().unwrap_or("erro")
        ));
    }

    let sources: AHashSet<_> = rows.iter().map(|r| r.src.as_path()).collect();
    for r in rows {
        if r.new_name.trim().is_empty()
            || r.new_name.contains(['/', '\0'])
            || matches!(r.new_name.as_str(), "." | "..")
            || r.src.ancestors().skip(1).any(|a| sources.contains(a))
        {
            return Err("Nome inválido ou caminhos aninhados".into());
        }
    }
    let ops: Vec<(PathBuf, PathBuf)> = rows
        .iter()
        .filter(|r| r.changed)
        .filter_map(|r| {
            let parent = r.src.parent()?;
            Some((r.src.clone(), parent.join(&r.new_name)))
        })
        .collect();

    if ops.is_empty() {
        return Ok(Vec::new());
    }

    let pid = std::process::id();
    let stamp = crate::model::now_unix_secs();
    let mut staged: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::with_capacity(ops.len());

    // Phase 1: move all sources to unique temp names
    for (i, (src, dst)) in ops.into_iter().enumerate() {
        let parent = src.parent().unwrap_or_else(|| Path::new("/"));
        let tmp = parent.join(format!(".kiba-br-{pid}-{stamp}-{i}"));
        if let Err(e) = crate::ops::rename_new(&src, &tmp) {
            let mut errors = vec![];
            for (orig, t, _) in staged.into_iter().rev() {
                if let Err(err) = crate::ops::rename_new(&t, &orig) {
                    errors.push(format!("{}: {err}", t.display()));
                }
            }
            return Err(format!(
                "Falha na fase 1 ({}): {e} {}",
                src.display(),
                errors.join(", ")
            ));
        }
        staged.push((src, tmp, dst));
    }

    // Phase 2: move temps to final destinations
    let mut completed: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(staged.len());
    for i in 0..staged.len() {
        let (ref orig, ref tmp, ref dst) = staged[i];
        if let Err(e) = crate::ops::rename_new(tmp, dst) {
            // Unwind the second phase into temporary slots first, including cycles.
            let mut errors = vec![];
            for (_, t, d) in staged[..i].iter().rev() {
                if let Err(err) = crate::ops::rename_new(d, t) {
                    errors.push(format!("{}: {err}", d.display()))
                }
            }
            for (o, t, _) in staged.iter().rev() {
                if let Err(err) = crate::ops::rename_new(t, o) {
                    errors.push(format!("{}: {err}", t.display()))
                }
            }
            return Err(format!(
                "Falha na fase 2 ({}): {e} {}",
                orig.display(),
                errors.join(", ")
            ));
        }
        completed.push((orig.clone(), dst.clone()));
    }

    Ok(completed)
}

pub fn undo_batch_rename(pairs: &[(PathBuf, PathBuf)]) -> Result<usize, String> {
    let own: AHashSet<_> = pairs.iter().map(|(_, d)| d).collect();
    for (orig, _) in pairs {
        if !own.contains(orig) && fs::symlink_metadata(orig).is_ok() {
            return Err(format!("Destino ocupado: {}", orig.display()));
        }
    }
    let rows: Vec<BatchPreviewRow> = pairs
        .iter()
        .map(|(orig, dst)| BatchPreviewRow {
            src: dst.clone(),
            old_name: dst
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            new_name: orig
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            changed: true,
            conflict: None,
        })
        .collect();
    let done = execute_batch_rename(&rows)?;
    Ok(done.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_rename_regex_and_undo_roundtrip() {
        let base = std::env::temp_dir().join(format!("kiba-br-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let a = base.join("foto_01.png");
        let b = base.join("foto_02.png");
        fs::write(&a, b"1").unwrap();
        fs::write(&b, b"2").unwrap();

        let mut form = BatchRenameForm::new(vec![a.clone(), b.clone()]);
        form.mode = BatchRenameMode::FindReplace;
        form.use_regex = true;
        form.find = r"foto_(\d+)".into();
        form.replace = "acid-$1".into();

        let preview = preview_batch_rename(&form).unwrap();
        assert_eq!(preview[0].new_name, "acid-01.png");
        assert_eq!(preview[1].new_name, "acid-02.png");

        let pairs = execute_batch_rename(&preview).unwrap();
        assert!(base.join("acid-01.png").exists());
        assert!(base.join("acid-02.png").exists());

        undo_batch_rename(&pairs).unwrap();
        assert!(a.exists() && b.exists());
        let _ = fs::remove_dir_all(&base);
    }
}
