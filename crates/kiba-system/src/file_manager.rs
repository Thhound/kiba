//! Local file URIs, startup windows and the optional FileManager1 service.
use std::{
    collections::BTreeMap, ffi::OsString, path::PathBuf, process::Command, sync::mpsc,
    time::Duration,
};
use zbus::fdo;

const NAME: &str = "org.freedesktop.FileManager1";
pub type Windows = BTreeMap<PathBuf, Vec<PathBuf>>;

fn local_path(arg: OsString) -> Result<PathBuf, String> {
    let path = match arg.to_str() {
        Some(s) if s.starts_with("file:") || s.contains("://") => url::Url::parse(s)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .ok_or("Somente URIs file:// locais são suportadas")?,
        _ => PathBuf::from(arg),
    };
    if path.as_os_str().as_encoded_bytes().contains(&0) {
        return Err("Caminho inválido".into());
    }
    std::path::absolute(path).map_err(|e| e.to_string())
}
pub fn parse_paths(args: impl IntoIterator<Item = OsString>) -> Result<Windows, String> {
    let mut windows = Windows::new();
    let mut select = false;
    let mut options = true;
    for arg in args {
        if options && arg == "--" {
            options = false;
            continue;
        }
        if options && arg == "--select" {
            select = true;
            continue;
        }
        let path = local_path(arg)?;
        if select {
            let parent = path.parent().ok_or("Item sem diretório pai")?;
            windows.entry(parent.into()).or_default().push(path);
        } else {
            let dir = if path.is_dir() {
                path
            } else {
                path.parent().ok_or("Sem pasta")?.to_owned()
            };
            windows.entry(dir).or_default();
        }
    }
    if select && windows.is_empty() {
        return Err("--select requer um item".into());
    }
    Ok(windows)
}
struct Manager {
    exe: PathBuf,
    activity: mpsc::Sender<()>,
}
impl Manager {
    fn open(&self, uris: Vec<String>, select: bool) -> fdo::Result<()> {
        let _ = self.activity.send(());
        let mut args = vec![];
        for uri in uris {
            if !uri.starts_with("file:") {
                return Err(fdo::Error::InvalidArgs("Esperada URI file:// local".into()));
            }
            args.push(local_path(uri.into()).map_err(fdo::Error::InvalidArgs)?);
        }
        if args.is_empty() {
            return Ok(());
        }
        let mut cmd = Command::new(&self.exe);
        if select {
            cmd.arg("--select");
        }
        // The CLI groups the items by parent into one window per directory.
        let mut child = cmd
            .arg("--")
            .args(args)
            .spawn()
            .map_err(|e| fdo::Error::Failed(e.to_string()))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}
#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl Manager {
    fn show_folders(&self, uris: Vec<String>, _startup_id: String) -> fdo::Result<()> {
        self.open(uris, false)
    }
    fn show_items(&self, uris: Vec<String>, _startup_id: String) -> fdo::Result<()> {
        self.open(uris, true)
    }
    fn show_item_properties(&self, _uris: Vec<String>, _startup_id: String) -> fdo::Result<()> {
        let _ = self.activity.send(());
        Err(fdo::Error::NotSupported(
            "Propriedades via D-Bus indisponíveis".into(),
        ))
    }
}
pub fn serve(exe: PathBuf) -> zbus::Result<()> {
    let (activity, rx) = mpsc::channel();
    let idle = Duration::from_millis(
        std::env::var("KIBA_DBUS_IDLE_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(30000),
    );
    let _bus = zbus::blocking::connection::Builder::session()?
        .serve_at("/org/freedesktop/FileManager1", Manager { exe, activity })?
        .name(NAME)?
        .build()?;
    while rx.recv_timeout(idle).is_ok() {}
    Ok(())
}
