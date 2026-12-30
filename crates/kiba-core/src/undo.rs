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
    pub message: String,
    pub focus_path: Option<PathBuf>,
}

pub fn execute_undo_op(op: UndoOp) -> UndoOutcome {
    match op {
        UndoOp::Rename { from, to } => match fs::rename(&to, &from) {
            Ok(()) => UndoOutcome {
                ok: true,
                message: format!(
                    "Desfeito: renomeado de volta para {}",
                    from.file_name().unwrap_or_default().to_string_lossy()
                ),
                focus_path: Some(from),
            },
            Err(e) => UndoOutcome {
                ok: false,
                message: format!("Não foi possível desfazer renomeação: {e}"),
                focus_path: None,
            },
        },
        UndoOp::BatchRename(pairs) => match crate::batch_rename::undo_batch_rename(&pairs) {
            Ok(n) => UndoOutcome {
                ok: true,
                message: format!("Desfeito: {n} itens restaurados ao nome original"),
                focus_path: pairs.first().map(|(orig, _)| orig.clone()),
            },
            Err(e) => UndoOutcome {
                ok: false,
                message: format!("Erro ao desfazer renomeação em lote: {e}"),
                focus_path: None,
            },
        },
        UndoOp::Move(pairs) => {
            let prog = TransferProgress::new("Desfazendo");
            let mut restored = 0usize;
            for (orig, dst) in pairs.iter().rev() {
                if let Some(parent) = orig.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if move_new(dst, orig, &prog).is_ok() {
                    restored += 1;
                }
            }
            UndoOutcome {
                ok: restored > 0,
                message: format!("Desfeito: {restored} item(ns) movido(s) de volta"),
                focus_path: pairs.first().map(|(o, _)| o.clone()),
            }
        }
        UndoOp::Copy(created) => {
            let mut removed = 0usize;
            for p in created.iter().rev() {
                if remove_path_any(p).is_ok() {
                    removed += 1;
                }
            }
            UndoOutcome {
                ok: removed > 0,
                message: format!("Desfeito: {removed} cópia(s) removida(s)"),
                focus_path: None,
            }
        }
        UndoOp::Mkdir(p) => match fs::remove_dir(&p) {
            Ok(()) => UndoOutcome {
                ok: true,
                message: "Desfeito: pasta removida".into(),
                focus_path: p.parent().map(|d| d.to_path_buf()),
            },
            Err(e) => UndoOutcome {
                ok: false,
                message: format!("Não foi possível remover pasta criada: {e}"),
                focus_path: None,
            },
        },
        UndoOp::CreateFile(p) => match fs::remove_file(&p) {
            Ok(()) => UndoOutcome {
                ok: true,
                message: "Desfeito: arquivo removido".into(),
                focus_path: p.parent().map(|d| d.to_path_buf()),
            },
            Err(e) => UndoOutcome {
                ok: false,
                message: format!("Não foi possível remover arquivo criado: {e}"),
                focus_path: None,
            },
        },
        UndoOp::Trash(names) => match restore_from_trash(&names) {
            Ok(n) => UndoOutcome {
                ok: true,
                message: format!("Desfeito: {n} item(ns) restaurado(s) da Lixeira"),
                focus_path: None,
            },
            Err(e) => UndoOutcome {
                ok: false,
                message: format!("Erro restaurando da Lixeira: {e}"),
                focus_path: None,
            },
        },
    }
}
