//! Native Arch-friendly archive operations using `bsdtar`, `tar`, `7z`, `unrar`.
//! Never requires the legacy `zip` binary (uses `bsdtar -a -cf` for `.zip`!).

use crate::ops::unique_dest_path;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    TarZst,
    TarGz,
    SevenZ,
}

impl ArchiveFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::TarZst => "tar.zst",
            Self::TarGz => "tar.gz",
            Self::SevenZ => "7z",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zip => ".zip (bsdtar)",
            Self::TarZst => ".tar.zst",
            Self::TarGz => ".tar.gz",
            Self::SevenZ => ".7z",
        }
    }
}

pub fn cmd_exists(bin: &str) -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if dir.join(bin).is_file() {
                return true;
            }
        }
    }
    false
}

pub fn is_archive_file(path: &Path) -> bool {
    let lower = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    [
        ".zip", ".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.zst", ".tzst", ".tar.bz2",
        ".tbz2", ".iso", ".gz", ".7z", ".rar",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

pub fn archive_stem(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "extraido".into());
    let lower = name.to_ascii_lowercase();
    for suffix in [".tar.zst", ".tar.gz", ".tar.xz", ".tar.bz2"] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            return name[..name.len() - suffix.len()].to_string();
        }
    }
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or(name)
}

use crate::TransferProgress;
use std::process::{Output, Stdio};

trait ArchiveCommand {
    fn run_archive(&mut self, progress: &TransferProgress) -> std::io::Result<Output>;
}
impl ArchiveCommand for Command {
    fn run_archive(&mut self, progress: &TransferProgress) -> std::io::Result<Output> {
        use std::{io::Read, os::unix::process::CommandExt};
        let mut child = self
            .process_group(0)
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stderr = child.stderr.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = (&mut stderr).take(16384).read_to_end(&mut buf);
            let _ = std::io::copy(&mut stderr, &mut std::io::sink());
            buf
        });
        let status = loop {
            if progress.is_cancelled() {
                // Only signal the new, still-unreaped process group and its compressor children.
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.wait();
                let _ = reader.join();
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Operação interrompida. Confira os arquivos parciais.",
                ));
            }
            if let Some(status) = child.try_wait()? {
                break status;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        };
        Ok(Output {
            status,
            stderr: reader.join().unwrap_or_default(),
            stdout: Vec::new(),
        })
    }
}

pub fn compress_paths(
    sources: &[PathBuf],
    dest_dir: &Path,
    base_name: &str,
    format: ArchiveFormat,
) -> Result<PathBuf, String> {
    compress_tracked(
        sources,
        dest_dir,
        base_name,
        format,
        &TransferProgress::new("Compactar"),
    )
}

pub fn compress_tracked(
    sources: &[PathBuf],
    dest_dir: &Path,
    base_name: &str,
    format: ArchiveFormat,
    progress: &TransferProgress,
) -> Result<PathBuf, String> {
    if sources.is_empty() {
        return Err("Nenhum item selecionado para compactar".into());
    }
    let out_path = unique_dest_path(dest_dir, &format!("{base_name}.{}", format.ext()));
    let rel_names: Vec<String> = sources
        .iter()
        .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    if rel_names.is_empty() {
        return Err("Caminhos inválidos".into());
    }
    let work_dir = sources[0].parent().unwrap_or(dest_dir);

    let output = match format {
        ArchiveFormat::Zip => {
            if cmd_exists("bsdtar") {
                Command::new("bsdtar")
                    .arg("-a")
                    .arg("-cf")
                    .arg(&out_path)
                    .arg("--")
                    .args(&rel_names)
                    .current_dir(work_dir)
                    .run_archive(progress)
            } else if cmd_exists("7z") {
                Command::new("7z")
                    .arg("a")
                    .arg("-tzip")
                    .arg(&out_path)
                    .arg("--")
                    .args(&rel_names)
                    .current_dir(work_dir)
                    .run_archive(progress)
            } else {
                return Err("Instale bsdtar (libarchive) ou 7z para criar .zip".into());
            }
        }
        ArchiveFormat::TarZst => {
            let bin = if cmd_exists("bsdtar") {
                "bsdtar"
            } else {
                "tar"
            };
            Command::new(bin)
                .arg("--zstd")
                .arg("-cf")
                .arg(&out_path)
                .arg("--")
                .args(&rel_names)
                .current_dir(work_dir)
                .run_archive(progress)
        }
        ArchiveFormat::TarGz => {
            let bin = if cmd_exists("bsdtar") {
                "bsdtar"
            } else {
                "tar"
            };
            Command::new(bin)
                .arg("-czf")
                .arg(&out_path)
                .arg("--")
                .args(&rel_names)
                .current_dir(work_dir)
                .run_archive(progress)
        }
        ArchiveFormat::SevenZ => {
            if !cmd_exists("7z") {
                return Err("Comando 7z não encontrado".into());
            }
            Command::new("7z")
                .arg("a")
                .arg(&out_path)
                .arg("--")
                .args(&rel_names)
                .current_dir(work_dir)
                .run_archive(progress)
        }
    }
    .map_err(|e| {
        if e.kind() == std::io::ErrorKind::Interrupted {
            let _ = fs::remove_file(&out_path);
        }
        format!("Falha ao executar compactador: {e}")
    })?;

    if !output.status.success() {
        let _ = fs::remove_file(&out_path);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Erro ao compactar: {}", stderr.trim()));
    }
    Ok(out_path)
}

pub fn extract_archive(archive: &Path, into_subfolder: bool) -> Result<PathBuf, String> {
    extract_tracked(archive, into_subfolder, &TransferProgress::new("Extrair"))
}
pub fn extract_tracked(
    archive: &Path,
    into_subfolder: bool,
    progress: &TransferProgress,
) -> Result<PathBuf, String> {
    let parent = archive.parent().ok_or("Arquivo sem pasta pai")?;
    let stem = archive_stem(archive);
    if matches!(stem.as_str(), "" | "." | "..") {
        return Err("Nome de arquivo inválido".into());
    }
    let dest = if into_subfolder {
        let d = unique_dest_path(parent, &archive_stem(archive));
        fs::create_dir(&d).map_err(|e| format!("Criar pasta destino falhou: {e}"))?;
        d
    } else {
        parent.to_path_buf()
    };

    let lower = archive
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if lower.ends_with(".gz") && !lower.ends_with(".tar.gz") {
        let target = unique_dest_path(&dest, &stem);
        let result = (|| {
            let file = fs::File::create_new(&target).map_err(|e| e.to_string())?;
            let result = Command::new("gzip")
                .args(["-dc", "--"])
                .arg(archive)
                .stdout(file)
                .run_archive(progress)
                .map_err(|e| format!("gzip: {e}"))
                .and_then(|o| {
                    if o.status.success() {
                        Ok(())
                    } else {
                        Err(String::from_utf8_lossy(&o.stderr).trim().to_owned())
                    }
                });
            if result.is_err() {
                let _ = fs::remove_file(target);
            }
            result
        })();
        if result.is_err() && into_subfolder {
            let _ = fs::remove_dir(&dest);
        }
        return result.map(|_| dest);
    }
    let output = if lower.ends_with(".rar") && cmd_exists("unrar") {
        Command::new("unrar")
            .args(["x", "-o-"])
            .arg(archive)
            .arg(&dest)
            .run_archive(progress)
    } else if (lower.ends_with(".7z") || lower.ends_with(".rar")) && cmd_exists("7z") {
        Command::new("7z")
            .arg("x")
            .arg("-aos")
            .arg(format!("-o{}", dest.display()))
            .arg(archive)
            .run_archive(progress)
    } else if cmd_exists("bsdtar") {
        Command::new("bsdtar")
            .arg("-xkf")
            .arg(archive)
            .arg("-C")
            .arg(&dest)
            .run_archive(progress)
    } else {
        Command::new("tar")
            .arg("-xkf")
            .arg(archive)
            .arg("-C")
            .arg(&dest)
            .run_archive(progress)
    }
    .map_err(|e| {
        if into_subfolder {
            let _ = fs::remove_dir(&dest);
        }
        format!("Falha ao executar extrator: {e}")
    })?;

    if !output.status.success() {
        if into_subfolder {
            let _ = fs::remove_dir(&dest);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Falha ao extrair: {}", stderr.trim()));
    }
    Ok(dest)
}

/// Lists up to `max_entries` items inside an archive for the Yazi-style Preview Pane.
pub fn list_archive_contents(archive: &Path, max_entries: usize) -> Vec<String> {
    let name = archive.to_string_lossy().to_ascii_lowercase();
    if name.ends_with(".gz") && !name.ends_with(".tar.gz") {
        return vec![archive_stem(archive)]
            .into_iter()
            .take(max_entries)
            .collect();
    }
    let output = if cmd_exists("bsdtar") {
        Command::new("bsdtar").arg("-tf").arg(archive).output().ok()
    } else if cmd_exists("7z") {
        Command::new("7z")
            .args(["l", "-slt"])
            .arg(archive)
            .output()
            .ok()
    } else {
        None
    };
    let Some(out) = output else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .take(max_entries)
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_stops_child() {
        let p = TransferProgress::new("teste");
        p.cancel();
        let err = Command::new("sleep").arg("5").run_archive(&p).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
    }

    #[test]
    fn gzip_and_tar_gzip() {
        let base = std::env::temp_dir().join(format!("kiba-gz-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let file = base.join("data.txt");
        fs::write(&file, b"hello").unwrap();
        let gz = base.join("data.txt.gz");
        assert!(is_archive_file(&gz));
        fs::write(
            &gz,
            Command::new("gzip")
                .arg("-c")
                .arg(&file)
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap();
        fs::write(&file, b"original").unwrap();
        extract_archive(&gz, false).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"original");
        assert_eq!(fs::read(base.join("data (1).txt")).unwrap(), b"hello");
        let tar = compress_paths(&[file], &base, "test", ArchiveFormat::TarGz).unwrap();
        assert_eq!(
            fs::read(extract_archive(&tar, true).unwrap().join("data.txt")).unwrap(),
            b"original"
        );
        fs::write(&gz, b"bad").unwrap();
        assert!(extract_archive(&gz, true).is_err());
        assert_eq!(fs::read_dir(&base).unwrap().count(), 5);
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn extract_iso_with_bsdtar() {
        if !cmd_exists("bsdtar") {
            return;
        }
        let dir = std::env::temp_dir().join(format!("kiba-iso-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("test.txt"), b"iso").unwrap();
        assert!(
            Command::new("bsdtar")
                .args(["--format", "iso9660", "-cf", "test.iso", "test.txt"])
                .current_dir(&dir)
                .status()
                .unwrap()
                .success()
        );
        let output = extract_archive(&dir.join("test.iso"), true).unwrap();
        assert_eq!(fs::read(output.join("test.txt")).unwrap(), b"iso");
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn zip_roundtrip_uses_bsdtar_natively() {
        if !cmd_exists("bsdtar") {
            return;
        }
        let base = std::env::temp_dir().join(format!("kiba-arch-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let f1 = base.join("hello.txt");
        fs::write(&f1, b"acid zip test").unwrap();

        let zip_path = compress_paths(&[f1], &base, "bundle", ArchiveFormat::Zip).unwrap();
        assert!(zip_path.is_file());

        let toc = list_archive_contents(&zip_path, 20);
        assert!(toc.iter().any(|l| l.contains("hello.txt")));

        let extracted = extract_archive(&zip_path, true).unwrap();
        assert_eq!(
            fs::read(extracted.join("hello.txt")).unwrap(),
            b"acid zip test"
        );
        let _ = fs::remove_dir_all(&base);
    }
}
