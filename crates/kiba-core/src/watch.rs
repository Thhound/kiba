//! True 0.0% idle CPU Linux `inotify` watcher using `libc::poll` + wake pipe.
//!
//! Instead of polling a timer every 60ms (which burns CPU and wakes GPUI),
//! the watcher thread sleeps inside the kernel `poll()` syscall until either:
//! - an actual filesystem event happens on the watched directory/expanded subdirs, OR
//! - `WatchHandle::stop()` writes 1 byte to the wake pipe.

use std::ffi::CString;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

pub struct WatchHandle {
    stop_flag: Arc<AtomicBool>,
    wake_tx: Option<File>,
}

impl WatchHandle {
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(mut tx) = self.wake_tx.take() {
            let _ = tx.write_all(&[1u8]);
        }
    }
}

impl Drop for WatchHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Debug)]
pub enum WatchError {
    LimitReached,
    Unsupported,
    Io(std::io::Error),
}
impl From<std::io::Error> for WatchError {
    fn from(e: std::io::Error) -> Self {
        match e.raw_os_error() {
            Some(libc::ENOSPC) => Self::LimitReached,
            Some(libc::EOPNOTSUPP) => Self::Unsupported,
            _ => Self::Io(e),
        }
    }
}
impl WatchError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::LimitReached => "Limite inotify atingido (max_user_watches)",
            Self::Unsupported => "Monitoramento remoto indisponível. Atualização ao focar.",
            Self::Io(_) => "Falha ao monitorar diretório",
        }
    }
}
pub fn is_remote(path: &Path) -> bool {
    if path
        .components()
        .any(|c| c.as_os_str() == "gvfs" || c.as_os_str().as_bytes().starts_with(b"sftp:"))
    {
        return true;
    }
    let Ok(mounts) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return false;
    };
    mounts
        .lines()
        .filter_map(|line| {
            let (fields, fs) = line.split_once(" - ")?;
            let mount = fields
                .split_whitespace()
                .nth(4)?
                .replace(r"\040", " ")
                .replace(r"\134", "\\");
            path.starts_with(&mount)
                .then_some((mount.len(), fs.split_whitespace().next()?))
        })
        .max_by_key(|m| m.0)
        .is_some_and(|(_, kind)| {
            matches!(
                kind,
                "nfs" | "nfs4" | "cifs" | "smb3" | "fuse.sshfs" | "fuse.gvfsd-fuse" | "fuse.rclone"
            )
        })
}
pub struct DirWatcher;

impl DirWatcher {
    /// Spawns a kernel-blocking `inotify` watcher for `root` and `expanded` subdirs.
    /// Calls `on_change()` (debounced ~90ms) strictly when real filesystem events happen.
    pub fn spawn(
        root: PathBuf,
        expanded: Vec<PathBuf>,
        mut on_change: impl FnMut() + Send + 'static,
    ) -> Result<WatchHandle, WatchError> {
        if is_remote(&root) {
            return Err(WatchError::Unsupported);
        }
        let inotify_fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if inotify_fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let inotify_file = unsafe { File::from_raw_fd(inotify_fd) };

        let mut pipe_fds: [RawFd; 2] = [-1, -1];
        if unsafe { libc::pipe2(pipe_fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let wake_rx = unsafe { File::from_raw_fd(pipe_fds[0]) };
        let wake_tx = unsafe { File::from_raw_fd(pipe_fds[1]) };

        let add_watch = |p: &Path| -> Result<(), WatchError> {
            let Ok(c) = CString::new(p.as_os_str().as_bytes()) else {
                return Err(WatchError::Unsupported);
            };
            let mask = libc::IN_CLOSE_WRITE
                | libc::IN_CREATE
                | libc::IN_DELETE
                | libc::IN_MOVED_FROM
                | libc::IN_MOVED_TO
                | libc::IN_DELETE_SELF
                | libc::IN_MOVE_SELF
                | libc::IN_ATTRIB;
            if unsafe { libc::inotify_add_watch(inotify_file.as_raw_fd(), c.as_ptr(), mask) } < 0 {
                Err(std::io::Error::last_os_error().into())
            } else {
                Ok(())
            }
        };

        add_watch(&root)?;
        for sub in expanded.iter().take(64) {
            if let Err(e @ WatchError::LimitReached) = add_watch(sub) {
                return Err(e);
            }
        }
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_bg = stop_flag.clone();

        thread::Builder::new()
            .name("kiba-inotify".into())
            .spawn(move || {
                let mut ino = inotify_file;
                let mut wake = wake_rx;
                let mut buf = [0u8; 16384];

                loop {
                    if stop_bg.load(Ordering::Acquire) {
                        break;
                    }
                    let mut fds = [
                        libc::pollfd {
                            fd: ino.as_raw_fd(),
                            events: libc::POLLIN,
                            revents: 0,
                        },
                        libc::pollfd {
                            fd: wake.as_raw_fd(),
                            events: libc::POLLIN,
                            revents: 0,
                        },
                    ];
                    let rc = unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
                    if rc < 0 {
                        let err = std::io::Error::last_os_error();
                        if err.kind() == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        break;
                    }
                    if fds[1].revents & libc::POLLIN != 0 || stop_bg.load(Ordering::Acquire) {
                        let _ = wake.read(&mut [0u8; 16]);
                        break;
                    }
                    if fds[0].revents & libc::POLLIN != 0 {
                        // Drain all queued inotify events
                        let mut saw_event = false;
                        for _ in 0..32 {
                            match ino.read(&mut buf) {
                                Ok(n) if n > 0 => saw_event = true,
                                _ => break,
                            }
                        }
                        if saw_event {
                            // Short coalesce window so bursts (like unzip) emit 1 refresh
                            thread::sleep(Duration::from_millis(85));
                            for _ in 0..32 {
                                match ino.read(&mut buf) {
                                    Ok(n) if n > 0 => {}
                                    _ => break,
                                }
                            }
                            if !stop_bg.load(Ordering::Acquire) {
                                on_change();
                            }
                        }
                    }
                }
            })?;

        Ok(WatchHandle {
            stop_flag,
            wake_tx: Some(wake_tx),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn watch_errors_distinguish_limit_and_remote() {
        assert!(matches!(
            WatchError::from(std::io::Error::from_raw_os_error(libc::ENOSPC)),
            WatchError::LimitReached
        ));
        let path = std::env::temp_dir().join("kiba-test-watch/gvfs/sftp:host=test");
        assert!(matches!(
            DirWatcher::spawn(path, vec![], || {}),
            Err(WatchError::Unsupported)
        ));
    }

    #[test]
    fn watcher_detects_create_and_stops_cleanly() {
        let dir = std::env::temp_dir().join(format!("kiba-watch-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let (tx, rx) = mpsc::channel();
        let mut handle = DirWatcher::spawn(dir.clone(), vec![], move || {
            let _ = tx.send(());
        })
        .expect("inotify watcher must spawn");

        std::fs::write(dir.join("hello.txt"), b"acid").unwrap();
        rx.recv_timeout(Duration::from_secs(2))
            .expect("watcher should fire on file creation");

        handle.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
