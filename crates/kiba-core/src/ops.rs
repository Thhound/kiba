use crate::model::{FileProperties, classify_file, format_permissions};
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

const COPY_BUF_SIZE: usize = 1024 * 1024; // 1 MiB streaming chunks
const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001B3;

#[derive(Debug)]
pub struct PartialError<T> {
    pub completed: Vec<T>,
    pub pending: Vec<T>,
    pub message: String,
}

pub struct TransferProgress {
    pub total_bytes: AtomicU64,
    pub done_bytes: AtomicU64,
    pub total_items: AtomicU64,
    pub done_items: AtomicU64,
    pub cancelled: AtomicBool,
    pub started: Instant,
    current_name: Mutex<String>,
    label: Mutex<String>,
}

impl TransferProgress {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            total_bytes: AtomicU64::new(0),
            done_bytes: AtomicU64::new(0),
            total_items: AtomicU64::new(0),
            done_items: AtomicU64::new(0),
            cancelled: AtomicBool::new(false),
            started: Instant::now(),
            current_name: Mutex::new(String::new()),
            label: Mutex::new(label.into()),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn set_current(&self, name: impl Into<String>) {
        if let Ok(mut g) = self.current_name.lock() {
            *g = name.into();
        }
    }

    pub fn current_name(&self) -> String {
        self.current_name
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn label(&self) -> String {
        self.label.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Returns `(fraction 0.0..=1.0, bytes_per_sec, eta_secs)`.
    pub fn stats(&self) -> (f32, f64, f64) {
        let total = self.total_bytes.load(Ordering::Relaxed);
        let done = self.done_bytes.load(Ordering::Relaxed);
        let elapsed = self.started.elapsed().as_secs_f64().max(0.05);
        let speed = done as f64 / elapsed;
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            let ti = self.total_items.load(Ordering::Relaxed);
            let di = self.done_items.load(Ordering::Relaxed);
            if ti > 0 {
                (di as f32 / ti as f32).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let remaining = total.saturating_sub(done) as f64;
        let eta = if speed > 1.0 { remaining / speed } else { 0.0 };
        (frac, speed, eta)
    }
}

pub fn same_filesystem(src: &Path, dest_dir: &Path) -> bool {
    let Ok(sm) = fs::symlink_metadata(src) else {
        return false;
    };
    let Ok(dm) = fs::metadata(dest_dir) else {
        return false;
    };
    sm.dev() == dm.dev()
}

pub fn partition_free_space_for(path: &Path) -> Option<(u64, u64)> {
    let c = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    let frsize = if stat.f_frsize > 0 {
        stat.f_frsize as u64
    } else {
        stat.f_bsize as u64
    };
    let total = (stat.f_blocks as u64).saturating_mul(frsize);
    let avail = (stat.f_bavail as u64).saturating_mul(frsize);
    Some((avail, total))
}

pub fn unique_dest_path(dest_dir: &Path, base_name: &str) -> PathBuf {
    let candidate = dest_dir.join(base_name);
    if !candidate.exists() && fs::symlink_metadata(&candidate).is_err() {
        return candidate;
    }
    let (stem, ext) = match base_name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, Some(e)),
        _ => (base_name, None),
    };
    for i in 1..10_000 {
        let next = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let p = dest_dir.join(next);
        if !p.exists() && fs::symlink_metadata(&p).is_err() {
            return p;
        }
    }
    dest_dir.join(format!("{base_name}-{}", crate::model::now_unix_secs()))
}

fn preserve_timestamps(src_meta: &fs::Metadata, dst: &Path) {
    let Ok(c_dst) = CString::new(dst.as_os_str().as_bytes()) else {
        return;
    };
    let times = [
        libc::timespec {
            tv_sec: src_meta.atime(),
            tv_nsec: src_meta.atime_nsec(),
        },
        libc::timespec {
            tv_sec: src_meta.mtime(),
            tv_nsec: src_meta.mtime_nsec(),
        },
    ];
    unsafe {
        libc::utimensat(
            libc::AT_FDCWD,
            c_dst.as_ptr(),
            times.as_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        );
    }
}

pub fn hash_file_fnv1a(path: &Path, progress: Option<&TransferProgress>) -> Result<u64, String> {
    let mut f = File::open(path).map_err(|e| format!("Erro lendo {}: {e}", path.display()))?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut hash = FNV_OFFSET;
    loop {
        if let Some(p) = progress {
            if p.is_cancelled() {
                return Err("Operação cancelada".into());
            }
        }
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("Erro lendo {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            hash ^= b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    Ok(hash)
}

fn copy_file_streaming(
    src: &Path,
    dst: &Path,
    progress: &TransferProgress,
    durable: bool,
) -> Result<(u64, u64), String> {
    let meta =
        fs::symlink_metadata(src).map_err(|e| format!("Stat falhou em {}: {e}", src.display()))?;
    use std::os::unix::fs::OpenOptionsExt;
    let mut reader = File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(src)
        .map_err(|e| format!("Abrir origem falhou: {e}"))?;
    if !reader.metadata().is_ok_and(|m| m.is_file()) {
        return Err("Arquivo especial não suportado".into());
    }
    let mut writer = File::create_new(dst).map_err(|e| format!("Criar destino falhou: {e}"))?;
    let mut buf = vec![0u8; COPY_BUF_SIZE];
    let mut hash = FNV_OFFSET;
    let mut written = 0u64;

    loop {
        if progress.is_cancelled() {
            drop(writer);
            let _ = fs::remove_file(dst);
            return Err("Transferência cancelada".into());
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Erro leitura: {e}"))?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n]).map_err(|e| {
            let _ = fs::remove_file(dst);
            format!("Erro escrita: {e}")
        })?;
        for &b in &buf[..n] {
            hash ^= b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        written += n as u64;
        progress.done_bytes.fetch_add(n as u64, Ordering::Relaxed);
    }

    writer.flush().map_err(|e| format!("Flush falhou: {e}"))?;
    let _ = fs::set_permissions(dst, meta.permissions());
    preserve_timestamps(&meta, dst);
    if durable {
        writer.sync_all().map_err(|e| e.to_string())?;
    }
    Ok((written, hash))
}

#[derive(PartialEq)]
struct SourceStamp {
    dev: u64,
    ino: u64,
    is_dir: bool,
    len: u64,
    mtime: (i64, i64),
}
impl SourceStamp {
    fn new(m: &fs::Metadata) -> Self {
        Self {
            dev: m.dev(),
            ino: m.ino(),
            is_dir: m.is_dir(),
            len: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
        }
    }
    fn matches(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok_and(|m| Self::new(&m) == *self)
    }
}
struct CopiedRecord {
    src: PathBuf,
    dst: PathBuf,
    stamp: SourceStamp,
    content_hash: Option<u64>,
    symlink_target: Option<PathBuf>,
}
fn copy_entry_recursive(
    src: &Path,
    dst: &Path,
    progress: &TransferProgress,
    records: &mut Option<Vec<CopiedRecord>>,
) -> Result<(), String> {
    if progress.is_cancelled() {
        return Err("Transferência cancelada".into());
    }
    let meta = fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    let mut rec = CopiedRecord {
        src: src.into(),
        dst: dst.into(),
        stamp: SourceStamp::new(&meta),
        content_hash: None,
        symlink_target: None,
    };
    progress.set_current(
        src.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
    );
    if meta.is_symlink() {
        let target = fs::read_link(src).map_err(|e| e.to_string())?;
        symlink(&target, dst).map_err(|e| e.to_string())?;
        preserve_timestamps(&meta, dst);
        rec.symlink_target = Some(target);
    } else if meta.is_dir() {
        fs::create_dir(dst).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            copy_entry_recursive(
                &entry.path(),
                &dst.join(entry.file_name()),
                progress,
                records,
            )?;
        }
        let dir = File::open(dst).map_err(|e| e.to_string())?;
        fs::set_permissions(dst, meta.permissions()).map_err(|e| e.to_string())?;
        preserve_timestamps(&meta, dst);
        if records.is_some() {
            dir.sync_all().map_err(|e| e.to_string())?;
        }
    } else {
        if !meta.is_file() {
            return Err(format!("Arquivo especial não suportado: {}", src.display()));
        }
        rec.content_hash = Some(copy_file_streaming(src, dst, progress, records.is_some())?.1);
    }
    if let Some(v) = records {
        v.push(rec)
    }
    progress.done_items.fetch_add(1, Ordering::Relaxed);
    Ok(())
}
pub fn measure_tree(paths: &[PathBuf], progress: &TransferProgress) -> Option<(u64, u64)> {
    let mut bytes = 0u64;
    let mut items = 0u64;
    let mut stack: Vec<PathBuf> = paths.to_vec();

    while let Some(p) = stack.pop() {
        if progress.is_cancelled() {
            return None;
        }
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        items += 1;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                for child in rd.flatten() {
                    stack.push(child.path());
                }
            }
        } else {
            bytes = bytes.saturating_add(meta.len());
        }
    }
    Some((bytes, items))
}

pub fn rename_new(src: &Path, dst: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let from = CString::new(src.as_os_str().as_bytes())?;
    let to = CString::new(dst.as_os_str().as_bytes())?;
    // SAFETY: both NUL-terminated strings live for this syscall.
    if unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    } == 0
    {
        return Ok(());
    }
    let err = Error::last_os_error();
    if !matches!(
        err.raw_os_error(),
        Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)
    ) {
        return Err(err);
    }
    // Best effort on filesystems without atomic no-replace.
    match fs::symlink_metadata(dst) {
        Ok(_) => Err(ErrorKind::AlreadyExists.into()),
        Err(e) if e.kind() == ErrorKind::NotFound => fs::rename(src, dst),
        Err(e) => Err(e),
    }
}
#[derive(Debug)]
pub enum MoveError {
    BeforePublish(String),
    PublishedSourceCleanupFailed {
        dst: PathBuf,
        failed_src: PathBuf,
        reason: String,
    },
}
impl std::fmt::Display for MoveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BeforePublish(e) => f.write_str(e),
            Self::PublishedSourceCleanupFailed {
                dst,
                failed_src,
                reason,
            } => write!(
                f,
                "Destino verificado e publicado em {}. Limpeza interrompida em {}: {reason}",
                dst.display(),
                failed_src.display()
            ),
        }
    }
}
impl std::error::Error for MoveError {}
pub fn move_new(src: &Path, dst: &Path, p: &TransferProgress) -> Result<(), MoveError> {
    if p.is_cancelled() {
        return Err(MoveError::BeforePublish("Cancelada".into()));
    }
    match rename_new(src, dst) {
        Ok(()) => {
            p.done_items.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => move_staged(src, dst, p, |_| {}),
        Err(e) => Err(MoveError::BeforePublish(format!(
            "Falha ao mover {}: {e}",
            src.display()
        ))),
    }
}
fn cleanup_stage(stage: &Path) -> std::io::Result<()> {
    fn unlock(p: &Path) {
        if !fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) {
            return;
        }
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o700));
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    unlock(&e.path())
                }
            }
        }
    }
    if fs::remove_dir_all(stage).is_err() {
        unlock(stage);
        fs::remove_dir_all(stage)?;
    }
    Ok(())
}
#[derive(PartialEq, Clone, Copy)]
pub enum MovePhase {
    Copied,
    Published,
}
/// Verified transfer used on EXDEV. Observers can cancel before publication.
pub fn move_staged(
    src: &Path,
    dst: &Path,
    p: &TransferProgress,
    mut observe: impl FnMut(MovePhase),
) -> Result<(), MoveError> {
    use MoveError::BeforePublish;
    use std::os::unix::fs::DirBuilderExt;
    let parent = dst
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stage = parent.join(format!(
        ".kiba-stage-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&stage)
        .map_err(|e| BeforePublish(e.to_string()))?;
    let staging = stage.join("item");
    let result = (|| -> Result<Vec<CopiedRecord>, String> {
        let mut records = Some(Vec::new());
        copy_entry_recursive(src, &staging, p, &mut records)?;
        let records = records.unwrap_or_default();
        observe(MovePhase::Copied);
        for r in &records {
            if let Some(hash) = r.content_hash {
                if fs::symlink_metadata(&r.dst)
                    .map_err(|e| e.to_string())?
                    .len()
                    != r.stamp.len
                    || hash_file_fnv1a(&r.dst, Some(p))? != hash
                {
                    return Err("Verificação de conteúdo falhou".into());
                }
            }
            if let Some(target) = &r.symlink_target
                && fs::read_link(&r.dst).as_ref().ok() != Some(target)
            {
                return Err("Symlink divergente".into());
            }
        }
        for r in &records {
            if !r.stamp.matches(&r.src) {
                return Err(format!("Origem alterada: {}", r.src.display()));
            }
        }
        if p.is_cancelled() {
            return Err("Cancelada".into());
        }
        rename_new(&staging, dst).map_err(|e| e.to_string())?;
        Ok(records)
    })();
    let cleanup = cleanup_stage(&stage);
    let records = result.map_err(|e| {
        BeforePublish(match &cleanup {
            Ok(()) => e,
            Err(c) => format!("{e}; limpeza: {c}"),
        })
    })?;
    let failure = |path: &Path, reason: String| MoveError::PublishedSourceCleanupFailed {
        dst: dst.into(),
        failed_src: path.into(),
        reason,
    };
    cleanup
        .and_then(|_| File::open(parent)?.sync_all())
        .map_err(|e| failure(src, e.to_string()))?;
    observe(MovePhase::Published);
    for r in records {
        // Removing children changes the directory length and mtime. Check identity, then rmdir only.
        let valid = if r.stamp.is_dir {
            fs::symlink_metadata(&r.src)
                .is_ok_and(|m| m.is_dir() && m.dev() == r.stamp.dev && m.ino() == r.stamp.ino)
        } else {
            r.stamp.matches(&r.src)
        };
        if !valid || p.is_cancelled() {
            return Err(failure(
                &r.src,
                "Origem alterada ou operação cancelada".into(),
            ));
        }
        if r.stamp.is_dir {
            fs::remove_dir(&r.src)
        } else {
            fs::remove_file(&r.src)
        }
        .map_err(|e| failure(&r.src, e.to_string()))?;
    }
    Ok(())
}
pub fn remove_path_any(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("Stat falhou: {e}"))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        fs::remove_file(path).map_err(|e| format!("Erro removendo {}: {e}", path.display()))
    } else {
        fs::remove_dir_all(path)
            .map_err(|e| format!("Erro removendo pasta {}: {e}", path.display()))
    }
}

pub fn copy_paths_tracked(
    sources: &[PathBuf],
    dest_dir: &Path,
    progress: &TransferProgress,
) -> Result<Vec<PathBuf>, PartialError<PathBuf>> {
    if let Some((bytes, items)) = measure_tree(sources, progress) {
        progress.total_bytes.store(bytes, Ordering::Relaxed);
        progress.total_items.store(items, Ordering::Relaxed);
    }
    let mut created = Vec::new();
    for src in sources {
        if progress.is_cancelled() {
            return Err(PartialError {
                pending: vec![],
                completed: created,
                message: "Cópia cancelada".into(),
            });
        }
        let Some(name) = src.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        if dest_dir.starts_with(src) && src.is_dir() {
            return Err(PartialError {
                pending: vec![],
                completed: created,
                message: format!("Não é possível copiar {} dentro de si mesma", src.display()),
            });
        }
        let dst = unique_dest_path(dest_dir, &name);
        let mut none_f = None;
        if let Err(e) = copy_entry_recursive(src, &dst, progress, &mut none_f) {
            return Err(PartialError {
                pending: vec![],
                completed: created,
                message: e.to_string(),
            });
        }
        created.push(dst);
    }
    Ok(created)
}

pub fn move_paths_tracked(
    sources: &[PathBuf],
    dest_dir: &Path,
    progress: &TransferProgress,
) -> Result<Vec<(PathBuf, PathBuf)>, PartialError<(PathBuf, PathBuf)>> {
    let cross_fs_sources: Vec<PathBuf> = sources
        .iter()
        .filter(|s| !same_filesystem(s, dest_dir))
        .cloned()
        .collect();
    if !cross_fs_sources.is_empty() {
        if let Some((bytes, items)) = measure_tree(&cross_fs_sources, progress) {
            progress.total_bytes.store(bytes, Ordering::Relaxed);
            progress.total_items.store(items, Ordering::Relaxed);
        }
    } else {
        progress
            .total_items
            .store(sources.len() as u64, Ordering::Relaxed);
    }

    let mut moved = Vec::new();
    for src in sources {
        if progress.is_cancelled() {
            return Err(PartialError {
                pending: vec![],
                completed: moved,
                message: "Movimentação cancelada".into(),
            });
        }
        if src.parent() == Some(dest_dir) {
            continue;
        }
        if dest_dir.starts_with(src) && src.is_dir() {
            return Err(PartialError {
                pending: vec![],
                completed: moved,
                message: format!("Não é possível mover {} dentro de si mesma", src.display()),
            });
        }
        let Some(name) = src.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        let dst = unique_dest_path(dest_dir, &name);
        if let Err(e) = move_new(src, &dst, progress) {
            return Err(PartialError {
                pending: vec![],
                completed: moved,
                message: e.to_string(),
            });
        }
        moved.push((src.clone(), dst));
    }
    Ok(moved)
}

pub fn create_folder_immediate(dir: &Path) -> Result<PathBuf, String> {
    let target = unique_dest_path(dir, "Nova Pasta");
    fs::create_dir(&target).map_err(|e| format!("Falha ao criar pasta: {e}"))?;
    Ok(target)
}

pub fn create_empty_file(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let clean = name.trim();
    if clean.is_empty() || clean.contains('/') || clean == "." || clean == ".." {
        return Err("Nome de arquivo inválido".into());
    }
    let target = dir.join(clean);
    if target.exists() || fs::symlink_metadata(&target).is_ok() {
        return Err(format!("Já existe um item chamado '{clean}'"));
    }
    File::create_new(&target).map_err(|e| format!("Falha ao criar arquivo: {e}"))?;
    Ok(target)
}

pub fn rename_item(src: &Path, new_name: &str) -> Result<PathBuf, String> {
    let clean = new_name.trim();
    if clean.is_empty() || clean.contains('/') || clean == "." || clean == ".." {
        return Err("Nome inválido".into());
    }
    let parent = src.parent().ok_or("Item sem pasta pai")?;
    let dst = parent.join(clean);
    if dst == src {
        return Ok(dst);
    }
    if dst.exists() || fs::symlink_metadata(&dst).is_ok() {
        return Err(format!("Já existe '{clean}' nesta pasta"));
    }
    rename_new(src, &dst).map_err(|e| format!("Falha ao renomear: {e}"))?;
    Ok(dst)
}

pub fn duplicate_paths(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let progress = TransferProgress::new("Duplicando");
    let mut created = Vec::new();
    for src in paths {
        let parent = src.parent().ok_or("Sem diretório pai")?;
        let name = src
            .file_name()
            .ok_or("Sem nome")?
            .to_string_lossy()
            .into_owned();
        let dst = unique_dest_path(parent, &name);
        let mut nf = None;
        copy_entry_recursive(src, &dst, &progress, &mut nf)?;
        created.push(dst);
    }
    Ok(created)
}

pub fn create_symlink_for(src: &Path, dest_dir: &Path) -> Result<PathBuf, String> {
    let name = src
        .file_name()
        .map(|s| format!("Link para {}", s.to_string_lossy()))
        .unwrap_or_else(|| "Link".into());
    let dst = unique_dest_path(dest_dir, &name);
    symlink(src, &dst).map_err(|e| format!("Erro criando symlink: {e}"))?;
    Ok(dst)
}

pub fn delete_permanently(paths: &[PathBuf]) -> Result<usize, String> {
    let mut count = 0usize;
    for p in paths {
        remove_path_any(p)?;
        count += 1;
    }
    Ok(count)
}

pub fn is_executable_file(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.is_file() && (m.mode() & 0o111 != 0))
        .unwrap_or(false)
}

pub fn set_executable_bit(path: &Path, executable: bool) -> Result<u32, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Stat falhou: {e}"))?;
    let mut mode = meta.mode();
    if executable {
        mode |= 0o111;
    } else {
        mode &= !0o111;
    }
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("chmod falhou: {e}"))?;
    Ok(mode)
}

pub fn inspect_file_properties(path: &Path) -> Result<FileProperties, String> {
    let lmeta = fs::symlink_metadata(path).map_err(|e| format!("Stat falhou: {e}"))?;
    let is_symlink = lmeta.file_type().is_symlink();
    let symlink_target = if is_symlink {
        fs::read_link(path)
            .ok()
            .map(|t| t.to_string_lossy().into_owned())
    } else {
        None
    };
    let meta = if is_symlink {
        fs::metadata(path).unwrap_or(lmeta)
    } else {
        lmeta
    };
    let is_dir = meta.is_dir();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let (_, kind) = classify_file(&name, is_dir, is_symlink, meta.mode());
    let (size, item_count) = if is_dir {
        let cancel = AtomicBool::new(false);
        match crate::dir::compute_dir_size_fast(path, 50_000, &cancel) {
            Some((b, c)) => (b, Some(c)),
            None => (0, None),
        }
    } else {
        (meta.len(), None)
    };
    let fnv1a_hex = if !is_dir && size <= 64 * 1024 * 1024 {
        hash_file_fnv1a(path, None)
            .ok()
            .map(|h| format!("{h:016x}"))
    } else {
        None
    };

    Ok(FileProperties {
        path: path.to_path_buf(),
        name,
        kind: kind.to_string(),
        is_dir,
        is_symlink,
        symlink_target,
        size,
        item_count,
        mode: meta.mode(),
        permissions: format_permissions(meta.mode(), is_dir, is_symlink),
        uid: meta.uid(),
        gid: meta.gid(),
        modified: meta.mtime(),
        accessed: meta.atime(),
        fnv1a_hex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_preserves_timestamps_and_fnv1a_matches() {
        let base = std::env::temp_dir().join(format!("kiba-ops-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let src = base.join("sample.bin");
        let dst_dir = base.join("out");
        fs::create_dir_all(&dst_dir).unwrap();
        fs::write(&src, b"acid-file-manager-integrity-check").unwrap();

        let prog = TransferProgress::new("Test");
        let copied = copy_paths_tracked(&[src.clone()], &dst_dir, &prog).unwrap();
        assert_eq!(copied.len(), 1);
        let h1 = hash_file_fnv1a(&src, None).unwrap();
        let h2 = hash_file_fnv1a(&copied[0], None).unwrap();
        assert_eq!(h1, h2);
        assert_eq!(
            fs::metadata(&src).unwrap().mtime(),
            fs::metadata(&copied[0]).unwrap().mtime()
        );
        let _ = fs::remove_dir_all(&base);
    }
}
