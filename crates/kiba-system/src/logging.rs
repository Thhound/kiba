//! Only typed events are accepted. Never persist paths, panic payloads or OS error text.
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
const LIMIT: u64 = 2 * 1024 * 1024;
fn append(line: &str) -> io::Result<()> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .ok_or(io::ErrorKind::NotFound)?;
    let dir = base.join("kiba");
    fs::create_dir_all(&dir)?;
    let path = dir.join("kiba.log");
    let line = format!(
        "{} {line}\n",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    );
    if fs::symlink_metadata(&path).is_ok_and(|m| m.len() + line.len() as u64 > LIMIT) {
        fs::rename(&path, dir.join("kiba.log.1"))?;
    }
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .mode(0o600)
        .open(path)?
        .write_all(line.as_bytes())
}
pub fn watch_warning(error: &kiba_core::watch::WatchError) {
    let _ = append(error.message());
}
pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        // Map arbitrary payloads to known diagnostics before they reach either sink.
        let raw = info.payload_as_str().unwrap_or_default();
        let message = [
            "index out of bounds",
            "attempt to subtract with overflow",
            "attempt to add with overflow",
            "called `Option::unwrap()`",
            "called `Result::unwrap()`",
            "assertion failed",
            "already borrowed",
        ]
        .into_iter()
        .find(|m| raw.starts_with(m))
        .unwrap_or("falha interna (detalhes privados omitidos)");
        let place = info
            .location()
            .map(|l| {
                format!(
                    "{}:{}:{}",
                    l.file().rsplit('/').next().unwrap_or("?"),
                    l.line(),
                    l.column()
                )
            })
            .unwrap_or_default();
        let trace = std::backtrace::Backtrace::force_capture();
        let line = format!("panic: {message} {place}\n{trace}");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(io::stderr(), "{now} {line}");
        let _ = append(&line);
    }));
}
