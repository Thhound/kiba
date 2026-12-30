//! `kiba-ui`: reusable ACID-styled GPUI 0.3.0 widgets, drag ghosts,
//! breadcrumbs, progress bars, and Yazi/Dolphin preview renderer.

pub mod breadcrumbs;
pub mod drag;
pub mod icons;
pub mod preview;
pub mod widgets;

pub use breadcrumbs::build_breadcrumbs;
pub use drag::{DragGhost, DraggedFiles};
pub use icons::{Icon, IconStyle, file_icon, file_icon_by_name, icon, icon_tinted};
pub use preview::render_preview_body;
pub use widgets::{acid_badge, hairline_h, hairline_v, key_hint, section_header, usage_bar};
