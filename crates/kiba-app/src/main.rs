mod actions;
mod harmonia;
mod state;
mod thumbnails;
mod view_chrome;
mod view_modals;
mod view_pane;
mod workers;

use gpui::{App, Bounds, WindowBounds, WindowDecorations, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use state::KibaApp;
use std::fs;
use std::path::PathBuf;

fn main() {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let raw_arg = std::env::args().nth(1);
    let start_devices = raw_arg.as_deref() == Some("--devices");
    let themes = raw_arg.as_deref() == Some("--themes");
    let arg_path = if start_devices || themes {
        None
    } else {
        raw_arg.map(|raw| {
            if let Some(stripped) = raw.strip_prefix("file://") {
                PathBuf::from(kiba_core::trash::url_decode_string(stripped))
            } else {
                PathBuf::from(raw)
            }
        })
    };

    let start_dir = arg_path
        .and_then(|p| {
            let canonical = fs::canonicalize(&p).unwrap_or(p);
            if canonical.is_dir() {
                Some(canonical)
            } else {
                canonical.parent().map(|d| d.to_path_buf())
            }
        })
        .unwrap_or_else(|| PathBuf::from(&home));

    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(1280.0), px(780.0)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_decorations: Some(WindowDecorations::Client),
            app_id: Some("kiba".into()),
            titlebar: None,
            focus: true,
            show: true,
            ..Default::default()
        };

        cx.open_window(opts, move |window, cx| {
            window.set_window_title("Kiba — Arquivos");
            cx.activate(true);
            cx.new(|cx| {
                let mut app = KibaApp::new(start_dir, start_devices, window, cx);
                if themes {
                    app.modal = Some(state::ModalState::Themes);
                }
                app
            })
        })
        .detach_and_log_err(cx);
    });
}
