use crate::ops::{TransferProgress, move_new, remove_path_any};
use crate::trash::restore_from_trash;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub enum UndoOp {
    Rename { from: PathBuf, to: PathBuf },
    BatchRename(Vec<(PathBuf, PathBuf)>),
    Move(Vec<(PathBuf, PathBuf)>),
    Copy(Vec<PathBuf>),
    Mkdir(PathBuf),
    CreateFile(PathBuf),
    Trash(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct UndoOutcome {
    pub ok: bool,
    pub remaining: Option<UndoOp>,
    pub message: String,
    pub focus_path: Option<PathBuf>,
}

fn outcome(result: Result<usize, String>, op: UndoOp, focus_path: Option<PathBuf>) -> UndoOutcome {
    match result {
        Ok(n) => UndoOutcome {
            ok: true,
            message: format!("Desfeito: {n} item(ns)"),
            remaining: None,
            focus_path,
        },
        Err(message) => UndoOutcome {
            ok: false,
            message,
            remaining: Some(op),
            focus_path: None,
        },
    }
}
fn undo_many<T>(
    items: Vec<T>,
    wrap: fn(Vec<T>) -> UndoOp,
    mut undo: impl FnMut(&T) -> Result<(), String>,
) -> UndoOutcome {
    let total = items.len();
    let mut pending = vec![];
    let mut first = None;
    for item in items.into_iter().rev() {
        if let Err(e) = undo(&item) {
            pending.push(item);
            first.get_or_insert(e);
        }
    }
    pending.reverse();
    let result = match first {
        Some(e) => Err(format!(
            "{} desfeitos, {} falharam: {e}",
            total - pending.len(),
            pending.len()
        )),
        None => Ok(total),
    };
    outcome(result, wrap(pending), None)
}
pub fn execute_undo_op(op: UndoOp) -> UndoOutcome {
    let (result, focus) = match &op {
        UndoOp::Rename { from, to } => (
            crate::ops::rename_new(to, from)
                .map(|_| 1)
                .map_err(|e| e.to_string()),
            Some(from.clone()),
        ),
        UndoOp::BatchRename(pairs) => (
            crate::batch_rename::undo_batch_rename(pairs),
            pairs.first().map(|p| p.0.clone()),
        ),
        UndoOp::Mkdir(path) => (
            fs::remove_dir(path).map(|_| 1).map_err(|e| e.to_string()),
            path.parent().map(PathBuf::from),
        ),
        UndoOp::CreateFile(path) => (
            fs::remove_file(path).map(|_| 1).map_err(|e| e.to_string()),
            path.parent().map(PathBuf::from),
        ),
        UndoOp::Trash(names) => match restore_from_trash(names) {
            Ok(n) => (Ok(n), None),
            Err(e) => return outcome(Err(e.message), UndoOp::Trash(e.pending), None),
        },
        _ => {
            return match op {
                UndoOp::Copy(paths) => undo_many(paths, UndoOp::Copy, |p| remove_path_any(p)),
                UndoOp::Move(pairs) => {
                    let prog = TransferProgress::new("Desfazendo");
                    undo_many(pairs, UndoOp::Move, |(orig, dst)| {
                        if let Some(parent) = orig.parent() {
                            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                        }
                        move_new(dst, orig, &prog).map_err(|e| e.to_string())
                    })
                }
                _ => unreachable!(),
            };
        }
    };
    outcome(result, op, focus)
}
