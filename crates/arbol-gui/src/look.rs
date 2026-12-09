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
    /// Typography first: no cards or column lines, share bars drawn behind
    /// the names, indigo accent.
    Ledger,
}

impl Look {
    pub const ALL: [Look; 4] = [Look::Fluent, Look::Canopy, Look::Ledger, Look::Classic];

    pub fn name(self) -> &'static str {
        match self {
            Look::Classic => "Classic",
            Look::Fluent => "Fluent",
            Look::Canopy => "Canopy",
            Look::Ledger => "Ledger",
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
            Look::Fluent | Look::Canopy => 32.0,
            Look::Ledger => 34.0,
        }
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
    /// Share bar behind names (Ledger).
    pub tint: Color32,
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
                tint: rgb(0xE8F0F9),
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
                tint: rgb(0x2C3A42),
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
                tint: rgb(0xE6F0EA),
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
                tint: rgb(0x27352D),
                info: rgb(0x24332B),
                warn: rgb(0xF2C14E),
                danger: rgb(0xF2A097),
            },
            (Look::Ledger, false) => Palette {
                base: rgb(0xFFFFFF),
                layer: rgb(0xFFFFFF),
                stroke: rgb(0xE6E8EC),
                text: rgb(0x111827),
                text_secondary: rgb(0x4B5563),
                accent: rgb(0x4338CA),
                accent_hover: rgb(0x3730A3),
                on_accent: rgb(0xFFFFFF),
                selected: rgb(0xEDEEFB),
                hover: rgb(0xF7F7FA),
                control: rgb(0xFFFFFF),
                control_stroke: rgb(0xCFD3DA),
                track: rgb(0xE8E9EE),
                tint: rgb(0xECEBFB),
                info: rgb(0xF1F1FC),
                warn: rgb(0x92400E),
                danger: rgb(0xB91C1C),
            },
            (Look::Ledger, true) => Palette {
                base: rgb(0x14161B),
                layer: rgb(0x14161B),
                stroke: rgb(0x2A2E36),
                text: rgb(0xF3F4F6),
                text_secondary: rgb(0xB3B9C4),
                accent: rgb(0xA5B4FC),
                accent_hover: rgb(0xC7D2FE),
                on_accent: rgb(0x111827),
                selected: rgb(0x262A40),
                hover: rgb(0x1C1F26),
                control: rgb(0x1B1E25),
                control_stroke: rgb(0x3A3F4A),
                track: rgb(0x2A2E36),
                tint: rgb(0x222538),
                info: rgb(0x1E2233),
                warn: rgb(0xFBBF24),
                danger: rgb(0xFCA5A5),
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
        Look::Ledger => CornerRadius::same(6),
        _ => CornerRadius::same(4),
    };
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Heading, FontId::new(20.0, semibold())),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();

    let s = &mut style.spacing;
    s.item_spacing = egui::vec2(8.0, 6.0);
    s.button_padding = egui::vec2(12.0, 6.0);
    s.interact_size = egui::vec2(32.0, 32.0);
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
    w.hovered.bg_stroke = Stroke::new(1.0, p.control_stroke);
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
    t.row_stroke = if look == Look::Ledger {
        Stroke::new(1.0, p.stroke)
    } else {
        Stroke::NONE
    };
    t.column_stroke = Stroke::NONE;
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
