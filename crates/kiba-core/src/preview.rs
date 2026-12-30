//! Non-blocking Yazi/Dolphin-style Preview builder.
//! Runs exclusively on background worker threads — never on the UI thread.

use crate::archive::{is_archive_file, list_archive_contents};
use crate::dir::{natural_cmp, stat_entry};
use crate::model::{FileEntry, format_permissions};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_TEXT_PREVIEW_BYTES: usize = 48 * 1024;
const MAX_TEXT_LINES: usize = 90;

#[derive(Clone, Debug)]
pub enum PreviewKind {
    Image {
        path: PathBuf,
        dimensions: Option<(u32, u32)>,
    },
    Text {
        lines: Vec<String>,
        truncated: bool,
        total_lines_hint: usize,
    },
    Directory {
        total_items: usize,
        sample: Vec<(String, bool, &'static str)>,
    },
    Archive {
        entries: Vec<String>,
    },
    Binary {
        hex_lines: Vec<String>,
    },
    Empty(String),
}

#[derive(Clone, Debug)]
pub struct PreviewData {
    pub entry: FileEntry,
    pub permissions: String,
    pub symlink_target: Option<String>,
    pub kind: PreviewKind,
}

pub fn is_previewable_image(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp"
    )
}

/// Fast zero-dependency header reader for PNG / JPEG / GIF / WebP / BMP dimensions.
pub fn read_image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut f = File::open(path).ok()?;
    let mut buf = [0u8; 64];
    let n = f.read(&mut buf).ok()?;
    if n < 24 {
        return None;
    }

    // PNG: 89 50 4E 47 0D 0A 1A 0A, IHDR width/height at 16..24
    if &buf[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([buf[16], buf[17], buf[18], buf[19]]);
        let h = u32::from_be_bytes([buf[20], buf[21], buf[22], buf[23]]);
        return Some((w, h));
    }

    // GIF87a / GIF89a
    if &buf[0..6] == b"GIF87a" || &buf[0..6] == b"GIF89a" {
        let w = u16::from_le_bytes([buf[6], buf[7]]) as u32;
        let h = u16::from_le_bytes([buf[8], buf[9]]) as u32;
        return Some((w, h));
    }

    // BMP
    if &buf[0..2] == b"BM" && n >= 26 {
        let w = i32::from_le_bytes([buf[18], buf[19], buf[20], buf[21]]).unsigned_abs();
        let h = i32::from_le_bytes([buf[22], buf[23], buf[24], buf[25]]).unsigned_abs();
        return Some((w, h));
    }

    // WebP (RIFF....WEBP)
    if n >= 30 && &buf[0..4] == b"RIFF" && &buf[8..12] == b"WEBP" {
        if &buf[12..16] == b"VP8X" {
            let w = 1 + u32::from_le_bytes([buf[24], buf[25], buf[26], 0]);
            let h = 1 + u32::from_le_bytes([buf[27], buf[28], buf[29], 0]);
            return Some((w, h));
        }
        if &buf[12..16] == b"VP8 " && n >= 30 {
            let w = (u16::from_le_bytes([buf[26], buf[27]]) & 0x3FFF) as u32;
            let h = (u16::from_le_bytes([buf[28], buf[29]]) & 0x3FFF) as u32;
            return Some((w, h));
        }
        if &buf[12..16] == b"VP8L" && n >= 25 {
            let bits = u32::from_le_bytes([buf[21], buf[22], buf[23], buf[24]]);
            let w = (bits & 0x3FFF) + 1;
            let h = ((bits >> 14) & 0x3FFF) + 1;
            return Some((w, h));
        }
    }

    // JPEG SOF scanner
    if buf[0] == 0xFF && buf[1] == 0xD8 {
        let mut f = File::open(path).ok()?;
        let mut full = vec![0u8; 64 * 1024];
        let len = f.read(&mut full).ok()?;
        let mut i = 2usize;
        while i + 3 < len {
            if full[i] != 0xFF {
                i += 1;
                continue;
            }
            while i + 1 < len && full[i + 1] == 0xFF {
                i += 1;
            }
            if i + 1 >= len {
                break;
            }
            let marker = full[i + 1];
            if marker == 0x00 || marker == 0x01 || matches!(marker, 0xD0..=0xD9) {
                i += 2;
                continue;
            }
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                if i + 8 >= len {
                    break;
                }
                let h = u16::from_be_bytes([full[i + 5], full[i + 6]]) as u32;
                let w = u16::from_be_bytes([full[i + 7], full[i + 8]]) as u32;
                return Some((w, h));
            }
            if i + 3 >= len {
                break;
            }
            let seg_len = u16::from_be_bytes([full[i + 2], full[i + 3]]) as usize;
            if seg_len < 2 {
                break;
            }
            i += 2 + seg_len;
        }
    }

    None
}

pub fn build_preview(path: &Path) -> Option<PreviewData> {
    let entry = stat_entry(path)?;
    let permissions = format_permissions(entry.mode, entry.is_dir, entry.is_symlink);
    let symlink_target = if entry.is_symlink {
        fs::read_link(path)
            .ok()
            .map(|t| t.to_string_lossy().into_owned())
    } else {
        None
    };

    let kind = if entry.is_dir {
        match fs::read_dir(path) {
            Ok(rd) => {
                let mut total = 0usize;
                let mut items: Vec<(String, bool, &'static str)> = Vec::new();
                for item in rd.flatten() {
                    total += 1;
                    if items.len() < 80 {
                        let name = item.file_name().to_string_lossy().into_owned();
                        let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        let (icon, _) = crate::model::classify_file(&name, is_dir, false, 0);
                        items.push((name, is_dir, icon));
                    }
                }
                items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| natural_cmp(&a.0, &b.0)));
                items.truncate(26);
                PreviewKind::Directory {
                    total_items: total,
                    sample: items,
                }
            }
            Err(e) => PreviewKind::Empty(format!("Sem acesso: {e}")),
        }
    } else if is_previewable_image(path) {
        let dims = read_image_dimensions(path);
        PreviewKind::Image {
            path: path.to_path_buf(),
            dimensions: dims,
        }
    } else if is_archive_file(path) {
        let entries = list_archive_contents(path, 40);
        if entries.is_empty() {
            PreviewKind::Empty("Arquivo compactado (sem listagem disponível)".into())
        } else {
            PreviewKind::Archive { entries }
        }
    } else if entry.size == 0 {
        PreviewKind::Empty("Arquivo vazio (0 B)".into())
    } else {
        match File::open(path) {
            Ok(mut f) => {
                let mut buf = vec![0u8; MAX_TEXT_PREVIEW_BYTES.min(entry.size as usize)];
                let n = f.read(&mut buf).unwrap_or(0);
                buf.truncate(n);
                let is_binary = buf.iter().take(4096).any(|&b| b == 0);
                if is_binary {
                    let mut hex_lines = Vec::new();
                    for (row, chunk) in buf.chunks(16).take(16).enumerate() {
                        let mut hex = String::with_capacity(48);
                        let mut ascii = String::with_capacity(16);
                        for &b in chunk {
                            hex.push_str(&format!("{b:02x} "));
                            ascii.push(if b.is_ascii_graphic() || b == b' ' {
                                b as char
                            } else {
                                '.'
                            });
                        }
                        hex_lines.push(format!("{:04x}  {:48} {ascii}", row * 16, hex));
                    }
                    PreviewKind::Binary { hex_lines }
                } else {
                    let text = String::from_utf8_lossy(&buf);
                    let mut lines = Vec::new();
                    let mut total_lines_hint = 0usize;
                    for line in text.lines() {
                        total_lines_hint += 1;
                        if lines.len() < MAX_TEXT_LINES {
                            let clean: String = line.chars().take(180).collect();
                            lines.push(clean);
                        }
                    }
                    let truncated = (entry.size as usize) > n || total_lines_hint > MAX_TEXT_LINES;
                    PreviewKind::Text {
                        lines,
                        truncated,
                        total_lines_hint,
                    }
                }
            }
            Err(e) => PreviewKind::Empty(format!("Não legível: {e}")),
        }
    };

    Some(PreviewData {
        entry,
        permissions,
        symlink_target,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_dimensions_handle_fill_bytes_before_sof() {
        let path = std::env::temp_dir().join(format!("kiba-jpg-pad-{}.jpg", std::process::id()));
        // SOI + APP0 (empty) + 0xFF 0xFF padding + SOF0 (640x480) + EOI
        let bytes: &[u8] = &[
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x02, 0xFF, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x01, 0xE0,
            0x02, 0x80, 0x03, 0x01, 0x11, 0x00, 0xFF, 0xD9, 0x00, 0x00,
        ];
        fs::write(&path, bytes).unwrap();
        assert_eq!(read_image_dimensions(&path), Some((640, 480)));
        let _ = fs::remove_file(&path);
    }
}
