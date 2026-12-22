//! The viewer (1.19.2): a version opened with Ansehen shows in a window of its own that only
//! looks. An orange frame and a band say so; the band names the version and who created, checked
//! and released it. No ribbon, menus or side panels: a slim bar to zoom, print, export, save a
//! copy and close; the page tabs and the zoom stay. Shapes can be clicked to read their data, but
//! nothing can be changed.

use egui::{Color32, RichText, Stroke, StrokeKind};

use crate::ShapeApp;
use crate::i18n::tr;
use crate::versions;
use crate::widgets::{Look, cmd_button};

/// The colour of the viewer's frame and band.
pub(crate) const ORANGE: Color32 = Color32::from_rgb(232, 120, 20);
/// Width of the frame around the window.
const FRAME: f32 = 4.0;

/// What the viewer's bar offers (command ids; `None` a separator).
pub(crate) const BAR: &[Option<&str>] = &[
    Some("view.zoom_in"),
    Some("view.zoom_out"),
    Some("view.whole_page"),
    Some("view.page_width"),
    None,
    Some("file.print"),
    Some("file.export"),
    Some("file.export_visio"),
    Some("file.export_drawio"),
    None,
    Some("file.save_as"),
];

/// Whether command `id` may run in the viewer.
pub(crate) fn allowed(id: &str) -> bool {
    BAR.iter().flatten().any(|b| *b == id) || matches!(id, "view.zoom_100" | "help.about" | "viewer.close")
}

impl ShapeApp {
    /// The window shows a version to look at.
    pub(crate) fn viewing(&self) -> bool {
        self.files.view_label.is_some()
    }

    /// A viewer starts on the whole first page, nothing selected, no tool.
    pub(crate) fn viewer_start(&mut self) {
        self.set_draw_tool(None);
        self.sel.clear();
        self.canvas.selected = None;
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
    }

    /// The whole viewer window (instead of menus, ribbon, side panels and editing).
    pub(crate) fn viewer_screen(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        self.viewer_keys(ui.ctx());
        self.viewer_band(ui, clicked);
        self.viewer_status(ui, clicked);
        self.viewer_tabs(ui);
        self.viewer_data(ui);
        self.drawing_area(ui);
        // The frame round the window, over everything.
        let rect = ui.ctx().content_rect();
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("sp_viewer_frame")));
        painter.rect_stroke(rect.shrink(FRAME / 2.0), 0.0, Stroke::new(FRAME, ORANGE), StrokeKind::Middle);
    }

    /// Keys in the viewer: Esc clears the selection, Ctrl+P prints; nothing that edits.
    fn viewer_keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.sel.clear();
            self.canvas.selected = None;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::P)) {
            self.run("file.print");
        }
        for (key, id) in [(egui::Key::Plus, "view.zoom_in"), (egui::Key::Equals, "view.zoom_in"), (egui::Key::Minus, "view.zoom_out")] {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
                self.run(id);
            }
        }
    }

    /// The band: what is shown, who did what, and the bar.
    fn viewer_band(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        let lang = self.lang;
        let label = self.files.view_label.clone().unwrap_or_default();
        let sigs = self.files.view_sigs.clone();
        egui::Panel::top("sp_viewer_band")
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(253, 236, 214)).inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 6 }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(lang, "viewer.title")).strong().color(Color32::WHITE).background_color(ORANGE));
                    ui.label(RichText::new(&label).strong());
                    ui.label(RichText::new(tr(lang, "viewer.read_only")).color(Color32::from_rgb(150, 70, 0)));
                });
                if !sigs.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for (role, s, ok) in &sigs {
                            let role_id = match *role {
                                versions::ROLE_CHECKED => "sigd.role_checked",
                                versions::ROLE_RELEASED => "sigd.role_released",
                                _ => "sigd.role_created",
                            };
                            let (mark, color) = if s.sig.is_empty() {
                                (tr(lang, "viewer.unsigned"), Color32::from_gray(110))
                            } else if *ok {
                                (if s.by_card() { tr(lang, "viewer.valid_card") } else { tr(lang, "viewer.valid") }, Color32::from_rgb(30, 120, 50))
                            } else {
                                (tr(lang, "viewer.invalid"), Color32::from_rgb(180, 50, 40))
                            };
                            ui.label(RichText::new(format!("{}:", tr(lang, role_id))).small().strong());
                            ui.label(RichText::new(format!("{} · {}", s.who(), s.at)).small());
                            ui.label(RichText::new(mark).small().color(color));
                            ui.add_space(12.0);
                        }
                    });
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for entry in BAR {
                        match entry {
                            Some(id) => {
                                if cmd_button(ui, lang, id, Look::Small, true, false).clicked() {
                                    *clicked = Some((*id).to_string());
                                }
                            }
                            None => {
                                ui.separator();
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr(lang, "viewer.close")).clicked() {
                            *clicked = Some("viewer.close".into());
                        }
                    });
                });
            });
    }

    /// The status bar of the viewer: the message and the page on the left, the zoom on the right.
    fn viewer_status(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        let msg = self.status.clone().unwrap_or_default();
        let page = format!("{} {}/{}", tr(self.lang, "viewer.page"), self.current + 1, self.pages.len().max(1));
        egui::Panel::bottom("sp_status").exact_size(26.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.zoom_control(ui, clicked);
                    ui.separator();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(page);
                        ui.separator();
                        ui.add(egui::Label::new(msg).truncate());
                    });
                });
            });
        });
    }

    /// The page tabs, only to switch pages.
    fn viewer_tabs(&mut self, ui: &mut egui::Ui) {
        let names: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let current = self.current;
        let mut go = None;
        egui::Panel::bottom("sp_viewer_pages").exact_size(24.0).show(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("sp_viewer_tabs").show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    for (i, n) in names.iter().enumerate() {
                        if ui.selectable_label(i == current, n).clicked() && i != current {
                            go = Some(i);
                        }
                    }
                });
            });
        });
        if let Some(i) = go {
            self.sel.clear();
            self.canvas.selected = None;
            self.switch_page(i);
        }
    }

    /// The data of the clicked shape, to read only.
    fn viewer_data(&mut self, ui: &mut egui::Ui) {
        let Some(&id) = self.sel.first() else { return };
        let Some(s) = self.shapes.iter().find(|s| s.id == id).cloned() else { return };
        let lang = self.lang;
        let mut close = false;
        egui::Panel::right("sp_viewer_data").default_size(260.0).resizable(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(lang, "viewer.shape_data")).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("✖").on_hover_text(tr(lang, "viewer.data_close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();
            let name = s.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_default();
            egui::Grid::new("sp_viewer_data_grid").num_columns(2).spacing([10.0, 3.0]).striped(true).show(ui, |ui| {
                if !name.is_empty() {
                    ui.label(RichText::new(tr(lang, "viewer.name")).small());
                    ui.label(RichText::new(&name).small());
                    ui.end_row();
                }
                if !s.text.trim().is_empty() {
                    ui.label(RichText::new(tr(lang, "viewer.text")).small());
                    ui.label(RichText::new(s.text.trim()).small());
                    ui.end_row();
                }
                for f in s.data.iter().filter(|f| !f.invisible) {
                    let label = if f.label.trim().is_empty() { &f.name } else { &f.label };
                    ui.label(RichText::new(label).small());
                    ui.label(RichText::new(&f.value).small());
                    ui.end_row();
                }
            });
            if s.data.iter().all(|f| f.invisible) {
                ui.label(RichText::new(tr(lang, "viewer.no_data")).small().weak());
            }
        });
        if close {
            self.sel.clear();
            self.canvas.selected = None;
        }
    }

    /// The pointer in the viewer: left drag moves the view, a click picks a shape to read.
    pub(crate) fn viewer_pointer(&mut self, ui: &egui::Ui, resp: &egui::Response, center: (f32, f32)) {
        if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            self.canvas.view.pan(d.x, d.y);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            return;
        }
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let q = self.canvas.view.to_page(center, (p.x, p.y));
            match self.shape_at((f64::from(q.0), f64::from(q.1))) {
                Some(id) => self.sel = vec![id],
                None => self.sel.clear(),
            }
            self.canvas.selected = None;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
}
