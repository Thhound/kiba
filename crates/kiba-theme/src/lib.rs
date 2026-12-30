//! Paletas compartilhadas pela interface do Kiba.

use gpui::{Rgba, rgb};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeVariant {
    #[default]
    Acid,
    Signal,
    Cafe,
    Manga,
    Memoria,
    Catppuccin,
    Bambu,
    Paperwhite,
    Neon,
    Anime,
    Jellyfish,
    Gruvbox,
    Nord,
    Dracula,
    TokyoNight,
    Everforest,
    RosePine,
    Kanagawa,
    Solarized,
    OneDark,
    Ayu,
    Monokai,
    MaterialOcean,
    Bosque,
    Linho,
    PorDoSol,
    Neblina,
    Matcha,
    Cacau,
    Jelly,
}
impl ThemeVariant {
    pub const ALL: [Self; 30] = [
        Self::Acid,
        Self::Signal,
        Self::Cafe,
        Self::Manga,
        Self::Memoria,
        Self::Catppuccin,
        Self::Bambu,
        Self::Paperwhite,
        Self::Neon,
        Self::Anime,
        Self::Jellyfish,
        Self::Gruvbox,
        Self::Nord,
        Self::Dracula,
        Self::TokyoNight,
        Self::Everforest,
        Self::RosePine,
        Self::Kanagawa,
        Self::Solarized,
        Self::OneDark,
        Self::Ayu,
        Self::Monokai,
        Self::MaterialOcean,
        Self::Bosque,
        Self::Linho,
        Self::PorDoSol,
        Self::Neblina,
        Self::Matcha,
        Self::Cacau,
        Self::Jelly,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Acid => "Ácido",
            Self::Signal => "Sinal",
            Self::Cafe => "Café",
            Self::Manga => "Manga",
            Self::Memoria => "Memória",
            Self::Catppuccin => "Catppuccin",
            Self::Bambu => "Bambu",
            Self::Paperwhite => "Paperwhite",
            Self::Neon => "Neon",
            Self::Anime => "Anime",
            Self::Jellyfish => "Jellyfish",
            Self::Gruvbox => "Gruvbox",
            Self::Nord => "Nord",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "Tokyo Night",
            Self::Everforest => "Everforest",
            Self::RosePine => "Rosé Pine",
            Self::Kanagawa => "Kanagawa",
            Self::Solarized => "Solarized",
            Self::OneDark => "One Dark",
            Self::Ayu => "Ayu",
            Self::Monokai => "Monokai",
            Self::MaterialOcean => "Material Ocean",
            Self::Bosque => "Bosque",
            Self::Linho => "Linho",
            Self::PorDoSol => "Pôr do Sol",
            Self::Neblina => "Neblina",
            Self::Matcha => "Matcha",
            Self::Cacau => "Cacau",
            Self::Jelly => "Jelly",
        }
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|v| *v == self).unwrap();
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub icon_style: u8,
    pub variant: ThemeVariant,
    /// Deep canvas background (hollow interior).
    pub bg: Rgba,
    /// Primary structural surface (sidebar, topbar, statusbar).
    pub surface: Rgba,
    /// Elevated surface (cards, modals, preview panel).
    pub surface_alt: Rgba,
    /// Subtle row hover highlight.
    pub hover: Rgba,
    /// Active selection fill (deep olive-acid in ACID theme).
    pub selected: Rgba,
    /// Dimmed selection fill for unfocused split pane.
    pub selected_inactive: Rgba,
    /// Strong 1px border.
    pub border: Rgba,
    /// Hairline 1px subtle divider.
    pub border_subtle: Rgba,
    /// Glowing active border / focus indicator.
    pub border_active: Rgba,
    /// Primary foreground ink.
    pub text: Rgba,
    /// Secondary metadata ink.
    pub text_muted: Rgba,
    /// Dim hints / inactive labels.
    pub text_dim: Rgba,
    /// Signature theme accent (`#A6FF00` in ACID).
    pub accent: Rgba,
    /// Foreground drawn on top of `accent`.
    pub accent_fg: Rgba,
    /// Toned-down accent for subtle tags / folder glyphs.
    pub accent_soft: Rgba,
    /// Progress/usage bar track.
    pub bar_track: Rgba,
    /// Progress/usage bar fill.
    pub bar_fill: Rgba,
    /// Semantic status colors.
    pub ok: Rgba,
    pub warn: Rgba,
    pub danger: Rgba,
    pub danger_bg: Rgba,
    /// Corner radius for list rows and controls.
    pub radius: f32,
    pub font_family: &'static str,
}

impl Palette {
    pub fn acid() -> Self {
        Self {
            variant: ThemeVariant::Acid,
            bg: rgb(0x101011),
            surface: rgb(0x141416),
            surface_alt: rgb(0x19191b),
            hover: rgb(0x232327),
            selected: rgb(0x273612),
            selected_inactive: rgb(0x1b2312),
            border: rgb(0x737372),
            border_subtle: rgb(0x323236),
            border_active: rgb(0xa6ff00),
            text: rgb(0xf5f4ef),
            text_muted: rgb(0xbcbcb7),
            text_dim: rgb(0x737372),
            accent: rgb(0xa6ff00),
            accent_fg: rgb(0x101011),
            accent_soft: rgb(0x7ec900),
            bar_track: rgb(0x252529),
            bar_fill: rgb(0xa6ff00),
            ok: rgb(0xb0ee79),
            warn: rgb(0xffc57e),
            danger: rgb(0xff806d),
            danger_bg: rgb(0x451f1a),
            icon_style: 0,
            radius: 9.0,
            font_family: "Noto Sans",
        }
    }

    pub fn signal() -> Self {
        Self {
            variant: ThemeVariant::Signal,
            selected: rgb(0x4a2215),
            selected_inactive: rgb(0x2b1711),
            border_active: rgb(0xff6029),
            accent: rgb(0xff6029),
            accent_fg: rgb(0x101011),
            accent_soft: rgb(0xd94d1e),
            bar_fill: rgb(0xff6029),
            ..Self::acid()
        }
    }

    pub fn cafe() -> Self {
        Self {
            variant: ThemeVariant::Cafe,
            bg: rgb(0x211a17),
            surface: rgb(0x271f1b),
            surface_alt: rgb(0x302621),
            hover: rgb(0x44342b),
            selected: rgb(0x594131),
            selected_inactive: rgb(0x3c2d24),
            border: rgb(0xa58165),
            border_subtle: rgb(0x544033),
            border_active: rgb(0xf2b779),
            text: rgb(0xffedd8),
            text_muted: rgb(0xcbb39c),
            text_dim: rgb(0x967c68),
            accent: rgb(0xf2b779),
            accent_fg: rgb(0x211a17),
            accent_soft: rgb(0xd8a879),
            bar_track: rgb(0x3b2d25),
            bar_fill: rgb(0xf2b779),
            ok: rgb(0xbad69c),
            warn: rgb(0xffc57e),
            danger: rgb(0xff9989),
            danger_bg: rgb(0x502a25),
            icon_style: 0,
            radius: 9.0,
            font_family: "Noto Sans",
        }
    }

    pub fn manga() -> Self {
        Self {
            variant: ThemeVariant::Manga,
            bg: rgb(0xffffff),
            surface: rgb(0xf7f7f7),
            surface_alt: rgb(0xfafafa),
            hover: rgb(0xf0f0f0),
            selected: rgb(0xe6e6e6),
            selected_inactive: rgb(0xf0f0f0),
            border: rgb(0x262626),
            border_subtle: rgb(0xd8d8d8),
            border_active: rgb(0x141414),
            text: rgb(0x141414),
            text_muted: rgb(0x5c5c5c),
            text_dim: rgb(0x888888),
            accent: rgb(0x141414),
            accent_fg: rgb(0xffffff),
            accent_soft: rgb(0x3d3d3d),
            bar_track: rgb(0xe5e5e5),
            bar_fill: rgb(0x141414),
            ok: rgb(0x1f5c3a),
            warn: rgb(0x8a5a00),
            danger: rgb(0x9e2222),
            danger_bg: rgb(0xfff4f4),
            icon_style: 0,
            radius: 9.0,
            font_family: "Noto Sans",
        }
    }

    pub fn memoria() -> Self {
        Self {
            variant: ThemeVariant::Memoria,
            bg: rgb(0x5c1aaa),
            surface: rgb(0x501791),
            surface_alt: rgb(0x481382),
            hover: rgb(0x7437bb),
            selected: rgb(0x8146c2),
            selected_inactive: rgb(0x6731a0),
            border: rgb(0xb995e4),
            border_subtle: rgb(0x8651c4),
            border_active: rgb(0xf5f4ef),
            text: rgb(0xffffff),
            text_muted: rgb(0xeadff9),
            text_dim: rgb(0xd9c9ed),
            accent: rgb(0xf5f4ef),
            accent_fg: rgb(0x5c1aaa),
            accent_soft: rgb(0xeae2f2),
            bar_track: rgb(0x401176),
            bar_fill: rgb(0xf5f4ef),
            ok: rgb(0xa6ffce),
            warn: rgb(0xffd98c),
            danger: rgb(0xffbabb),
            danger_bg: rgb(0x641b4c),
            icon_style: 0,
            radius: 9.0,
            font_family: "Noto Sans",
        }
    }

    // Derived tones keep the same hue relationship across surfaces, selections and metadata.
    pub fn tonal(
        variant: ThemeVariant,
        base: u32,
        chrome: u32,
        ink: u32,
        highlight: u32,
        secondary: u32,
        light: bool,
    ) -> Self {
        let (bg, surface, text, accent, accent_soft) = (
            rgb(base),
            rgb(chrome),
            rgb(ink),
            rgb(highlight),
            rgb(secondary),
        );
        let mix = |a: Rgba, b: Rgba, t: f32| Rgba {
            r: a.r + (b.r - a.r) * t,
            g: a.g + (b.g - a.g) * t,
            b: a.b + (b.b - a.b) * t,
            a: 1.,
        };
        Self {
            variant,
            bg,
            surface,
            text,
            accent,
            accent_soft,
            surface_alt: mix(surface, text, 0.045),
            hover: mix(bg, text, 0.085),
            selected: mix(bg, accent, 0.16),
            selected_inactive: mix(bg, accent, 0.085),
            border: mix(bg, text, 0.3),
            border_subtle: mix(bg, text, 0.115),
            border_active: accent,
            text_muted: mix(bg, text, 0.81),
            text_dim: mix(bg, text, 0.66),
            accent_fg: bg,
            bar_fill: accent,
            bar_track: mix(surface, text, 0.12),
            ..if light { Self::manga() } else { Self::acid() }
        }
    }
    pub fn for_variant(variant: ThemeVariant) -> Self {
        match variant {
            ThemeVariant::Acid => Self::acid(),
            ThemeVariant::Signal => Self::signal(),
            ThemeVariant::Cafe => Self::cafe(),
            ThemeVariant::Manga => Self::manga(),
            ThemeVariant::Memoria => Self::memoria(),
            ThemeVariant::Catppuccin => Self::tonal(
                variant, 0x1e1e2e, 0x181825, 0xcdd6f4, 0xcba6f7, 0x94e2d5, false,
            ),
            ThemeVariant::Bambu => Self::tonal(
                variant, 0x19231e, 0x121c18, 0xe4ecdb, 0xb2d58c, 0xe5bc83, false,
            ),
            ThemeVariant::Paperwhite => Self::tonal(
                variant, 0xfffdf7, 0xf0eee5, 0x292e34, 0x255975, 0x85502d, true,
            ),
            ThemeVariant::Neon => Self::tonal(
                variant, 0x10131e, 0x0a0d16, 0xe6ecff, 0x44f1d0, 0xed92fe, false,
            ),
            ThemeVariant::Anime => Self::tonal(
                variant, 0x241e31, 0x1c1828, 0xffedf5, 0xffaccd, 0xa8c8ff, false,
            ),
            ThemeVariant::Jellyfish => Self::tonal(
                variant, 0x102135, 0x0b1828, 0xe1f3ff, 0x7adef0, 0xc4acff, false,
            ),
            ThemeVariant::Gruvbox => Self::tonal(
                variant, 0x282828, 0x1d2021, 0xebdbb2, 0xfabd2f, 0xb8bb26, false,
            ),
            ThemeVariant::Nord => Self::tonal(
                variant, 0x2e3440, 0x242933, 0xeceff4, 0x88c0d0, 0xb48ead, false,
            ),
            ThemeVariant::Dracula => Self::tonal(
                variant, 0x282a36, 0x20222c, 0xf8f8f2, 0xd1afff, 0x50fa7b, false,
            ),
            ThemeVariant::TokyoNight => Self::tonal(
                variant, 0x1a1b26, 0x16161e, 0xc0caf5, 0x92b7ff, 0xbb9af7, false,
            ),
            ThemeVariant::Everforest => Self::tonal(
                variant, 0x2d353b, 0x232a2e, 0xd3c6aa, 0xa7c080, 0xe69875, false,
            ),
            ThemeVariant::RosePine => Self::tonal(
                variant, 0x191724, 0x1f1d2e, 0xe0def4, 0xebbcba, 0xc4a7e7, false,
            ),
            ThemeVariant::Kanagawa => Self::tonal(
                variant, 0x1f1f28, 0x16161d, 0xdcd7ba, 0x7fb4ca, 0xe6c384, false,
            ),
            ThemeVariant::Solarized => Self::tonal(
                variant, 0x002b36, 0x00212b, 0xe3ece6, 0x7ddbd0, 0xc9c265, false,
            ),
            ThemeVariant::OneDark => Self::tonal(
                variant, 0x282c34, 0x21252b, 0xdce1ec, 0x8ed1ff, 0x98c379, false,
            ),
            ThemeVariant::Ayu => Self::tonal(
                variant, 0x10141c, 0x0c1016, 0xd9d7ce, 0xffcc66, 0x73d0ff, false,
            ),
            ThemeVariant::Monokai => Self::tonal(
                variant, 0x272822, 0x1e1f1a, 0xf8f8f2, 0xa6e22e, 0xf993bd, false,
            ),
            ThemeVariant::MaterialOcean => Self::tonal(
                variant, 0x0f111a, 0x090b12, 0xbfc7d5, 0x89ddff, 0xc792ea, false,
            ),
            ThemeVariant::Bosque => Self::tonal(
                variant, 0x202620, 0x293229, 0xf5eedf, 0xe9bb87, 0xbec9b6, false,
            ),
            ThemeVariant::Linho => Self::tonal(
                variant, 0xfbf7ee, 0xe9e5d9, 0x33392f, 0x674c25, 0x456147, true,
            ),
            ThemeVariant::PorDoSol => Self::tonal(
                variant, 0x292331, 0x382c3d, 0xffeee2, 0xf69a84, 0xd3bfce, false,
            ),
            ThemeVariant::Neblina => Self::tonal(
                variant, 0x282c38, 0x20242e, 0xf0efff, 0xc9bcfd, 0xa6d2de, false,
            ),
            ThemeVariant::Matcha => Self::tonal(
                variant, 0xf6f7e9, 0xe8edd8, 0x253323, 0x365922, 0x785232, true,
            ),
            ThemeVariant::Cacau => Self::tonal(
                variant, 0x261c1b, 0x1e1514, 0xffe8d6, 0xf1b888, 0xd39b93, false,
            ),
            ThemeVariant::Jelly => Self::tonal(
                variant, 0xfff8fe, 0xf3eaf6, 0x382942, 0x80356c, 0x345498, true,
            ),
        }
    }
}

#[test]
fn memoria_has_light_ink_on_purple() {
    let p = Palette::memoria();
    assert_eq!(p.bg, rgb(0x5c1aaa));
    assert_eq!(p.accent, rgb(0xf5f4ef));
    assert_eq!(p.accent_fg, p.bg);
}

#[test]
fn new_palettes_remain_readable() {
    let luminance = |c: Rgba| {
        let linear = |x: f32| {
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    };
    for variant in &ThemeVariant::ALL[5..] {
        let p = Palette::for_variant(*variant);
        for (ink, bg) in [
            (p.text, p.bg),
            (p.text_muted, p.surface),
            (p.accent, p.selected),
            (p.accent_fg, p.accent),
        ] {
            let (a, b) = (luminance(ink), luminance(bg));
            assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5, "{variant:?}");
        }
    }
}
