#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
//! The ShapePilot interface: a window in the style of classic Visio (version 4 / 2000) with menu
//! bar, toolbar, stencil panel, drawing page, page tabs and status bar.
//!
//! Version 0.2 is the frame only: Exit, About, Language and "Open CAD Interface" work; the other
//! entries are shown greyed out until later versions fill them in. The host (the desktop app)
//! owns the window and reads [`ShapeApp::requests`] after each frame.

pub mod i18n;

pub use i18n::{Lang, tr};

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, vec2};

/// Storage key of the interface language.
pub const LANG_KEY: &str = "shapepilot.lang";

/// Page size of the empty drawing page in millimetres (A4 landscape).
pub const PAGE_MM: (f32, f32) = (297.0, 210.0);

/// What the host should do after a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Requests {
    /// Close the window (File ▸ Exit).
    pub quit: bool,
    /// Start the CAD interface and close this window (Tools ▸ Open CAD Interface).
    pub open_cad: bool,
}

/// State of the ShapePilot interface.
pub struct ShapeApp {
    /// Interface language.
    pub lang: Lang,
    /// Requests for the host; the host clears them after acting.
    pub requests: Requests,
    version: String,
    show_about: bool,
    /// A message for the status bar (replaces "Ready" until the next one).
    status: Option<String>,
    /// Pointer position on the page in millimetres (origin bottom left), while over the page.
    cursor_mm: Option<(f32, f32)>,
}

impl ShapeApp {
    /// A new interface showing `version` in the About window.
    pub fn new(version: impl Into<String>, lang: Lang) -> Self {
        Self { lang, requests: Requests::default(), version: version.into(), show_about: false, status: None, cursor_mm: None }
    }

    /// Show `message` in the status bar instead of "Ready".
    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status = Some(message.into());
    }

    /// One-time setup of the egui context: light colours, as classic Visio.
    pub fn setup(ctx: &egui::Context) {
        ctx.set_theme(egui::ThemePreference::Light);
    }

    fn t(&self, id: &str) -> String {
        tr(self.lang, id).to_string()
    }

    /// Draw the whole window for one frame.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.menu_bar(ui);
        self.toolbar(ui);
        self.status_bar(ui);
        self.page_tabs(ui);
        self.stencils(ui);
        self.drawing_page(ui);
        self.about(ui.ctx());
    }

    /// A menu entry that is not available yet: greyed out, with a hint.
    fn soon(&self, ui: &mut egui::Ui, id: &str) {
        let hint = self.t("status.soon");
        ui.add_enabled(false, egui::Button::new(self.t(id))).on_disabled_hover_text(hint);
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("sp_menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(self.t("menu.file"), |ui| {
                    for id in ["file.new", "file.open", "file.save", "file.save_as"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    for id in ["file.page_setup", "file.print"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    if ui.button(self.t("file.exit")).clicked() {
                        self.requests.quit = true;
                        ui.close();
                    }
                });
                ui.menu_button(self.t("menu.edit"), |ui| {
                    for id in ["edit.undo", "edit.redo"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    for id in ["edit.cut", "edit.copy", "edit.paste", "edit.delete"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    self.soon(ui, "edit.select_all");
                });
                ui.menu_button(self.t("menu.view"), |ui| {
                    for id in ["view.rulers", "view.grid", "view.guides", "view.connection_points"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    for id in ["view.zoom", "view.whole_page"] {
                        self.soon(ui, id);
                    }
                });
                ui.menu_button(self.t("menu.insert"), |ui| {
                    for id in ["insert.page", "insert.picture", "insert.text", "insert.cad"] {
                        self.soon(ui, id);
                    }
                });
                ui.menu_button(self.t("menu.format"), |ui| {
                    for id in ["format.text", "format.line", "format.fill", "format.style"] {
                        self.soon(ui, id);
                    }
                });
                ui.menu_button(self.t("menu.tools"), |ui| {
                    self.soon(ui, "tools.snap");
                    ui.separator();
                    ui.menu_button(self.t("tools.language"), |ui| {
                        let (de, en) = (self.t("lang.de"), self.t("lang.en"));
                        if ui.radio_value(&mut self.lang, Lang::De, de).clicked() {
                            ui.close();
                        }
                        if ui.radio_value(&mut self.lang, Lang::En, en).clicked() {
                            ui.close();
                        }
                    });
                    if ui.button(self.t("tools.open_cad")).clicked() {
                        self.requests.open_cad = true;
                        ui.close();
                    }
                    ui.separator();
                    self.soon(ui, "tools.options");
                });
                ui.menu_button(self.t("menu.shape"), |ui| {
                    for id in ["shape.group", "shape.ungroup"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    for id in ["shape.front", "shape.back", "shape.rotate"] {
                        self.soon(ui, id);
                    }
                    ui.separator();
                    self.soon(ui, "shape.connect");
                });
                ui.menu_button(self.t("menu.window"), |ui| {
                    for id in ["window.stencils", "window.size_position", "window.shape_data"] {
                        self.soon(ui, id);
                    }
                });
                ui.menu_button(self.t("menu.help"), |ui| {
                    if ui.button(self.t("help.about")).clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("sp_toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let groups: [&[&str]; 3] =
                    [&["tb.new", "tb.open", "tb.save", "tb.print"], &["tb.pointer", "tb.connector", "tb.text"], &["tb.rectangle", "tb.ellipse", "tb.line", "tb.zoom"]];
                for (i, group) in groups.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    for id in *group {
                        let hint = self.t("status.soon");
                        ui.add_enabled(false, egui::Button::new(self.t(id)).small()).on_disabled_hover_text(hint);
                    }
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("sp_status").exact_size(24.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let msg = self.status.clone().unwrap_or_else(|| self.t("status.ready"));
                ui.label(msg);
                ui.separator();
                ui.label(self.t("status.page"));
                ui.separator();
                ui.label(self.t("status.paper"));
                if let Some((x, y)) = self.cursor_mm {
                    ui.separator();
                    ui.label(format!("X: {} mm   Y: {} mm", mm_text(x, self.lang), mm_text(y, self.lang)));
                }
            });
        });
    }

    fn page_tabs(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("sp_pages").exact_size(24.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let _ = ui.selectable_label(true, self.t("page.1"));
            });
        });
    }

    fn stencils(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("sp_stencils").resizable(true).default_size(200.0).min_size(120.0).show(ui, |ui| {
            ui.add_space(4.0);
            ui.strong(self.t("stencils.title"));
            ui.separator();
            ui.label(egui::RichText::new(self.t("stencils.empty")).small().weak());
        });
    }

    fn drawing_page(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_rgb(160, 168, 180))).show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            let response = ui.allocate_rect(area, Sense::hover());
            let Some(layout) = PageLayout::fit(area, 24.0) else {
                self.cursor_mm = None;
                return;
            };
            let painter = ui.painter_at(area);
            let shadow = layout.page.translate(vec2(4.0, 4.0));
            painter.rect_filled(shadow, 0.0, Color32::from_black_alpha(60));
            painter.rect_filled(layout.page, 0.0, Color32::WHITE);
            painter.rect_stroke(layout.page, 0.0, Stroke::new(1.0, Color32::from_gray(110)), StrokeKind::Outside);
            painter.text(
                layout.page.left_top() + vec2(8.0, 6.0),
                Align2::LEFT_TOP,
                self.t("page.1"),
                FontId::proportional(11.0),
                Color32::from_gray(170),
            );
            self.cursor_mm = response.hover_pos().and_then(|p| layout.to_mm(p));
        });
    }

    fn about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let lang = self.lang;
        let t = |id: &str| tr(lang, id).to_string();
        let version = self.version.clone();
        let mut open = true;
        let mut close = false;
        egui::Window::new(t("about.title")).id(egui::Id::new("sp_about")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.heading("ShapePilot");
            ui.label(t("about.tagline"));
            ui.label(format!("{} {version}", t("about.version")));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(t("about.based_on")).small());
            ui.label(egui::RichText::new(t("about.license")).small());
            ui.add_space(6.0);
            if ui.button(t("about.close")).clicked() {
                close = true;
            }
        });
        self.show_about = open && !close;
    }
}

/// A length in millimetres with one decimal, with a decimal comma in German.
pub fn mm_text(v: f32, lang: Lang) -> String {
    let s = format!("{v:.1}");
    match lang {
        Lang::De => s.replace('.', ","),
        Lang::En => s,
    }
}

/// Where the page sits on screen and how screen points map to millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageLayout {
    /// The page rectangle on screen.
    pub page: Rect,
    /// Screen points per millimetre.
    pub scale: f32,
}

impl PageLayout {
    /// The page fitted into `area` with `margin` points around it, centred. `None` when the area
    /// is too small or not finite.
    pub fn fit(area: Rect, margin: f32) -> Option<PageLayout> {
        let (w, h) = (area.width() - 2.0 * margin, area.height() - 2.0 * margin);
        if !(w.is_finite() && h.is_finite()) || w < 10.0 || h < 10.0 {
            return None;
        }
        let scale = (w / PAGE_MM.0).min(h / PAGE_MM.1);
        let size = vec2(PAGE_MM.0 * scale, PAGE_MM.1 * scale);
        Some(PageLayout { page: Rect::from_center_size(area.center(), size), scale })
    }

    /// The page position of screen point `p` in millimetres, origin at the bottom left (as in
    /// Visio); `None` outside the page.
    pub fn to_mm(&self, p: Pos2) -> Option<(f32, f32)> {
        if !self.page.contains(p) || self.scale <= 0.0 {
            return None;
        }
        Some(((p.x - self.page.left()) / self.scale, (self.page.bottom() - p.y) / self.scale))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_fits_and_maps_corners() {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0));
        let l = PageLayout::fit(area, 24.0).unwrap();
        assert!((l.page.width() / l.page.height() - PAGE_MM.0 / PAGE_MM.1).abs() < 1e-3);
        let (x, y) = l.to_mm(l.page.left_bottom()).unwrap();
        assert!(x.abs() < 1e-3 && y.abs() < 1e-3);
        let (x, y) = l.to_mm(l.page.right_top()).unwrap();
        assert!((x - PAGE_MM.0).abs() < 1e-2 && (y - PAGE_MM.1).abs() < 1e-2);
        assert!(l.to_mm(Pos2::ZERO).is_none());
    }

    #[test]
    fn tiny_area_has_no_page() {
        assert!(PageLayout::fit(Rect::from_min_size(Pos2::ZERO, vec2(30.0, 30.0)), 24.0).is_none());
    }

    #[test]
    fn decimal_comma_in_german() {
        assert_eq!(mm_text(12.34, Lang::De), "12,3");
        assert_eq!(mm_text(12.34, Lang::En), "12.3");
    }
}
