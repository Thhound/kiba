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
use kiba_system::file_manager;
use state::KibaApp;
use std::path::PathBuf;

fn main() {
    kiba_system::logging::install();
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s| s == "--file-manager-daemon") {
        if let Err(e) = std::env::current_exe()
            .map_err(|e| e.to_string())
            .and_then(|exe| file_manager::serve(exe).map_err(|e| e.to_string()))
        {
            eprintln!("FileManager1: {e}");
            std::process::exit(1)
        }
        return;
    }
    let start_devices = args.first().is_some_and(|s| s == "--devices");
    let themes = args.first().is_some_and(|s| s == "--themes");
    let mut windows =
        file_manager::parse_paths(args.into_iter().skip(usize::from(start_devices || themes)))
            .unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(2)
            });
    if windows.is_empty() {
        windows.insert(PathBuf::from(home), vec![]);
    }
    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        for (start_dir, selection) in windows {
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
                    let mut app = KibaApp::new(start_dir, selection, start_devices, window, cx);
                    if themes {
                        app.modal = Some(state::ModalState::Themes);
                    }
                    app
                })
            })
            .detach_and_log_err(cx);
        }
    });
}
