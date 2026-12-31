use ahash::{AHashMap, AHashSet};
use kiba_core::{
    BatchRenameForm, BatchRenameMode, CaseMode, PreviewKind, SearchOptions, SortColumn,
    TransferProgress, UndoOp, build_preview, build_tree_rows, copy_paths_tracked,
    create_empty_file, create_folder_immediate, execute_batch_rename, execute_undo_op,
    move_paths_tracked, preview_batch_rename, rename_item, search_recursive_dir,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

fn fresh_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiba-integ-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn inline_tree_and_natural_sort() {
    let root = fresh_dir("tree");
    let sub = root.join("sub");
    fs::create_dir(&sub).unwrap();
    fs::write(root.join("cap-10.txt"), b"x").unwrap();
    fs::write(root.join("cap-2.txt"), b"x").unwrap();
    fs::write(root.join("cap-1.txt"), b"x").unwrap();
    fs::write(sub.join("inside.rs"), b"fn main() {}").unwrap();

    let mut expanded = AHashSet::new();
    expanded.insert(sub.clone());

    let rows = build_tree_rows(
        &root,
        &expanded,
        false,
        SortColumn::Name,
        false,
        true,
        "",
        &AHashMap::new(),
    )
    .unwrap();

    let names: Vec<(&str, u16)> = rows
        .iter()
        .map(|r| (r.entry.name.as_str(), r.depth))
        .collect();
    assert_eq!(
        names,
        vec![
            ("sub", 0),
            ("inside.rs", 1),
            ("cap-1.txt", 0),
            ("cap-2.txt", 0),
            ("cap-10.txt", 0),
        ]
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn recursive_search_substring_and_regex() {
    let root = fresh_dir("search");
    let deep = root.join("a/b/c");
    fs::create_dir_all(&deep).unwrap();
    fs::write(root.join("alpha-01.md"), b"hello").unwrap();
    fs::write(deep.join("beta-42.rs"), b"fn x(){}").unwrap();
    fs::write(deep.join(".secret"), b"hid").unwrap();

    let stop = AtomicBool::new(false);
    let (hits, errs) = search_recursive_dir(&root, "beta", SearchOptions::default(), |_| {}, &stop);
    assert_eq!(errs, 0);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].entry.name.ends_with("beta-42.rs"));

    let (re_hits, _) = search_recursive_dir(
        &root,
        r".*-\d{2}\.(rs|md)$",
        SearchOptions {
            show_hidden: false,
            use_regex: true,
        },
        |_| {},
        &stop,
    );
    assert_eq!(re_hits.len(), 2);

    let (hid_hits, _) = search_recursive_dir(
        &root,
        "secret",
        SearchOptions {
            show_hidden: true,
            use_regex: false,
        },
        |_| {},
        &stop,
    );
    assert_eq!(hid_hits.len(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn copy_move_rename_and_undo_roundtrip() {
    let root = fresh_dir("undo");
    let src_dir = root.join("src");
    let dst_dir = root.join("dst");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();

    let f = create_empty_file(&src_dir, "acid.txt").unwrap();
    fs::write(&f, b"hello acid").unwrap();

    // Copy + Undo Copy
    let prog = TransferProgress::new("copy");
    let copied = copy_paths_tracked(&[f.clone()], &dst_dir, &prog).unwrap();
    assert!(copied[0].exists());
    let out = execute_undo_op(UndoOp::Copy(copied.clone()));
    assert!(out.ok);
    assert!(!copied[0].exists());

    // Move + Undo Move
    let prog2 = TransferProgress::new("move");
    let moved = move_paths_tracked(&[f.clone()], &dst_dir, &prog2).unwrap();
    assert!(!f.exists() && moved[0].1.exists());
    let out2 = execute_undo_op(UndoOp::Move(moved));
    assert!(out2.ok);
    assert!(f.exists());

    // Rename + Undo Rename
    let renamed = rename_item(&f, "kiba.txt").unwrap();
    assert!(renamed.exists());
    let out3 = execute_undo_op(UndoOp::Rename {
        from: f.clone(),
        to: renamed.clone(),
    });
    assert!(out3.ok);
    assert!(f.exists() && !renamed.exists());

    // Mkdir + Undo Mkdir
    let created_dir = create_folder_immediate(&src_dir).unwrap();
    assert!(created_dir.is_dir());
    let out4 = execute_undo_op(UndoOp::Mkdir(created_dir.clone()));
    assert!(out4.ok);
    assert!(!created_dir.exists());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn bulk_rename_case_numbering_and_conflict_detection() {
    let root = fresh_dir("bulk");
    let f1 = root.join("My Photo One.jpg");
    let f2 = root.join("My Photo Two.jpg");
    fs::write(&f1, b"1").unwrap();
    fs::write(&f2, b"2").unwrap();

    let mut form = BatchRenameForm::new(vec![f1.clone(), f2.clone()]);
    form.mode = BatchRenameMode::CaseTransform;
    form.case_mode = CaseMode::SnakeCase;
    let prev = preview_batch_rename(&form).unwrap();
    assert_eq!(prev[0].new_name, "my_photo_one.jpg");
    assert_eq!(prev[1].new_name, "my_photo_two.jpg");

    let pairs = execute_batch_rename(&prev).unwrap();
    assert!(root.join("my_photo_one.jpg").exists());
    assert!(root.join("my_photo_two.jpg").exists());

    // Undo batch rename
    let undo_out = execute_undo_op(UndoOp::BatchRename(pairs));
    assert!(undo_out.ok);
    assert!(f1.exists() && f2.exists());

    // Collision detection
    let mut bad = BatchRenameForm::new(vec![f1.clone(), f2.clone()]);
    bad.mode = BatchRenameMode::FindReplace;
    bad.use_regex = true;
    bad.find = ".*".into();
    bad.replace = "same".into();
    let bad_prev = preview_batch_rename(&bad).unwrap();
    assert!(bad_prev.iter().any(|r| r.conflict.is_some()));
    assert!(execute_batch_rename(&bad_prev).is_err());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn preview_handles_text_binary_and_directory() {
    let root = fresh_dir("preview");
    let txt = root.join("notes.rs");
    let bin = root.join("raw.bin");
    fs::write(&txt, "fn main() {\n    println!(\"acid\");\n}\n").unwrap();
    fs::write(&bin, b"\x00\x01\x02\x03ELF\x00\xff").unwrap();

    let pt = build_preview(&txt).unwrap();
    assert!(matches!(pt.kind, PreviewKind::Text { .. }));

    let pb = build_preview(&bin).unwrap();
    assert!(matches!(pb.kind, PreviewKind::Binary { .. }));

    let pd = build_preview(&root).unwrap();
    assert!(matches!(
        pd.kind,
        PreviewKind::Directory { total_items: 2, .. }
    ));

    let _ = fs::remove_dir_all(&root);
}

use kiba_core::ops::{MoveError, MovePhase, move_new, move_staged};
use std::os::unix::fs::{PermissionsExt, symlink};
#[test]
fn move_and_rename_refuse_overwrite_existing_dest() {
    let d = fresh_dir("overwrite");
    let a = d.join("a");
    let b = d.join("b");
    fs::write(&a, "a").unwrap();
    fs::write(&b, "b").unwrap();
    assert!(move_new(&a, &b, &TransferProgress::new("")).is_err());
    assert!(rename_item(&a, "b").is_err());
    assert_eq!(fs::read(&b).unwrap(), b"b");
    assert_eq!(fs::read(&a).unwrap(), b"a");
}
#[test]
fn create_empty_file_rejects_broken_symlink() {
    let d = fresh_dir("broken");
    symlink("missing", d.join("link")).unwrap();
    assert!(create_empty_file(&d, "link").is_err());
    assert!(!d.join("missing").exists());
}
#[test]
fn copy_rejects_fifo_without_hanging() {
    use std::os::unix::ffi::OsStrExt;
    let d = fresh_dir("fifo");
    let f = d.join("pipe");
    let c = std::ffi::CString::new(f.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tx.send(copy_paths_tracked(&[f], &d, &TransferProgress::new("")))
            .unwrap()
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_secs(3))
            .unwrap()
            .unwrap_err()
            .message
            .contains("especial")
    );
}
#[test]
fn cancelled_copy_cleans_staging_with_readonly_subdir_0555() {
    let d = fresh_dir("cancel");
    let src = d.join("src");
    let ro = src.join("ro");
    fs::create_dir_all(&ro).unwrap();
    fs::write(ro.join("x"), "x").unwrap();
    fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
    let p = TransferProgress::new("");
    assert!(matches!(
        move_staged(&src, &d.join("dst"), &p, |_| p.cancel()),
        Err(MoveError::BeforePublish(_))
    ));
    assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    assert!(ro.join("x").exists());
    fs::set_permissions(ro, fs::Permissions::from_mode(0o700)).unwrap();
}
#[test]
fn cross_device_move_aborts_if_source_changes_and_reports_post_publish_cleanup_error() {
    let d = fresh_dir("exdev");
    let src = d.join("src");
    let dst = d.join("dst");
    fs::create_dir(&src).unwrap();
    let f = src.join("x");
    fs::write(&f, "old").unwrap();
    let p = TransferProgress::new("");
    assert!(matches!(
        move_staged(&src, &dst, &p, |phase| if phase == MovePhase::Copied {
            fs::write(&f, "edited").unwrap()
        }),
        Err(MoveError::BeforePublish(_))
    ));
    assert!(!dst.exists());
    assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    assert!(matches!(
        move_staged(&src, &dst, &p, |phase| if phase == MovePhase::Published {
            fs::write(src.join("new"), "new").unwrap()
        }),
        Err(MoveError::PublishedSourceCleanupFailed { .. })
    ));
    assert_eq!(fs::read(dst.join("x")).unwrap(), b"edited");
    assert_eq!(fs::read(src.join("new")).unwrap(), b"new");
}
#[test]
fn undo_rename_blocks_overwrite_and_returns_remaining() {
    let d = fresh_dir("renameundo");
    let from = d.join("a");
    let to = d.join("b");
    fs::write(&from, "new").unwrap();
    fs::write(&to, "old").unwrap();
    let out = execute_undo_op(UndoOp::Rename {
        from: from.clone(),
        to,
    });
    assert!(!out.ok);
    assert_eq!(fs::read(&from).unwrap(), b"new");
    fs::remove_file(from).unwrap();
    assert!(execute_undo_op(out.remaining.unwrap()).ok);
}
// Never change process-global XDG variables while other tests run.
fn trash_child(test: &str) -> bool {
    if std::env::var("KIBA_TEST_TRASH").as_deref() == Ok(test) {
        return true;
    }
    let dir = fresh_dir(test);
    assert!(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test])
            .env("KIBA_TEST_TRASH", test)
            .env("XDG_DATA_HOME", dir)
            .status()
            .unwrap()
            .success()
    );
    false
}
#[test]
fn undo_move_and_trash_preserve_pending_items_on_failure() {
    if !trash_child("undo_move_and_trash_preserve_pending_items_on_failure") {
        return;
    }
    let d = fresh_dir("moveundo");
    let a = d.join("a");
    let b = d.join("b");
    let c = d.join("c");
    let e = d.join("e");
    for x in [&a, &b, &e] {
        fs::write(x, "test").unwrap()
    }
    let out = execute_undo_op(UndoOp::Move(vec![(a.clone(), b.clone()), (c.clone(), e)]));
    assert!(!out.ok);
    assert!(c.exists());
    assert!(matches!(out.remaining,Some(UndoOp::Move(v)) if v==vec![(a.clone(),b)]));
    let mut names = kiba_core::move_to_trash_tracked(&[a.clone()]).unwrap();
    names.insert(0, "missing".into());
    let out = execute_undo_op(UndoOp::Trash(names));
    assert!(!out.ok);
    assert!(matches!(out.remaining,Some(UndoOp::Trash(v)) if v==["missing"]));
    assert!(a.exists());
    let out = execute_undo_op(UndoOp::Copy(vec![a, d.join("absent")]));
    assert!(matches!(out.remaining,Some(UndoOp::Copy(v)) if v.len()==1));
}
#[test]
fn trash_preserves_symlink_original_path_without_resolving_target() {
    if !trash_child("trash_preserves_symlink_original_path_without_resolving_target") {
        return;
    }
    let d = fresh_dir("trashlink");
    let link = d.join("link");
    fs::write(d.join("file"), "data").unwrap();
    symlink("file", &link).unwrap();
    let names = kiba_core::move_to_trash_tracked(&[link.clone()]).unwrap();
    kiba_core::restore_from_trash(&names).unwrap();
    assert_eq!(fs::read_link(&link).unwrap(), PathBuf::from("file"));
    let names = kiba_core::move_to_trash_tracked(&[link.clone()]).unwrap();
    symlink("missing", &link).unwrap();
    kiba_core::restore_from_trash(&names).unwrap();
    assert_eq!(fs::read_link(link).unwrap(), PathBuf::from("missing"));
}
fn row(src: PathBuf, name: &str) -> kiba_core::BatchPreviewRow {
    kiba_core::BatchPreviewRow {
        old_name: src.file_name().unwrap().to_string_lossy().into_owned(),
        src,
        new_name: name.into(),
        changed: true,
        conflict: None,
    }
}
#[test]
fn batch_rename_swap_ab_chain_abc_and_undo_blocks_overwrite() {
    let d = fresh_dir("chain");
    let a = d.join("a");
    let b = d.join("b");
    fs::write(&a, "A").unwrap();
    fs::write(&b, "B").unwrap();
    let pairs = execute_batch_rename(&[row(a.clone(), "b"), row(b.clone(), "a")]).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"B");
    assert!(execute_undo_op(UndoOp::BatchRename(pairs)).ok);
    let pairs = execute_batch_rename(&[row(a.clone(), "b"), row(b.clone(), "c")]).unwrap();
    fs::write(&a, "occupied").unwrap();
    let out = execute_undo_op(UndoOp::BatchRename(pairs));
    assert!(!out.ok);
    assert_eq!(fs::read(&a).unwrap(), b"occupied");
    fs::remove_file(&a).unwrap();
    assert!(execute_undo_op(out.remaining.unwrap()).ok);
    assert_eq!(fs::read(&a).unwrap(), b"A");
}
#[test]
fn batch_rename_rejects_nested_paths_and_phase2_rollback_restores_all() {
    let d = fresh_dir("nested");
    let a = d.join("a");
    let b = d.join("b");
    let c = d.join("c");
    for p in [&a, &b, &c] {
        fs::write(p, p.as_os_str().as_encoded_bytes()).unwrap()
    }
    assert!(execute_batch_rename(&[row(d.clone(), "other"), row(a.clone(), "b")]).is_err());
    assert!(execute_batch_rename(&[row(a.clone(), "bad\0")]).is_err());
    fs::write(d.join("occupied"), "x").unwrap();
    let err = execute_batch_rename(&[
        row(a.clone(), "b"),
        row(b.clone(), "a"),
        row(c.clone(), "occupied"),
    ])
    .unwrap_err();
    assert!(err.contains("fase 2"));
    for p in [&a, &b, &c] {
        assert_eq!(fs::read(p).unwrap(), p.as_os_str().as_encoded_bytes())
    }
    assert_eq!(fs::read_dir(d).unwrap().count(), 4);
}
