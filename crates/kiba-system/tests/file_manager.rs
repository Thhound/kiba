use kiba_system::file_manager::{parse_paths, serve};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn cli_parses_select_and_percent_encoded_file_uris_with_spaces_and_accents() {
    let root = std::env::temp_dir().join(format!("kiba-test-cli-{}", std::process::id()));
    let folder = root.join("Minha área");
    fs::create_dir_all(&folder).unwrap();
    let uri = format!("file://{}/Minha%20%C3%A1rea/a%20b.png", root.display());
    let windows = parse_paths([
        "--select".into(),
        uri.into(),
        folder.join("b").into(),
        root.join("x").into(),
    ])
    .unwrap();
    assert_eq!(windows.len(), 2);
    assert_eq!(windows[&folder], [folder.join("a b.png"), folder.join("b")]);
    assert_eq!(
        parse_paths([folder.clone().into(), root.clone().into()])
            .unwrap()
            .len(),
        2
    );
    assert!(parse_paths(["file://example.org/x".into()]).is_err());
    assert!(parse_paths(["--select".into()]).is_err());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn file_manager1_idle_timer_resets_on_second_call_in_dbus_run_session() {
    let root = std::env::temp_dir().join(format!("kiba-test-bus-{}", std::process::id()));
    if let Some(exe) = std::env::var_os("KIBA_TEST_STUB") {
        serve(exe.into()).unwrap();
        return;
    }
    fs::create_dir_all(&root).unwrap();
    let stub = root.join("stub");
    fs::write(&stub, "#!/bin/sh\nprintf '%s\\n' \"$@\" >> calls\n").unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).unwrap();
    let status = Command::new("dbus-run-session")
        .arg("--")
        .arg("sh")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/file_manager_idle.sh"
        ))
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "file_manager1_idle_timer_resets_on_second_call_in_dbus_run_session",
        ])
        .current_dir(&root)
        .env("KIBA_TEST_STUB", stub)
        .status()
        .unwrap();
    assert!(status.success());
    let calls = fs::read_to_string(root.join("calls")).unwrap();
    assert!(calls.contains("--select\n--\n") && calls.contains("item 1"));
    fs::remove_dir_all(root).unwrap();
}
