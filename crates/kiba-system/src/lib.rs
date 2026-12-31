//! `kiba-system`: Linux desktop integration, persistent config, storage devices,
//! udisks2/GVFS SFTP mounts, and Wayland/X11 clipboard (zero GPUI dependency).

pub mod config;
pub mod desktop;
pub mod devices;

pub use config::{
    AppConfig, SidebarFavorite, SshBookmark, default_sidebar_favorites, icon_for_favorite_path,
};
pub use desktop::{
    copy_text_to_clipboard, copy_uris_to_clipboard, open_ssh_in_terminal, open_terminal_in,
    open_with_default_app, read_uris_from_clipboard,
};
pub use devices::{
    MountDevice, StorageSnapshot, eject_block_device, is_gvfs_path, mount_block_device,
    mount_ssh_bookmark, parse_gvfs_sftp_path, scan_storage, unmount_block_device,
};
pub mod file_manager;
pub mod logging;
