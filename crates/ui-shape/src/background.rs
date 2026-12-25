//! Hintergrund: a picture, a PDF page (read in as a picture at 300 dpi) or a background sheet
//! behind a page. Background sheets (Hintergrundblätter) are pages that are not printed on their
//! own and lie behind the pages that choose them.

use egui::{Color32, Pos2, RichText, Stroke};

use crate::output::ColorMode;
use crate::page::{Background, PageSettings};
use crate::shapes::{Kind, P, Shape};
use crate::{ShapeApp, tr};

/// PDF pages are read in at this resolution.
const PDF_DPI: f32 = 300.0;

/// State of the background window.
#[derive(Clone, Debug, PartialEq)]
pub struct BgWin {
    /// Width and height change together.
    pub keep_aspect: bool,
    /// The real distance typed for Maßstab über zwei Punkte (mm on the page's drawing scale).
    pub distance: f64,
    /// Whether this opening already went into the undo history.
    pub changed: bool,
}

impl Default for BgWin {
    fn default() -> Self {
        BgWin { keep_aspect: true, distance: 1000.0, changed: false }
    }
}

/// A PDF being read in: its bytes and which page.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfPick {
    pub bytes: Vec<u8>,
    pub file: String,
    pub pages: usize,
    pub page: usize,
}

/// Dragging the background in the align mode.
#[derive(Clone, Debug, PartialEq)]
pub enum BgDrag {
    /// The whole picture: start point and the background then.
    Move { from: P, orig: Background },
    /// A corner (0 = lower left, counter-clockwise), opposite corner fixed.
    Corner { corner: usize, orig: Background },
}

/// The number of pages of a PDF, if it can be read.
fn pdf_pages(bytes: &[u8]) -> Option<usize> {
    let data = bytes.to_vec();
    std::panic::catch_unwind(move || craft_pdf::open_slice(&data, None).ok().map(|p| p.pages().len())).ok().flatten()
}

/// Page `page` (0 = first) of a PDF as PNG at [`PDF_DPI`], its size in pixels and in mm.
fn pdf_page_png(bytes: &[u8], page: usize) -> Option<(Vec<u8>, (u32, u32), (f64, f64))> {
    let data = bytes.to_vec();
    std::panic::catch_unwind(move || {
        let pdf = craft_pdf::open_slice(&data, None).ok()?;
        let pages = pdf.pages();
        let p = pages.get(page)?;
        let (w, h) = p.render_dimensions();
        let mut k = PDF_DPI / 72.0;
        // At most 8000 pixels a side (the renderer's limit is 8192).
        k = k.min(8_000.0 / w.max(h).max(1.0));
        let cache = craft_pdf::raster::RenderCache::new();
        let options = craft_pdf::raster::Options { scale: [k, k], background: [255, 255, 255, 255], ..Default::default() };
        let px = craft_pdf::raster::render(p, &cache, &craft_pdf::interpret::InterpreterSettings::default(), &options).ok()?;
        let size = (px.width, px.height);
        let img = image::RgbaImage::from_raw(px.width, px.height, px.bytes().to_vec())?;
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
        Some((png, size, (f64::from(w) * 25.4 / 72.0, f64::from(h) * 25.4 / 72.0)))
    })
    .ok()
    .flatten()
}

impl ShapeApp {
    /// The background sheets of the drawing: (id, page index, page name).
    pub(crate) fn bg_sheets(&self) -> Vec<(u64, usize, String)> {
        (0..self.pages.len())
            .filter_map(|i| {
                let (s, _) = self.page_parts(i)?;
                (s.bg_sheet != 0).then(|| (s.bg_sheet, i, self.pages.get(i).map(|p| p.name.clone()).unwrap_or_default()))
            })
            .collect()
    }

    /// Whether page `i` is a background sheet.
    pub(crate) fn is_bg_sheet(&self, i: usize) -> bool {
        self.page_parts(i).is_some_and(|(s, _)| s.bg_sheet != 0)
    }

    /// Make page `i` a background sheet (it moves behind the other pages) or a page again.
    pub(crate) fn toggle_bg_sheet(&mut self, i: usize) {
        if i >= self.pages.len() {
            return;
        }
        self.sync_page();
        let was = self.pages[i].settings.bg_sheet;
        if was == 0 {
            // At least one page stays a page.
            if self.pages.iter().enumerate().filter(|(j, p)| *j != i && p.settings.bg_sheet == 0).count() == 0 {
                self.set_status(self.t("bg.last_page"));
                return;
            }
            let id = self.pages.iter().map(|p| p.settings.bg_sheet).max().unwrap_or(0) + 1;
            let mut e = self.pages.remove(i);
            e.settings.bg_sheet = id;
            // A background sheet has no background of its own.
            e.settings.background = None;
            self.pages.push(e);
        } else {
            let mut e = self.pages.remove(i);
            e.settings.bg_sheet = 0;
            let at = self.pages.iter().position(|p| p.settings.bg_sheet != 0).unwrap_or(self.pages.len());
            self.pages.insert(at, e);
            // Pages that had it behind them have none now.
            for p in &mut self.pages {
                if p.settings.background.as_ref().is_some_and(|b| b.picture.is_none() && b.sheet == was) {
                    p.settings.background = None;
                }
            }
        }
        self.current = self.current.min(self.pages.len().saturating_sub(1));
        self.page = self.pages[self.current].settings.clone();
        self.load_page_shapes();
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
    }

    /// Paint the background of page `page` (page mm → screen by `to`, `zoom` units per mm);
    /// `print`: for paper or PDF (left out when it is not to be printed).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_background(&self, painter: &egui::Painter, page: usize, to: &dyn Fn(P) -> Pos2, zoom: f32, print: Option<ColorMode>, exact: bool, depth: u8) {
        let Some((settings, _)) = self.page_parts(page) else { return };
        if settings.bg_sheet != 0 || depth > 4 {
            return;
        }
        let Some(b) = &settings.background else { return };
        if print.is_some() && !b.print {
            return;
        }
        if let Some(pic) = &b.picture {
            let s = picture_shape(b, pic);
            let s = match print {
                Some(mode) => crate::output::styled(&s, mode),
                None => s,
            };
            crate::format::paint_shape_jumping(painter, &s, &|q: P| to(q), zoom, &self.fonts, false, exact, None);
        } else if b.sheet != 0
            && let Some((_, j, _)) = self.bg_sheets().into_iter().find(|(id, j, _)| *id == b.sheet && *j != page)
        {
            // A background sheet: faded with the opacity by painting it on a layer is not possible
            // here, so it is shown as it is.
            self.paint_page_shapes(painter, j, to, zoom, print, exact, true, page, depth + 1);
        }
    }

    /// The background of the active page on the canvas, with the align marks when aligning.
    pub(crate) fn paint_page_background(&self, painter: &egui::Painter, center: (f32, f32)) {
        let v = self.canvas.view;
        let to = |p: P| {
            let s = v.to_screen(center, (p.0 as f32, p.1 as f32));
            Pos2::new(s.0, s.1)
        };
        self.paint_background(painter, self.current, &to, v.zoom, None, false, 0);
        if (self.bg_align || self.bg_measure.is_some())
            && let Some(b) = self.page.background.as_ref().filter(|b| b.picture.is_some())
        {
            let (x0, y0, x1, y1) = b.page_box();
            let pts = [to((x0, y0)), to((x1, y0)), to((x1, y1)), to((x0, y1))];
            let blue = Color32::from_rgb(30, 110, 220);
            painter.add(egui::Shape::closed_line(pts.to_vec(), Stroke::new(1.5, blue)));
            if self.bg_align {
                for p in pts {
                    painter.rect_filled(egui::Rect::from_center_size(p, egui::vec2(9.0, 9.0)), 1.0, blue);
                }
            }
            if let Some(m) = &self.bg_measure {
                for p in m {
                    let q = to(*p);
                    painter.circle_stroke(q, 5.0, Stroke::new(2.0, Color32::from_rgb(220, 40, 40)));
                }
                if let [a, c] = m.as_slice() {
                    painter.line_segment([to(*a), to(*c)], Stroke::new(1.5, Color32::from_rgb(220, 40, 40)));
                }
            }
        }
    }

    /// Canvas input in the align mode: drag the picture or a corner. Whether it was used.
    pub(crate) fn bg_input(&mut self, resp: &egui::Response, center: (f32, f32), p: P) -> bool {
        if self.bg_measure.is_some() {
            if resp.clicked() {
                let m = self.bg_measure.get_or_insert_with(Vec::new);
                if m.len() >= 2 {
                    m.clear();
                }
                m.push(p);
            }
            return true;
        }
        if !self.bg_align {
            return false;
        }
        let Some(b) = self.page.background.clone().filter(|b| b.picture.is_some()) else {
            self.bg_align = false;
            return false;
        };
        let v = self.canvas.view;
        let screen = |q: P| {
            let s = v.to_screen(center, (q.0 as f32, q.1 as f32));
            Pos2::new(s.0, s.1)
        };
        if resp.drag_started() {
            let (x0, y0, x1, y1) = b.page_box();
            let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
            let at = screen(p);
            let hit = corners.iter().position(|c| screen(*c).distance(at) < 8.0);
            self.bg_drag = Some(match hit {
                Some(corner) => BgDrag::Corner { corner, orig: b },
                None => BgDrag::Move { from: p, orig: b },
            });
        }
        if resp.dragged()
            && let Some(d) = self.bg_drag.clone()
        {
            let free = resp.ctx.input(|i| i.modifiers.shift);
            let mut nb = match d {
                BgDrag::Move { from, orig } => {
                    let mut n = orig.clone();
                    n.at = (orig.at.0 + p.0 - from.0, orig.at.1 + p.1 - from.1);
                    n
                }
                BgDrag::Corner { corner, orig } => drag_corner(&orig, corner, p, !free),
            };
            nb.sanitize();
            self.page.background = Some(nb);
        }
        if resp.drag_stopped() {
            self.bg_drag = None;
        }
        true
    }

    /// Hintergrund › Bild…: a picture file behind the active page (Originalgröße if it fits,
    /// else fitted).
    pub(crate) fn bg_picture_dialog(&mut self) {
        let Some(p) = self.ask_logo_file() else { return };
        let Some((id, px)) = crate::pictures::load_logo(&p) else {
            self.files.error = Some(format!("{}\n{}", self.t("picture.unreadable"), p.display()));
            return;
        };
        let dpi = crate::media::get(&id).and_then(|b| crate::pictures::dpi(&b)).unwrap_or(96.0);
        let natural = (f64::from(px.0) * 25.4 / dpi, f64::from(px.1) * 25.4 / dpi);
        let file = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.set_bg_picture(crate::media::Picture::new(&id, px), natural, file, 0);
    }

    /// Hintergrund › PDF…: choose a PDF; with several pages the page is asked for.
    pub(crate) fn bg_pdf_dialog(&mut self) {
        let ask = crate::docfile::FileAsk { save: false, title: self.t("bg.pdf_title"), dir: None, name: String::new(), filters: vec![("PDF".into(), vec!["pdf".into()])] };
        let Some(p) = self.ask_file(&ask) else { return };
        let bytes = match std::fs::metadata(&p) {
            Ok(m) if m.is_file() && m.len() <= 200 * 1024 * 1024 => std::fs::read(&p).unwrap_or_default(),
            _ => Vec::new(),
        };
        let file = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match pdf_pages(&bytes) {
            Some(0) | None => self.files.error = Some(format!("{}\n{}", self.t("bg.pdf_unreadable"), p.display())),
            Some(1) => self.bg_pdf_page(&bytes, file, 0),
            Some(n) => self.pdf_pick = Some(PdfPick { bytes, file, pages: n, page: 0 }),
        }
    }

    /// Page `page` of a PDF behind the active page.
    fn bg_pdf_page(&mut self, bytes: &[u8], file: String, page: usize) {
        match pdf_page_png(bytes, page).and_then(|(png, px, mm)| crate::media::put(png).map(|id| (id, px, mm))) {
            Some((id, px, mm)) => self.set_bg_picture(crate::media::Picture::new(&id, px), mm, file, page as u32 + 1),
            None => self.files.error = Some(format!("{}\n{file}", self.t("bg.pdf_unreadable"))),
        }
    }

    /// A picture as the background of the active page: Originalgröße if it fits on the page,
    /// else fitted; the window opens.
    fn set_bg_picture(&mut self, pic: crate::media::Picture, natural: (f64, f64), file: String, pdf_page: u32) {
        if self.page.bg_sheet != 0 {
            self.set_status(self.t("bg.not_on_sheet"));
            return;
        }
        let size = self.page.size_mm();
        let old = self.page.background.clone().unwrap_or_default();
        let mut b = Background { picture: Some(pic), sheet: 0, natural, file, pdf_page, opacity: old.opacity, print: old.print, ..Background::default() };
        if natural.0 <= f64::from(size.0) && natural.1 <= f64::from(size.1) {
            b.original(size);
        } else {
            b.fit(size);
        }
        b.sanitize();
        self.page.background = Some(b);
        self.bg_win.get_or_insert_with(BgWin::default).changed = true;
    }

    /// A background sheet behind the active page.
    pub(crate) fn set_bg_sheet(&mut self, id: u64) {
        if self.page.bg_sheet != 0 {
            self.set_status(self.t("bg.not_on_sheet"));
            return;
        }
        let old = self.page.background.clone().unwrap_or_default();
        self.page.background = Some(Background { picture: None, sheet: id, opacity: old.opacity, print: old.print, ..Background::default() });
    }

    /// Hintergrund › Entfernen.
    pub(crate) fn clear_background(&mut self) {
        self.page.background = None;
        self.bg_align = false;
        self.bg_measure = None;
    }

    /// The menu of the Hintergrund button.
    pub(crate) fn background_menu(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        if self.page.bg_sheet != 0 {
            ui.label(RichText::new(tr(lang, "bg.not_on_sheet")).weak());
            return;
        }
        if ui.button(tr(lang, "bg.picture")).clicked() {
            ui.close();
            self.bg_picture_dialog();
        }
        if ui.button(tr(lang, "bg.pdf")).clicked() {
            ui.close();
            self.bg_pdf_dialog();
        }
        let sheets = self.bg_sheets();
        ui.menu_button(tr(lang, "bg.sheet"), |ui| {
            if sheets.is_empty() {
                ui.label(RichText::new(tr(lang, "bg.no_sheets")).weak());
            }
            for (id, _, name) in &sheets {
                let on = self.page.background.as_ref().is_some_and(|b| b.picture.is_none() && b.sheet == *id);
                if ui.selectable_label(on, name.as_str()).clicked() {
                    ui.close();
                    self.set_bg_sheet(*id);
                }
            }
        });
        ui.separator();
        let has = self.page.background.is_some();
        if ui.add_enabled(has, egui::Button::new(tr(lang, "bg.edit"))).clicked() {
            ui.close();
            self.bg_win.get_or_insert_with(BgWin::default);
        }
        let pic = self.page.background.as_ref().is_some_and(|b| b.picture.is_some());
        if ui.add_enabled(pic, egui::Button::new(tr(lang, "bg.align"))).clicked() {
            ui.close();
            self.bg_align = true;
            self.bg_measure = None;
            self.set_status(self.t("bg.align_status"));
        }
        if ui.add_enabled(has, egui::Button::new(tr(lang, "bg.remove"))).clicked() {
            ui.close();
            self.clear_background();
        }
    }

    /// The background window and the PDF page question.
    pub(crate) fn background_windows(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        if let Some(mut pick) = self.pdf_pick.take() {
            let mut open = true;
            let mut go = false;
            egui::Window::new(tr(lang, "bg.pdf_page_title")).id(egui::Id::new("sp_bg_pdf_page")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label(tr(lang, "bg.pdf_page").replace("{n}", &pick.pages.to_string()).replace("{f}", &pick.file));
                let mut no = pick.page + 1;
                ui.add(egui::DragValue::new(&mut no).range(1..=pick.pages));
                pick.page = no.saturating_sub(1).min(pick.pages.saturating_sub(1));
                go = ui.button(tr(lang, "bg.read")).clicked();
            });
            if go {
                let PdfPick { bytes, file, page, .. } = pick;
                self.bg_pdf_page(&bytes, file, page);
            } else if open {
                self.pdf_pick = Some(pick);
            }
        }
        let Some(mut w) = self.bg_win.take() else { return };
        let Some(old) = self.page.background.clone() else { return };
        let mut b = old.clone();
        let mut open = true;
        let size = self.page.size_mm();
        let sheets = self.bg_sheets();
        let (mut fit, mut original, mut turn, mut align, mut measure, mut apply_measure, mut remove) = (false, false, false, false, false, false, false);
        let measured = self.bg_measure.as_ref().filter(|m| m.len() == 2).map(|m| ((m[1].0 - m[0].0).powi(2) + (m[1].1 - m[0].1).powi(2)).sqrt());
        let scale = self.page.scale;
        egui::Window::new(tr(lang, "bg.title")).id(egui::Id::new("sp_bg_window")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            match &b.picture {
                Some(_) => {
                    let src = if b.pdf_page > 0 { format!("{} ({} {})", b.file, tr(lang, "bg.page"), b.pdf_page) } else { b.file.clone() };
                    ui.label(RichText::new(src).strong());
                    egui::Grid::new("sp_bg_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label("X");
                        ui.add(egui::DragValue::new(&mut b.at.0).speed(0.5).suffix(" mm").max_decimals(2));
                        ui.end_row();
                        ui.label("Y");
                        ui.add(egui::DragValue::new(&mut b.at.1).speed(0.5).suffix(" mm").max_decimals(2));
                        ui.end_row();
                        let (ow, oh) = b.size;
                        ui.label(tr(lang, "bg.width"));
                        let rw = ui.add(egui::DragValue::new(&mut b.size.0).speed(0.5).range(0.1..=100_000.0).suffix(" mm").max_decimals(2));
                        ui.end_row();
                        ui.label(tr(lang, "bg.height"));
                        let rh = ui.add(egui::DragValue::new(&mut b.size.1).speed(0.5).range(0.1..=100_000.0).suffix(" mm").max_decimals(2));
                        ui.end_row();
                        if w.keep_aspect {
                            if rw.changed() && ow > 0.0 {
                                b.size.1 = oh * b.size.0 / ow;
                            } else if rh.changed() && oh > 0.0 {
                                b.size.0 = ow * b.size.1 / oh;
                            }
                        }
                        ui.label(tr(lang, "bg.scale"));
                        let mut pct = b.size.0 / b.natural.0.max(1e-6) * 100.0;
                        if ui.add(egui::DragValue::new(&mut pct).speed(0.5).range(0.1..=100_000.0).suffix(" %").max_decimals(2)).changed() {
                            let k = pct / 100.0;
                            let ratio = if w.keep_aspect { b.natural.1 / b.natural.0.max(1e-6) } else { b.size.1 / b.size.0.max(1e-6) };
                            b.size = (b.natural.0 * k, b.natural.0 * k * ratio);
                        }
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut w.keep_aspect, tr(lang, "bg.keep_aspect"));
                        ui.end_row();
                    });
                    ui.horizontal(|ui| {
                        original = ui.button(tr(lang, "bg.original")).clicked();
                        fit = ui.button(tr(lang, "bg.fit")).clicked();
                        turn = ui.button(tr(lang, "bg.turn")).clicked();
                        align = ui.button(tr(lang, "bg.align")).clicked();
                    });
                    ui.separator();
                    ui.label(RichText::new(tr(lang, "bg.measure")).strong());
                    ui.horizontal(|ui| {
                        measure = ui.button(tr(lang, "bg.measure_pick")).on_hover_text(tr(lang, "bg.measure_tip")).clicked();
                        ui.label(tr(lang, "bg.distance"));
                        ui.add(egui::DragValue::new(&mut w.distance).speed(1.0).range(0.001..=1e9).suffix(" mm").max_decimals(3));
                        apply_measure = ui.add_enabled(measured.is_some(), egui::Button::new(tr(lang, "bg.measure_apply"))).clicked();
                    });
                    if let Some(m) = measured {
                        ui.label(RichText::new(tr(lang, "bg.measured").replace("{}", &crate::page::trim_num(m as f32))).small().weak());
                    }
                }
                None => {
                    let name = sheets.iter().find(|(id, _, _)| *id == b.sheet).map_or_else(|| tr(lang, "bg.sheet_missing").to_string(), |s| s.2.clone());
                    ui.label(RichText::new(format!("{}: {name}", tr(lang, "bg.sheet"))).strong());
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr(lang, "bg.opacity"));
                let mut pct = b.opacity * 100.0;
                if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %")).changed() {
                    b.opacity = pct / 100.0;
                }
            });
            ui.checkbox(&mut b.print, tr(lang, "bg.print"));
            remove = ui.button(tr(lang, "bg.remove")).clicked();
        });
        if original {
            b.original(size);
        }
        if fit {
            b.fit(size);
        }
        if turn {
            // A quarter to the left around the centre of its box.
            let (x0, y0, x1, y1) = b.page_box();
            b.turn = (b.turn + 1) % 4;
            let (pw, ph) = if b.turn % 2 == 1 { (b.size.1, b.size.0) } else { b.size };
            b.at = ((x0 + x1 - pw) / 2.0, (y0 + y1 - ph) / 2.0);
        }
        if apply_measure
            && let (Some(m), Some(pts)) = (measured, self.bg_measure.clone())
            && m > 1e-6
        {
            // The real distance on the page's drawing scale (page : drawing).
            let target = w.distance * f64::from(scale.0) / f64::from(scale.1).max(1e-9);
            b.scale_about(pts[0], target / m);
            self.bg_measure = None;
        }
        if measure {
            self.bg_measure = Some(Vec::new());
            self.bg_align = false;
            self.set_status(self.t("bg.measure_status"));
        }
        if align {
            self.bg_align = true;
            self.bg_measure = None;
            self.set_status(self.t("bg.align_status"));
        }
        b.sanitize();
        if b != old {
            w.changed = true;
            self.page.background = Some(b);
        }
        if remove {
            self.clear_background();
            return;
        }
        if open {
            self.bg_win = Some(w);
        } else {
            self.bg_align = false;
            self.bg_measure = None;
        }
    }
}

/// The picture of background `b` as a shape (no fill, no line, its opacity).
pub(crate) fn picture_shape(b: &Background, pic: &crate::media::Picture) -> Shape {
    let ((cx, cy), w, h, angle) = b.placement();
    let mut s = Shape::from_drag(0, Kind::Rect, (cx - w / 2.0, cy - h / 2.0), (cx + w / 2.0, cy + h / 2.0));
    s.angle = angle;
    s.style.fill = None;
    s.style.line = None;
    s.style.gradient = None;
    s.style.pattern = None;
    s.style.shadow = None;
    s.style.transparency = ((1.0 - b.opacity.clamp(0.0, 1.0)) * 100.0).round() as u8;
    s.image = Some(pic.clone());
    s
}

/// The background with corner `corner` (of its page box) dragged to `p`, the opposite corner
/// fixed; `keep` keeps the aspect ratio.
fn drag_corner(orig: &Background, corner: usize, p: P, keep: bool) -> Background {
    let (x0, y0, x1, y1) = orig.page_box();
    let fixed = match corner {
        0 => (x1, y1),
        1 => (x0, y1),
        2 => (x0, y0),
        _ => (x1, y0),
    };
    let (mut bw, mut bh) = ((p.0 - fixed.0).abs().max(0.5), (p.1 - fixed.1).abs().max(0.5));
    let (ow, oh) = (x1 - x0, y1 - y0);
    if keep && ow > 0.0 && oh > 0.0 {
        let k = (bw / ow).max(bh / oh);
        bw = ow * k;
        bh = oh * k;
    }
    let nx0 = if p.0 < fixed.0 { fixed.0 - bw } else { fixed.0 };
    let ny0 = if p.1 < fixed.1 { fixed.1 - bh } else { fixed.1 };
    let mut n = orig.clone();
    n.at = (nx0, ny0);
    n.size = if orig.turn % 2 == 1 { (bh, bw) } else { (bw, bh) };
    n
}

/// The page settings of a page as a background sheet's page, for tests.
#[cfg(test)]
fn sheet(id: u64) -> PageSettings {
    PageSettings { bg_sheet: id, ..PageSettings::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;

    #[test]
    fn background_boxes_turn_fit_and_scale() {
        let mut b = Background { natural: (200.0, 100.0), ..Background::default() };
        b.fit((297.0, 210.0));
        assert!((b.size.0 - 297.0).abs() < 1e-9 && (b.size.1 - 148.5).abs() < 1e-9, "{:?}", b.size);
        b.turn = 1;
        b.fit((297.0, 210.0));
        let (x0, y0, x1, y1) = b.page_box();
        assert!((y1 - y0 - 210.0).abs() < 1e-9 && x1 - x0 < 297.0, "turned: {:?}", (x0, y0, x1, y1));
        b.turn = 0;
        b.original((297.0, 210.0));
        assert_eq!(b.size, (200.0, 100.0));
        b.scale_about(b.at, 0.5);
        assert_eq!(b.size, (100.0, 50.0));
        let d = drag_corner(&b, 2, (b.at.0 + 200.0, b.at.1 + 10.0), true);
        assert!((d.size.0 / d.size.1 - 2.0).abs() < 1e-9, "aspect kept");
        let _ = sheet(1);
    }

    #[test]
    fn background_sheets_are_no_pages() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.add_page();
        a.add_page();
        a.toggle_bg_sheet(0);
        assert!(a.pages.last().is_some_and(|p| p.settings.bg_sheet != 0), "moves to the end");
        assert_eq!(a.bg_sheets().len(), 1);
        let id = a.bg_sheets()[0].0;
        a.switch_page(0);
        a.set_bg_sheet(id);
        assert_eq!(a.page_info().pages, "2");
        assert_eq!(a.page.background.as_ref().map(|b| b.sheet), Some(id));
        // The last page stays a page.
        a.toggle_bg_sheet(0);
        a.toggle_bg_sheet(0);
        assert_eq!(a.pages.iter().filter(|p| p.settings.bg_sheet == 0).count(), 1);
    }
}
