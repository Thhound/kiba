//! Exercise desktop helpers in a child process with its own PATH and XDG config.
use kiba_system::{AppConfig, SshBookmark, desktop::open_wine, devices::mount_iso};
use std::{
    fs,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::Command,
};

fn executable(dir: &Path, name: &str, script: &str) {
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o700)
        .open(dir.join(name))
        .unwrap();
    writeln!(f, "#!/bin/sh\nset -eu\n{script}").unwrap();
}

#[test]
fn desktop_helpers() {
    if std::env::var_os("KIBA_DESKTOP_TEST_CHILD").is_some() {
        let root = std::env::current_dir().unwrap();
        let mut cfg = AppConfig::load();
        assert!(cfg.ssh_bookmarks.is_empty());
        use kiba_system::config::CustomTheme;
        let mut theme = CustomTheme {
            name: "Teste".into(),
            colors: ["111111", "222222", "FFFFFF", "AAFFEE", "EE5555"].map(String::from),
            radius: 12,
        };
        theme.save().unwrap();
        theme.save().unwrap();
        assert_eq!(CustomTheme::load_all()[0].colors, theme.colors);
        CustomTheme::delete(&theme.name).unwrap();
        assert!(CustomTheme::load_all().is_empty());
        let blank = CustomTheme {
            name: "   ".into(),
            ..theme.clone()
        };
        assert!(blank.save().is_err());
        theme.colors[2] = "111111".into();
        assert!(theme.save().is_err());
        cfg.icon_style = 2;
        cfg.zoom = [96, 288];
        cfg.directory_views
            .insert(root.clone(), kiba_core::ViewMode::Gallery);
        cfg.save().unwrap();
        let restored = AppConfig::load();
        assert_eq!(restored.icon_style, 2);
        assert_eq!(restored.zoom, [96, 288]);
        assert_eq!(
            restored.directory_views[&root],
            kiba_core::ViewMode::Gallery
        );
        cfg.ssh_bookmarks
            .push(SshBookmark::parse("demo@example.org:2222").unwrap());
        cfg.save().unwrap();
        assert_eq!(AppConfig::load().ssh_bookmarks[0].port, 2222);
        assert_eq!(
            fs::metadata("kiba/config.json")
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        // Fake topology and UDisks live on the isolated child PATH.
        let snapshot = kiba_system::scan_storage();
        let system = snapshot
            .devices
            .iter()
            .find(|d| d.device_path == "/dev/system-test")
            .unwrap();
        assert!(!system.can_detach);
        assert_eq!(
            system.mount_point.as_deref(),
            Some(std::path::Path::new("/"))
        );
        assert!(kiba_system::unmount_block_device("/dev/system-test").is_err());
        assert!(kiba_system::eject_block_device("/dev/system-test").is_err());
        assert!(kiba_system::unmount_block_device("/dev/unknown-test").is_err());
        assert!(!root.join("actions").exists());
        assert!(
            snapshot
                .devices
                .iter()
                .any(|d| d.device_path == "/dev/loop999999" && d.can_detach)
        );
        kiba_system::unmount_block_device("/dev/loop999999").unwrap();
        let iso = root.join("arquivo teste.iso");
        assert_eq!(mount_iso(&iso).unwrap(), Path::new("/media/test disc"));
        let actions = fs::read_to_string("actions").unwrap();
        assert!(actions.contains("loop-setup --read-only --no-partition-scan --file "));
        assert!(actions.contains("mount -b /dev/loop999999"));
        fs::write("fail", "").unwrap();
        assert!(mount_iso(&iso).is_err());
        assert!(
            fs::read_to_string("actions")
                .unwrap()
                .contains("loop-delete -b /dev/loop999999")
        );
        open_wine(&root.join("setup file.MSI")).unwrap();
        for _ in 0..100 {
            if fs::read_to_string("wine.log").unwrap_or_default()
                == format!("msiexec\n/i\n{}/setup file.MSI\n", root.display())
            {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("Wine did not receive expected arguments");
    }
    let root = std::env::temp_dir().join(format!("kiba-desktop-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::create_dir_all(root.join(".config/tana")).unwrap();
    fs::write(
        root.join(".config/tana/config.json"),
        r#"{"ssh_bookmarks":[{"name":"example","user":"demo","host":"example.org"}]}"#,
    )
    .unwrap();
    executable(
        &root,
        "lsblk",
        r#"
if test -f fail; then echo '{"blockdevices":[]}'; exit 0; fi
echo '{"blockdevices":[{"path":"/dev/nvme-test","children":[{"path":"/dev/system-test","fstype":"btrfs","mountpoint":"/var/log","mountpoints":["/var/log","/home","/"]}]},{"path":"/dev/loop999999","fstype":"iso9660","mountpoint":"/run/media/user/disc","mountpoints":["/run/media/user/disc"]}]}'
"#,
    );
    executable(
        &root,
        "udisksctl",
        r#"
echo "$*" >>actions
case "$1" in
loop-setup) echo "Mapped file $5 as /dev/loop999999." ;;
mount) test ! -f fail || exit 1; echo 'Mounted /dev/loop999999 at /media/test disc.' ;;
unmount|loop-delete) exit 0 ;;
*) exit 1 ;;
esac"#,
    );
    executable(&root, "wine", r#"printf '%s\n' "$@" >wine.log"#);
    let status = Command::new(std::env::current_exe().unwrap())
        .current_dir(&root)
        .args(["--exact", "desktop_helpers"])
        .env("KIBA_DESKTOP_TEST_CHILD", "1")
        .env("HOME", &root)
        .env("PATH", &root)
        .env("XDG_CONFIG_HOME", &root)
        .status()
        .unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(status.success());
}
