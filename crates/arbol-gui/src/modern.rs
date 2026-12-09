//! The Fluent-inspired layouts (every look except Classic).

use std::path::PathBuf;
use std::time::Duration;

use arbol_core::format_size;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2,
};
use egui_extras::{Column, TableBuilder};

use crate::look::{semibold, Look, Palette};
use crate::model::{own_files, visible_rows, Row, RowKind, SortKey};
use crate::{can_elevate, restart_as_admin, row_info, row_menu, Action, ArbolApp, RowInfo};

/// Below this window width the Canopy locations pane is hidden.
const PANE_MIN_WINDOW: f32 = 900.0;

impl ArbolApp {
    pub(crate) fn modern_ui(&mut self, ui: &mut egui::Ui) {
        let look = self.settings.look;
        let p = Palette::current(look, ui);
        let window_width = ui.available_width();
        let pane = look == Look::Canopy && window_width >= PANE_MIN_WINDOW;
        let side = if look == Look::Compact { 8 } else { 12 };

        egui::Panel::top("m-top")
            .frame(Frame::new().fill(p.base).inner_margin(Margin {
                left: side,
                right: side,
                top: 2,
                bottom: 10,
            }))
            .show_separator_line(!look.card())
            .show(ui, |ui| {
                self.menu_bar(ui);
                ui.add_space(6.0);
                self.command_bar(ui, &p, !pane);
            });

        egui::Panel::bottom("m-status")
            .frame(
                Frame::new()
                    .fill(p.base)
                    .inner_margin(Margin::symmetric(side + 4, 6)),
            )
            .show_separator_line(!look.card())
            .show(ui, |ui| self.modern_status(ui, &p));

        if pane {
            egui::Panel::left("m-places")
                .frame(Frame::new().fill(p.base).inner_margin(Margin {
                    left: 12,
                    right: 4,
                    top: 4,
                    bottom: 8,
                }))
                .resizable(false)
                .exact_size(212.0)
                .show_separator_line(false)
                .show(ui, |ui| self.places_pane(ui, &p));
        }

        let outer = match look {
            Look::Compact => Margin::ZERO,
            _ => Margin {
                left: if pane { 4 } else { 12 },
                right: 12,
                top: 0,
                bottom: 0,
            },
        };
        egui::CentralPanel::default_margins()
            .frame(Frame::new().fill(p.base).inner_margin(outer))
            .show(ui, |ui| {
                let card = if look.card() {
                    Frame::new()
                        .fill(p.layer)
                        .stroke(Stroke::new(1.0, p.stroke))
                        .corner_radius(if look == Look::Contrast { 4 } else { 8 })
                        .inner_margin(Margin::symmetric(8, 6))
                } else {
                    Frame::new()
                        .fill(p.layer)
                        .inner_margin(Margin::symmetric(8, 4))
                };
                card.show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if self.scan.is_some() {
                        self.modern_scanning(ui, &p);
                    } else if self.done.is_none() {
                        self.empty_state(ui, &p, !pane);
                    } else {
                        // The large total gives way to rows in short windows.
                        if look.big_total() && tall_window(ui) {
                            self.summary_header(ui, &p, look);
                        }
                        self.admin_hint(ui, &p);
                        self.modern_table(ui, &p, look);
                    }
                });
            });
    }

    fn command_bar(&mut self, ui: &mut egui::Ui, p: &Palette, drive_picker: bool) {
        let scanning = self.scan.is_some();
        let roomy = ui.available_width() >= 720.0;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!scanning, |ui| {
                if drive_picker {
                    egui::ComboBox::from_id_salt("m-drive")
                        .selected_text("Drives")
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            for d in &self.drives {
                                if ui.selectable_label(self.target == *d, d).clicked() {
                                    self.target = d.clone();
                                }
                            }
                        });
                }
                // Leave room for Browse, Scan and (when it fits) the size
                // switch on the right.
                let reserve = if roomy { 370.0 } else { 190.0 };
                let width = (ui.available_width() - reserve).max(120.0);
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.target)
                        .desired_width(width)
                        .margin(Margin::symmetric(
                            10,
                            ((ui.spacing().interact_size.y - 18.0) / 2.0) as i8,
                        ))
                        .hint_text("Drive or folder"),
                );
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.start_scan(ui.ctx());
                }
                if ui.button("Browse…").clicked() {
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_directory(&self.target)
                        .pick_folder()
                    {
                        self.target = dir.display().to_string();
                    }
                }
            });
            if scanning {
                if ui.button("Stop").clicked() {
                    if let Some(scan) = &self.scan {
                        scan.scanner.cancel();
                    }
                }
            } else if accent_button(ui, p, "Scan", !self.target.trim().is_empty()).clicked() {
                self.start_scan(ui.ctx());
            }
            if roomy {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    segmented(
                        ui,
                        p,
                        &mut self.settings.on_disk,
                        [(true, "On disk"), (false, "File size")],
                    )
                    .on_hover_text("Show file sizes, or the space files use on disk");
                });
            }
        });
    }

    fn places_pane(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.add_space(10.0);
        ui.label(
            RichText::new("Locations")
                .font(FontId::new(13.0, semibold()))
                .color(p.text_secondary),
        );
        ui.add_space(4.0);
        let idle = self.scan.is_none();
        let mut pick = None;
        for d in &self.drives {
            let selected = self.target.trim() == d.as_str();
            if nav_item(ui, p, d, selected, Icon::Drive).clicked() && idle {
                pick = Some(d.clone());
            }
        }
        ui.add_space(6.0);
        if nav_item(ui, p, "Choose folder…", false, Icon::Folder).clicked() && idle {
            if let Some(dir) = rfd::FileDialog::new()
                .set_directory(&self.target)
                .pick_folder()
            {
                pick = Some(dir.display().to_string());
            }
        }
        if let Some(target) = pick {
            self.target = target;
            self.start_scan(ui.ctx());
        }
    }

    fn summary_header(&self, ui: &mut egui::Ui, p: &Palette, look: Look) {
        let Some(d) = &self.done else { return };
        let size = if self.settings.on_disk {
            d.tree.allocated
        } else {
            d.tree.size
        };
        let pad = if look.card() { 12 } else { 4 };
        Frame::new()
            .inner_margin(Margin {
                left: pad,
                right: pad,
                top: 10,
                bottom: 12,
            })
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(d.root.display().to_string())
                            .size(13.0)
                            .color(p.text_secondary),
                    )
                    .truncate(),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format_size(size))
                            .font(FontId::new(30.0, semibold()))
                            .color(p.text),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "in {} files and {} folders",
                                group(d.tree.files),
                                group(d.tree.dirs)
                            ))
                            .color(p.text_secondary),
                        )
                        .truncate(),
                    );
                });
            });
    }

    fn admin_hint(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(d) = &self.done else { return };
        if !cfg!(windows) || d.fast || !can_elevate() {
            return;
        }
        let narrow = ui.available_width() < 640.0;
        Frame::new()
            .fill(p.info)
            .corner_radius(4)
            .inner_margin(Margin::symmetric(12, 6))
            .outer_margin(Margin {
                left: 0,
                right: 0,
                top: 0,
                bottom: 6,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 8.0, p.accent);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "i",
                        FontId::new(12.0, semibold()),
                        p.on_accent,
                    );
                    let text = if narrow {
                        "Faster as administrator."
                    } else {
                        "Scans are much faster when Arbol runs as administrator."
                    };
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Restart as administrator").clicked() {
                            restart_as_admin(&self.target);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(text).color(p.text)).truncate());
                        });
                    });
                });
            });
    }

    fn modern_status(&self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            if let Some(msg) = &self.message {
                ui.add(egui::Label::new(RichText::new(msg).color(p.warn)).truncate());
                return;
            }
            let Some(d) = &self.done else {
                let text = if self.scan.is_some() {
                    "Scanning…"
                } else {
                    "Ready"
                };
                ui.label(RichText::new(text).color(p.text_secondary));
                return;
            };
            let mut parts = Vec::new();
            if !self.settings.look.big_total() || !tall_window(ui) {
                let size = if self.settings.on_disk {
                    d.tree.allocated
                } else {
                    d.tree.size
                };
                parts.push(format!(
                    "{} in {} files and {} folders",
                    format_size(size),
                    group(d.tree.files),
                    group(d.tree.dirs)
                ));
            }
            parts.push(format!("Scanned in {:.1} s", d.elapsed.as_secs_f64()));
            if d.fast {
                parts.push("fast NTFS scan".into());
            }
            if d.errors > 0 {
                parts.push(format!("{} items could not be read", group(d.errors)));
            }
            ui.add(
                egui::Label::new(RichText::new(parts.join("  ·  ")).color(p.text_secondary))
                    .truncate(),
            );
        });
    }

    fn modern_scanning(&self, ui: &mut egui::Ui, p: &Palette) {
        let Some(scan) = &self.scan else { return };
        let s = scan.progress.snapshot();
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 3.0 - 40.0).max(12.0));
            ui.add(egui::Spinner::new().size(32.0).color(p.accent));
            ui.add_space(12.0);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Scanning {}", scan.root.display()))
                        .font(FontId::new(20.0, semibold())),
                )
                .truncate(),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{} files  ·  {} folders  ·  {}  ·  {:.0} s",
                    group(s.files),
                    group(s.dirs),
                    format_size(s.bytes),
                    scan.started.elapsed().as_secs_f64()
                ))
                .color(p.text_secondary),
            );
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    fn empty_state(&mut self, ui: &mut egui::Ui, p: &Palette, list_drives: bool) {
        let mut pick = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 4.0).max(12.0));
            ui.label(RichText::new("Choose what to scan").font(FontId::new(24.0, semibold())));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Arbol ranks folders and files by size, largest first.")
                    .color(p.text_secondary),
            );
            ui.add_space(20.0);
            if list_drives {
                let width = ui.available_width().min(320.0);
                for d in self.drives.iter().take(6) {
                    let resp = ui.add_sized(
                        [width, 40.0],
                        egui::Button::new(RichText::new(d)).right_text(""),
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(
                            Pos2::new(resp.rect.right() - 22.0, resp.rect.center().y),
                            Vec2::splat(16.0),
                        ),
                        Icon::Chevron(false),
                        p,
                    );
                    if resp.clicked() {
                        pick = Some(d.clone());
                    }
                }
            } else {
                ui.label(
                    RichText::new("Pick a location on the left, or type a path above.")
                        .color(p.text_secondary),
                );
            }
        });
        if let Some(target) = pick {
            self.target = target;
            self.start_scan(ui.ctx());
        }
    }

    fn modern_table(&mut self, ui: &mut egui::Ui, p: &Palette, look: Look) {
        let Some(done) = &self.done else { return };
        let rows = visible_rows(&done.tree, &done.root, &self.expanded);
        let on_disk = self.settings.on_disk;
        let width = ui.available_width();
        let show_files = width >= 620.0;
        let show_folders = width >= 720.0;
        let ts = look.text_size();
        let bar_h = match look {
            Look::Compact => 3.0,
            Look::Contrast => 8.0,
            _ => 4.0,
        };

        let mut toggle: Option<PathBuf> = None;
        let mut select: Option<PathBuf> = None;
        let mut new_sort: Option<SortKey> = None;
        let mut action: Option<(Action, Row)> = None;
        let size_key = if on_disk {
            SortKey::Allocated
        } else {
            SortKey::Size
        };
        let sort = self.sort;

        let mut table = TableBuilder::new(ui)
            .id_salt(("m-table", look_id(look)))
            .striped(false)
            .resizable(true)
            .min_scrolled_height(0.0)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .cell_margin(Margin::symmetric(8, 0))
            .column(
                Column::remainder()
                    .at_least(180.0)
                    .clip(true)
                    .resizable(false),
            )
            .column(Column::initial(96.0).at_least(80.0))
            .column(Column::initial(150.0).at_least(100.0));
        if show_files {
            table = table.column(Column::initial(84.0).at_least(60.0));
        }
        if show_folders {
            table = table.column(Column::initial(80.0).at_least(60.0));
        }

        table
            .header(
                if look == Look::Compact { 30.0 } else { 36.0 },
                |mut header| {
                    let mut head =
                        |ui: &mut egui::Ui, label: &str, key: Option<SortKey>, right: bool| {
                            let layout = if right {
                                Layout::right_to_left(Align::Center)
                            } else {
                                Layout::left_to_right(Align::Center)
                            };
                            ui.with_layout(layout, |ui| {
                                if header_label(ui, p, label, key.map(|k| k == sort), ts - 1.0)
                                    .clicked()
                                {
                                    if let Some(k) = key {
                                        new_sort = Some(k);
                                    }
                                }
                            });
                        };
                    header.col(|ui| head(ui, "Name", Some(SortKey::Name), false));
                    header.col(|ui| {
                        head(
                            ui,
                            if on_disk { "On disk" } else { "Size" },
                            Some(size_key),
                            true,
                        )
                    });
                    header.col(|ui| head(ui, "% of parent", None, true));
                    if show_files {
                        header.col(|ui| head(ui, "Files", Some(SortKey::Files), true));
                    }
                    if show_folders {
                        header.col(|ui| head(ui, "Folders", None, true));
                    }
                },
            )
            .body(|body| {
                body.rows(look.row_height(), rows.len(), |mut row| {
                    let r = &rows[row.index()];
                    let Some(RowInfo {
                        node,
                        name,
                        size,
                        parent_size,
                        files,
                        folders,
                        expandable,
                    }) = row_info(done, r, on_disk)
                    else {
                        return;
                    };
                    let frac = if parent_size == 0 {
                        0.0
                    } else {
                        size as f32 / parent_size as f32
                    };
                    let is_open = self.expanded.contains(&r.path) && r.kind == RowKind::Folder;
                    let selected = self.selected.as_ref() == Some(&r.path);
                    row.set_selected(selected);

                    row.col(|ui| {
                        let cell = ui.max_rect();
                        if selected {
                            // Fluent selection indicator.
                            let pill = Rect::from_center_size(
                                Pos2::new(cell.left() - 5.0, cell.center().y),
                                Vec2::new(3.0, 16.0),
                            );
                            ui.painter().rect_filled(pill, 2, p.accent);
                        }
                        ui.add_space(r.depth as f32 * 20.0);
                        let has_items =
                            expandable && (!node.children.is_empty() || own_files(node).2 > 0);
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        if has_items {
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if resp.hovered() {
                                ui.painter().rect_filled(rect, 4, p.track);
                            }
                            paint_icon(ui.painter(), rect, Icon::Chevron(is_open), p);
                            if resp.clicked() {
                                toggle = Some(r.path.clone());
                            }
                        }
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        let icon = match r.kind {
                            RowKind::Folder => Icon::Folder,
                            _ => Icon::File,
                        };
                        paint_icon_for(ui.painter(), icon_rect, icon, p, look);
                        let text = match r.kind {
                            RowKind::Folder => {
                                RichText::new(name).font(FontId::new(ts, semibold()))
                            }
                            RowKind::File(_) => RichText::new(name),
                            RowKind::Files => RichText::new(name).italics().color(p.text_secondary),
                        };
                        let text = if node.error && r.kind == RowKind::Folder {
                            text.color(p.danger)
                        } else {
                            text
                        };
                        ui.add(egui::Label::new(text).truncate().selectable(false));
                    });
                    row.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format_size(size)));
                        });
                    });
                    row.col(|ui| {
                        let pct =
                            RichText::new(format!("{:.1}%", frac * 100.0)).color(p.text_secondary);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_sized(
                                [ts * 3.4, 20.0],
                                egui::Label::new(pct).halign(Align::Max),
                            );
                            let w = ui.available_width().max(10.0);
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(w, bar_h), Sense::hover());
                            ui.painter().rect_filled(rect, 2, p.track);
                            if look == Look::Contrast {
                                ui.painter().rect_stroke(
                                    rect,
                                    2,
                                    Stroke::new(1.0, p.text),
                                    StrokeKind::Outside,
                                );
                            }
                            let mut fill = rect;
                            fill.set_width((rect.width() * frac).max(if frac > 0.0 {
                                2.0
                            } else {
                                0.0
                            }));
                            ui.painter().rect_filled(fill, 2, p.accent);
                        });
                    });
                    if show_files {
                        row.col(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if r.kind == RowKind::Folder || r.kind == RowKind::Files {
                                    ui.label(RichText::new(group(files)).color(p.text_secondary));
                                }
                            });
                        });
                    }
                    if show_folders {
                        row.col(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if let Some(n) = folders {
                                    ui.label(RichText::new(group(n)).color(p.text_secondary));
                                }
                            });
                        });
                    }

                    let response = row.response();
                    let is_folder = r.kind == RowKind::Folder;
                    if is_folder || matches!(r.kind, RowKind::File(_)) {
                        if response.clicked() {
                            select = Some(r.path.clone());
                        }
                        if is_folder && response.double_clicked() {
                            toggle = Some(r.path.clone());
                        }
                        response.context_menu(|ui| row_menu(ui, r, &mut action));
                    }
                });
            });

        self.after_table(ui.ctx(), toggle, select, new_sort, action);
    }
}

/// Separate column widths per look, so switching looks starts fresh.
fn look_id(look: Look) -> &'static str {
    look.name()
}

/// 1234567 -> "1,234,567".
pub(crate) fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Whether the window is tall enough for the large total above the table.
fn tall_window(ui: &egui::Ui) -> bool {
    ui.ctx().content_rect().height() > 560.0
}

fn body_size(ui: &egui::Ui) -> f32 {
    egui::TextStyle::Body.resolve(ui.style()).size
}

/// The primary action: accent fill, text in the "on accent" colour.
fn accent_button(ui: &mut egui::Ui, p: &Palette, label: &str, enabled: bool) -> egui::Response {
    let font = FontId::new(body_size(ui), semibold());
    let galley = ui.painter().layout_no_wrap(label.into(), font, p.on_accent);
    let h = ui.spacing().interact_size.y;
    let size = Vec2::new((galley.size().x + 32.0).max(80.0), h);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let fill = if !enabled {
        p.track
    } else if resp.is_pointer_button_down_on() || resp.hovered() {
        p.accent_hover
    } else {
        p.accent
    };
    ui.painter().rect_filled(rect, 4, fill);
    let color = if enabled {
        p.on_accent
    } else {
        p.text_secondary
    };
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

/// A two-way switch drawn as one control with two segments.
fn segmented<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut T,
    options: [(T, &str); 2],
) -> egui::Response {
    // Laid out right to left, so the options come in reverse.
    Frame::new()
        .fill(p.control)
        .stroke(Stroke::new(1.0, p.control_stroke))
        .corner_radius(4)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().interact_size.y -= 6.0;
            ui.spacing_mut().button_padding.y = 3.0;
            for (v, label) in options {
                let on = *value == v;
                let text = if on {
                    RichText::new(label)
                        .font(FontId::new(body_size(ui), semibold()))
                        .color(p.text)
                } else {
                    RichText::new(label).color(p.text_secondary)
                };
                let b = egui::Button::new(text)
                    .fill(if on { p.selected } else { Color32::TRANSPARENT })
                    .stroke(Stroke::NONE)
                    .corner_radius(3)
                    .min_size(Vec2::new(0.0, ui.spacing().interact_size.y));
                if ui.add(b).clicked() {
                    *value = v;
                }
            }
        })
        .response
}

fn header_label(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    active: Option<bool>,
    size: f32,
) -> egui::Response {
    let on = active == Some(true);
    let font = FontId::new(size, semibold());
    let color = if on { p.text } else { p.text_secondary };
    let galley = ui.painter().layout_no_wrap(label.into(), font, color);
    let arrow = if on { 14.0 } else { 0.0 };
    let sense = if active.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + arrow, 24.0), sense);
    let text_pos = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
    let color = if resp.hovered() && active.is_some() {
        p.text
    } else {
        color
    };
    ui.painter().galley(text_pos, galley, color);
    if on {
        let c = Pos2::new(rect.right() - 5.0, rect.center().y);
        chevron(ui.painter(), c, true, 3.5, p.text);
    }
    if active.is_some() {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

fn nav_item(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    selected: bool,
    icon: Icon,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 4, p.selected);
        let pill = Rect::from_center_size(
            Pos2::new(rect.left() + 1.5, rect.center().y),
            Vec2::new(3.0, 16.0),
        );
        painter.rect_filled(pill, 2, p.accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, 4, p.hover);
    }
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 22.0, rect.center().y),
        Vec2::splat(16.0),
    );
    paint_icon_for(painter, icon_rect, icon, p, Look::Canopy);
    let font = if selected {
        FontId::new(14.0, semibold())
    } else {
        FontId::proportional(14.0)
    };
    let galley = painter.layout(
        label.to_string(),
        font,
        p.text,
        (rect.width() - 50.0).max(10.0),
    );
    painter.galley(
        Pos2::new(rect.left() + 40.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy)]
enum Icon {
    Folder,
    File,
    Drive,
    /// Open (pointing down) or closed (pointing right).
    Chevron(bool),
}

fn chevron(painter: &egui::Painter, c: Pos2, down: bool, r: f32, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let pts = if down {
        vec![
            Pos2::new(c.x - r, c.y - r / 2.0),
            Pos2::new(c.x, c.y + r / 2.0),
            Pos2::new(c.x + r, c.y - r / 2.0),
        ]
    } else {
        vec![
            Pos2::new(c.x - r / 2.0, c.y - r),
            Pos2::new(c.x + r / 2.0, c.y),
            Pos2::new(c.x - r / 2.0, c.y + r),
        ]
    };
    painter.add(egui::Shape::line(pts, stroke));
}

fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, p: &Palette) {
    paint_icon_for(painter, rect, icon, p, Look::Fluent)
}

/// Small line icons, drawn so that they look the same on every platform.
fn paint_icon_for(painter: &egui::Painter, rect: Rect, icon: Icon, p: &Palette, look: Look) {
    let c = rect.center();
    match icon {
        Icon::Chevron(open) => chevron(painter, c, open, 4.0, p.text_secondary),
        Icon::Folder => {
            let body = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.top() + 4.0),
                Pos2::new(rect.right() - 1.0, rect.bottom() - 2.0),
            );
            let tab = Rect::from_min_max(
                Pos2::new(body.left(), body.top() - 2.0),
                Pos2::new(body.left() + 6.0, body.top() + 2.0),
            );
            match look {
                Look::Contrast => {
                    let s = Stroke::new(1.5, p.text);
                    painter.rect_stroke(tab, CornerRadius::same(1), s, StrokeKind::Inside);
                    painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
                }
                _ => {
                    let fill = match look {
                        Look::Canopy => p.accent.gamma_multiply(0.75),
                        // Catppuccin Yellow (Latte / Mocha).
                        Look::Catppuccin if p.base.r() < 128 => Color32::from_rgb(0xF9, 0xE2, 0xAF),
                        Look::Catppuccin => Color32::from_rgb(0xDF, 0x8E, 0x1D),
                        _ if p.base.r() < 128 => Color32::from_rgb(0xE8, 0xB3, 0x4B),
                        _ => Color32::from_rgb(0xF2, 0xBE, 0x4A),
                    };
                    let back = fill.gamma_multiply(0.8);
                    painter.rect_filled(tab, 1, back);
                    painter.rect_filled(body, 2, fill);
                }
            }
        }
        Icon::File => {
            let page = Rect::from_center_size(c, Vec2::new(11.0, 14.0));
            let s = Stroke::new(1.2, p.text_secondary);
            painter.rect_stroke(page, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(page.left() + 3.0, c.y),
                    Pos2::new(page.right() - 3.0, c.y),
                ],
                Stroke::new(1.0, p.text_secondary),
            );
            painter.line_segment(
                [
                    Pos2::new(page.left() + 3.0, c.y + 3.0),
                    Pos2::new(page.right() - 3.0, c.y + 3.0),
                ],
                Stroke::new(1.0, p.text_secondary),
            );
        }
        Icon::Drive => {
            let body = Rect::from_center_size(c, Vec2::new(15.0, 9.0));
            let s = Stroke::new(1.3, p.text_secondary);
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.circle_filled(Pos2::new(body.right() - 3.5, c.y), 1.2, p.accent);
        }
    }
}
