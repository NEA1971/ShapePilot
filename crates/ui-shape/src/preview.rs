//! The page view (Seitenansicht): the pages as they are printed – frame, title block and shapes,
//! no grid, guides, construction lines, connection points or selection – on a white sheet on grey,
//! in place of the drawing area. Opened from the print window it shows the chosen paper with its
//! margins, the fitting and the colours.

use egui::{Color32, Key, Modifiers, Rect, RichText, Ui, pos2, vec2};

use crate::output::{ColorMode, PrintDlg};
use crate::{ShapeApp, tr, widgets};

/// Smallest and largest zoom, screen points per mm of paper.
const ZOOM_MIN: f32 = 0.1;
const ZOOM_MAX: f32 = 40.0;

/// The page view.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    /// The pages shown, and which of them is.
    pub pages: Vec<usize>,
    pub at: usize,
    /// Screen points per mm of paper; 0 = whole page at the next frame.
    pub zoom: f32,
    /// The point of the paper (mm from its top left) in the middle of the view.
    pub center: (f32, f32),
    /// The print window it came from (shown again when the view closes).
    pub from: Option<Box<PrintDlg>>,
}

/// Where the sheet lies on the paper.
struct Layout {
    paper: (f32, f32),
    margins: Option<[f32; 4]>,
    sheet_at: (f32, f32),
    scale: f32,
    color: ColorMode,
}

impl ShapeApp {
    /// Open the page view on the current page.
    pub(crate) fn open_preview(&mut self) {
        let pages: Vec<usize> = (0..self.pages.len()).collect();
        let at = pages.iter().position(|p| *p == self.current).unwrap_or(0);
        self.end_text_edit_for_view();
        self.output.preview = Some(Preview { pages, at, zoom: 0.0, center: (0.0, 0.0), from: None });
    }

    /// Open the page view from the print window, with its settings.
    pub(crate) fn preview_from_print(&mut self, d: PrintDlg, pages: Vec<usize>) {
        let pages = if pages.is_empty() { vec![self.current] } else { pages };
        let at = pages.iter().position(|p| *p == self.current).unwrap_or(0);
        self.output.preview = Some(Preview { pages, at, zoom: 0.0, center: (0.0, 0.0), from: Some(Box::new(d)) });
    }

    /// Close the page view (back to the print window it came from).
    pub(crate) fn close_preview(&mut self) {
        if let Some(p) = self.output.preview.take()
            && let Some(d) = p.from
        {
            self.output.print = Some(*d);
        }
    }

    fn end_text_edit_for_view(&mut self) {
        if self.text_edit.is_some() {
            let _ = self.finish_text_edit();
        }
    }

    fn preview_layout(&self, page: usize, from: Option<&PrintDlg>) -> Layout {
        let sheet = self.pages.get(page).map(|e| if page == self.current { self.page.size_mm() } else { e.settings.size_mm() }).unwrap_or((210.0, 297.0));
        match from {
            Some(d) if !cfg!(windows) => {
                let (paper, m) = crate::output::oriented(sheet, crate::output::paper_mm(&d.prefs.paper), crate::output::effective_margins(d));
                let (scale, at, _) = crate::output::place(sheet, paper, m, d.prefs.fit);
                Layout { paper, margins: Some(m), sheet_at: at, scale, color: d.prefs.color }
            }
            Some(d) => Layout { paper: sheet, margins: None, sheet_at: (0.0, 0.0), scale: 1.0, color: d.prefs.color },
            None => Layout { paper: sheet, margins: None, sheet_at: (0.0, 0.0), scale: 1.0, color: ColorMode::Color },
        }
    }

    /// The page view in place of the drawing area, with its bar on top.
    pub(crate) fn preview_screen(&mut self, ui: &mut Ui) {
        let Some(mut pv) = self.output.preview.clone() else { return };
        let lang = self.lang;
        let n = pv.pages.len().max(1);
        let mut close = false;
        let mut print = false;
        let mut fit = pv.zoom <= 0.0;
        let mut zoom_by = 1.0f32;
        let ctx = ui.ctx().clone();
        // Keys: page up/down, Esc, and the user's keys for the view itself and for printing.
        let typing = ctx.egui_wants_keyboard_input();
        if !typing {
            ctx.input_mut(|i| {
                for m in [Modifiers::NONE, Modifiers::COMMAND] {
                    if i.consume_key(m, Key::PageUp) && pv.at > 0 {
                        pv.at -= 1;
                        fit = true;
                    }
                    if i.consume_key(m, Key::PageDown) && pv.at + 1 < n {
                        pv.at += 1;
                        fit = true;
                    }
                }
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    close = true;
                }
            });
            for (id, c) in crate::keys::bindings() {
                if matches!(id, "view.preview" | "file.print") && ctx.input_mut(|i| crate::keys::take(i, c)) {
                    if id == "view.preview" {
                        close = true;
                    } else {
                        print = true;
                    }
                }
            }
        }
        egui::Panel::top("sp_preview_bar").frame(egui::Frame::NONE.fill(Color32::from_rgb(243, 243, 243)).inner_margin(egui::Margin::symmetric(8, 4))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(tr(lang, "view.preview"));
                ui.separator();
                if widgets::icon_button(ui, crate::commands::icon("page.prev"), pv.at > 0).on_hover_text(tr(lang, "pv.prev")).clicked() && pv.at > 0 {
                    pv.at -= 1;
                    fit = true;
                }
                ui.label(tr(lang, "pv.page").replacen("{}", &(pv.at + 1).to_string(), 1).replacen("{}", &n.to_string(), 1));
                if widgets::icon_button(ui, crate::commands::icon("page.next"), pv.at + 1 < n).on_hover_text(tr(lang, "pv.next")).clicked() && pv.at + 1 < n {
                    pv.at += 1;
                    fit = true;
                }
                ui.separator();
                if widgets::icon_button(ui, crate::commands::icon("view.zoom_out"), true).on_hover_text(tr(lang, "view.zoom_out")).clicked() {
                    zoom_by = 1.0 / 1.25;
                }
                let mut pct = pv.zoom / crate::page::ZOOM_100 * 100.0;
                let slider = egui::Slider::new(&mut pct, ZOOM_MIN / crate::page::ZOOM_100 * 100.0..=ZOOM_MAX / crate::page::ZOOM_100 * 100.0).logarithmic(true).show_value(false);
                if ui.add_sized([110.0, 18.0], slider).on_hover_text(tr(lang, "sb.zoom")).changed() && pv.zoom > 0.0 {
                    zoom_by = pct / 100.0 * crate::page::ZOOM_100 / pv.zoom;
                }
                ui.label(format!("{:.0} %", pv.zoom / crate::page::ZOOM_100 * 100.0));
                if widgets::icon_button(ui, crate::commands::icon("view.zoom_in"), true).on_hover_text(tr(lang, "view.zoom_in")).clicked() {
                    zoom_by = 1.25;
                }
                if widgets::icon_button(ui, crate::commands::icon("view.whole_page"), true).on_hover_text(tr(lang, "view.whole_page")).clicked() {
                    fit = true;
                }
                ui.separator();
                if ui.button(tr(lang, "file.print")).clicked() {
                    print = true;
                }
                if ui.button(tr(lang, "pv.close")).clicked() {
                    close = true;
                }
                ui.separator();
                ui.label(RichText::new(tr(lang, "pv.hint")).small().weak());
            });
        });
        let page = pv.pages.get(pv.at.min(n - 1)).copied().unwrap_or(self.current);
        let lay = self.preview_layout(page, pv.from.as_deref());
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::from_gray(128))).show(ui, |ui| {
            let rect = ui.max_rect();
            let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            if fit || pv.zoom <= 0.0 {
                let z = ((rect.width() - 40.0) / lay.paper.0).min((rect.height() - 40.0) / lay.paper.1);
                pv.zoom = z.clamp(ZOOM_MIN, ZOOM_MAX);
                pv.center = (lay.paper.0 / 2.0, lay.paper.1 / 2.0);
            }
            if resp.double_clicked() {
                let z = ((rect.width() - 40.0) / lay.paper.0).min((rect.height() - 40.0) / lay.paper.1);
                pv.zoom = z.clamp(ZOOM_MIN, ZOOM_MAX);
                pv.center = (lay.paper.0 / 2.0, lay.paper.1 / 2.0);
            }
            if resp.dragged() {
                let d = resp.drag_delta();
                pv.center = (pv.center.0 - d.x / pv.zoom, pv.center.1 - d.y / pv.zoom);
            }
            // The wheel zooms around the pointer.
            let mid = rect.center();
            let mut pivot = mid;
            if resp.hovered() {
                let (scroll, pinch, ptr) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
                let f = pinch * (scroll * 0.0025).exp();
                if (f - 1.0).abs() > 1e-4 {
                    zoom_by *= f;
                    pivot = ptr.unwrap_or(mid);
                }
            }
            if (zoom_by - 1.0).abs() > 1e-6 {
                let at = (pv.center.0 + (pivot.x - mid.x) / pv.zoom, pv.center.1 + (pivot.y - mid.y) / pv.zoom);
                pv.zoom = (pv.zoom * zoom_by).clamp(ZOOM_MIN, ZOOM_MAX);
                pv.center = (at.0 - (pivot.x - mid.x) / pv.zoom, at.1 - (pivot.y - mid.y) / pv.zoom);
            }
            let z = pv.zoom;
            let origin = pos2(mid.x - pv.center.0 * z, mid.y - pv.center.1 * z);
            let at = |x: f32, y: f32| pos2(origin.x + x * z, origin.y + y * z);
            let painter = ui.painter_at(rect);
            let paper = Rect::from_min_max(at(0.0, 0.0), at(lay.paper.0, lay.paper.1));
            painter.rect_filled(paper.translate(vec2(4.0, 4.0)), 0.0, Color32::from_black_alpha(70));
            painter.rect_filled(paper, 0.0, Color32::WHITE);
            if let Some(m) = lay.margins {
                let a = [at(m[0], m[1]), at(lay.paper.0 - m[2], m[1]), at(lay.paper.0 - m[2], lay.paper.1 - m[3]), at(m[0], lay.paper.1 - m[3]), at(m[0], m[1])];
                for w in a.windows(2) {
                    painter.extend(egui::Shape::dashed_line(&[w[0], w[1]], egui::Stroke::new(1.0, Color32::from_gray(190)), 4.0, 3.0));
                }
            }
            // The sheet, painted as it is printed, at this zoom (sharp text at every size).
            let (_, captured) = self.capture_page_at(&ctx, page, lay.color, u64::MAX - 1, z * lay.scale, false);
            let (clips, mut shapes): (Vec<Rect>, Vec<egui::Shape>) = captured.into_iter().map(|c| (c.clip_rect, c.shape)).unzip();
            crate::raster::map_shapes(&mut shapes, lay.color);
            let off = at(lay.sheet_at.0, lay.sheet_at.1).to_vec2();
            let sheet_clip = if lay.margins.is_some() {
                let m = lay.margins.unwrap_or([0.0; 4]);
                Rect::from_min_max(at(m[0], m[1]), at(lay.paper.0 - m[2], lay.paper.1 - m[3])).intersect(rect)
            } else {
                paper.intersect(rect)
            };
            let sheet_painter = painter.with_clip_rect(sheet_clip);
            for (r, mut s) in clips.into_iter().zip(shapes) {
                s.translate(off);
                // Viewports clip what they show.
                if r.is_finite() && r.is_positive() {
                    sheet_painter.with_clip_rect(r.translate(off)).add(s);
                } else {
                    sheet_painter.add(s);
                }
            }
        });
        if self.output.preview.is_some() {
            self.output.preview = Some(pv);
        }
        if print {
            let from = self.output.preview.take().and_then(|p| p.from);
            match from {
                Some(d) => self.output.print = Some(*d),
                None => self.open_print_dialog(),
            }
        } else if close {
            self.close_preview();
        }
    }
}
