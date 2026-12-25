//! Ansichtsfenster: named views of a page (the whole page or a part of it) and viewports, shapes
//! that show such a view live on another page of the same drawing – on the screen, in print, in
//! PDF; the Visio export gets a picture of them.

use egui::{Color32, Pos2, RichText};

use crate::output::ColorMode;
use crate::page::{NamedView, PageSettings};
use crate::shapes::{Kind, P, Shape, Viewport};
use crate::{ShapeApp, tr};

/// How deep viewports may show viewports.
const MAX_DEPTH: u8 = 4;

thread_local! {
    /// While a page is captured for print, PDF or a picture: the layers viewports painted into
    /// and the rectangles they are clipped to (the capture layer itself is clipped to nothing so
    /// that it never shows on the screen).
    static CLIPS: std::cell::RefCell<Vec<(egui::LayerId, egui::Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A painter that collects shapes without showing them on the screen (for print, PDF, pictures).
pub(crate) fn capture_painter(ctx: &egui::Context, layer: egui::LayerId) -> egui::Painter {
    CLIPS.with(|c| c.borrow_mut().clear());
    egui::Painter::new(ctx.clone(), layer, egui::Rect::NOTHING)
}

/// What was painted with [`capture_painter`] on `layer`, each shape with its real clip (the
/// viewports' content clipped to them).
pub(crate) fn captured(ctx: &egui::Context, layer: egui::LayerId) -> Vec<egui::epaint::ClippedShape> {
    let clips = CLIPS.with(|c| std::mem::take(&mut *c.borrow_mut()));
    ctx.graphics(|g| {
        let mut out: Vec<egui::epaint::ClippedShape> = g.get(layer).map(|l| l.all_entries().map(|c| egui::epaint::ClippedShape::new(egui::Rect::EVERYTHING, c.shape.clone())).collect()).unwrap_or_default();
        for (id, r) in clips {
            if let Some(l) = g.get(id) {
                out.extend(l.all_entries().map(|c| egui::epaint::ClippedShape::new(r, c.shape.clone())));
            }
        }
        out
    })
}

/// A painter for what a viewport shows within `rect`: on the screen clipped to it; while
/// capturing, an invisible layer of its own whose clip is remembered.
fn clipped_painter(painter: &egui::Painter, rect: egui::Rect, key: (u64, usize, u8)) -> egui::Painter {
    if !painter.clip_rect().is_negative() {
        return painter.with_clip_rect(rect);
    }
    let base = painter.layer_id();
    let id = egui::LayerId::new(base.order, base.id.with(("sp_viewport_clip", key)));
    CLIPS.with(|c| c.borrow_mut().push((id, rect)));
    egui::Painter::new(painter.ctx().clone(), id, egui::Rect::NOTHING)
}

/// State of the views window (Ansicht › Ansichten…).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewsWin {
    /// The view being renamed and its new name.
    pub rename: Option<(u64, String)>,
    /// Asked whether to delete this view.
    pub delete: Option<u64>,
}

impl ShapeApp {
    /// Settings and shapes of page `i` (the active page from the live state).
    pub(crate) fn page_parts(&self, i: usize) -> Option<(&PageSettings, &[Shape])> {
        if i == self.current {
            return Some((&self.page, &self.shapes));
        }
        self.pages.get(i).map(|p| (&p.settings, p.shapes.as_slice()))
    }

    /// The page holding view `id`, and the view.
    pub(crate) fn find_view(&self, id: u64) -> Option<(usize, &NamedView)> {
        (0..self.pages.len()).find_map(|i| self.page_parts(i).and_then(|(s, _)| s.views.iter().find(|v| v.id == id)).map(|v| (i, v)))
    }

    /// A new view id, unique in the drawing.
    fn new_view_id(&self) -> u64 {
        (0..self.pages.len()).filter_map(|i| self.page_parts(i)).flat_map(|(s, _)| s.views.iter().map(|v| v.id)).max().unwrap_or(0) + 1
    }

    /// Add a view of the active page: `area` (x0, y0, x1, y1 mm) or the whole page.
    pub(crate) fn add_view(&mut self, area: Option<[f64; 4]>) -> u64 {
        let id = self.new_view_id();
        let base = self.pages.get(self.current).map(|p| p.name.clone()).unwrap_or_default();
        let taken = |n: &str| (0..self.pages.len()).filter_map(|i| self.page_parts(i)).any(|(s, _)| s.views.iter().any(|v| v.name == n));
        let name = if area.is_none() && !taken(&base) { base.clone() } else { (1..).map(|k| format!("{base} {k}")).find(|n| !taken(n)).unwrap_or(base) };
        self.page.views.push(NamedView { id, name, area });
        id
    }

    /// Pages (names) whose viewports show view `id`.
    pub(crate) fn view_users(&self, id: u64) -> Vec<String> {
        (0..self.pages.len())
            .filter(|&i| self.page_parts(i).is_some_and(|(_, sh)| sh.iter().any(|s| uses_view(s, id))))
            .filter_map(|i| self.pages.get(i).map(|p| p.name.clone()))
            .collect()
    }

    /// Whether page `from` shows page `target` through its viewports (directly or over others).
    fn reaches(&self, from: usize, target: usize) -> bool {
        let mut seen = vec![from];
        let mut todo = vec![from];
        while let Some(p) = todo.pop() {
            if p == target {
                return true;
            }
            let Some((_, sh)) = self.page_parts(p) else { continue };
            let mut next = Vec::new();
            for s in sh {
                collect_views(s, &mut next);
            }
            for v in next {
                if let Some((q, _)) = self.find_view(v)
                    && !seen.contains(&q)
                {
                    seen.push(q);
                    todo.push(q);
                }
            }
        }
        false
    }

    /// Whether view `id` may be shown on the active page (not its own page, no loop).
    pub(crate) fn view_allowed_here(&self, id: u64) -> bool {
        self.find_view(id).is_some_and(|(p, _)| p != self.current && !self.reaches(p, self.current))
    }

    /// Einfügen › Ansichtsfenster: a viewport showing view `id`, in the middle of the view.
    pub(crate) fn insert_viewport(&mut self, id: u64) {
        if !self.view_allowed_here(id) {
            self.set_status(self.t("vp.loop"));
            return;
        }
        let Some((p, v)) = self.find_view(id) else { return };
        let size = self.page_parts(p).map(|(s, _)| s.size_mm()).unwrap_or((210.0, 297.0));
        let r = v.rect(size);
        let (aw, ah) = (r.2 - r.0, r.3 - r.1);
        let (pw, _) = self.page.size_mm();
        let w = aw.min(f64::from(pw) / 3.0).max(10.0);
        let h = w * ah / aw;
        let c = (f64::from(self.canvas.view.center.0), f64::from(self.canvas.view.center.1));
        let mut s = Shape::from_drag(0, Kind::Rect, (c.0 - w / 2.0, c.1 - h / 2.0), (c.0 + w / 2.0, c.1 + h / 2.0));
        s.style = self.default_style.clone();
        s.style.fill = None;
        s.style.gradient = None;
        s.style.pattern = None;
        s.viewport = Some(Viewport { view: id, ..Viewport::default() });
        s.lock.aspect = true;
        s.lock.rotate = true;
        s.sanitize();
        self.remember();
        s.id = self.new_id();
        let sid = s.id;
        self.shapes.push(s);
        self.sel = vec![sid];
    }

    /// Doppelklick on a viewport: to the page and part it shows.
    pub(crate) fn jump_to_view(&mut self, id: u64) {
        let Some((p, v)) = self.find_view(id) else { return };
        let area = v.area;
        self.switch_page(p);
        self.canvas.fit = None;
        match area {
            Some(_) => {
                let r = self.find_view(id).map(|(_, v)| v.rect(self.page.size_mm())).unwrap_or((0.0, 0.0, 1.0, 1.0));
                let turn = self.canvas.view.turn;
                let mut view = crate::page::View::fit_turned(self.canvas.size, ((r.2 - r.0) as f32, (r.3 - r.1) as f32), 30.0, false, turn);
                view.center = (((r.0 + r.2) / 2.0) as f32, ((r.1 + r.3) / 2.0) as f32);
                self.canvas.view = view;
            }
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
    }

    /// Paint what viewport `s` shows (page mm → screen by `to`, `zoom` screen units per mm).
    /// `print`: for paper or PDF (printed layers, colour mode), else for the screen. `host` is the
    /// page `s` lies on, `depth` how many viewports deep this is.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_viewport(&self, painter: &egui::Painter, s: &Shape, to: &dyn Fn(P) -> Pos2, zoom: f32, print: Option<ColorMode>, exact: bool, host: usize, depth: u8) {
        let Some(vp) = &s.viewport else { return };
        let b = s.bounds();
        let (a, c) = (to((b.0, b.1)), to((b.2, b.3)));
        let rect = egui::Rect::from_two_pos(a, c);
        let p2 = clipped_painter(painter, rect, (s.id, host, depth));
        let missing = |key: &str| {
            let t = self.t(key);
            let size = (rect.height() * 0.12).clamp(6.0, 18.0);
            p2.text(rect.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(size), Color32::from_rgb(160, 60, 60));
        };
        let Some((src, view)) = self.find_view(vp.view) else {
            missing("vp.missing");
            return;
        };
        if src == host || depth >= MAX_DEPTH {
            missing("vp.loop_shown");
            return;
        }
        let Some((settings, _)) = self.page_parts(src) else { return };
        let size = settings.size_mm();
        let area = view.rect(size);
        let k = vp.factor(s.w, s.h, area);
        let (cx, cy) = ((area.0 + area.2) / 2.0, (area.1 + area.3) / 2.0);
        let pin = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
        let map = |q: P| to((pin.0 + (q.0 - cx) * k, pin.1 + (q.1 - cy) * k));
        self.paint_background(&p2, src, &map, zoom * k as f32, print, exact, depth + 1);
        self.paint_page_shapes(&p2, src, &map, zoom * k as f32, print, exact, vp.show_frame, src, depth);
    }

    /// Paint the shapes of page `src` (page mm → screen by `map`, `z` screen units per mm), with
    /// frame and title blocks if `with_frame`; page values (in frames) of page `info_of`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_page_shapes(&self, p2: &egui::Painter, src: usize, map: &dyn Fn(P) -> Pos2, z: f32, print: Option<ColorMode>, exact: bool, with_frame: bool, info_of: usize, depth: u8) {
        let Some((settings, source)) = self.page_parts(src) else { return };
        let size = settings.size_mm();
        let mut shapes: Vec<Shape> = source.to_vec();
        crate::frames::fit_layout(&mut shapes, size);
        let info = match self.page_parts(info_of) {
            Some((st, _)) => self.page_info_for(info_of, st),
            None => self.page_info_for(src, settings),
        };
        for sh in &mut shapes {
            if crate::frames::has_logo(sh) {
                crate::frames::put_logo(sh, &self.doc.logo, self.doc.logo_px);
            }
            crate::headui::fitted(p2.ctx(), &self.fonts, sh);
        }
        for sh in &shapes {
            let shown = match print {
                Some(_) => settings.layers.printed(&sh.layers),
                None => settings.layers.visible(&sh.layers),
            };
            if !shown || (!with_frame && (sh.frame.is_some() || sh.dock.is_some())) {
                continue;
            }
            if let Some(t) = &sh.frame {
                let o = (sh.pin.0 - sh.w / 2.0, sh.pin.1 - sh.h / 2.0);
                let to32 = |p: (f32, f32)| map((f64::from(p.0) + o.0, f64::from(p.1) + o.1));
                crate::pages::paint_frame_on(p2, t, (sh.w as f32, sh.h as f32), &self.doc, &info, z, to32, self.doc_lang());
                continue;
            }
            let coloured = crate::sheetui::layer_colored(&settings.layers, sh);
            let one = coloured.as_ref().unwrap_or(sh);
            let one = match print {
                Some(mode) => crate::output::styled(one, mode),
                None => one.clone(),
            };
            crate::format::paint_shape_jumping(p2, &one, &|q: P| map(q), z, &self.fonts, false, exact, None);
            if one.viewport.is_some() {
                self.paint_viewport(p2, &one, map, z, print, exact, src, depth + 1);
            }
        }
    }

    /// A viewport as a picture (PNG at 300 dpi) with its size in pixels, for the Visio export.
    pub(crate) fn viewport_png(&self, ctx: &egui::Context, s: &Shape, host: usize) -> Option<(Vec<u8>, (u32, u32))> {
        let z = 300.0 / 25.4;
        let b = s.bounds();
        let (w, h) = ((((b.2 - b.0) as f32) * z).ceil().max(1.0) as usize, (((b.3 - b.1) as f32) * z).ceil().max(1.0) as usize);
        if w > 12_000 || h > 12_000 {
            return None;
        }
        let layer = egui::LayerId::new(egui::Order::Background, egui::Id::new(("sp_viewport_png", s.id)));
        let painter = capture_painter(ctx, layer);
        let to = |p: P| Pos2::new(((p.0 - b.0) as f32) * z, ((b.3 - p.1) as f32) * z);
        let mut frame_only = s.clone();
        frame_only.viewport = None;
        self.paint_viewport(&painter, s, &to, z, Some(ColorMode::Color), false, host, 0);
        crate::format::paint_shape_jumping(&painter, &frame_only, &to, z, &self.fonts, false, false, None);
        let shapes = captured(ctx, layer);
        let prims = ctx.tessellate(shapes, 1.0);
        let mut atlas = Some(crate::raster::Tex::new(&ctx.fonts(|f| f.image())));
        let mut texture = |t: egui::TextureId| -> Option<crate::raster::Tex> {
            if t == egui::TextureId::default() {
                return atlas.take();
            }
            let id = crate::pictures::of_texture(t)?;
            let bytes = crate::media::get(&id)?;
            crate::pictures::decode(&bytes, 4096).map(|(img, _)| crate::raster::Tex::new(&img))
        };
        let scene = crate::raster::Scene::new(prims, (w, h), false, &mut texture);
        let bgr = scene.band(0, scene.height);
        let stride = (scene.width * 3 + 3) / 4 * 4;
        let mut img = egui::ColorImage::new([scene.width, scene.height], vec![Color32::WHITE; scene.width * scene.height]);
        for y in 0..scene.height {
            for x in 0..scene.width {
                let o = y * stride + x * 3;
                if let (Some(&bb), Some(&g), Some(&r)) = (bgr.get(o), bgr.get(o + 1), bgr.get(o + 2)) {
                    img.pixels[y * scene.width + x] = Color32::from_rgb(r, g, bb);
                }
            }
        }
        let png = crate::pictures::png_of(&img)?;
        Some((png, (scene.width as u32, scene.height as u32)))
    }

    /// Ansicht › Ansichten…: the named views of the drawing.
    pub(crate) fn views_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.views_win.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let mut add_page = false;
        let mut pick = false;
        let mut insert = None;
        let mut jump = None;
        let mut renamed = None;
        let mut delete_now = None;
        let list: Vec<(u64, String, String, String, bool)> = (0..self.pages.len())
            .filter_map(|i| self.page_parts(i).map(|(s, _)| (i, s)))
            .flat_map(|(i, s)| {
                let page = self.pages.get(i).map(|p| p.name.clone()).unwrap_or_default();
                s.views
                    .iter()
                    .map(|v| {
                        let area = match v.area {
                            None => tr(lang, "vp.whole_page").to_string(),
                            Some(_) => {
                                let r = v.rect(s.size_mm());
                                format!("{} × {} mm", crate::page::trim_num((r.2 - r.0) as f32), crate::page::trim_num((r.3 - r.1) as f32))
                            }
                        };
                        (v.id, v.name.clone(), page.clone(), area, self.view_allowed_here(v.id))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        egui::Window::new(tr(lang, "vp.views")).id(egui::Id::new("sp_views_window")).open(&mut open).collapsible(false).resizable(true).default_width(560.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                add_page = ui.button(tr(lang, "vp.add_page")).on_hover_text(tr(lang, "vp.add_page_tip")).clicked();
                pick = ui.button(tr(lang, "vp.add_area")).on_hover_text(tr(lang, "vp.add_area_tip")).clicked();
            });
            ui.separator();
            if list.is_empty() {
                ui.label(RichText::new(tr(lang, "vp.none")).weak());
            }
            egui::ScrollArea::vertical().id_salt("sp_views_scroll").max_height(320.0).show(ui, |ui| {
                egui::Grid::new("sp_views_grid").num_columns(4).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    for k in ["vp.name", "vp.page", "vp.area", ""] {
                        ui.label(RichText::new(if k.is_empty() { String::new() } else { tr(lang, k).to_string() }).strong());
                    }
                    ui.end_row();
                    for (id, name, page, area, allowed) in &list {
                        match &mut w.rename {
                            Some((rid, text)) if rid == id => {
                                let r = ui.add(egui::TextEdit::singleline(text).desired_width(160.0));
                                if r.lost_focus() {
                                    renamed = Some((*id, text.trim().to_string()));
                                }
                                r.request_focus();
                            }
                            _ => {
                                if ui.add(egui::Label::new(name.as_str()).sense(egui::Sense::click())).on_hover_text(tr(lang, "vp.rename_tip")).double_clicked() {
                                    w.rename = Some((*id, name.clone()));
                                }
                            }
                        }
                        ui.label(page.as_str());
                        ui.label(area.as_str());
                        ui.horizontal(|ui| {
                            if ui.add_enabled(*allowed, egui::Button::new(tr(lang, "vp.insert"))).on_disabled_hover_text(tr(lang, "vp.not_here")).clicked() {
                                insert = Some(*id);
                            }
                            if ui.button(tr(lang, "vp.show")).clicked() {
                                jump = Some(*id);
                            }
                            if ui.button(tr(lang, "vp.rename")).clicked() {
                                w.rename = Some((*id, name.clone()));
                            }
                            if ui.button(tr(lang, "vp.delete")).clicked() {
                                if self.view_users(*id).is_empty() {
                                    delete_now = Some(*id);
                                } else {
                                    w.delete = Some(*id);
                                }
                            }
                        });
                        ui.end_row();
                    }
                });
            });
            ui.label(RichText::new(tr(lang, "vp.hint")).small().weak());
        });
        // Deleting a view still in use: the pages that show it.
        if let Some(id) = w.delete {
            let users = self.view_users(id).join(", ");
            let mut answer = None;
            egui::Window::new(tr(lang, "vp.delete_title")).id(egui::Id::new("sp_views_delete")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(ctx, |ui| {
                ui.label(tr(lang, "vp.delete_used").replace("{}", &users));
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "vp.delete")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(tr(lang, "dlg.cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
            match answer {
                Some(true) => {
                    delete_now = Some(id);
                    w.delete = None;
                }
                Some(false) => w.delete = None,
                None => {}
            }
        }
        if let Some((id, name)) = renamed {
            w.rename = None;
            if !name.is_empty() {
                self.edit_view(id, |v| v.name = name.chars().take(120).collect());
            }
        }
        if let Some(id) = delete_now {
            self.remember();
            self.page.views.retain(|v| v.id != id);
            for p in &mut self.pages {
                p.settings.views.retain(|v| v.id != id);
            }
        }
        if add_page {
            self.remember();
            self.add_view(None);
        }
        if pick {
            self.view_pick = true;
            self.set_status(self.t("vp.pick_status"));
        }
        if let Some(id) = insert {
            self.insert_viewport(id);
        }
        if let Some(id) = jump {
            self.jump_to_view(id);
        }
        if open {
            self.views_win = Some(w);
        }
    }

    /// Change view `id` wherever it is.
    fn edit_view(&mut self, id: u64, f: impl Fn(&mut NamedView)) {
        self.remember();
        for v in self.page.views.iter_mut().filter(|v| v.id == id) {
            f(v);
        }
        for p in &mut self.pages {
            for v in p.settings.views.iter_mut().filter(|v| v.id == id) {
                f(v);
            }
        }
    }

    /// Bereich aufziehen is done: the rectangle from `a` to `b` (page mm) becomes a view.
    pub(crate) fn view_picked(&mut self, a: P, b: P) {
        self.view_pick = false;
        if (a.0 - b.0).abs() < 1.0 || (a.1 - b.1).abs() < 1.0 {
            return;
        }
        self.remember();
        self.add_view(Some([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]));
        self.views_win.get_or_insert_with(ViewsWin::default);
        self.set_status(self.t("vp.picked"));
    }

    /// Objekteigenschaften › Ansichtsfenster.
    pub(crate) fn viewport_section(&mut self, ui: &mut egui::Ui, s: &Shape) {
        let Some(old) = s.viewport.clone() else { return };
        let lang = self.lang;
        let mut vp = old.clone();
        let views: Vec<(u64, String, bool)> = (0..self.pages.len())
            .filter_map(|i| self.page_parts(i))
            .flat_map(|(st, _)| st.views.iter().map(|v| (v.id, v.name.clone())).collect::<Vec<_>>())
            .map(|(id, n)| (id, n, self.view_allowed_here(id) || id == old.view))
            .collect();
        let mut jump = false;
        egui::CollapsingHeader::new(tr(lang, "vp.section")).id_salt("fmt_viewport").default_open(true).open(self.fmt.all_now).show(ui, |ui| {
            egui::Grid::new("fmt_viewport_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "vp.view"));
                let shown = views.iter().find(|v| v.0 == vp.view).map_or_else(|| tr(lang, "vp.missing").to_string(), |v| v.1.clone());
                egui::ComboBox::from_id_salt("fmt_vp_view").selected_text(shown).show_ui(ui, |ui| {
                    for (id, name, ok) in &views {
                        ui.add_enabled_ui(*ok, |ui| ui.selectable_value(&mut vp.view, *id, name.as_str()));
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "vp.size"));
                ui.vertical(|ui| {
                    let mut fixed = vp.scale.is_some();
                    ui.radio_value(&mut fixed, false, tr(lang, "vp.fit"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut fixed, true, tr(lang, "vp.fixed"));
                        if fixed {
                            // As 1 : n (n source mm per viewport mm) or n : 1.
                            let k = vp.scale.unwrap_or(1.0);
                            let mut n = if k <= 1.0 { 1.0 / k } else { k };
                            let big = k > 1.0;
                            ui.label(if big { "" } else { "1 :" });
                            let r = ui.add(egui::DragValue::new(&mut n).range(1.0..=1000.0).speed(0.1).max_decimals(2));
                            if big {
                                ui.label(": 1");
                            }
                            if r.changed() || vp.scale.is_none() {
                                vp.scale = Some(if big { n } else { 1.0 / n });
                            }
                        } else {
                            vp.scale = None;
                        }
                    });
                    if !fixed {
                        vp.scale = None;
                    }
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut vp.show_frame, tr(lang, "vp.show_frame"));
                ui.end_row();
            });
            jump = ui.button(tr(lang, "vp.show")).clicked();
        });
        if vp != old {
            self.edit_selected(ui, move |s| {
                if s.viewport.is_some() {
                    s.viewport = Some(vp.clone());
                }
            });
        }
        if jump {
            self.jump_to_view(old.view);
        }
    }
}

/// Whether `s` (or a shape in it) is a viewport showing view `id`.
fn uses_view(s: &Shape, id: u64) -> bool {
    s.viewport.as_ref().is_some_and(|v| v.view == id) || s.children.iter().any(|c| uses_view(c, id))
}

/// The views shown by the viewports in `s`.
fn collect_views(s: &Shape, out: &mut Vec<u64>) {
    if let Some(v) = &s.viewport {
        out.push(v.view);
    }
    for c in &s.children {
        collect_views(c, out);
    }
}

/// Whether `s` holds a viewport.
pub(crate) fn has_viewport(s: &Shape) -> bool {
    s.viewport.is_some() || s.children.iter().any(has_viewport)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;

    #[test]
    fn captures_never_show_on_the_screen() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (50.0, 40.0)), false);
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let (_, shapes) = a.capture_page(ui.ctx(), 0, ColorMode::Color, 7);
            assert!(!shapes.is_empty());
            let layer = egui::LayerId::new(egui::Order::Background, egui::Id::new(("sp_capture", 0usize, 7u64)));
            let shown = ui.ctx().graphics(|g| g.get(layer).is_some_and(|l| l.all_entries().any(|c| !c.clip_rect.is_negative())));
            assert!(!shown, "the capture layer is clipped to nothing");
        }).textures_delta.clear();
    }

    #[test]
    fn views_viewports_and_loops() {
        let mut a = ShapeApp::new("x", Lang::De);
        let legend = a.add_view(None);
        assert!(!a.view_allowed_here(legend), "not on its own page");
        a.add_page();
        assert!(a.view_allowed_here(legend));
        a.insert_viewport(legend);
        assert_eq!(a.shapes.iter().filter(|s| s.viewport.is_some()).count(), 1);
        // Page 2 shows page 1: page 1 may not show page 2.
        let two = a.add_view(None);
        a.switch_page(0);
        assert!(!a.view_allowed_here(two), "a loop");
        a.insert_viewport(two);
        assert!(a.shapes.iter().all(|s| s.viewport.is_none()));
        assert_eq!(a.view_users(legend).len(), 1);
        // A part of a page, the whole page.
        let part = a.add_view(Some([10.0, 10.0, 50.0, 30.0]));
        let (_, v) = a.find_view(part).map(|(p, v)| (p, v.clone())).unwrap_or_default();
        assert_eq!(v.rect((297.0, 210.0)), (10.0, 10.0, 50.0, 30.0));
        let whole = NamedView::default();
        assert_eq!(whole.rect((297.0, 210.0)), (0.0, 0.0, 297.0, 210.0));
        let vp = Viewport::default();
        assert!((vp.factor(100.0, 50.0, (0.0, 0.0, 200.0, 50.0)) - 0.5).abs() < 1e-9);
        let fixed = Viewport { scale: Some(0.25), ..Viewport::default() };
        assert!((fixed.factor(100.0, 50.0, (0.0, 0.0, 200.0, 50.0)) - 0.25).abs() < 1e-9);
    }
}
