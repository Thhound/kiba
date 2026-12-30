use gpui::{Context, FontWeight, Render, Window, div, prelude::*, px};
use kiba_theme::Palette;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct DraggedFiles {
    pub paths: Vec<PathBuf>,
    pub label: String,
}

pub struct DragGhost {
    pub drag: DraggedFiles,
    pub palette: Palette,
}

impl Render for DragGhost {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let mods = window.modifiers();
        let (kind, badge, accent_mode) = if mods.shift {
            (crate::icons::Icon::Move, "Mover", true)
        } else if mods.control {
            (crate::icons::Icon::Copy, "Copiar", true)
        } else {
            (
                crate::icons::Icon::Drag,
                "Soltar (Shift=Mover · Ctrl=Copiar)",
                false,
            )
        };
        let fg = if accent_mode { p.accent_fg } else { p.text };

        div()
            .px(px(10.0))
            .py(px(6.0))
            .bg(if accent_mode { p.accent } else { p.surface_alt })
            .text_color(fg)
            .rounded(px(10.))
            .shadow_md()
            .border_color(p.border_active)
            .font_family(p.font_family)
            .text_size(px(11.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .font_weight(FontWeight::BOLD)
                    .child(crate::icons::icon_tinted(kind, 13.0, fg, p))
                    .child(badge),
            )
            .child(div().child(self.drag.label.clone()))
    }
}
