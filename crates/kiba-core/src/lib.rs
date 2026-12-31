//! `kiba-core`: pure headless filesystem engine (zero GPUI dependency).
//!
//! Designed for sub-millisecond unit tests, zero-allocation hot loops,
//! FNV-1a verified cross-device transfers, natural sorting, Thunar-class
//! bulk rename, Yazi-class async previews, and 0.0% idle CPU inotify watching.

pub mod archive;
pub mod batch_rename;
pub mod dir;
pub mod model;
pub mod ops;
pub mod preview;
pub mod recent;
pub mod search;
pub mod trash;
pub mod undo;
pub mod watch;

pub use archive::{
    ArchiveFormat, archive_stem, compress_paths, extract_archive, is_archive_file,
    list_archive_contents,
};
pub use batch_rename::{
    BatchPreviewRow, BatchRenameForm, BatchRenameMode, CaseMode, execute_batch_rename,
    preview_batch_rename,
};
pub use dir::{
    build_tree_rows, cmp_ci, compute_dir_size_fast, contains_ci, natural_cmp, read_dir_entries,
    sort_entries, stat_entry,
};
pub use model::{
    FileEntry, FileProperties, PaneLocation, RecentEntry, SortColumn, TrashEntry, ViewMode,
    VisibleRow, classify_file, format_eta, format_permissions, format_size, format_timestamp,
    now_unix_secs, shorten_home,
};
pub use ops::{
    PartialError, TransferProgress, copy_paths_tracked, create_empty_file, create_folder_immediate,
    create_symlink_for, delete_permanently, duplicate_paths, hash_file_fnv1a,
    inspect_file_properties, is_executable_file, move_new, move_paths_tracked,
    partition_free_space_for, rename_item, same_filesystem, set_executable_bit,
};
pub use preview::{
    PreviewData, PreviewKind, build_preview, is_previewable_image, read_image_dimensions,
};
pub use recent::{clear_recent_xbel, list_recent_entries, record_recent_xbel};
pub use search::{SearchOptions, search_recursive_dir};
pub use trash::{
    delete_from_trash, empty_trash, list_trash_entries, move_to_trash_tracked, restore_from_trash,
    trash_count, trash_root,
};
pub use undo::{UndoOp, UndoOutcome, execute_undo_op};
pub use watch::{DirWatcher, WatchHandle};
pub mod text_input;
