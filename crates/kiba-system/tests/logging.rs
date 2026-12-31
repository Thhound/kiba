#[test]
fn logging_rotates_file_over_limit_in_temp_xdg_state_home() {
    if std::env::var_os("KIBA_LOG_CHILD").is_some() {
        kiba_system::logging::install();
        let _ = std::panic::catch_unwind(|| {
            panic!("ssh://test:password@192.168.1.2 private_file_content")
        });
        return;
    }
    let root = std::env::temp_dir().join(format!("kiba-test-log-{}", std::process::id()));
    let dir = root.join("kiba");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("kiba.log");
    std::fs::write(&path, vec![0; 2097153]).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("KIBA_LOG_CHILD", "1")
        .env("XDG_STATE_HOME", &root)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        std::fs::metadata(dir.join("kiba.log.1")).unwrap().len(),
        2097153
    );
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("panic:") && text.contains("logging.rs"));
    for secret in ["password", "192.168", "private_file_content"] {
        assert!(!text.contains(secret));
    }
    std::fs::remove_dir_all(root).unwrap();
}
