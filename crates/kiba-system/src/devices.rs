//! Linux storage & GVFS SFTP device discovery (`/proc/mounts`, `statvfs`, `lsblk`, `udisksctl`).

use crate::config::SshBookmark;
use kiba_core::partition_free_space_for;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct MountDevice {
    pub name: String,
    pub device_path: String,
    pub mount_point: Option<PathBuf>,
    pub fs_type: String,
    pub model: String,
    pub removable: bool,
    pub total_bytes: u64,
    pub avail_bytes: u64,
    pub is_network: bool,
    pub can_detach: bool,
}

impl MountDevice {
    pub fn used_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        let used = self.total_bytes.saturating_sub(self.avail_bytes);
        (used as f32 / self.total_bytes as f32).clamp(0.0, 1.0)
    }

    pub fn icon(&self) -> &'static str {
        if self.is_network {
            "󰣀"
        } else if self.removable {
            "󱊟"
        } else if self.device_path.contains("nvme") {
            "󰋊"
        } else {
            "󰆼"
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StorageSnapshot {
    pub devices: Vec<MountDevice>,
}

#[derive(Deserialize)]
struct LsblkRoot {
    #[serde(default)]
    blockdevices: Vec<LsblkNode>,
}

#[derive(Deserialize)]
struct LsblkNode {
    name: Option<String>,
    path: Option<String>,
    label: Option<String>,
    fstype: Option<String>,
    mountpoint: Option<String>,
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
    model: Option<String>,
    rm: Option<bool>,
    size: Option<u64>,
    #[serde(default)]
    children: Vec<LsblkNode>,
}

fn unescape_mount_path(s: &str) -> String {
    s.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

impl LsblkNode {
    fn mounts(&self) -> impl Iterator<Item = &str> {
        self.mountpoints
            .iter()
            .flatten()
            .map(String::as_str)
            .chain(self.children.iter().flat_map(|c| c.all_mounts()))
    }
    fn all_mounts(&self) -> Vec<&str> {
        self.mounts().collect()
    }
}

fn allowed_volume(path: &str) -> bool {
    let p = Path::new(path);
    ["/run/media", "/media", "/mnt"]
        .iter()
        .any(|root| p.starts_with(root) && p != Path::new(root))
}

fn detachable(node: &LsblkNode) -> bool {
    let mounts = node.all_mounts();
    !mounts.is_empty() && mounts.iter().all(|m| allowed_volume(m))
}

// Always re-read the kernel's block topology before changing a mount.
// Unknown devices, system volumes and their shared parent disks fail closed.
fn authorize_detach(dev: &str, power_off: bool) -> Result<(), String> {
    let denied = "Volume protegido ou indisponível para desmontagem".to_string();
    let out = Command::new("lsblk")
        .args(["-J", "--tree", "-o", "PATH,MOUNTPOINTS,RM"])
        .output()
        .map_err(|_| denied.clone())?;
    if !out.status.success() {
        return Err(denied);
    }
    let tree: LsblkRoot = serde_json::from_slice(&out.stdout).map_err(|_| denied.clone())?;
    if tree.blockdevices.iter().any(|disk| {
        let Some(node) = std::iter::once(disk)
            .chain(&disk.children)
            .find(|n| n.path.as_deref() == Some(dev))
        else {
            return false;
        };
        detachable(disk)
            && detachable(node)
            && node.children.is_empty()
            && (!power_off || (disk.rm == Some(true) && disk.all_mounts().len() == 1))
    }) {
        Ok(())
    } else {
        Err(denied)
    }
}

pub fn scan_storage() -> StorageSnapshot {
    let mut devices = Vec::new();
    let mut seen_mounts: HashSet<PathBuf> = HashSet::new();

    // 1. Try `lsblk -J -b` for rich block hardware + unmounted partitions
    if let Ok(out) = Command::new("lsblk")
        .args([
            "-J",
            "-b",
            "-o",
            "NAME,PATH,LABEL,FSTYPE,MOUNTPOINT,MOUNTPOINTS,MODEL,RM,SIZE",
        ])
        .output()
    {
        if out.status.success() {
            if let Ok(parsed) = serde_json::from_slice::<LsblkRoot>(&out.stdout) {
                for disk in parsed.blockdevices {
                    let detachable_disk = detachable(&disk);
                    let single = disk.all_mounts().len() == 1;
                    let disk_model = disk.model.clone().unwrap_or_default().trim().to_string();
                    let disk_rm = disk.rm.unwrap_or(false);
                    let mut nodes = Vec::new();
                    if disk.children.is_empty() {
                        nodes.push(disk);
                    } else {
                        nodes.extend(disk.children);
                    }
                    for part in nodes {
                        let can_detach =
                            detachable_disk && detachable(&part) && part.children.is_empty();
                        let fs_type = part.fstype.clone().unwrap_or_default();
                        if fs_type.is_empty() || fs_type == "swap" || fs_type == "zram" {
                            continue;
                        }
                        let dev_path = part.path.unwrap_or_else(|| {
                            format!("/dev/{}", part.name.clone().unwrap_or_default())
                        });
                        if dev_path.contains("zram")
                            || (dev_path.contains("loop")
                                && !matches!(fs_type.as_str(), "iso9660" | "udf"))
                        {
                            continue;
                        }
                        // lsblk can report a subvolume such as /var/log first.
                        // Keep the hardware metadata on the system volume.
                        let mount_point = if fs_type == "btrfs"
                            && part.mountpoints.iter().flatten().any(|mp| mp == "/")
                        {
                            Some("/".to_owned())
                        } else {
                            part.mountpoint
                        }
                        .filter(|m| !m.is_empty() && m != "[SWAP]")
                        .map(PathBuf::from);
                        if let Some(ref mp) = mount_point {
                            if mp.starts_with("/boot") || mp.starts_with("/efi") {
                                continue;
                            }
                            seen_mounts.insert(mp.clone());
                        }
                        let (avail, total) = mount_point
                            .as_deref()
                            .and_then(partition_free_space_for)
                            .unwrap_or((0, part.size.unwrap_or(0)));

                        let label = part
                            .label
                            .filter(|l| !l.trim().is_empty())
                            .or_else(|| {
                                mount_point.as_ref().map(|mp| {
                                    if mp == Path::new("/") {
                                        "Sistema (/)".into()
                                    } else {
                                        mp.file_name()
                                            .map(|s| s.to_string_lossy().into_owned())
                                            .unwrap_or_else(|| mp.to_string_lossy().into_owned())
                                    }
                                })
                            })
                            .unwrap_or_else(|| part.name.unwrap_or_else(|| dev_path.clone()));

                        devices.push(MountDevice {
                            name: label,
                            device_path: dev_path,
                            mount_point,
                            fs_type,
                            model: disk_model.clone(),
                            can_detach,
                            removable: single && disk_rm && part.rm.unwrap_or(disk_rm),
                            total_bytes: total,
                            avail_bytes: avail,
                            is_network: false,
                        });
                    }
                }
            }
        }
    }

    // 2. Fallback / supplement with `/proc/mounts` (catches GVFS SFTP, FUSE, NFS, CIFS)
    if let Ok(mounts) = fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            let mut parts = line.split_whitespace();
            let Some(dev) = parts.next() else { continue };
            let Some(mp_raw) = parts.next() else { continue };
            let Some(fs_type) = parts.next() else {
                continue;
            };

            let mp = PathBuf::from(unescape_mount_path(mp_raw));
            if seen_mounts.contains(&mp) {
                continue;
            }
            let is_gvfs = is_gvfs_path(&mp);
            let is_net = is_gvfs || matches!(fs_type, "cifs" | "nfs" | "nfs4" | "fuse.sshfs");
            let is_real_disk = dev.starts_with("/dev/")
                && !dev.starts_with("/dev/loop")
                && !dev.starts_with("/dev/zram")
                && !mp.starts_with("/boot")
                && !mp.starts_with("/efi");

            if !is_net && !is_real_disk {
                continue;
            }

            let (avail, total) = partition_free_space_for(&mp).unwrap_or((0, 0));
            let name = if mp == Path::new("/") {
                "Sistema (/)".into()
            } else {
                mp.file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| mp.to_string_lossy().into_owned())
            };
            seen_mounts.insert(mp.clone());
            devices.push(MountDevice {
                name,
                device_path: dev.to_string(),
                mount_point: Some(mp),
                fs_type: fs_type.to_string(),
                model: if is_net { "Rede".into() } else { String::new() },
                removable: false,
                total_bytes: total,
                avail_bytes: avail,
                can_detach: false,
                is_network: is_net,
            });
        }
    }

    collapse_btrfs_mounts(&mut devices);
    StorageSnapshot { devices }
}

// /proc/mounts lists each subvolume separately, including when lsblk is unavailable.
fn collapse_btrfs_mounts(devices: &mut Vec<MountDevice>) {
    let mut seen = HashSet::new();
    for device in devices.iter() {
        if device.fs_type == "btrfs" && device.mount_point.as_deref() == Some(Path::new("/")) {
            seen.insert(device.device_path.clone());
        }
    }
    devices.retain(|device| {
        device.fs_type != "btrfs"
            || device.mount_point.as_deref() == Some(Path::new("/"))
            || seen.insert(device.device_path.clone())
    });
}

#[test]
fn btrfs_subvolumes_share_one_device() {
    let volume = |dev: &str, mp: &str| MountDevice {
        name: mp.into(),
        device_path: dev.into(),
        mount_point: Some(mp.into()),
        fs_type: "btrfs".into(),
        model: String::new(),
        removable: false,
        total_bytes: 0,
        avail_bytes: 0,
        is_network: false,
        can_detach: false,
    };
    let mut devices = vec![
        volume("/dev/nvme0n1p2", "/var/log"),
        volume("/dev/nvme0n1p2", "/"),
        volume("/dev/nvme0n1p2", "/home"),
        volume("/dev/nvme0n1p3", "/data"),
        volume("/dev/nvme0n1p3", "/data/photos"),
    ];
    collapse_btrfs_mounts(&mut devices);
    assert_eq!(devices.len(), 2);
    assert_eq!(devices[0].name, "/");
    assert_eq!(devices[1].name, "/data");
}

pub fn mount_block_device(dev_path: &str) -> Result<PathBuf, String> {
    let out = Command::new("udisksctl")
        .env("LC_ALL", "C")
        .args(["mount", "-b", dev_path])
        .output()
        .map_err(|e| format!("Falha chamando udisksctl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    if let Some((_, rest)) = stdout.split_once(" at ") {
        let p = rest.trim().trim_end_matches('.');
        return Ok(PathBuf::from(p));
    }
    Err("Montado, mas ponto de montagem não retornado".into())
}

// Keep ownership local to this process. A reused loop number must never
// cause an unrelated disk image to be detached.
static ISO_LOOPS: std::sync::Mutex<Vec<(String, PathBuf)>> = std::sync::Mutex::new(Vec::new());

fn loop_backing(dev: &str) -> Option<PathBuf> {
    let id = dev.strip_prefix("/dev/loop")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let path = fs::read_to_string(format!("/sys/block/loop{id}/loop/backing_file")).ok()?;
    Some(path.trim_end_matches('\n').into())
}

pub fn unmount_block_device(dev_path: &str) -> Result<(), String> {
    authorize_detach(dev_path, false)?;
    let out = Command::new("udisksctl")
        .args(["unmount", "-b", dev_path, "--no-user-interaction"])
        .output()
        .map_err(|e| format!("Falha chamando udisksctl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let owned = ISO_LOOPS.lock().ok().and_then(|mut list| {
        let i = list.iter().position(|(dev, _)| dev == dev_path)?;
        Some(list.swap_remove(i).1)
    });
    if let Some(path) = owned {
        if loop_backing(dev_path).as_ref() == Some(&path) {
            let result = Command::new("udisksctl")
                .args(["loop-delete", "-b", dev_path])
                .output()
                .map_err(|e| e.to_string())?;
            if !result.status.success() {
                return Err(format!(
                    "ISO desmontada, falha ao liberar dispositivo: {}",
                    String::from_utf8_lossy(&result.stderr)
                ));
            }
        }
    }
    Ok(())
}

pub fn eject_block_device(dev_path: &str) -> Result<(), String> {
    authorize_detach(dev_path, true)?;
    unmount_block_device(dev_path)?;
    let out = Command::new("udisksctl")
        .args(["power-off", "-b", dev_path, "--no-user-interaction"])
        .output()
        .map_err(|e| format!("Falha chamando udisksctl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

pub fn is_gvfs_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.contains("/gvfs/")
}

pub fn gvfs_sftp_mount_root(bm: &SshBookmark) -> Option<PathBuf> {
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;
    let gvfs = PathBuf::from(runtime).join("gvfs");
    let rd = fs::read_dir(&gvfs).ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if matches_sftp(&name, bm) {
            return Some(entry.path());
        }
    }
    None
}

pub fn mount_ssh_bookmark(bm: &SshBookmark) -> Result<PathBuf, String> {
    if let Some(root) = gvfs_sftp_mount_root(bm) {
        let target = join_remote_sub(&root, &bm.remote_path);
        return Ok(if target.exists() { target } else { root });
    }
    let uri = if bm.port == 22 {
        format!("sftp://{}@{}/", bm.user, bm.host)
    } else {
        format!("sftp://{}@{}:{}/", bm.user, bm.host, bm.port)
    };
    let out = Command::new("gio")
        .args(["mount", &uri])
        .output()
        .map_err(|e| format!("gio mount falhou: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !stderr.contains("Already mounted") && !stderr.contains("Já montado") {
            return Err(format!("Erro montando SFTP: {}", stderr.trim()));
        }
    }
    if let Some(root) = gvfs_sftp_mount_root(bm) {
        let target = join_remote_sub(&root, &bm.remote_path);
        return Ok(if target.exists() { target } else { root });
    }
    Err("SFTP montado, mas diretório GVFS não localizado".into())
}

fn join_remote_sub(root: &Path, remote_path: &str) -> PathBuf {
    let trimmed = remote_path.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        root.to_path_buf()
    } else {
        root.join(trimmed)
    }
}

pub fn parse_gvfs_sftp_path(
    dir: &Path,
    bookmarks: &[SshBookmark],
) -> Option<(String, PathBuf, PathBuf)> {
    let s = dir.to_string_lossy();
    let idx = s.find("/gvfs/sftp:")?;
    let after = &s[idx + 6..];
    let mount_dir_name = after.split('/').next()?;
    let mount_root = PathBuf::from(&s[..idx + 6 + mount_dir_name.len()]);
    let sub = dir
        .strip_prefix(&mount_root)
        .unwrap_or_else(|_| Path::new(""))
        .to_path_buf();

    let label = bookmarks
        .iter()
        .find(|b| matches_sftp(mount_dir_name, b))
        .map(|b| b.name.clone())
        .unwrap_or_else(|| mount_dir_name.to_string());

    Some((label, mount_root, sub))
}

fn loop_path(output: &str) -> Result<&str, String> {
    let dev = output
        .trim()
        .trim_end_matches('.')
        .split_whitespace()
        .last()
        .unwrap_or("");
    dev.strip_prefix("/dev/loop")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map(|_| dev)
        .ok_or("UDisks não identificou o dispositivo da ISO".into())
}
pub fn mount_iso(path: &Path) -> Result<PathBuf, String> {
    let out = Command::new("udisksctl")
        .env("LC_ALL", "C")
        .args(["loop-setup", "--read-only", "--no-partition-scan", "--file"])
        .arg(path)
        .output()
        .map_err(|e| format!("Instale UDisks2: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().into());
    }
    let msg = String::from_utf8_lossy(&out.stdout);
    let dev = loop_path(&msg)?;
    let result = match mount_block_device(dev) {
        Ok(path) => Ok(path),
        Err(e) => {
            if let Some(mp) = scan_storage()
                .devices
                .into_iter()
                .find(|d| d.device_path == dev)
                .and_then(|d| d.mount_point)
            {
                Ok(mp)
            } else {
                let _ = Command::new("udisksctl")
                    .args(["loop-delete", "-b", dev])
                    .output();
                Err(e)
            }
        }
    };
    if result.is_ok() {
        if let Some(backing) = loop_backing(dev) {
            if let Ok(mut list) = ISO_LOOPS.lock() {
                list.retain(|(d, _)| d != dev);
                list.push((dev.into(), backing));
            }
        }
    }
    result
}

fn matches_sftp(name: &str, bm: &SshBookmark) -> bool {
    let Some(fields) = name.strip_prefix("sftp:") else {
        return false;
    };
    let value = |key: &str| {
        fields
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    value("host").is_some_and(|h| h.eq_ignore_ascii_case(&bm.host))
        && value("user") == Some(&bm.user)
        && value("port").unwrap_or("22").parse::<u16>() == Ok(bm.port)
}
#[test]
fn device_matching() {
    assert_eq!(
        loop_path("Mapped file /tmp/test.iso as /dev/loop42.").unwrap(),
        "/dev/loop42"
    );
    assert!(loop_path("anything /dev/sda").is_err());
    let b = SshBookmark::parse("test@host").unwrap();
    assert!(matches_sftp("sftp:host=host,user=test", &b));
    assert!(!matches_sftp("sftp:host=host2,user=test", &b));
    assert!(!matches_sftp("sftp:host=host,user=other", &b));
    assert!(!matches_sftp("sftp:host=host,user=test,port=2222", &b));
}

#[test]
fn only_user_volumes_can_detach() {
    for mount in [
        "/",
        "/boot",
        "/boot/efi",
        "/home",
        "/usr",
        "/var",
        "/etc",
        "/mnt",
        "/run",
        "[SWAP]",
        "/mediafoo/test",
    ] {
        assert!(!allowed_volume(mount));
    }
    for mount in ["/run/media/user/USB", "/media/disk", "/mnt/data"] {
        assert!(allowed_volume(mount));
    }
    let disk: LsblkNode = serde_json::from_str(
        r#"{"children":[{"mountpoints":["/"]},{"mountpoints":["/media/other"]}]}"#,
    )
    .unwrap();
    assert!(!detachable(&disk));
    assert!(detachable(&disk.children[1]));
}
