use crate::state::{InputFocus, KibaApp, ModalState, PromptKind, PromptModal};
use gpui::{Context, Div, MouseButton, div, prelude::*, px, relative};
use kiba_core::{PaneLocation, ViewMode};
use kiba_system::{SidebarFavorite, config::CustomTheme, icon_for_favorite_path};
use std::path::PathBuf;

#[derive(Clone)]
pub struct FavoriteDrag(pub PathBuf, pub String, pub kiba_theme::Palette);
impl gpui::Render for FavoriteDrag {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .bg(self.2.surface)
            .text_color(self.2.text)
            .rounded(px(8.))
            .p(px(10.))
            .child(kiba_ui::icon(kiba_ui::Icon::Folder, 18., self.2))
            .child(self.1.clone())
    }
}
impl KibaApp {
    pub fn tile_size(&self, i: usize) -> f32 {
        let base = self.config.zoom[i].clamp(32, 384);
        (if self.pane(i).view == ViewMode::Gallery {
            (base + 56).min(384)
        } else {
            base
        }) as f32
    }
    pub fn zoom_by(&mut self, i: usize, step: i32, cx: &mut Context<Self>) {
        if self.pane(i).current_dir().is_none() {
            return;
        }
        self.active_pane = i;
        if !matches!(self.active().view, ViewMode::Gallery | ViewMode::Grid) {
            self.set_view(ViewMode::Grid, cx);
        }
        let gallery = self.active().view == ViewMode::Gallery;
        let z = &mut self.config.zoom[i];
        *z = if step == 0 {
            128
        } else {
            ((*z).clamp(32, if gallery { 328 } else { 384 }) + step).clamp(32, 384)
        };
        self.scroll_cursor_into_view(i);
        self.zoom_gen += 1;
        let generation = self.zoom_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(240))
                .await;
            let _ = this.update(cx, |app, _| {
                if app.zoom_gen == generation {
                    app.save_config()
                }
            });
        })
        .detach();
        cx.notify();
    }
    pub fn expand_branch(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.branches.remove(&path).is_some() {
            cx.notify();
            return;
        }
        self.branches.insert(path.clone(), vec![]);
        let dir = path.clone();
        let hidden = self.config.show_hidden;
        cx.spawn(async move |this, cx| {
            let children = cx
                .background_executor()
                .spawn(async move {
                    let mut items = std::fs::read_dir(dir)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter(|e| {
                            e.file_type().is_ok_and(|t| t.is_dir())
                                && (hidden || !e.file_name().to_string_lossy().starts_with('.'))
                        })
                        .map(|e| e.path())
                        .collect::<Vec<_>>();
                    items.sort();
                    items
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(slot) = app.branches.get_mut(&path) {
                    *slot = children;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
    pub fn tree_rows(
        &self,
        mut list: gpui::Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let p = self.palette;
        let mut stack = vec![(PathBuf::from("/"), 0usize)];
        let mut idx = 0usize;
        while let Some((path, depth)) = stack.pop() {
            idx += 1;
            let open = self.branches.get(&path);
            if let Some(items) = open {
                stack.extend(items.iter().rev().map(|d| (d.clone(), depth + 1)))
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "/".into());
            let current = self.active().current_dir() == Some(&path);
            let nav = path.clone();
            let danger = path.parent() == Some(std::path::Path::new("/"))
                && matches!(
                    name.as_str(),
                    "usr"
                        | "etc"
                        | "boot"
                        | "bin"
                        | "sbin"
                        | "lib"
                        | "lib64"
                        | "dev"
                        | "proc"
                        | "sys"
                        | "var"
                        | "root"
                        | "run"
                        | "opt"
                );
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .h(px(30.))
                    .flex_shrink_0()
                    .pl(px(5. + (depth.min(8) * 12) as f32))
                    .rounded(px(7.))
                    .bg(if current { p.selected } else { p.surface })
                    .text_size(px(12.))
                    .text_color(if danger { p.danger } else { p.text })
                    .child(
                        div()
                            .id(("branch", idx))
                            .cursor_pointer()
                            .w(px(20.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.expand_branch(path.clone(), cx)
                            }))
                            .child(if open.is_some() { "▾" } else { "▸" }),
                    )
                    .child(
                        div()
                            .id(("tree-nav", idx))
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .cursor_pointer()
                            .hover(|s| s.text_color(p.accent))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.navigate_to(
                                    this.active_pane,
                                    PaneLocation::Dir(nav.clone()),
                                    cx,
                                )
                            }))
                            .child(name),
                    ),
            );
        }
        list
    }
    pub fn ask(
        &mut self,
        kind: PromptKind,
        title: &str,
        hint: &str,
        value: String,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(ModalState::Prompt(PromptModal {
            kind,
            title: title.into(),
            subtitle: hint.into(),
            value,
            error: None,
        }));
        self.edit_cursor = usize::MAX;
        self.input_focus = InputFocus::Prompt;
        cx.notify();
    }
    pub fn edit_group(&mut self, id: Option<String>, val: &str) -> Result<String, String> {
        if let Some(key) = id {
            if val.is_empty() && key.starts_with("user:") {
                self.config.sections.retain(|n| n != &key);
                self.config.collapsed.retain(|n| n != &key);
                self.config.names.remove(&key);
                for f in &mut self.config.favorites {
                    if f.group == key {
                        f.group.clear();
                    }
                }
            } else if !val.is_empty() {
                self.config.names.insert(key, val.into());
            } else {
                return Err("Informe o nome".into());
            }
        } else {
            if val.is_empty() {
                return Err("Informe o nome".into());
            }
            let key = format!("user:{val}");
            if self.config.sections.contains(&key) {
                return Err("Grupo existente".into());
            }
            self.config.sections.push(key.clone());
            self.config.names.insert(key, val.into());
        }
        self.save_config();
        Ok("Barra lateral atualizada".into())
    }
    pub fn edit_favorite(&mut self, path: PathBuf, val: &str) -> Result<String, String> {
        if val.is_empty() {
            self.config.favorites.retain(|f| f.path != path);
        } else if let Some(f) = self.config.favorites.iter_mut().find(|f| f.path == path) {
            f.name = val.to_owned();
        }
        self.save_config();
        Ok("Favoritos atualizados".into())
    }
    pub fn pin(&mut self, path: PathBuf, group: String, cx: &mut Context<Self>) {
        if let Some(f) = self.config.favorites.iter_mut().find(|f| f.path == path) {
            f.group = group;
        } else {
            self.config.favorites.push(SidebarFavorite {
                name: path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy()
                    .into_owned(),
                icon: icon_for_favorite_path(&path).into(),
                path,
                group,
            });
        }
        self.save_config();
        cx.notify();
    }
    pub fn section_title(
        &self,
        index: usize,
        id: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette;
        let key = id.to_string();
        let edit = key.clone();
        let drop_key = key.clone();
        let group = if id == "Favoritos" {
            String::new()
        } else {
            key.clone()
        };
        let label = self
            .config
            .names
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.into());
        let old = label.clone();
        let closed = self.config.collapsed.contains(&key);
        div()
            .id(("group-row", index))
            .flex()
            .items_center()
            .flex_shrink_0()
            .mx(px(10.))
            .mt(px(12.))
            .h(px(26.))
            .text_size(px(11.))
            .text_color(p.text_muted)
            .gap(px(6.))
            .when(id == "Favoritos" || id.starts_with("user:"), |row| {
                row.drag_over::<FavoriteDrag>(move |s, _, _, _| s.bg(p.selected))
                    .on_drop(cx.listener(move |this, drag: &FavoriteDrag, _, cx| {
                        cx.stop_propagation();
                        this.pin(drag.0.clone(), group.clone(), cx);
                    }))
                    .drag_over::<kiba_ui::DraggedFiles>(move |s, _, _, _| s.bg(p.selected))
                    .on_drop(
                        cx.listener(move |this, drag: &kiba_ui::DraggedFiles, _, cx| {
                            cx.stop_propagation();
                            for path in &drag.paths {
                                if this
                                    .active()
                                    .rows
                                    .iter()
                                    .any(|r| r.entry.path == *path && r.entry.is_dir)
                                    || this.config.favorites.iter().any(|f| f.path == *path)
                                {
                                    this.pin(
                                        path.clone(),
                                        if drop_key == "Favoritos" {
                                            String::new()
                                        } else {
                                            drop_key.clone()
                                        },
                                        cx,
                                    );
                                }
                            }
                        }),
                    )
            })
            .child(
                div()
                    .id(("section", index))
                    .cursor_pointer()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if closed {
                            this.config.collapsed.retain(|k| k != &key)
                        } else {
                            this.config.collapsed.push(key.clone())
                        }
                        this.save_config();
                        cx.notify();
                    }))
                    .child(format!("{}  {label}", if closed { "▸" } else { "▾" })),
            )
            .child(
                div()
                    .id(("rename-section", index))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask(
                            PromptKind::Group(Some(edit.clone())),
                            "Editar seção",
                            if edit.starts_with("user:") {
                                "Esvazie para remover o grupo e manter os favoritos"
                            } else {
                                "Nome da seção"
                            },
                            old.clone(),
                            cx,
                        )
                    }))
                    .child("✎"),
            )
            .child(
                div()
                    .id(("move-section", index))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let len = this.config.sections.len();
                        this.config.sections.swap(index, (index + len - 1) % len);
                        this.save_config();
                        cx.notify();
                    }))
                    .child("↑"),
            )
    }
    pub fn update_draft(&mut self, i: usize, val: &str) -> Result<String, String> {
        let Some(t) = self.draft.as_mut() else {
            return Err("Nenhum tema em edição".into());
        };
        if i == 5 {
            t.name = val.into()
        } else if i == 6 {
            t.radius = val
                .parse::<u8>()
                .ok()
                .filter(|n| *n <= 22)
                .ok_or("Use 0 a 22")?
        } else {
            let value = if val.contains(',') {
                let rgb = val
                    .split(',')
                    .map(|s| s.trim().parse::<u8>())
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "RGB inválido")?;
                if rgb.len() != 3 {
                    return Err("Use R,G,B".into());
                }
                format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
            } else {
                val.trim_start_matches('#').to_string()
            };
            if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Cor inválida".into());
            }
            t.colors[i] = value;
        }
        Ok("Atualizado".into())
    }
    pub fn start_editor(&mut self, cx: &mut Context<Self>) {
        let p = self.palette;
        let mut name = "Meu tema".to_string();
        let mut number = 1;
        while self.customs.iter().any(|t| t.name == name) {
            number += 1;
            name = format!("Meu tema {number}");
        }
        self.draft = Some(CustomTheme {
            name,
            colors: [p.bg, p.surface, p.text, p.accent, p.accent_soft]
                .map(|c| format!("{:06x}", u32::from(c) >> 8)),
            radius: p.radius as u8,
        });
        self.modal = Some(ModalState::Editor);
        cx.notify();
    }
    pub fn editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let fallback = CustomTheme {
            name: "Meu tema".into(),
            colors: ["101011", "141416", "f5f4ef", "a6ff00", "7ec900"].map(String::from),
            radius: 9,
        };
        let draft = self.draft.as_ref().unwrap_or(&fallback);
        let palette = draft.palette();
        let p = palette.clone().unwrap_or(self.palette);
        let mut card = div()
            .id("editor")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(px(410.))
            .max_w(relative(0.94))
            .max_h(relative(0.9))
            .overflow_y_scroll()
            .rounded(px(18.))
            .p(px(20.))
            .bg(p.surface)
            .text_color(p.text)
            .text_size(px(14.))
            .child("Personalizar tema");
        for (i, label) in [
            "Fundo", "Painéis", "Texto", "Destaque", "Ícones", "Nome", "Raio",
        ]
        .iter()
        .enumerate()
        {
            let value = match i {
                5 => draft.name.clone(),
                6 => draft.radius.to_string(),
                _ => draft.colors[i].clone(),
            };
            let copy = value.clone();
            card = card.child(
                div()
                    .id(("field", i))
                    .mt(px(7.))
                    .p(px(8.))
                    .flex()
                    .gap(px(10.))
                    .rounded(px(p.radius))
                    .cursor_pointer()
                    .bg(p.bg)
                    .hover(|s| s.bg(p.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask(
                            PromptKind::ThemeField(i),
                            "Editar valor",
                            "HEX ou R,G,B para cores · Ctrl+U limpa · Enter aplica",
                            copy.clone(),
                            cx,
                        )
                    }))
                    .when(i < 5, |row| {
                        row.child(
                            div()
                                .size(px(16.))
                                .rounded_full()
                                .bg(gpui::rgb(u32::from_str_radix(&value, 16).unwrap_or(0))),
                        )
                    })
                    .child(div().flex_1().child(*label))
                    .child(value),
            );
        }
        card = card.child(
            div().flex().gap(px(5.)).mt(px(10.)).children(
                [
                    "ed967c", "e3bd70", "99ce83", "77ded0", "88bcff", "cba6f7", "ffabcc", "762d58",
                    "18436e", "315434",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, color)| {
                    div()
                        .id(("swatch", i))
                        .cursor_pointer()
                        .size(px(23.))
                        .rounded_full()
                        .bg(gpui::rgb(u32::from_str_radix(color, 16).unwrap()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(t) = this.draft.as_mut() {
                                t.colors[3] = color.into();
                                cx.notify();
                            }
                        }))
                }),
            ),
        );
        if let Err(e) = palette {
            card = card.child(div().text_color(p.danger).child(e));
        }
        card.child(
            div()
                .id("save-theme")
                .cursor_pointer()
                .mt(px(12.))
                .p(px(10.))
                .bg(p.accent)
                .text_color(p.accent_fg)
                .rounded(px(9.))
                .text_center()
                .child("Salvar tema")
                .on_click(cx.listener(|this, _, _, cx| {
                    let Some(t) = this.draft.as_ref() else {
                        return;
                    };
                    match t.palette().and_then(|pal| t.save().map(|()| pal)) {
                        Ok(mut pal) => {
                            pal.icon_style = this.config.icon_style;
                            this.config.custom = Some(t.name.clone());
                            this.palette = pal;
                            this.customs = CustomTheme::load_all();
                            this.save_config();
                            this.modal = None;
                            cx.notify();
                        }
                        Err(e) => this.set_toast(e, true, cx),
                    }
                })),
        )
    }
    pub fn commands(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .id("cmd")
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(px(335.))
            .rounded(px(18.))
            .p(px(14.))
            .bg(p.surface)
            .children(
                [
                    "Aparência",
                    "Criar tema",
                    "Favoritar pasta · Ctrl+D",
                    "Dividir · F3",
                    "Modo zen · F11",
                    "Mostrar ocultos",
                    "Alternar transições de cor",
                    "Alternar espaçamento das listas",
                    "Nova pasta",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, title)| {
                    div()
                        .id(("cmd", i))
                        .cursor_pointer()
                        .rounded(px(8.))
                        .p(px(9.))
                        .hover(|s| s.bg(p.hover))
                        .child(title)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.modal = None;
                            match i {
                                0 => this.modal = Some(ModalState::Themes),
                                1 => this.start_editor(cx),
                                2 => this.toggle_favorite_current(cx),
                                3 => this.toggle_split(cx),
                                4 => {
                                    this.config.zen = !this.config.zen;
                                    this.save_config();
                                }
                                5 => this.toggle_hidden(cx),
                                6 => {
                                    this.config.fade = !this.config.fade;
                                    this.save_config();
                                }
                                7 => {
                                    this.config.spacious = !this.config.spacious;
                                    this.save_config();
                                }
                                _ => this.open_new_folder_prompt(cx),
                            }
                            cx.notify();
                        }))
                }),
            )
    }
}
