//! The app's looks: "Classic" (egui's own style, as Arbol first shipped) and
//! the Fluent-inspired looks, each with a light and a dark palette.

use std::sync::{Arc, OnceLock};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Look {
    /// egui's built-in style: the look Arbol shipped with.
    Classic,
    /// Windows 11 style: neutral Mica-like backdrop, content on a card,
    /// Windows blue accent.
    Fluent,
    /// Locations pane on the left, a large total, a calm green accent.
    Canopy,
    /// Dense: smaller text and rows, the table edge to edge, teal accent.
    /// For people who want to see many rows at once.
    Compact,
    /// High contrast: larger text, solid lines and thick share bars; black
    /// and yellow in dark mode.
    Contrast,
    /// The Catppuccin palette (catppuccin.com, MIT licence): Latte in light
    /// mode, Mocha in dark mode, mauve accent.
    Catppuccin,
}

impl Look {
    pub const ALL: [Look; 6] = [
        Look::Fluent,
        Look::Canopy,
        Look::Compact,
        Look::Contrast,
        Look::Catppuccin,
        Look::Classic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Look::Classic => "Classic",
            Look::Fluent => "Fluent",
            Look::Canopy => "Canopy",
            Look::Compact => "Compact",
            Look::Contrast => "Contrast",
            Look::Catppuccin => "Catppuccin",
        }
    }

    /// Set fonts and both theme styles for this look.
    pub fn apply(self, ctx: &egui::Context) {
        ctx.set_fonts(fonts(self));
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let mut style = egui::Style {
                visuals: match theme {
                    egui::Theme::Light => egui::Visuals::light(),
                    egui::Theme::Dark => egui::Visuals::dark(),
                },
                ..Default::default()
            };
            if self != Look::Classic {
                let p = Palette::of(self, theme == egui::Theme::Dark);
                restyle(&mut style, self, &p);
            }
            ctx.set_style_of(theme, style);
        }
    }

    /// Height of a table row.
    pub fn row_height(self) -> f32 {
        match self {
            Look::Classic => 20.0,
            Look::Fluent | Look::Canopy | Look::Catppuccin => 32.0,
            Look::Compact => 26.0,
            Look::Contrast => 36.0,
        }
    }

    /// Size of body text.
    pub fn text_size(self) -> f32 {
        match self {
            Look::Compact => 13.0,
            Look::Contrast => 15.0,
            _ => 14.0,
        }
    }

    /// Height of buttons and text boxes.
    pub fn control_height(self) -> f32 {
        match self {
            Look::Compact => 28.0,
            Look::Contrast => 36.0,
            _ => 32.0,
        }
    }

    /// Content sits on a raised card (otherwise edge to edge).
    pub fn card(self) -> bool {
        matches!(
            self,
            Look::Fluent | Look::Canopy | Look::Contrast | Look::Catppuccin
        )
    }

    /// A large total above the table (otherwise the total is in the status bar).
    pub fn big_total(self) -> bool {
        matches!(self, Look::Canopy | Look::Contrast)
    }
}

/// Colours of a Fluent look.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Window backdrop.
    pub base: Color32,
    /// Card / content layer.
    pub layer: Color32,
    /// Hairlines and card outlines.
    pub stroke: Color32,
    pub text: Color32,
    /// Secondary text; still at least 4.5:1 against `layer` and `base`.
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    /// Text on an accent fill.
    pub on_accent: Color32,
    /// Selected row background.
    pub selected: Color32,
    /// Hovered row / subtle button background.
    pub hover: Color32,
    /// Control (button, text box) background.
    pub control: Color32,
    pub control_stroke: Color32,
    /// Empty part of a share bar.
    pub track: Color32,
    /// Info bar background.
    pub info: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Palette {
    pub fn of(look: Look, dark: bool) -> Palette {
        match (look, dark) {
            (Look::Fluent | Look::Classic, false) => Palette {
                base: rgb(0xF3F3F3),
                layer: rgb(0xFFFFFF),
                stroke: rgb(0xE3E3E3),
                text: rgb(0x1B1B1B),
                text_secondary: rgb(0x5C5C5C),
                accent: rgb(0x005FB8),
                accent_hover: rgb(0x1A6EBF),
                on_accent: rgb(0xFFFFFF),
                selected: rgb(0xE5EEF8),
                hover: rgb(0xF5F5F5),
                control: rgb(0xFFFFFF),
                control_stroke: rgb(0xD1D1D1),
                track: rgb(0xE6E6E6),
                info: rgb(0xEAF2FB),
                warn: rgb(0x9D5D00),
                danger: rgb(0xC42B1C),
            },
            (Look::Fluent | Look::Classic, true) => Palette {
                base: rgb(0x202020),
                layer: rgb(0x2B2B2B),
                stroke: rgb(0x3A3A3A),
                text: rgb(0xFFFFFF),
                text_secondary: rgb(0xC5C5C5),
                accent: rgb(0x60CDFF),
                accent_hover: rgb(0x7BD5FF),
                on_accent: rgb(0x000000),
                selected: rgb(0x2E3F4A),
                hover: rgb(0x323232),
                control: rgb(0x2D2D2D),
                control_stroke: rgb(0x454545),
                track: rgb(0x404040),
                info: rgb(0x26343D),
                warn: rgb(0xFCE100),
                danger: rgb(0xFF99A4),
            },
            (Look::Canopy, false) => Palette {
                base: rgb(0xF5F4EF),
                layer: rgb(0xFFFFFF),
                stroke: rgb(0xE2DFD6),
                text: rgb(0x1C1F1B),
                text_secondary: rgb(0x575C54),
                accent: rgb(0x2A7354),
                accent_hover: rgb(0x23644A),
                on_accent: rgb(0xFFFFFF),
                selected: rgb(0xE2EEE7),
                hover: rgb(0xF4F3EE),
                control: rgb(0xFFFFFF),
                control_stroke: rgb(0xD3D0C6),
                track: rgb(0xE8E5DD),
                info: rgb(0xE9F1EC),
                warn: rgb(0x8A5300),
                danger: rgb(0xB3261E),
            },
            (Look::Canopy, true) => Palette {
                base: rgb(0x1A1C1A),
                layer: rgb(0x232623),
                stroke: rgb(0x343933),
                text: rgb(0xF1F3EF),
                text_secondary: rgb(0xBCC3B9),
                accent: rgb(0x74C69D),
                accent_hover: rgb(0x8BD2AE),
                on_accent: rgb(0x0F1B14),
                selected: rgb(0x2A3B31),
                hover: rgb(0x2A2E2A),
                control: rgb(0x272B27),
                control_stroke: rgb(0x40463F),
                track: rgb(0x363B35),
                info: rgb(0x24332B),
                warn: rgb(0xF2C14E),
                danger: rgb(0xF2A097),
            },
            (Look::Compact, false) => Palette {
                base: rgb(0xF7F7F7),
                layer: rgb(0xFFFFFF),
                stroke: rgb(0xE1E1E1),
                text: rgb(0x1A1A1A),
                text_secondary: rgb(0x595959),
                accent: rgb(0x00727A),
                accent_hover: rgb(0x005F66),
                on_accent: rgb(0xFFFFFF),
                selected: rgb(0xDDEFF0),
                hover: rgb(0xF2F4F4),
                control: rgb(0xFFFFFF),
                control_stroke: rgb(0xCFCFCF),
                track: rgb(0xE4E6E6),
                info: rgb(0xE6F3F3),
                warn: rgb(0x8F5200),
                danger: rgb(0xC42B1C),
            },
            (Look::Compact, true) => Palette {
                base: rgb(0x1C1C1C),
                layer: rgb(0x232323),
                stroke: rgb(0x363636),
                text: rgb(0xF5F5F5),
                text_secondary: rgb(0xBDBDBD),
                accent: rgb(0x4FC3C7),
                accent_hover: rgb(0x72D1D4),
                on_accent: rgb(0x00262A),
                selected: rgb(0x203A3C),
                hover: rgb(0x2B2D2D),
                control: rgb(0x2A2A2A),
                control_stroke: rgb(0x444444),
                track: rgb(0x3A3D3D),
                info: rgb(0x1F3335),
                warn: rgb(0xF5C451),
                danger: rgb(0xFF99A4),
            },
            // Latte: https://catppuccin.com/palette/
            (Look::Catppuccin, false) => Palette {
                base: rgb(0xE6E9EF),           // Mantle
                layer: rgb(0xEFF1F5),          // Base
                stroke: rgb(0xCCD0DA),         // Surface 0
                text: rgb(0x4C4F69),           // Text
                text_secondary: rgb(0x5C5F77), // Subtext 1
                accent: rgb(0x8839EF),         // Mauve
                accent_hover: rgb(0x7287FD),   // Lavender
                on_accent: rgb(0xEFF1F5),
                selected: rgb(0xE0D5F4),
                hover: rgb(0xE6E9EF),
                control: rgb(0xEFF1F5),
                control_stroke: rgb(0xBCC0CC), // Surface 1
                track: rgb(0xCCD0DA),
                info: rgb(0xD6E0F5),
                warn: rgb(0xB35A00),
                danger: rgb(0xD20F39), // Red
            },
            // Mocha
            (Look::Catppuccin, true) => Palette {
                base: rgb(0x181825),           // Mantle
                layer: rgb(0x1E1E2E),          // Base
                stroke: rgb(0x313244),         // Surface 0
                text: rgb(0xCDD6F4),           // Text
                text_secondary: rgb(0xBAC2DE), // Subtext 1
                accent: rgb(0xCBA6F7),         // Mauve
                accent_hover: rgb(0xB4BEFE),   // Lavender
                on_accent: rgb(0x11111B),      // Crust
                selected: rgb(0x3D3652),
                hover: rgb(0x26263A),
                control: rgb(0x24243A),
                control_stroke: rgb(0x45475A), // Surface 1
                track: rgb(0x313244),
                info: rgb(0x2E354D),
                warn: rgb(0xF9E2AF),   // Yellow
                danger: rgb(0xF38BA8), // Red
            },
            (Look::Contrast, false) => Palette {
                base: rgb(0xFFFFFF),
                layer: rgb(0xFFFFFF),
                stroke: rgb(0x6B6B6B),
                text: rgb(0x000000),
                text_secondary: rgb(0x2E2E2E),
                accent: rgb(0x0A3BA8),
                accent_hover: rgb(0x062C80),
                on_accent: rgb(0xFFFFFF),
                selected: rgb(0xD6E0F7),
                hover: rgb(0xEDEDED),
                control: rgb(0xFFFFFF),
                control_stroke: rgb(0x3D3D3D),
                track: rgb(0xFFFFFF),
                info: rgb(0xE3EAF9),
                warn: rgb(0x7A3E00),
                danger: rgb(0xA4000F),
            },
            (Look::Contrast, true) => Palette {
                base: rgb(0x000000),
                layer: rgb(0x000000),
                stroke: rgb(0x9A9A9A),
                text: rgb(0xFFFFFF),
                text_secondary: rgb(0xE6E6E6),
                accent: rgb(0xFFD60A),
                accent_hover: rgb(0xFFE24D),
                on_accent: rgb(0x000000),
                selected: rgb(0x3D3300),
                hover: rgb(0x1F1F1F),
                control: rgb(0x000000),
                control_stroke: rgb(0xC8C8C8),
                track: rgb(0x000000),
                info: rgb(0x2A2400),
                warn: rgb(0xFFD60A),
                danger: rgb(0xFF8A8A),
            },
        }
    }

    /// The palette for the theme `ui` is currently drawn in.
    pub fn current(look: Look, ui: &egui::Ui) -> Palette {
        Palette::of(look, ui.visuals().dark_mode)
    }
}

fn restyle(style: &mut egui::Style, look: Look, p: &Palette) {
    let radius = match look {
        Look::Contrast => CornerRadius::same(2),
        Look::Catppuccin => CornerRadius::same(6),
        _ => CornerRadius::same(4),
    };
    let ts = look.text_size();
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(ts - 2.0)),
        (TextStyle::Body, FontId::proportional(ts)),
        (TextStyle::Button, FontId::proportional(ts)),
        (TextStyle::Heading, FontId::new(ts + 6.0, semibold())),
        (TextStyle::Monospace, FontId::monospace(ts - 1.0)),
    ]
    .into();

    let s = &mut style.spacing;
    s.item_spacing = egui::vec2(8.0, 6.0);
    let h = look.control_height();
    s.button_padding = egui::vec2(
        if look == Look::Compact { 10.0 } else { 12.0 },
        (h - ts) / 2.0 - 3.0,
    );
    s.interact_size = egui::vec2(h, h);
    s.menu_margin = Margin::same(6);
    s.window_margin = Margin::same(20);
    s.combo_height = 300.0;
    s.icon_width = 18.0;
    s.icon_width_inner = 10.0;
    s.icon_spacing = 8.0;

    let v = &mut style.visuals;
    v.override_text_color = None;
    v.panel_fill = p.base;
    v.window_fill = p.layer;
    v.window_stroke = Stroke::new(1.0, p.stroke);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    let shadow_alpha = if v.dark_mode { 90 } else { 28 };
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.faint_bg_color = p.hover;
    v.extreme_bg_color = p.control;
    v.text_edit_bg_color = Some(p.control);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.text_cursor.stroke = Stroke::new(1.5, p.accent);
    v.weak_text_color = Some(p.text_secondary);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.layer;
    w.noninteractive.weak_bg_fill = p.layer;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.stroke);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = p.control;
    w.inactive.weak_bg_fill = p.control;
    w.inactive.bg_stroke = Stroke::new(1.0, p.control_stroke);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = radius;

    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = if look == Look::Contrast {
        Stroke::new(1.5, p.accent)
    } else {
        Stroke::new(1.0, p.control_stroke)
    };
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.track;
    w.active.weak_bg_fill = p.track;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.text);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open = w.hovered;

    let t = &mut v.table;
    t.striped = false;
    t.header_fill = Color32::TRANSPARENT;
    t.hovered_row_fill = Some(p.hover);
    t.selected_row_fill = Some(p.selected);
    t.header_stroke = Stroke::new(1.0, p.stroke);
    t.row_stroke = if look == Look::Contrast {
        Stroke::new(1.0, p.stroke)
    } else {
        Stroke::NONE
    };
    t.column_stroke = Stroke::NONE;
    if look == Look::Compact {
        t.header_fill = p.base;
    }
    t.outer_stroke = Stroke::NONE;
    t.resize_stroke = Some(Stroke::NONE);
}

/// Font family for headings, column titles and folder names.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn fonts(look: Look) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    // Classic still needs the semibold family to exist; it falls back to
    // the default font.
    let mut semibold_list = defs.families[&FontFamily::Proportional].clone();
    if look != Look::Classic {
        if let Some((regular, bold)) = system_fonts() {
            defs.font_data
                .insert("ui".into(), Arc::new(FontData::from_owned(regular.clone())));
            defs.font_data.insert(
                "ui-semibold".into(),
                Arc::new(FontData::from_owned(bold.clone())),
            );
            defs.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "ui".into());
            semibold_list.insert(0, "ui-semibold".into());
        }
    }
    defs.families.insert(semibold(), semibold_list);
    defs
}

/// The platform's UI font, regular and semibold: Segoe UI on Windows,
/// otherwise the first of a few common sans-serif fonts that is installed.
fn system_fonts() -> Option<&'static (Vec<u8>, Vec<u8>)> {
    static FONTS: OnceLock<Option<(Vec<u8>, Vec<u8>)>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
            let candidates: Vec<(String, String)> = if cfg!(windows) {
                vec![(
                    format!(r"{windir}\Fonts\segoeui.ttf"),
                    format!(r"{windir}\Fonts\seguisb.ttf"),
                )]
            } else {
                [
                    (
                        "opentype/inter/Inter-Regular.otf",
                        "opentype/inter/Inter-SemiBold.otf",
                    ),
                    (
                        "truetype/inter/Inter-Regular.ttf",
                        "truetype/inter/Inter-SemiBold.ttf",
                    ),
                    (
                        "truetype/noto/NotoSans-Regular.ttf",
                        "truetype/noto/NotoSans-SemiBold.ttf",
                    ),
                    (
                        "truetype/dejavu/DejaVuSans.ttf",
                        "truetype/dejavu/DejaVuSans-Bold.ttf",
                    ),
                ]
                .iter()
                .map(|(r, b)| {
                    (
                        format!("/usr/share/fonts/{r}"),
                        format!("/usr/share/fonts/{b}"),
                    )
                })
                .collect()
            };
            candidates.into_iter().find_map(|(regular, bold)| {
                Some((std::fs::read(regular).ok()?, std::fs::read(bold).ok()?))
            })
        })
        .as_ref()
}
