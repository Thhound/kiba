//! Linux Wayland/X11 desktop integration: `xdg-open`, terminal launcher, SSH, clipboard.

use kiba_core::archive::cmd_exists;
use kiba_core::trash::{url_decode_string, url_encode_path};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn open_with_default_app(path: &Path) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("xdg-open falhou: {e}"))?;
    Ok(())
}

pub fn open_terminal_in(dir: &Path) -> Result<(), String> {
    let candidates: &[(&str, &[&str])] = &[
        ("kitty", &["--directory"]),
        ("alacritty", &["--working-directory"]),
        ("foot", &["--working-directory"]),
        ("wezterm", &["start", "--cwd"]),
        ("konsole", &["--workdir"]),
        ("gnome-terminal", &["--working-directory"]),
        ("xterm", &[]),
    ];

    if let Ok(term) = std::env::var("TERMINAL") {
        let t = term.trim();
        if !t.is_empty() && cmd_exists(t) {
            if Command::new(t)
                .current_dir(dir)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
    }

    for (bin, args) in candidates {
        if cmd_exists(bin) {
            let mut cmd = Command::new(bin);
            if args.is_empty() {
                cmd.current_dir(dir);
            } else {
                cmd.args(*args).arg(dir);
            }
            cmd.stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if cmd.spawn().is_ok() {
                return Ok(());
            }
        }
    }
    Err("Nenhum emulador de terminal encontrado no PATH".into())
}

pub fn open_ssh_in_terminal(user: &str, host: &str, port: u16) -> Result<(), String> {
    crate::SshBookmark::parse(&format!("{user}@{host}:{port}"))?;
    let target = format!("{user}@{host}");
    let port_str = port.to_string();
    let launch = |term: &str| -> bool {
        if !cmd_exists(term) {
            return false;
        }
        let mut cmd = Command::new(term);
        match term {
            "kitty" | "foot" => {
                cmd.args(["ssh", "-p", &port_str, "--", &target]);
            }
            "wezterm" => {
                cmd.args(["start", "--", "ssh", "-p", &port_str, "--", &target]);
            }
            "gnome-terminal" => {
                cmd.args(["--", "ssh", "-p", &port_str, "--", &target]);
            }
            _ => {
                cmd.args(["-e", "ssh", "-p", &port_str, "--", &target]);
            }
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd.spawn().is_ok()
    };

    if let Ok(term) = std::env::var("TERMINAL") {
        let t = term.trim();
        if !t.is_empty() && launch(t) {
            return Ok(());
        }
    }
    for term in [
        "kitty",
        "alacritty",
        "foot",
        "wezterm",
        "konsole",
        "gnome-terminal",
        "xterm",
    ] {
        if launch(term) {
            return Ok(());
        }
    }
    Err("Nenhum terminal encontrado para abrir sessão SSH".into())
}

pub fn copy_text_to_clipboard(text: &str) {
    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    if is_wayland && cmd_exists("wl-copy") {
        if let Ok(mut child) = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return;
        }
    }
    if cmd_exists("xclip") {
        if let Ok(mut child) = Command::new("xclip")
            .args(["-selection", "clipboard"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
        }
    }
}

pub fn copy_uris_to_clipboard(paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let mut uri_list = String::new();
    for p in paths {
        uri_list.push_str("file://");
        uri_list.push_str(&url_encode_path(p));
        uri_list.push_str("\r\n");
    }

    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    if is_wayland && cmd_exists("wl-copy") {
        if let Ok(mut child) = Command::new("wl-copy")
            .args(["--type", "text/uri-list"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(uri_list.as_bytes());
            }
            return;
        }
    }
    if cmd_exists("xclip") {
        if let Ok(mut child) = Command::new("xclip")
            .args(["-selection", "clipboard", "-t", "text/uri-list"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(uri_list.as_bytes());
            }
        }
    }
}

pub fn read_uris_from_clipboard() -> Vec<PathBuf> {
    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let out = if is_wayland && cmd_exists("wl-paste") {
        Command::new("wl-paste")
            .args(["--no-newline", "--type", "text/uri-list"])
            .output()
            .ok()
    } else if cmd_exists("xclip") {
        Command::new("xclip")
            .args(["-o", "-selection", "clipboard", "-t", "text/uri-list"])
            .output()
            .ok()
    } else {
        None
    };

    let Some(out) = out else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed.strip_prefix("file://")?;
            let p = PathBuf::from(url_decode_string(rest));
            if p.exists() { Some(p) } else { None }
        })
        .collect()
}

pub fn open_wine(path: &std::path::Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new("wine");
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat"))
    {
        cmd.args(["cmd", "/c"]);
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("msi"))
    {
        cmd.args(["msiexec", "/i"]);
    }
    if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }
    cmd.arg(path)
        .spawn()
        .map_err(|e| format!("Não foi possível iniciar Wine: {e}"))?;
    Ok(())
}
