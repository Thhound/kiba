//! Strictly non-blocking async workers for `kiba-app`.
//!
//! Zero `std::fs` on the UI thread, zero busy-polling loops:
//! - `DirWatcher` sleeps inside kernel `poll()` and wakes a single GPUI task ONLY on real FS events.
//! - Transfer progress ticks ONLY while a transfer is actively running.
//! - Previews are debounced (35ms) and generation-gated so fast arrow scrolling stays silky smooth.

use crate::state::KibaApp;
use ahash::AHashMap;
use gpui::{Context, ScrollStrategy};
use kiba_core::{
    ArchiveFormat, DirWatcher, PaneLocation, SearchOptions, SortColumn, TransferProgress, UndoOp,
    VisibleRow, build_preview, build_tree_rows, compute_dir_size_fast, copy_paths_tracked,
    list_recent_entries, list_trash_entries, move_paths_tracked, partition_free_space_for,
    search_recursive_dir, trash_count,
};
use kiba_system::{is_gvfs_path, scan_storage};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

impl KibaApp {
    pub fn refresh_pane(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        self.pane_gen[pane_idx] = self.pane_gen[pane_idx].wrapping_add(1);
        let generation = self.pane_gen[pane_idx];
        self.search_cancel[pane_idx].store(true, Ordering::Release);
        let cancel = Arc::new(AtomicBool::new(false));
        self.search_cancel[pane_idx] = cancel.clone();

        // Stop old watcher cleanly before spawning a new one
        self.watches[pane_idx] = None;

        let show_hidden = self.config.show_hidden
            || (pane_idx == 0
                && self.startup_selection.iter().any(|p| {
                    p.file_name()
                        .is_some_and(|s| s.as_encoded_bytes().starts_with(b"."))
                }));
        let folders_first = self.config.folders_first;
        let home_dir = self.home_dir.clone();
        let extra_recent = self.extra_recent.clone();

        let location = self.pane(pane_idx).location.clone();
        self.pane_mut(pane_idx).error_msg = None;
        self.pane_mut(pane_idx).searching = false;
        self.pane_mut(pane_idx).skipped = 0;

        if !matches!(location, PaneLocation::Dir(_)) {
            let pane = self.pane_mut(pane_idx);
            pane.rows = Default::default();
            pane.clear_selection();
            pane.columns = 1;
            if pane_idx == self.active_pane {
                self.schedule_preview_for_cursor(cx);
            }
        }
        match location {
            PaneLocation::Dir(dir) => {
                let expanded = self.pane(pane_idx).expanded_dirs.clone();
                let sort_col = self.pane(pane_idx).sort_col;
                let sort_desc = self.pane(pane_idx).sort_desc;
                let filter = self.pane(pane_idx).filter.clone();
                let use_regex = self.pane(pane_idx).filter_regex;
                let local = !kiba_core::watch::is_remote(&dir);
                let recursive =
                    self.pane(pane_idx).filter_recursive && !filter.trim().is_empty() && local;

                // Spawn true 0.0% idle CPU kernel-blocking inotify watcher for local directories
                if !recursive {
                    let (tx, rx) = crossbeam_channel::bounded::<()>(2);
                    let exp_vec: Vec<PathBuf> = expanded.iter().cloned().collect();
                    match DirWatcher::spawn(dir.clone(), exp_vec, move || {
                        let _ = tx.try_send(());
                    }) {
                        Err(e) => {
                            kiba_system::logging::watch_warning(&e);
                            if matches!(e, kiba_core::watch::WatchError::LimitReached) {
                                self.set_toast(e.message(), true, cx);
                            }
                        }
                        Ok(handle) => {
                            self.watches[pane_idx] = Some(handle);
                            cx.spawn(async move |this, cx| {
                                // Blocks inside kernel/channel on background pool at 0.00% CPU until real FS change!
                                let changed = cx
                                    .background_executor()
                                    .spawn(async move { rx.recv().is_ok() })
                                    .await;
                                if changed {
                                    let _ = this.update(cx, |app, cx| {
                                        if app.pane_gen[pane_idx] == generation {
                                            app.refresh_pane(pane_idx, cx);
                                        }
                                    });
                                }
                            })
                            .detach();
                        }
                    }
                }

                let size_map: AHashMap<PathBuf, u64> = if sort_col == SortColumn::Size {
                    self.dir_sizes
                        .iter()
                        .map(|(k, (b, _))| (k.clone(), *b))
                        .collect()
                } else {
                    AHashMap::new()
                };

                if recursive {
                    self.pane_mut(pane_idx).searching = true;
                    self.pane_mut(pane_idx).rows = Arc::new(Vec::new());
                    self.pane_mut(pane_idx).clear_selection();
                }

                cx.spawn(async move |this, cx| {
                    if !filter.is_empty() {
                        cx.background_executor()
                            .timer(Duration::from_millis(75))
                            .await;
                    }
                    if cancel.load(Ordering::Acquire) {
                        return;
                    }

                    let (batch_tx, batch_rx) = crossbeam_channel::unbounded::<Vec<VisibleRow>>();
                    let cancel_bg = cancel.clone();
                    let worker = cx.background_executor().spawn(async move {
                        let space = if local {
                            partition_free_space_for(&dir)
                        } else {
                            None
                        };
                        let mut skipped = 0usize;
                        let result = if recursive {
                            let (rows, errs) = search_recursive_dir(
                                &dir,
                                &filter,
                                SearchOptions {
                                    show_hidden,
                                    use_regex,
                                },
                                |batch| {
                                    let _ = batch_tx.send(batch);
                                },
                                &cancel_bg,
                            );
                            skipped = errs;
                            Ok(rows)
                        } else {
                            build_tree_rows(
                                &dir,
                                &expanded,
                                show_hidden,
                                sort_col,
                                sort_desc,
                                folders_first,
                                &filter,
                                &size_map,
                            )
                        };
                        (space, result, skipped)
                    });

                    // Stream intermediate search batches ONLY while searching
                    if recursive {
                        let mut streamed = Vec::new();
                        loop {
                            let rx_clone = batch_rx.clone();
                            let next = cx
                                .background_executor()
                                .spawn(async move { rx_clone.recv().ok() })
                                .await;
                            match next {
                                Some(batch) => {
                                    streamed.extend(batch);
                                    let snap = Arc::new(streamed.clone());
                                    let keep = this.update(cx, |app, cx| {
                                        if app.pane_gen[pane_idx] != generation {
                                            return false;
                                        }
                                        app.pane_mut(pane_idx).rows = snap;
                                        cx.notify();
                                        true
                                    });
                                    if !matches!(keep, Ok(true)) {
                                        return;
                                    }
                                }
                                None => break,
                            }
                        }
                    }

                    let (space, result, skipped) = worker.await;
                    let _ = this.update(cx, |app, cx| {
                        if app.pane_gen[pane_idx] != generation {
                            return;
                        }
                        let pane = app.pane_mut(pane_idx);
                        pane.searching = false;
                        pane.skipped = skipped;
                        pane.free_space = space;
                        match result {
                            Ok(rows) => {
                                let len = rows.len();
                                pane.rows = Arc::new(rows);
                                if pane.anchor_idx.is_some_and(|i| i >= len) {
                                    pane.anchor_idx = None;
                                }
                                if len == 0 {
                                    pane.cursor_idx = 0;
                                } else if pane.cursor_idx >= len {
                                    pane.cursor_idx = len - 1;
                                }
                            }
                            Err(err) => {
                                pane.error_msg = Some(err);
                                pane.rows = Arc::new(Vec::new());
                                pane.cursor_idx = 0;
                            }
                        }
                        if pane_idx == 0 && !app.startup_selection.is_empty() {
                            let mut wanted = std::mem::take(&mut app.startup_selection);
                            let pane = app.pane_mut(pane_idx);
                            wanted.retain(|path| pane.rows.iter().any(|r| r.entry.path == *path));
                            if let Some(i) = pane
                                .rows
                                .iter()
                                .position(|r| wanted.contains(&r.entry.path))
                            {
                                pane.cursor_idx = i;
                                pane.anchor_idx = Some(i);
                                pane.selected = wanted;
                                app.scroll_cursor_into_view(0);
                            }
                        }
                        if pane_idx == app.active_pane {
                            app.schedule_preview_for_cursor(cx);
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            PaneLocation::Trash => {
                cx.spawn(async move |this, cx| {
                    let entries = cx
                        .background_executor()
                        .spawn(async move { list_trash_entries() })
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        if app.pane_gen[pane_idx] != generation {
                            return;
                        }
                        app.trash_count = entries.len();
                        app.pane_mut(pane_idx).trash_rows = Arc::new(entries);
                        cx.notify();
                    });
                })
                .detach();
            }
            PaneLocation::Recent => {
                cx.spawn(async move |this, cx| {
                    let entries = cx
                        .background_executor()
                        .spawn(async move { list_recent_entries(&extra_recent, &home_dir) })
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        if app.pane_gen[pane_idx] != generation {
                            return;
                        }
                        app.pane_mut(pane_idx).recent_rows = Arc::new(entries);
                        cx.notify();
                    });
                })
                .detach();
            }
            PaneLocation::Devices => {
                self.refresh_storage(cx);
            }
        }
        cx.notify();
    }

    pub fn refresh_storage(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let (snap, tcount) = cx
                .background_executor()
                .spawn(async move { (scan_storage(), trash_count()) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.storage = snap;
                app.trash_count = tcount;
                cx.notify();
            });
        })
        .detach();
    }

    /// Debounced async preview + directory size computation — never blocks UI thread.
    pub fn schedule_preview_for_cursor(&mut self, cx: &mut Context<Self>) {
        self.preview_gen = self.preview_gen.wrapping_add(1);
        if !self.config.show_preview {
            return;
        }
        let target = self
            .active()
            .focused_row()
            .map(|r| (r.entry.path.clone(), r.entry.is_dir));
        let Some((path, is_dir)) = target else {
            self.preview = None;
            return;
        };

        let generation = self.preview_gen;

        let preview_path = path.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(35))
                .await;
            let data = cx
                .background_executor()
                .spawn(async move { build_preview(&preview_path) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.preview_gen != generation {
                    return;
                }
                app.preview = data;
                cx.notify();
            });
        })
        .detach();

        if is_dir && !is_gvfs_path(&path) && !self.dir_sizes.contains_key(&path) {
            self.dir_size_cancel.store(true, Ordering::Release);
            let cancel = Arc::new(AtomicBool::new(false));
            self.dir_size_cancel = cancel.clone();
            let dir_path = path.clone();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move { compute_dir_size_fast(&dir_path, 40_000, &cancel) })
                    .await;
                if let Some(stats) = res {
                    let _ = this.update(cx, |app, cx| {
                        app.dir_sizes.insert(path, stats);
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    }

    pub fn start_copy_or_move(
        &mut self,
        sources: Vec<PathBuf>,
        dest_dir: PathBuf,
        is_move: bool,
        cx: &mut Context<Self>,
    ) {
        if self.active_transfer.is_some() {
            self.set_toast("Aguarde a operação atual ou cancele com Esc", true, cx);
            return;
        }

        if sources.is_empty() {
            return;
        }
        let label = if is_move {
            format!("Movendo {} item(ns)", sources.len())
        } else {
            format!("Copiando {} item(ns)", sources.len())
        };
        let progress = Arc::new(TransferProgress::new(label));
        self.active_transfer = Some(progress.clone());
        cx.notify();

        let done_flag = Arc::new(AtomicBool::new(false));
        let done_poll = done_flag.clone();
        // Progress refresh task runs ONLY until `done_flag` turns true!
        cx.spawn(async move |this, cx| {
            while !done_poll.load(Ordering::Acquire) {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                if done_poll.load(Ordering::Acquire) {
                    break;
                }
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();

        let prog_bg = progress.clone();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    if is_move {
                        move_paths_tracked(&sources, &dest_dir, &prog_bg)
                            .map(|pairs| {
                                (
                                    Some(UndoOp::Move(pairs.clone())),
                                    format!("{} item(ns) movido(s)", pairs.len()),
                                )
                            })
                            .map_err(|pe| pe.message)
                    } else {
                        copy_paths_tracked(&sources, &dest_dir, &prog_bg)
                            .map(|created| {
                                (
                                    Some(UndoOp::Copy(created.clone())),
                                    format!("{} item(ns) copiado(s)", created.len()),
                                )
                            })
                            .map_err(|pe| pe.message)
                    }
                })
                .await;
            done_flag.store(true, Ordering::Release);

            let _ = this.update(cx, |app, cx| {
                app.active_transfer = None;
                match outcome {
                    Ok((undo, msg)) => {
                        if let Some(op) = undo {
                            app.undo_stack.push(op);
                        }
                        app.set_toast(msg, false, cx);
                    }
                    Err(err) => {
                        app.set_toast(err, true, cx);
                    }
                }
                app.refresh_pane(0, cx);
                if app.config.split_view {
                    app.refresh_pane(1, cx);
                }
            });
        })
        .detach();
    }

    pub fn start_compress(
        &mut self,
        sources: Vec<PathBuf>,
        dest_dir: PathBuf,
        format: ArchiveFormat,
        cx: &mut Context<Self>,
    ) {
        if self.active_transfer.is_some() {
            self.set_toast("Aguarde a operação atual ou cancele com Esc", true, cx);
            return;
        }

        let base_name = if sources.len() == 1 {
            sources[0]
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "arquivo".into())
        } else {
            "selecao".into()
        };
        let progress = Arc::new(TransferProgress::new(format!(
            "Compactando {}…",
            format.label()
        )));
        self.active_transfer = Some(progress.clone());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    kiba_core::archive::compress_tracked(
                        &sources, &dest_dir, &base_name, format, &progress,
                    )
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.active_transfer = None;
                match res {
                    Ok(out) => app.set_toast(
                        format!(
                            "Criado {}",
                            out.file_name().unwrap_or_default().to_string_lossy()
                        ),
                        false,
                        cx,
                    ),
                    Err(e) => app.set_toast(e, true, cx),
                }
                app.refresh_pane(0, cx);
                if app.config.split_view {
                    app.refresh_pane(1, cx);
                }
            });
        })
        .detach();
    }

    pub fn start_extract(
        &mut self,
        archive: PathBuf,
        into_subfolder: bool,
        cx: &mut Context<Self>,
    ) {
        if self.active_transfer.is_some() {
            self.set_toast("Aguarde a operação atual ou cancele com Esc", true, cx);
            return;
        }

        let progress = Arc::new(TransferProgress::new("Extraindo arquivo…"));
        self.active_transfer = Some(progress.clone());
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    kiba_core::archive::extract_tracked(&archive, into_subfolder, &progress)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.active_transfer = None;
                match res {
                    Ok(dest) => app.set_toast(format!("Extraído em {}", dest.display()), false, cx),
                    Err(e) => app.set_toast(e, true, cx),
                }
                app.refresh_pane(0, cx);
                if app.config.split_view {
                    app.refresh_pane(1, cx);
                }
            });
        })
        .detach();
    }

    pub fn scroll_cursor_into_view(&self, pane_idx: usize) {
        let idx = self.pane(pane_idx).cursor_idx;
        self.pane(pane_idx)
            .scroll
            .scroll_to_item(idx / self.pane(pane_idx).columns, ScrollStrategy::Nearest);
    }
}
