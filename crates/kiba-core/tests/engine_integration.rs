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
