// No console window behind the app in Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod look;
mod model;
mod modern;

use std::collections::HashSet;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use arbol_core::{format_size, Node, Progress, ScanOptions, Scanner};
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};

use look::Look;
use model::{
    node_at, own_files, remove_at, remove_file_at, sort_tree, visible_rows, Row, RowKind, SortKey,
};

const REPO_URL: &str = "https://github.com/tokitaari/arbol";

/// Preferences kept between runs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    /// List individual files in each folder (takes effect on the next scan).
    show_files: bool,
    /// Show size on disk instead of file size.
    on_disk: bool,
    theme: Theme,
    /// How the app looks.
    look: Look,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            show_files: true,
            on_disk: false,
            theme: Theme::System,
            look: Look::Classic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    fn apply(self, ctx: &egui::Context) {
        ctx.set_theme(match self {
            Theme::System => egui::ThemePreference::System,
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
        });
    }
}

fn main() {
    // Release builds on Windows have no console, so a panic would vanish
    // without a trace: show it in a message box instead.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default_hook(info);
        show_error(&format!("Arbol crashed:\n\n{info}"));
    }));

    let start = std::env::args_os().nth(1).map(PathBuf::from);
    let mut errors = Vec::new();
    for renderer in renderers() {
        match run(renderer, start.clone()) {
            Ok(()) => return,
            Err(e) => errors.push(format!("{renderer:?}: {e}")),
        }
    }
    let message = format!(
        "Arbol could not open its window. This usually means the graphics \
         driver supports neither Direct3D 12 nor OpenGL 2.\n\n{}\n\n\
         The command line tool (arbol) works without graphics.",
        errors.join("\n")
    );
    eprintln!("{message}");
    show_error(&message);
    std::process::exit(1);
}

/// Renderers to try, in order. Windows starts with wgpu (Direct3D 12, which
/// falls back to the software WARP driver on virtual machines and remote
/// desktops without OpenGL); elsewhere OpenGL comes first. `ARBOL_RENDERER`
/// sets the order, e.g. `glow` or `wgpu,glow`.
fn renderers() -> Vec<eframe::Renderer> {
    use eframe::Renderer::{Glow, Wgpu};
    let chosen: Vec<_> = std::env::var("ARBOL_RENDERER")
        .unwrap_or_default()
        .split(',')
        .filter_map(|name| match name.trim() {
            "wgpu" => Some(Wgpu),
            "glow" => Some(Glow),
            _ => None,
        })
        .collect();
    if !chosen.is_empty() {
        chosen
    } else if cfg!(windows) {
        vec![Wgpu, Glow]
    } else {
        vec![Glow, Wgpu]
    }
}

fn run(renderer: eframe::Renderer, start: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_title("Arbol")
            .with_inner_size([1000.0, 680.0])
            .with_min_inner_size([600.0, 360.0])
            .with_icon(egui::IconData {
                rgba: include_bytes!("../../../assets/arbol-64.rgba").to_vec(),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "Arbol",
        options,
        Box::new(move |cc| {
            let settings: Settings = cc
                .storage
                .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
                .unwrap_or_default();
            Ok(Box::new(ArbolApp::new(&cc.egui_ctx, start, settings)))
        }),
    )
}

fn show_error(message: &str) {
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Arbol")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

struct RunningScan {
    scanner: Scanner,
    progress: Arc<Progress>,
    root: PathBuf,
    started: Instant,
    result: Receiver<io::Result<Node>>,
}

struct Finished {
    tree: Node,
    root: PathBuf,
    elapsed: Duration,
    fast: bool,
    errors: u64,
}

struct ArbolApp {
    drives: Vec<String>,
    target: String,
    scan: Option<RunningScan>,
    done: Option<Finished>,
    expanded: HashSet<PathBuf>,
    selected: Option<PathBuf>,
    sort: SortKey,
    settings: Settings,
    show_settings: bool,
    show_about: bool,
    message: Option<String>,
    confirm_delete: Option<Row>,
}

impl ArbolApp {
    fn new(ctx: &egui::Context, start: Option<PathBuf>, settings: Settings) -> Self {
        settings.theme.apply(ctx);
        settings.look.apply(ctx);
        let drives = list_drives();
        let mut app = ArbolApp {
            target: drives.first().cloned().unwrap_or_else(|| "/".into()),
            drives,
            scan: None,
            done: None,
            expanded: HashSet::new(),
            selected: None,
            sort: SortKey::Size,
            settings,
            show_settings: false,
            show_about: false,
            message: None,
            confirm_delete: None,
        };
        if let Some(path) = start {
            app.target = path.display().to_string();
            app.start_scan(ctx);
        }
        app
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        let root = PathBuf::from(self.target.trim());
        let scanner = Scanner::new(ScanOptions {
            keep_files: self.settings.show_files,
            ..ScanOptions::default()
        });
        let progress = scanner.progress();
        let (tx, rx) = mpsc::channel();
        let worker = scanner.clone();
        let path = root.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(worker.scan(&path));
            ctx.request_repaint();
        });
        self.message = None;
        self.scan = Some(RunningScan {
            scanner,
            progress,
            root,
            started: Instant::now(),
            result: rx,
        });
    }

    /// Pick up a finished scan from the worker thread.
    fn poll_scan(&mut self) {
        let Some(scan) = &self.scan else { return };
        let result = match scan.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            // The worker thread died without sending a result.
            Err(mpsc::TryRecvError::Disconnected) => Err(io::Error::other("the scan crashed")),
        };
        let scan = self.scan.take().unwrap();
        let cancelled = scan.scanner.is_cancelled();
        match result {
            Ok(mut tree) => {
                sort_tree(&mut tree, self.sort);
                let stats = scan.progress.snapshot();
                self.expanded.clear();
                self.expanded.insert(scan.root.clone());
                self.selected = None;
                if cancelled {
                    self.message = Some("Scan stopped: sizes are incomplete.".into());
                }
                self.done = Some(Finished {
                    tree,
                    root: scan.root,
                    elapsed: scan.started.elapsed(),
                    fast: stats.fast,
                    errors: stats.errors,
                });
            }
            Err(_) if cancelled => self.message = Some("Scan stopped.".into()),
            Err(err) => self.message = Some(format!("Cannot scan {}: {err}", scan.root.display())),
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let scanning = self.scan.is_some();
            ui.add_enabled_ui(!scanning, |ui| {
                egui::ComboBox::from_id_salt("drive")
                    .selected_text("Drives")
                    .width(80.0)
                    .show_ui(ui, |ui| {
                        for d in &self.drives {
                            if ui.selectable_label(self.target == *d, d).clicked() {
                                self.target = d.clone();
                            }
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.target)
                        .desired_width(360.0)
                        .hint_text("Drive or folder"),
                );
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
            } else if ui
                .add_enabled(!self.target.trim().is_empty(), egui::Button::new("Scan"))
                .clicked()
            {
                self.start_scan(ui.ctx());
            }
            ui.separator();
            ui.checkbox(&mut self.settings.on_disk, "Size on disk")
                .on_hover_text("Show the space used on disk instead of the file sizes");
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(msg) = &self.message {
                ui.colored_label(ui.visuals().warn_fg_color, msg);
                ui.separator();
            }
            if let Some(d) = &self.done {
                let size = if self.settings.on_disk {
                    d.tree.allocated
                } else {
                    d.tree.size
                };
                ui.label(format!(
                    "{} in {} files and {} folders · scanned in {:.1}s",
                    format_size(size),
                    d.tree.files,
                    d.tree.dirs,
                    d.elapsed.as_secs_f64()
                ));
                if d.fast {
                    ui.label(
                        RichText::new("· fast NTFS scan").color(Color32::from_rgb(80, 160, 90)),
                    );
                }
                if d.errors > 0 {
                    ui.label(format!("· {} items could not be read", d.errors));
                }
                if cfg!(windows) && !d.fast && can_elevate() {
                    ui.separator();
                    ui.label("Run as administrator for a much faster scan.");
                    if ui.button("Restart as administrator").clicked() {
                        restart_as_admin(&self.target);
                    }
                }
            }
        });
    }

    fn scanning_view(&self, ui: &mut egui::Ui) {
        let Some(scan) = &self.scan else { return };
        let p = scan.progress.snapshot();
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.spinner();
            ui.heading(format!("Scanning {}", scan.root.display()));
            ui.label(format!(
                "{} files · {} folders · {} · {:.0}s",
                p.files,
                p.dirs,
                format_size(p.bytes),
                scan.started.elapsed().as_secs_f64()
            ));
        });
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    fn table(&mut self, ui: &mut egui::Ui) {
        let Some(done) = &self.done else {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                ui.heading("Pick a drive or folder and press Scan.");
                ui.label("Arbol shows which folders take up the most space, largest first.");
            });
            return;
        };
        let rows = visible_rows(&done.tree, &done.root, &self.expanded);
        let on_disk = self.settings.on_disk;
        let mut toggle: Option<PathBuf> = None;
        let mut select: Option<PathBuf> = None;
        let mut new_sort: Option<SortKey> = None;
        let mut action: Option<(Action, Row)> = None;

        let size_key = if on_disk {
            SortKey::Allocated
        } else {
            SortKey::Size
        };

        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(
                Column::remainder()
                    .at_least(240.0)
                    .clip(true)
                    .resizable(false),
            )
            .column(Column::initial(90.0).at_least(70.0))
            .column(Column::initial(140.0).at_least(80.0))
            .column(Column::initial(80.0).at_least(60.0))
            .column(Column::initial(70.0).at_least(50.0))
            .header(22.0, |mut header| {
                let mut head = |ui: &mut egui::Ui, label: &str, key: Option<SortKey>| {
                    let active = key == Some(self.sort);
                    let text = label.to_string();
                    if let Some(key) = key {
                        if ui
                            .selectable_label(active, RichText::new(text).strong())
                            .clicked()
                        {
                            new_sort = Some(key);
                        }
                    } else {
                        ui.strong(text);
                    }
                };
                header.col(|ui| head(ui, "Name", Some(SortKey::Name)));
                header.col(|ui| head(ui, if on_disk { "On disk" } else { "Size" }, Some(size_key)));
                header.col(|ui| head(ui, "% of parent", None));
                header.col(|ui| head(ui, "Files", Some(SortKey::Files)));
                header.col(|ui| head(ui, "Folders", None));
            })
            .body(|body| {
                body.rows(20.0, rows.len(), |mut row| {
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
                    let is_open = self.expanded.contains(&r.path) && r.kind == RowKind::Folder;
                    row.set_selected(self.selected.as_ref() == Some(&r.path));

                    row.col(|ui| {
                        ui.add_space(r.depth as f32 * 16.0);
                        if expandable && (!node.children.is_empty() || own_files(node).2 > 0) {
                            let (_, resp) =
                                ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            egui::collapsing_header::paint_default_icon(
                                ui,
                                if is_open { 1.0 } else { 0.0 },
                                &resp,
                            );
                            if resp.clicked() {
                                toggle = Some(r.path.clone());
                            }
                        } else {
                            ui.add_space(16.0 + ui.spacing().item_spacing.x);
                        }
                        // Folders stand out; files are plain; the "[N files]"
                        // summary row is dimmed.
                        let text = match r.kind {
                            RowKind::Folder => RichText::new(name).strong(),
                            RowKind::File(_) => RichText::new(name),
                            RowKind::Files => RichText::new(name).italics().weak(),
                        };
                        ui.add(egui::Label::new(text).truncate().selectable(false));
                    });
                    row.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.monospace(format_size(size));
                        });
                    });
                    row.col(|ui| {
                        let frac = if parent_size == 0 {
                            0.0
                        } else {
                            size as f32 / parent_size as f32
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_height(12.0)
                                .text(format!("{:.1}%", frac * 100.0)),
                        );
                    });
                    row.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if r.kind == RowKind::Folder || r.kind == RowKind::Files {
                                ui.monospace(files.to_string());
                            }
                        });
                    });
                    row.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.monospace(folders.map(|n| n.to_string()).unwrap_or_default());
                        });
                    });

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

    /// Apply what the user did in the table this frame.
    fn after_table(
        &mut self,
        ctx: &egui::Context,
        toggle: Option<PathBuf>,
        select: Option<PathBuf>,
        new_sort: Option<SortKey>,
        action: Option<(Action, Row)>,
    ) {
        if let Some(path) = toggle {
            if !self.expanded.remove(&path) {
                self.expanded.insert(path);
            }
        }
        if let Some(path) = select {
            self.selected = Some(path);
        }
        if let Some(key) = new_sort {
            self.sort = key;
            if let Some(done) = &mut self.done {
                sort_tree(&mut done.tree, key);
            }
        }
        if let Some((action, row)) = action {
            self.run_action(ctx, action, row);
        }
    }

    fn run_action(&mut self, ctx: &egui::Context, action: Action, row: Row) {
        let result = match action {
            Action::Open => opener::open(&row.path).map_err(|e| e.to_string()),
            Action::Reveal => opener::reveal(&row.path).map_err(|e| e.to_string()),
            Action::CopyPath => {
                ctx.copy_text(row.path.display().to_string());
                Ok(())
            }
            Action::Rescan => {
                self.target = row.path.display().to_string();
                self.start_scan(ctx);
                Ok(())
            }
            Action::Delete => {
                self.confirm_delete = Some(row.clone());
                Ok(())
            }
        };
        if let Err(err) = result {
            self.message = Some(format!("{}: {err}", row.path.display()));
        }
    }

    fn delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(row) = self.confirm_delete.clone() else {
            return;
        };
        let is_file = matches!(row.kind, RowKind::File(_));
        let size = self
            .done
            .as_ref()
            .and_then(|d| node_at(&d.tree, &row.index))
            .map(|n| match row.kind {
                RowKind::File(i) => n
                    .file_list
                    .get(i)
                    .map(|f| format_size(f.size))
                    .unwrap_or_default(),
                _ => {
                    let noun = if n.files == 1 { "file" } else { "files" };
                    format!("{} in {} {noun}", format_size(n.size), n.files)
                }
            })
            .unwrap_or_default();
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(if is_file {
                "Delete this file?"
            } else {
                "Delete this folder?"
            });
            ui.add_space(4.0);
            ui.label(RichText::new(row.path.display().to_string()).monospace());
            ui.label(size);
            ui.add_space(4.0);
            ui.label("It will be moved to the Recycle Bin (Trash).");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                if ui
                    .button(RichText::new("Delete").color(Color32::from_rgb(200, 60, 60)))
                    .clicked()
                {
                    match trash::delete(&row.path) {
                        Ok(()) => {
                            if let Some(done) = &mut self.done {
                                match row.kind {
                                    RowKind::File(i) => {
                                        remove_file_at(&mut done.tree, &row.index, i);
                                    }
                                    _ => {
                                        remove_at(&mut done.tree, &row.index);
                                    }
                                }
                            }
                            self.selected = None;
                            self.message =
                                Some(format!("Moved {} to the Recycle Bin.", row.path.display()));
                        }
                        Err(err) => {
                            self.message =
                                Some(format!("Could not delete {}: {err}", row.path.display()));
                        }
                    }
                    close = true;
                }
            });
        });
        if close || modal.should_close() {
            self.confirm_delete = None;
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let idle = self.scan.is_none();
                if ui
                    .add_enabled(
                        idle && !self.target.trim().is_empty(),
                        egui::Button::new("Scan"),
                    )
                    .clicked()
                {
                    self.start_scan(ui.ctx());
                }
                if ui
                    .add_enabled(idle, egui::Button::new("Choose folder…"))
                    .clicked()
                {
                    if let Some(dir) = rfd::FileDialog::new()
                        .set_directory(&self.target)
                        .pick_folder()
                    {
                        self.target = dir.display().to_string();
                        self.start_scan(ui.ctx());
                    }
                }
                ui.separator();
                if ui.button("Exit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.settings.on_disk, "Size on disk");
                ui.checkbox(&mut self.settings.show_files, "Show files")
                    .on_hover_text("List individual files in folders (applies on the next scan)");
                ui.separator();
                if ui.button("Expand all").clicked() {
                    if let Some(done) = &self.done {
                        expand_all(&done.tree, &done.root, &mut self.expanded);
                    }
                }
                if ui.button("Collapse all").clicked() {
                    self.expanded.clear();
                    if let Some(done) = &self.done {
                        self.expanded.insert(done.root.clone());
                    }
                }
                ui.separator();
                if ui.button("Settings…").clicked() {
                    self.show_settings = true;
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Arbol on GitHub").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(REPO_URL));
                }
                if ui.button("About Arbol").clicked() {
                    self.show_about = true;
                }
            });
        });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_settings;
        egui::Window::new("Settings")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("settings-grid")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Show files");
                        ui.checkbox(&mut self.settings.show_files, "List files inside folders")
                            .on_hover_text(
                                "Applies on the next scan. Uses about 100 bytes of memory per file.",
                            );
                        ui.end_row();

                        ui.label("Sizes");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.settings.on_disk, false, "File size");
                            ui.radio_value(&mut self.settings.on_disk, true, "Size on disk");
                        });
                        ui.end_row();

                        ui.label("Theme");
                        let before = self.settings.theme;
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut self.settings.theme, Theme::System, "System");
                            ui.radio_value(&mut self.settings.theme, Theme::Light, "Light");
                            ui.radio_value(&mut self.settings.theme, Theme::Dark, "Dark");
                        });
                        if self.settings.theme != before {
                            self.settings.theme.apply(ui.ctx());
                        }
                        ui.end_row();

                        ui.label("Look");
                        let before = self.settings.look;
                        egui::ComboBox::from_id_salt("look")
                            .selected_text(self.settings.look.name())
                            .show_ui(ui, |ui| {
                                for look in Look::ALL {
                                    ui.selectable_value(&mut self.settings.look, look, look.name());
                                }
                            });
                        if self.settings.look != before {
                            self.settings.look.apply(ui.ctx());
                        }
                        ui.end_row();
                    });
                ui.add_space(8.0);
                if ui.button("Reset to defaults").clicked() {
                    self.settings = Settings::default();
                    self.settings.theme.apply(ui.ctx());
                    self.settings.look.apply(ui.ctx());
                }
            });
        self.show_settings = open;
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_about;
        egui::Window::new("About Arbol")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading(RichText::new("Arbol").strong().size(24.0));
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label("See which folders and files take up the most space.");
                    ui.add_space(6.0);
                    ui.hyperlink_to("github.com/tokitaari/arbol", REPO_URL);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Free software under the GNU GPL v3 or later.")
                            .small()
                            .weak(),
                    );
                });
            });
        self.show_about = open;
    }
}

/// Add every folder in the tree to the expanded set.
fn expand_all(node: &Node, path: &std::path::Path, expanded: &mut HashSet<PathBuf>) {
    expanded.insert(path.to_path_buf());
    for child in &node.children {
        expand_all(child, &path.join(&child.name), expanded);
    }
}

/// What a table row shows.
struct RowInfo<'a> {
    /// The folder (or, for file rows, the folder holding the file).
    node: &'a Node,
    name: String,
    size: u64,
    /// Size of the folder this row is measured against for "% of parent".
    parent_size: u64,
    files: u64,
    folders: Option<u64>,
    expandable: bool,
}

fn row_info<'a>(done: &'a Finished, r: &Row, on_disk: bool) -> Option<RowInfo<'a>> {
    let size_of = |n: &Node| if on_disk { n.allocated } else { n.size };
    let node = node_at(&done.tree, &r.index)?;
    // A folder's share of its parent folder. The root, and file rows, are
    // measured against the folder that holds them.
    let parent_size = if r.kind != RowKind::Folder || r.index.is_empty() {
        size_of(node)
    } else {
        node_at(&done.tree, &r.index[..r.index.len() - 1])
            .map(size_of)
            .unwrap_or(0)
    };
    let (name, size, files, folders, expandable) = match r.kind {
        RowKind::Folder => {
            let name = if r.index.is_empty() {
                done.root.display().to_string()
            } else {
                node.name.clone()
            };
            let name = if node.error {
                format!("{name}  (access denied)")
            } else {
                name
            };
            (name, size_of(node), node.files, Some(node.dirs), true)
        }
        RowKind::File(i) => {
            let f = node.file_list.get(i)?;
            (
                f.name.clone(),
                if on_disk { f.allocated } else { f.size },
                1,
                None,
                false,
            )
        }
        RowKind::Files => {
            let (size, allocated, count) = own_files(node);
            let label = if count == 1 { "file" } else { "files" };
            (
                format!("[{count} {label}]"),
                if on_disk { allocated } else { size },
                count,
                None,
                false,
            )
        }
    };
    Some(RowInfo {
        node,
        name,
        size,
        parent_size,
        files,
        folders,
        expandable,
    })
}

/// The right-click menu of a folder or file row.
fn row_menu(ui: &mut egui::Ui, r: &Row, action: &mut Option<(Action, Row)>) {
    let is_folder = r.kind == RowKind::Folder;
    if ui.button("Open").clicked() {
        *action = Some((Action::Open, r.clone()));
        ui.close();
    }
    if ui.button("Show in file manager").clicked() {
        *action = Some((Action::Reveal, r.clone()));
        ui.close();
    }
    if ui.button("Copy path").clicked() {
        *action = Some((Action::CopyPath, r.clone()));
        ui.close();
    }
    if is_folder && ui.button("Scan this folder").clicked() {
        *action = Some((Action::Rescan, r.clone()));
        ui.close();
    }
    ui.separator();
    let can_delete = !r.index.is_empty();
    if ui
        .add_enabled(can_delete, egui::Button::new("Delete to Recycle Bin…"))
        .clicked()
    {
        *action = Some((Action::Delete, r.clone()));
        ui.close();
    }
}

#[derive(Debug, Clone, Copy)]
enum Action {
    Open,
    Reveal,
    CopyPath,
    Rescan,
    Delete,
}

impl eframe::App for ArbolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_scan();
        if self.settings.look != Look::Classic {
            self.modern_ui(ui);
            let ctx = ui.ctx().clone();
            self.delete_dialog(&ctx);
            self.settings_window(&ctx);
            self.about_window(&ctx);
            return;
        }
        egui::Panel::top("toolbar").show(ui, |ui| {
            self.menu_bar(ui);
            ui.add_space(4.0);
            self.toolbar(ui);
            ui.add_space(4.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(2.0);
            self.status_bar(ui);
            ui.add_space(2.0);
        });
        egui::CentralPanel::default_margins().show(ui, |ui| {
            if self.scan.is_some() {
                self.scanning_view(ui);
            } else {
                self.table(ui);
            }
        });
        let ctx = ui.ctx().clone();
        self.delete_dialog(&ctx);
        self.settings_window(&ctx);
        self.about_window(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
    }
}

#[cfg(windows)]
fn list_drives() -> Vec<String> {
    (b'A'..=b'Z')
        .map(|l| format!("{}:\\", l as char))
        .filter(|d| std::path::Path::new(d).exists())
        .collect()
}

#[cfg(not(windows))]
fn list_drives() -> Vec<String> {
    let mut drives = vec!["/".to_string()];
    if let Some(home) = std::env::var_os("HOME") {
        drives.push(PathBuf::from(home).display().to_string());
    }
    for base in ["/mnt", "/media", "/Volumes"] {
        if let Ok(entries) = std::fs::read_dir(base) {
            for e in entries.flatten() {
                if e.path().is_dir() {
                    drives.push(e.path().display().to_string());
                }
            }
        }
    }
    drives
}

/// Whether "Restart as administrator" can work. An MSIX package (the
/// Microsoft Store version) may only elevate when its manifest declares the
/// `allowElevation` capability; the manifest sits next to the executable.
fn can_elevate() -> bool {
    static CAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CAN.get_or_init(|| {
        let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|d| d.to_path_buf()))
        else {
            return true;
        };
        match std::fs::read_to_string(dir.join("AppxManifest.xml")) {
            Ok(manifest) => manifest.contains("\"allowElevation\""),
            // Not packaged: zip or installer, elevation always works.
            Err(_) => true,
        }
    })
}

/// Start a new elevated copy of Arbol for `target` and close this one.
#[cfg(windows)]
fn restart_as_admin(target: &str) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
    // Quote for the Windows command line; a trailing backslash (as in C:\)
    // would escape the closing quote, so double it.
    let mut path = target.trim().to_string();
    if path.ends_with('\\') {
        path.push('\\');
    }
    let arg = format!("'\"{}\"'", path.replace('\'', "''"));
    let status = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &format!(
                "Start-Process -FilePath {} -ArgumentList {} -Verb RunAs",
                quote(&exe.display().to_string()),
                arg
            ),
        ])
        .status();
    if matches!(status, Ok(s) if s.success()) {
        std::process::exit(0);
    }
}

#[cfg(not(windows))]
fn restart_as_admin(_target: &str) {}
