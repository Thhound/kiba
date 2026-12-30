use kiba_system::{SshBookmark, parse_gvfs_sftp_path};
use std::path::{Path, PathBuf};

/// Produces clickable `(label, full_path)` breadcrumb segments,
/// supporting pretty `~` home prefix and GVFS SFTP mounts.
pub fn build_breadcrumbs(
    dir: &Path,
    home: &str,
    ssh_bookmarks: &[SshBookmark],
) -> Vec<(String, PathBuf)> {
    let mut segs = Vec::new();

    if let Some((label, mount_root, sub)) = parse_gvfs_sftp_path(dir, ssh_bookmarks) {
        segs.push((format!("󰣀 {label}"), mount_root.clone()));
        let mut acc = mount_root;
        for comp in sub.components() {
            let part = comp.as_os_str().to_string_lossy().into_owned();
            if part == "/" || part.is_empty() {
                continue;
            }
            acc = acc.join(&part);
            segs.push((part, acc.clone()));
        }
        return segs;
    }

    let home_pb = PathBuf::from(home);
    if dir == home_pb {
        segs.push(("~".into(), home_pb));
        return segs;
    }
    if let Ok(rel) = dir.strip_prefix(&home_pb) {
        segs.push(("~".into(), home_pb.clone()));
        let mut acc = home_pb;
        for comp in rel.components() {
            let part = comp.as_os_str().to_string_lossy().into_owned();
            if part == "/" || part.is_empty() {
                continue;
            }
            acc = acc.join(&part);
            segs.push((part, acc.clone()));
        }
        return segs;
    }

    segs.push(("/".into(), PathBuf::from("/")));
    let mut acc = PathBuf::from("/");
    for comp in dir.components() {
        let part = comp.as_os_str().to_string_lossy().into_owned();
        if part == "/" || part.is_empty() {
            continue;
        }
        acc = acc.join(&part);
        segs.push((part, acc.clone()));
    }
    segs
}
