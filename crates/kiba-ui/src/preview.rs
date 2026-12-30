use gpui::{Div, FontWeight, ObjectFit, div, img, prelude::*, px};
use kiba_core::{PreviewData, PreviewKind, format_size, format_timestamp};
use kiba_theme::Palette;

/// Renders the Yazi/Dolphin-inspired Inspector/Preview content in ACID style.
pub fn render_preview_body(
    data: &PreviewData,
    dir_size_cached: Option<(u64, u64)>,
    max_img_height: f32,
    p: Palette,
    thumbnail: Option<std::sync::Arc<gpui::RenderImage>>,
) -> Div {
    let e = &data.entry;
    let mut root = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .text_color(p.text);

    // Header: Icon + Name + Kind pill
    root = root.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pb(px(8.0))
            .border_b_1()
            .border_color(p.border_subtle)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(crate::icons::file_icon(e, 22.0, p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .child(e.name.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.5))
                    .text_color(p.text_muted)
                    .child(e.kind_label)
                    .child(data.permissions.clone()),
            ),
    );

    // Content preview block
    match &data.kind {
        PreviewKind::Image { path, dimensions } => {
            let mut img_box = div()
                .w_full()
                .rounded(px(p.radius))
                .bg(p.bg)
                .p(px(6.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.0))
                .child(if let Some(thumb) = thumbnail {
                    img(thumb)
                        .w_full()
                        .h(px(max_img_height))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                } else if max_img_height > 220. || kiba_system::is_gvfs_path(path) {
                    img(path.clone())
                        .max_w_full()
                        .max_h(px(max_img_height))
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(11.))
                        .text_color(p.text_dim)
                        .child("Espaço para ampliar")
                        .into_any_element()
                });
            if let Some((w, h)) = dimensions {
                img_box = img_box.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.accent)
                        .child(format!("{w} × {h} px · {}", format_size(e.size))),
                );
            }
            root = root.child(img_box);
        }
        PreviewKind::Text {
            lines,
            truncated,
            total_lines_hint,
        } => {
            let mut code_box = div()
                .w_full()
                .rounded(px(p.radius))
                .bg(p.bg)
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(1.5))
                .overflow_hidden();

            for (idx, line) in lines.iter().take(42).enumerate() {
                code_box = code_box.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .child(
                            div()
                                .w(px(26.0))
                                .flex_shrink_0()
                                .text_color(p.text_dim)
                                .child(format!("{:>3}", idx + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(p.text_muted)
                                .child(if line.is_empty() {
                                    " ".to_string()
                                } else {
                                    line.clone()
                                }),
                        ),
                );
            }
            if *truncated {
                code_box = code_box.child(
                    div()
                        .pt(px(4.0))
                        .text_size(px(11.))
                        .text_color(p.accent)
                        .child(format!(
                            "… ({total_lines_hint}+ linhas · Espaço p/ Quick Look)"
                        )),
                );
            }
            root = root.child(code_box);
        }
        PreviewKind::Directory {
            total_items,
            sample,
        } => {
            let mut box_el = div()
                .w_full()
                .rounded(px(p.radius))
                .bg(p.bg)
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .pb(px(4.0))
                        .child(match dir_size_cached {
                            Some((bytes, deep)) => format!(
                                "{total_items} diretos · {deep} totais · {}",
                                format_size(bytes)
                            ),
                            None => format!("{total_items} item(ns) na pasta"),
                        }),
                );

            for (name, is_dir, icon) in sample.iter().take(20) {
                box_el = box_el.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.))
                        .child(crate::icons::file_icon_by_name(
                            name, *is_dir, false, 0, *icon, 14.0, p,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(if *is_dir { p.text } else { p.text_muted })
                                .child(name.clone()),
                        ),
                );
            }
            if *total_items > sample.len() {
                box_el = box_el.child(
                    div()
                        .pt(px(3.0))
                        .text_size(px(11.))
                        .text_color(p.text_dim)
                        .child(format!("+ {} itens restantes", total_items - sample.len())),
                );
            }
            root = root.child(box_el);
        }
        PreviewKind::Archive { entries } => {
            let mut box_el = div()
                .w_full()
                .rounded(px(p.radius))
                .bg(p.bg)
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .pb(px(4.0))
                        .child(format!("CONTEÚDO ({} exibidos)", entries.len())),
                );
            for item in entries.iter().take(24) {
                box_el = box_el.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.text_muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(item.clone()),
                );
            }
            root = root.child(box_el);
        }
        PreviewKind::Binary { hex_lines } => {
            let mut box_el = div()
                .w_full()
                .rounded(px(p.radius))
                .bg(p.bg)
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(1.5))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.warn)
                        .pb(px(3.0))
                        .child("Binário · cabeçalho hexadecimal"),
                );
            for line in hex_lines.iter().take(12) {
                box_el = box_el.child(
                    div()
                        .text_size(px(9.5))
                        .text_color(p.text_dim)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(line.clone()),
                );
            }
            root = root.child(box_el);
        }
        PreviewKind::Empty(msg) => {
            root = root.child(
                div()
                    .w_full()
                    .border_1()
                    .border_color(p.border_subtle)
                    .bg(p.bg)
                    .p(px(10.0))
                    .text_size(px(12.))
                    .text_color(p.text_dim)
                    .child(msg.clone()),
            );
        }
    }

    // Metadata table
    let size_display = if e.is_dir {
        match dir_size_cached {
            Some((b, _)) => format_size(b),
            None => "Calculando…".into(),
        }
    } else {
        format_size(e.size)
    };

    let mut meta = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .pt(px(6.0))
        .border_t_1()
        .border_color(p.border_subtle)
        .text_size(px(12.))
        .child(meta_row("Tamanho", size_display, p))
        .child(meta_row("Modificado", format_timestamp(e.modified), p))
        .child(meta_row("Permissões", data.permissions.clone(), p));

    if let Some(ref target) = data.symlink_target {
        meta = meta.child(meta_row("Link →", target.clone(), p));
    }

    root.child(meta)
}

fn meta_row(label: &'static str, value: String, p: Palette) -> Div {
    div()
        .flex()
        .flex_row()
        .justify_between()
        .gap(px(8.0))
        .child(div().text_color(p.text_dim).child(label))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(p.text_muted)
                .child(value),
        )
}
