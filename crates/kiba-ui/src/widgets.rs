use gpui::{Div, FontWeight, div, prelude::*, px, relative};
use kiba_theme::Palette;

pub fn hairline_h(p: Palette) -> Div {
    div().w_full().h(px(1.0)).bg(p.border_subtle)
}

pub fn hairline_v(p: Palette) -> Div {
    div().h_full().w(px(1.0)).bg(p.border_subtle)
}

pub fn section_header(title: &'static str, p: Palette) -> Div {
    div()
        .px(px(17.0))
        .pt(px(16.0))
        .pb(px(4.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::BOLD)
        .text_color(p.text_dim)
        .child(title)
}

pub fn acid_badge(label: impl Into<String>, active: bool, p: Palette) -> Div {
    let text = label.into();
    div()
        .px(px(6.0))
        .py(px(1.0))
        .rounded(px(6.))
        .border_color(if active {
            p.border_active
        } else {
            p.border_subtle
        })
        .bg(if active { p.selected } else { p.surface_alt })
        .text_color(if active { p.accent } else { p.text_muted })
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

pub fn key_hint(key: &'static str, desc: &'static str, p: Palette) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .px(px(4.0))
                .rounded(px(6.))
                .border_color(p.border_subtle)
                .bg(p.bg)
                .text_color(p.accent)
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .child(key),
        )
        .child(div().text_size(px(11.0)).text_color(p.text_dim).child(desc))
}

pub fn usage_bar(fraction: f32, height: f32, warn_high: bool, p: Palette) -> Div {
    let pct = fraction.clamp(0.0, 1.0);
    let fill = if warn_high && pct > 0.90 {
        p.danger
    } else if warn_high && pct > 0.78 {
        p.warn
    } else {
        p.bar_fill
    };
    div()
        .w_full()
        .h(px(height))
        .rounded_full()
        .bg(p.bar_track)
        .overflow_hidden()
        .child(div().h_full().w(relative(pct)).rounded_full().bg(fill))
}

/// Folded folder with a contrasting tab, shared by the header and directory rows.
pub fn folder_mark(p: Palette, size: f32) -> Div {
    let r = size * 0.16;
    div()
        .w(px(size))
        .h(px(size * 0.82))
        .flex_shrink_0()
        .relative()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(relative(0.48))
                .h(relative(0.52))
                .rounded(px(r))
                .bg(p.accent_soft),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(relative(0.82))
                .rounded(px(r))
                .bg(p.accent_soft),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(relative(0.69))
                .rounded(px(r))
                .bg(p.accent)
                .child(
                    div()
                        .absolute()
                        .right(px(size * 0.14))
                        .bottom(px(size * 0.15))
                        .w(px(size * 0.26))
                        .h(px((size * 0.075).max(1.)))
                        .rounded_full()
                        .bg(p.accent_fg),
                ),
        )
}
