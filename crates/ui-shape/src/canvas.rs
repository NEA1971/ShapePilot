//! The drawing area: grey work surface with the page, grid, rulers, guides and the snapped
//! cursor; zooming and panning with the mouse.

use egui::{Align2, Color32, CursorIcon, FontId, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::clines::ClDraft;
use crate::page::{self, GridStyle, View};
use crate::widgets::accent;
use crate::{ShapeApp, tr};

/// Ruler thickness in points.
const RULER: f32 = 22.0;
/// Margin around the page when fitting.
const FIT_MARGIN: f32 = 28.0;

/// How the mouse wheel acts on the canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wheel {
    /// Wheel zooms around the pointer, middle button pans (CAD).
    #[default]
    Cad,
    /// Wheel scrolls, Shift+wheel sideways, Ctrl+wheel zooms (Visio).
    Visio,
}

/// A pending fit of the view, done when the canvas size is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    WholePage,
    PageWidth,
}

/// Which part of a guide cross is grabbed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossPart {
    /// The crossing point: both arms move.
    Center,
    /// The vertical arm: only x moves.
    Vertical,
    /// The horizontal arm: only y moves.
    Horizontal,
}

/// A selected guide, guide cross or construction line (index into its list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sel {
    Guide(usize),
    Cross(usize),
    CLine(usize),
}

/// What is being dragged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Drag {
    #[default]
    None,
    /// A guide: new from a ruler (`index` None) or an existing one; `pos` in page mm.
    Guide { vertical: bool, index: Option<usize>, pos: f32 },
    /// The ruler zero point, from the ruler corner.
    Zero,
    /// A construction line, to pass through `point` (page mm).
    CLine { index: usize, point: (f32, f32) },
    /// A guide cross: new from the ruler corner (`index` None) or an existing one.
    Cross { index: Option<usize>, part: CrossPart, x: f32, y: f32 },
}

/// State of the drawing area.
#[derive(Clone, Debug)]
pub struct Canvas {
    pub view: View,
    pub fit: Option<Fit>,
    pub drag: Drag,
    /// Snapped pointer position in page mm, while over the canvas.
    pub cursor: Option<(f32, f32)>,
    /// Whether the cursor was snapped (x, y).
    pub snapped: (bool, bool),
    /// Canvas centre and size from the last frame.
    pub center: (f32, f32),
    pub size: (f32, f32),
    /// Page size the view was last fitted to.
    fitted_size: (f32, f32),
    /// The last fit with the view it gave and the room it had, until the user does something: a
    /// window still growing after the start (maximised, side bars) is fitted again (1.22.24).
    fresh_fit: Option<(Fit, View, (f32, f32))>,
    /// Guide under the pointer when the context menu opened.
    menu_guide: Option<usize>,
    /// Construction line under the pointer when the context menu opened.
    menu_cline: Option<usize>,
    /// Guide cross under the pointer when the context menu opened.
    menu_cross: Option<usize>,
    /// The context menu is the one for the selected shapes (else the page's).
    pub menu_obj: bool,
    /// Page point where the context menu opened (paste here).
    pub menu_at: Option<(f32, f32)>,
    /// The construction line tool at work.
    pub tool: Option<ClDraft>,
    /// Selected guide, guide cross or construction line (Delete removes it).
    pub selected: Option<Sel>,
    /// Line under the pointer while a tool picks lines.
    pub hover_line: Option<page::CLine>,
    /// Last angle used with "point and angle".
    pub last_angle: f32,
    /// Kind of shape point the pointer snapped to, shown next to it.
    pub snap_kind: Option<crate::shapes::PointKind>,
    /// Helper lines the pointer snapped to (from, to), drawn dashed.
    pub snap_rays: Vec<(crate::shapes::P, crate::shapes::P)>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            view: View::default(),
            fit: Some(Fit::WholePage),
            drag: Drag::None,
            cursor: None,
            snapped: (false, false),
            center: (0.0, 0.0),
            size: (800.0, 600.0),
            fitted_size: (0.0, 0.0),
            fresh_fit: None,
            menu_guide: None,
            menu_cline: None,
            menu_cross: None,
            menu_obj: false,
            menu_at: None,
            tool: None,
            selected: None,
            hover_line: None,
            last_angle: 0.0,
            snap_kind: None,
            snap_rays: Vec::new(),
        }
    }
}

fn c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

impl ShapeApp {
    /// Zoom by `factor` around the canvas centre.
    pub(crate) fn zoom_center(&mut self, factor: f32) {
        let c = self.canvas.center;
        self.canvas.view.zoom_at(c, c, factor);
    }

    /// The whole drawing area for one frame.
    pub(crate) fn drawing_area(&mut self, ui: &mut Ui) {
        // Around a master being edited the area is tinted: it is not a drawing sheet.
        let desk = if self.editing_master() { Color32::from_rgb(206, 190, 158) } else { Color32::from_rgb(160, 168, 180) };
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(desk)).show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            // Rulers stay hidden while the view is turned (Ansicht drehen).
            let rulers = self.toggles.contains("view.rulers") && self.canvas.view.turn % 4 == 0;
            let r = if rulers { RULER } else { 0.0 };
            let canvas = Rect::from_min_max(pos2(full.left() + r, full.top() + r), full.max);
            if canvas.width() < 20.0 || canvas.height() < 20.0 {
                return;
            }
            let center = (canvas.center().x, canvas.center().y);
            self.canvas.center = center;
            self.canvas.size = (canvas.width(), canvas.height());

            // Fit when asked or when the page size changed.
            let size = self.page.size_mm();
            if self.canvas.fitted_size != size && self.canvas.fit.is_none() {
                self.canvas.fit = Some(Fit::WholePage);
            }
            if let Some((fit, view, room)) = self.canvas.fresh_fit {
                let busy = ui.input(|i| i.pointer.any_down() || i.events.iter().any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::MouseWheel { .. } | egui::Event::PointerButton { .. } | egui::Event::Zoom(_))));
                if busy || self.canvas.view != view {
                    self.canvas.fresh_fit = None;
                } else if room != self.canvas.size && self.canvas.fit.is_none() {
                    self.canvas.fit = Some(fit);
                }
            }
            if let Some(fit) = self.canvas.fit.take() {
                self.canvas.view = View::fit_turned(self.canvas.size, size, FIT_MARGIN, fit == Fit::PageWidth, self.canvas.view.turn);
                self.canvas.fitted_size = size;
                self.canvas.fresh_fit = Some((fit, self.canvas.view, self.canvas.size));
            }

            let resp = ui.interact(canvas, ui.id().with("sp_canvas"), Sense::click_and_drag());
            self.canvas_input(ui, &resp, center);

            let painter = ui.painter_at(canvas);
            self.paint_page(&painter, canvas, center);
            self.paint_page_background(&painter, center);
            if self.toggles.contains("view.grid") {
                self.paint_grid(&painter, canvas, center);
            }
            self.paint_shapes(&painter, center);
            self.paint_spelling(&painter, center);
            self.paint_rows(&painter, center);
            self.paint_dim_signs(&painter, &crate::connect::screen(self.canvas.view, center));
            let (pw, ph) = size;
            let a = self.canvas.view.to_screen(center, (0.0, ph));
            let b = self.canvas.view.to_screen(center, (pw, 0.0));
            painter.rect_stroke(Rect::from_two_pos(pos2(a.0, a.1), pos2(b.0, b.1)), 0.0, Stroke::new(1.0, Color32::from_gray(110)), StrokeKind::Outside);
            if self.toggles.contains("view.guides") {
                self.paint_guides(&painter, canvas, center);
            }
            self.paint_clines(&painter, canvas, center);
            {
                let v = self.canvas.view;
                self.paint_crop(&painter, &crate::connect::screen(v, center));
            }
            self.paint_open_group(&painter, center);
            self.paint_array_preview(&painter, center);
            self.paint_place_preview(&painter, center);
            self.paint_cad_tool(&painter, &crate::connect::screen(self.canvas.view, center));
            self.paint_cmd(&painter, &crate::connect::screen(self.canvas.view, center));
            self.paint_dim_tool(&painter, &crate::connect::screen(self.canvas.view, center));
            self.paint_selection(&painter, center);
            self.paint_text_block(&painter, center);
            self.paint_edit_points(&painter, center);
            self.paint_cursor(&painter, center);

            if rulers {
                self.rulers(ui, full, canvas, center);
            }
            {
                self.text_editor(ui, center);
            }
            self.head_arrow(ui, canvas, center);
            self.paint_link_hover(ui);
        });
    }

    fn canvas_input(&mut self, ui: &mut Ui, resp: &egui::Response, center: (f32, f32)) {
        let (scroll, zoom_delta, pointer) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.latest_pos()));
        if resp.hovered() {
            let anchor = pointer.map_or(center, |p| (p.x, p.y));
            match self.wheel {
                Wheel::Cad => {
                    let factor = (scroll.y * 0.0025).exp() * zoom_delta;
                    if (factor - 1.0).abs() > 1e-4 {
                        self.canvas.view.zoom_at(center, anchor, factor);
                    }
                    if scroll.x.abs() > 0.0 {
                        self.canvas.view.pan(scroll.x, 0.0);
                    }
                }
                Wheel::Visio => {
                    if (zoom_delta - 1.0).abs() > 1e-4 {
                        self.canvas.view.zoom_at(center, anchor, zoom_delta);
                    } else if scroll != egui::Vec2::ZERO {
                        self.canvas.view.pan(scroll.x, scroll.y);
                    }
                }
            }
        }
        // Double click with the middle button: the whole page.
        if resp.hovered() && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Middle)) {
            self.canvas.fit = Some(Fit::WholePage);
        }
        if resp.dragged_by(PointerButton::Middle) {
            let d = resp.drag_delta();
            self.canvas.view.pan(d.x, d.y);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        // The viewer only moves the view and picks shapes to read (1.19.2).
        if self.viewing() {
            self.canvas.cursor = None;
            self.viewer_pointer(ui, resp, center);
            return;
        }

        // Pointer position, snapped.
        self.canvas.cursor = None;
        self.canvas.snapped = (false, false);
        self.canvas.snap_kind = None;
        self.canvas.snap_rays.clear();
        let busy = self.canvas.drag != Drag::None || self.obj_drag.is_some();
        if let Some(p) = resp.hover_pos().or_else(|| if busy { pointer } else { None }) {
            let raw = self.canvas.view.to_page(center, (p.x, p.y));
            let exclude = self.snap_exclude();
            let (snapped, flags, kind, rays) = self.snap_all(raw, &exclude);
            self.canvas.snap_rays = rays;
            self.canvas.cursor = Some(snapped);
            self.canvas.snapped = flags;
            self.canvas.snap_kind = kind;
        }

        // Aligning or measuring the background: the mouse is for that alone.
        if self.bg_align || self.bg_measure.is_some() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.bg_align = false;
                self.bg_measure = None;
                return;
            }
            let at = resp.interact_pointer_pos().or(pointer).map(|p| self.canvas.view.to_page(center, (p.x, p.y)));
            if let Some(q) = at
                && self.bg_input(resp, center, (f64::from(q.0), f64::from(q.1)))
            {
                return;
            }
        }
        // Shapes first (handles, shapes, drawing tools); guide lines lying over a shape still win.
        let over_line = self.canvas.drag != Drag::None
            || pointer.is_some_and(|p| self.cross_at(center, p).is_some() || self.guide_at(center, p).is_some() || self.cline_at(center, p).is_some());
        self.master_drop_input(resp);
        self.row_drop_input(resp);
        let objects_busy = self.object_input(ui, resp, center, pointer, over_line);

        // Guide crosses, guides and construction lines: hover, select, drag with the left button.
        let tool = self.canvas.tool.is_some() || objects_busy;
        let hovered_cross = if tool { None } else { pointer.and_then(|p| self.cross_at(center, p)) };
        let hovered_guide = if tool || hovered_cross.is_some() { None } else { pointer.and_then(|p| self.guide_at(center, p)) };
        let hovered_cline =
            if tool || hovered_cross.is_some() || hovered_guide.is_some() { None } else { pointer.and_then(|p| self.cline_at(center, p)) };
        if self.canvas.drag == Drag::None {
            match hovered_cross {
                Some((_, CrossPart::Vertical)) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
                Some((_, CrossPart::Horizontal)) => ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical),
                Some((_, CrossPart::Center)) => ui.ctx().set_cursor_icon(CursorIcon::Move),
                None if hovered_guide.is_some() || hovered_cline.is_some() => ui.ctx().set_cursor_icon(CursorIcon::Move),
                None => {}
            }
        }
        if objects_busy {
            self.canvas.hover_line = None;
        } else if tool {
            let wants_line = self.canvas.tool.as_ref().is_some_and(ClDraft::wants_line);
            self.canvas.hover_line = if wants_line { pointer.and_then(|p| self.line_ref_at(center, p)) } else { None };
            if wants_line {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
            if resp.clicked()
                && let Some(c) = self.canvas.cursor
            {
                if wants_line {
                    let line = self.canvas.hover_line;
                    self.cl_pick(line, c);
                } else {
                    self.cl_point(c);
                }
            }
        } else {
            self.canvas.hover_line = None;
            if resp.drag_started_by(PointerButton::Primary) {
                if let Some((i, part)) = hovered_cross
                    && let Some(c) = self.page.crosses.get(i)
                {
                    self.canvas.drag = Drag::Cross { index: Some(i), part, x: c.x, y: c.y };
                    self.canvas.selected = Some(Sel::Cross(i));
                } else if let Some(i) = hovered_guide
                    && let Some(g) = self.page.guides.get(i)
                {
                    self.canvas.drag = Drag::Guide { vertical: g.vertical, index: Some(i), pos: g.pos };
                    self.canvas.selected = Some(Sel::Guide(i));
                } else if let Some(i) = hovered_cline
                    && let Some(c) = self.canvas.cursor
                {
                    self.canvas.drag = Drag::CLine { index: i, point: c };
                    self.canvas.selected = Some(Sel::CLine(i));
                }
            }
            if resp.clicked() {
                self.canvas.selected = hovered_cross.map(|(i, _)| Sel::Cross(i)).or(hovered_guide.map(Sel::Guide)).or(hovered_cline.map(Sel::CLine));
            }
            if resp.double_clicked() {
                if let Some((i, _)) = hovered_cross {
                    self.open_cross_dialog(i);
                } else if let Some(i) = hovered_cline {
                    self.open_cline_dialog(i);
                }
            }
        }
        if let Drag::Guide { vertical, index: Some(i), .. } = self.canvas.drag {
            if let Some(c) = self.canvas.cursor {
                self.canvas.drag = Drag::Guide { vertical, index: Some(i), pos: if vertical { c.0 } else { c.1 } };
            }
            if resp.drag_stopped() {
                let on_canvas = pointer.is_some_and(|p| resp.rect.contains(p));
                self.finish_guide_drag(on_canvas);
            }
        }
        if let Drag::Cross { index: Some(i), part, x, y } = self.canvas.drag {
            if let Some(c) = self.canvas.cursor {
                let (nx, ny) = match part {
                    CrossPart::Center => c,
                    CrossPart::Vertical => (c.0, y),
                    CrossPart::Horizontal => (x, c.1),
                };
                self.canvas.drag = Drag::Cross { index: Some(i), part, x: nx, y: ny };
            }
            if resp.drag_stopped() {
                let on_canvas = pointer.is_some_and(|p| resp.rect.contains(p));
                self.finish_cross_drag(on_canvas);
            }
        }
        if let Drag::CLine { index, .. } = self.canvas.drag {
            if let Some(c) = self.canvas.cursor {
                self.canvas.drag = Drag::CLine { index, point: c };
            }
            if resp.drag_stopped() {
                let on_canvas = pointer.is_some_and(|p| resp.rect.contains(p));
                self.finish_cline_drag(on_canvas);
            }
        }

        // Context menu: delete a guide, zoom.
        if resp.secondary_clicked() {
            self.canvas.menu_guide = hovered_guide;
            self.canvas.menu_cline = hovered_cline;
            self.canvas.menu_cross = hovered_cross.map(|(i, _)| i);
            self.canvas.menu_at = pointer.map(|p| self.canvas.view.to_page(center, (p.x, p.y)));
            // A shape under the pointer: it is selected (a selection it belongs to stays) and the
            // menu is the one for shapes. Guide lines lying over a shape win.
            let free = self.canvas.tool.is_none()
                && self.draw_tool.is_none()
                && self.text_edit.is_none()
                && hovered_guide.is_none()
                && hovered_cline.is_none()
                && hovered_cross.is_none();
            let all =
                if free { self.canvas.menu_at.map(|p| self.shapes_at((f64::from(p.0), f64::from(p.1)))).unwrap_or_default() } else { Vec::new() };
            // Shapes protected against selection only get a small menu to free them.
            let stack: Vec<u64> = all.iter().copied().filter(|id| self.shapes.iter().any(|s| s.id == *id && self.pickable(s))).collect();
            self.tsheet.menu_locked = if stack.is_empty() { all.iter().copied().find(|id| self.shapes.iter().any(|s| s.id == *id && s.lock.select && self.page.layers.visible(&s.layers))) } else { None };
            self.canvas.menu_obj = !stack.is_empty();
            self.spell_at(ui, center, if free { pointer } else { None });
            // Form bearbeiten: the menu of a point or an edge of the edited shape.
            self.pt_menu = None;
            if self.pts_tool
                && let Some(p) = pointer
            {
                self.pt_menu = match self.edit_point_at(center, p) {
                    Some(i) => Some(crate::editpts::PtMenu::Point(i)),
                    None => self.edit_edge_at(center, p).map(|(i, q)| crate::editpts::PtMenu::Edge(i, q)),
                };
            }
            if let Some(top) = stack.first()
                && !stack.iter().any(|x| self.sel.contains(x))
            {
                self.sel = vec![*top];
                self.canvas.selected = None;
            }
        }
        let lang = self.lang;
        resp.context_menu(|ui| {
            if self.pts_tool && self.edit_point_menu(ui) {
                return;
            }
            self.spell_menu(ui);
            if self.canvas.menu_obj && !self.sel.is_empty() {
                self.object_menu(ui);
                return;
            }
            if let Some(id) = self.tsheet.menu_locked {
                ui.label(egui::RichText::new(format!("🔒 {}", tr(lang, "ctx.locked_menu"))).small().weak());
                for c in ["format.protection", "format.special"] {
                    if ui.button(tr(lang, c)).clicked() {
                        self.sel = vec![id];
                        self.run(c);
                        self.sel.clear();
                        ui.close();
                    }
                }
                return;
            }
            if self.canvas.tool.is_some() && ui.button(tr(lang, "cl.finish")).clicked() {
                self.end_cline_tool();
                ui.close();
            }
            if let Some(i) = self.canvas.menu_cross {
                if ui.button(tr(lang, "cross.split")).clicked() {
                    self.split_cross(i);
                    self.canvas.menu_cross = None;
                    ui.close();
                }
                if ui.button(tr(lang, "cross.position")).clicked() {
                    self.open_cross_dialog(i);
                    ui.close();
                }
                if ui.button(tr(lang, "cross.delete")).clicked() {
                    self.delete_sel(Sel::Cross(i));
                    self.canvas.menu_cross = None;
                    ui.close();
                }
                ui.separator();
            }
            if let Some(i) = self.canvas.menu_cline {
                if ui.button(tr(lang, "cl.delete")).clicked() {
                    self.delete_sel(Sel::CLine(i));
                    self.canvas.menu_cline = None;
                    ui.close();
                }
                if ui.button(tr(lang, "cl.properties")).clicked() {
                    self.open_cline_dialog(i);
                    ui.close();
                }
                ui.separator();
            }
            if let Some(i) = self.canvas.menu_guide
                && ui.button(tr(lang, "guide.delete")).clicked()
            {
                self.delete_sel(Sel::Guide(i));
                self.canvas.menu_guide = None;
                ui.close();
            }
            self.page_menu(ui);
        });
    }

    /// Finish dragging a guide: keep it when dropped on the canvas, otherwise remove it.
    fn finish_guide_drag(&mut self, on_canvas: bool) {
        if let Drag::Guide { vertical, index, pos } = self.canvas.drag {
            match (index, on_canvas) {
                (Some(i), true) => {
                    if let Some(g) = self.page.guides.get_mut(i) {
                        g.pos = pos;
                    }
                }
                (Some(i), false) => self.delete_sel(Sel::Guide(i)),
                (None, true) => {
                    self.page.guides.push(page::Guide { vertical, pos });
                    self.toggles.insert("view.guides".to_string());
                }
                (None, false) => {}
            }
        }
        self.canvas.drag = Drag::None;
    }

    /// The guide within a few points of screen position `p`.
    fn guide_at(&self, center: (f32, f32), p: Pos2) -> Option<usize> {
        if !self.toggles.contains("view.guides") {
            return None;
        }
        let v = &self.canvas.view;
        self.page.guides.iter().position(|g| {
            let (up, at) = v.line_on_screen(center, g.vertical, g.pos);
            (if up { at - p.x } else { at - p.y }).abs() <= 4.0
        })
    }

    /// Snap a page point per axis to what is switched on, within the snap strength: guides
    /// first, then the grid, then the ruler subdivisions.
    pub(crate) fn snap(&self, raw: (f32, f32)) -> ((f32, f32), (bool, bool)) {
        let (p, f, _) = self.snap_full(raw, &[]);
        (p, f)
    }

    /// Snap with everything that is switched on, see [`Self::snap_all`].
    pub(crate) fn snap_full(&self, raw: (f32, f32), exclude: &[u64]) -> ((f32, f32), (bool, bool), Option<crate::shapes::PointKind>) {
        let (p, f, k, _) = self.snap_all(raw, exclude);
        (p, f, k)
    }

    /// Snap with everything that is switched on: shape points first (not the shapes in
    /// `exclude`), then where helper lines and edges cross, construction lines, edges and helper
    /// lines (where the grid or a guide crosses them, if near), then guides, grid and ruler.
    #[allow(clippy::type_complexity)]
    pub(crate) fn snap_all(&self, raw: (f32, f32), exclude: &[u64]) -> ((f32, f32), (bool, bool), Option<crate::shapes::PointKind>, Vec<(crate::shapes::P, crate::shapes::P)>) {
        if !self.toggles.contains("snap.enabled") {
            return (raw, (false, false), None, Vec::new());
        }
        let zoom = self.canvas.view.zoom.max(page::ZOOM_MIN);
        let reach = self.snap_px.clamp(2.0, 50.0) / zoom;
        if let Some((p, k)) = self.snap_to_shapes(raw, reach, exclude) {
            return (p, (true, true), Some(k), Vec::new());
        }
        let out = self.snap_axes(raw, reach, zoom);
        let (crossing, along) = self.snap_along((f64::from(raw.0), f64::from(raw.1)), f64::from(reach), exclude, out.map(|v| v.map(f64::from)));
        let found = |h: crate::snapext::Hit| ((h.at.0 as f32, h.at.1 as f32), (true, true), h.kind, h.rays);
        if let Some(h) = crossing {
            return found(h);
        }
        if let Some(p) = self.snap_to_lines(raw, reach) {
            return (p, (true, true), None, Vec::new());
        }
        if let Some(h) = along {
            return found(h);
        }
        ((out[0].unwrap_or(raw.0), out[1].unwrap_or(raw.1)), (out[0].is_some(), out[1].is_some()), None, Vec::new())
    }

    /// The values of guides, grid and ruler near `raw`, across and up.
    fn snap_axes(&self, raw: (f32, f32), reach: f32, zoom: f32) -> [Option<f32>; 2] {
        let raw_axis = |axis: usize| if axis == 0 { raw.0 } else { raw.1 };
        let mut out = [None::<f32>, None::<f32>];
        // Guides and guide-cross arms (the nearest one), except the one being dragged.
        if self.toggles.contains("snap.to_guides") && self.toggles.contains("view.guides") {
            let positions = self.guide_positions();
            for axis in 0..2 {
                let best = positions
                    .iter()
                    .filter(|(vertical, _)| *vertical == (axis == 0))
                    .map(|(_, pos)| *pos)
                    .filter(|p| (p - raw_axis(axis)).abs() <= reach)
                    .min_by(|a, b| (a - raw_axis(axis)).abs().total_cmp(&(b - raw_axis(axis)).abs()));
                out[axis] = best;
            }
        }
        let mut steps: Vec<((f32, f32), (f32, f32))> = Vec::new();
        if self.toggles.contains("snap.to_grid")
            && let Some(step) = self.page.snap_step_page(zoom)
        {
            steps.push((self.page.grid_origin_page(), step));
        }
        if self.toggles.contains("snap.to_ruler") {
            let step = self.ruler_minor_step(zoom);
            steps.push((self.page.ruler_zero_page(), (step, step)));
        }
        for (origin, step) in steps {
            for axis in 0..2 {
                if out[axis].is_some() {
                    continue;
                }
                let (o, st) = if axis == 0 { (origin.0, step.0) } else { (origin.1, step.1) };
                let v = page::snap_to_step(raw_axis(axis), o, st);
                if (v - raw_axis(axis)).abs() <= reach {
                    out[axis] = Some(v);
                }
            }
        }
        out
    }

    /// Distance between labelled ruler ticks, in page mm.
    fn ruler_label_step(&self, zoom: f32) -> f32 {
        page::nice_step(self.page.ruler.density.label_px(), zoom, self.page.ratio(), self.page.unit)
    }

    /// Distance between the smallest ruler ticks, in page mm.
    fn ruler_minor_step(&self, zoom: f32) -> f32 {
        let label = self.ruler_label_step(zoom);
        let px = label * zoom;
        let parts = if px / 10.0 >= 5.0 {
            10.0
        } else if px / 5.0 >= 5.0 {
            5.0
        } else {
            2.0
        };
        label / parts
    }

    fn paint_page(&self, painter: &egui::Painter, _canvas: Rect, center: (f32, f32)) {
        let (pw, ph) = self.page.size_mm();
        let v = &self.canvas.view;
        let a = v.to_screen(center, (0.0, ph));
        let b = v.to_screen(center, (pw, 0.0));
        let page_rect = Rect::from_two_pos(pos2(a.0, a.1), pos2(b.0, b.1));
        painter.rect_filled(page_rect.translate(vec2(4.0, 4.0)), 0.0, Color32::from_black_alpha(60));
        painter.rect_filled(page_rect, 0.0, Color32::WHITE);
    }

    /// The grid over the whole visible area, from its origin, so the page edge only cuts it.
    fn paint_grid(&self, painter: &egui::Painter, canvas: Rect, center: (f32, f32)) {
        let v = &self.canvas.view;
        let g = &self.page.grid;
        let (sx, sy) = self.page.grid_step_page(v.zoom);
        // Too dense to see (a fixed grid zoomed far out): leave it out.
        if sx * v.zoom < 3.0 || sy * v.zoom < 3.0 {
            return;
        }
        let (ox, oy) = self.page.grid_origin_page();
        let (lo, hi) = v.page_bounds(center, (canvas.left(), canvas.top(), canvas.right(), canvas.bottom()));
        let Some((ix0, ix1)) = page::line_range(ox, sx, lo.0, hi.0, 3000) else { return };
        let Some((iy0, iy1)) = page::line_range(oy, sy, lo.1, hi.1, 3000) else { return };
        let minor = c32(g.color);
        let major = c32(g.major_color);
        let is_major = |i: i64| g.major_every > 0 && i.rem_euclid(i64::from(g.major_every)) == 0;
        // A page line across the whole canvas (turned views: page x lines may run across).
        let across = |vertical: bool, pos: f32, stroke: Stroke| {
            let (up, at) = v.line_on_screen(center, vertical, pos);
            let pts = if up { [pos2(at, canvas.top()), pos2(at, canvas.bottom())] } else { [pos2(canvas.left(), at), pos2(canvas.right(), at)] };
            painter.line_segment(pts, stroke);
        };
        match g.style {
            GridStyle::Lines => {
                for i in ix0..=ix1 {
                    across(true, ox + i as f32 * sx, Stroke::new(g.width, if is_major(i) { major } else { minor }));
                }
                for j in iy0..=iy1 {
                    across(false, oy + j as f32 * sy, Stroke::new(g.width, if is_major(j) { major } else { minor }));
                }
            }
            GridStyle::Dots => {
                let count = (ix1 - ix0 + 1).saturating_mul(iy1 - iy0 + 1);
                if count > 40_000 {
                    return;
                }
                let r = (g.width * 0.8).max(0.6);
                for i in ix0..=ix1 {
                    for j in iy0..=iy1 {
                        let s = v.to_screen(center, (ox + i as f32 * sx, oy + j as f32 * sy));
                        let col = if is_major(i) && is_major(j) { major } else { minor };
                        painter.circle_filled(pos2(s.0, s.1), if col == major { r * 1.5 } else { r }, col);
                    }
                }
            }
        }
    }

    fn paint_guides(&self, painter: &egui::Painter, canvas: Rect, center: (f32, f32)) {
        let v = &self.canvas.view;
        let line = |vertical: bool, pos: f32, color: Color32, width: f32| {
            let (up, at) = v.line_on_screen(center, vertical, pos);
            let pts = if up { [pos2(at, canvas.top()), pos2(at, canvas.bottom())] } else { [pos2(canvas.left(), at), pos2(canvas.right(), at)] };
            painter.extend(Shape::dashed_line(&pts, Stroke::new(width, color), 6.0, 4.0));
        };
        let blue = Color32::from_rgb(40, 110, 220);
        for (i, g) in self.page.guides.iter().enumerate() {
            if let Drag::Guide { index: Some(d), .. } = self.canvas.drag
                && d == i
            {
                continue;
            }
            let w = if self.canvas.selected == Some(Sel::Guide(i)) { 2.5 } else { 1.0 };
            line(g.vertical, g.pos, blue, w);
        }
        if let Drag::Guide { vertical, pos, .. } = self.canvas.drag {
            line(vertical, pos, accent(), 1.0);
        }
        let cross = |x: f32, y: f32, color: Color32, width: f32| {
            line(true, x, color, width);
            line(false, y, color, width);
            let s = v.to_screen(center, (x, y));
            painter.circle_stroke(pos2(s.0, s.1), 4.0, Stroke::new(width.max(1.5), color));
        };
        for (i, c) in self.page.crosses.iter().enumerate() {
            if let Drag::Cross { index: Some(d), .. } = self.canvas.drag
                && d == i
            {
                continue;
            }
            let w = if self.canvas.selected == Some(Sel::Cross(i)) { 2.5 } else { 1.0 };
            cross(c.x, c.y, blue, w);
        }
        if let Drag::Cross { x, y, .. } = self.canvas.drag {
            cross(x, y, accent(), 1.0);
        }
    }

    /// Over a link: a chain beside the pointer, over everything; with Ctrl the hand pointer.
    fn paint_link_hover(&self, ui: &Ui) {
        let Some((p, ctrl)) = self.tui.link_hover else { return };
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("sp_link_hover")));
        let at = Rect::from_min_size(p + vec2(12.0, 14.0), vec2(14.0, 14.0));
        painter.circle_filled(at.center(), 10.0, Color32::from_white_alpha(235));
        painter.circle_stroke(at.center(), 10.0, Stroke::new(1.0, crate::richtext::LINK_BLUE));
        crate::icons::paint(&painter, "link", at.shrink(1.0), crate::richtext::LINK_BLUE);
        if ctrl {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn paint_cursor(&self, painter: &egui::Painter, center: (f32, f32)) {
        // With Ctrl over a link the hand shows instead of the snap cross.
        if self.tui.link_hover.is_some_and(|(_, ctrl)| ctrl) {
            return;
        }
        let Some(c) = self.canvas.cursor else { return };
        if !(self.canvas.snapped.0 || self.canvas.snapped.1) {
            return;
        }
        let s = self.canvas.view.to_screen(center, c);
        let p = pos2(s.0, s.1);
        let stroke = Stroke::new(1.5, Color32::from_rgb(220, 60, 40));
        painter.line_segment([p - vec2(7.0, 0.0), p + vec2(7.0, 0.0)], stroke);
        painter.line_segment([p - vec2(0.0, 7.0), p + vec2(0.0, 7.0)], stroke);
        painter.circle_stroke(p, 3.0, stroke);
    }

    /// Rulers along the top and left, the corner (drag for the zero point), guides from rulers.
    fn rulers(&mut self, ui: &mut Ui, full: Rect, canvas: Rect, center: (f32, f32)) {
        let top = Rect::from_min_max(pos2(canvas.left(), full.top()), pos2(canvas.right(), canvas.top()));
        let left = Rect::from_min_max(pos2(full.left(), canvas.top()), pos2(canvas.left(), canvas.bottom()));
        let corner = Rect::from_min_max(full.min, pos2(canvas.left(), canvas.top()));
        let pointer = ui.input(|i| i.pointer.latest_pos());

        // Interaction: drag a guide out of a ruler, drag the zero point out of the corner.
        let lang = self.lang;
        let top_r = ui.interact(top, ui.id().with("sp_ruler_top"), Sense::drag()).on_hover_text(tr(lang, "ruler.drag_guide"));
        let left_r = ui.interact(left, ui.id().with("sp_ruler_left"), Sense::drag()).on_hover_text(tr(lang, "ruler.drag_guide"));
        let corner_r = ui.interact(corner, ui.id().with("sp_ruler_corner"), Sense::click_and_drag()).on_hover_text(tr(lang, "ruler.zero_hint"));
        for (r, vertical) in [(&top_r, false), (&left_r, true)] {
            if r.drag_started() {
                self.canvas.drag = Drag::Guide { vertical, index: None, pos: 0.0 };
            }
            if r.dragged()
                && let Drag::Guide { index: None, .. } = self.canvas.drag
                && let Some(p) = pointer
            {
                let raw = self.canvas.view.to_page(center, (p.x, p.y));
                let (s, _) = self.snap(raw);
                self.canvas.drag = Drag::Guide { vertical, index: None, pos: if vertical { s.0 } else { s.1 } };
            }
            if r.drag_stopped() {
                let on_canvas = pointer.is_some_and(|p| canvas.contains(p));
                self.finish_guide_drag(on_canvas);
            }
        }
        if corner_r.double_clicked() {
            self.page.ruler.zero_mm = (0.0, 0.0);
        } else if corner_r.drag_started() {
            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
            self.canvas.drag = if ctrl { Drag::Zero } else { Drag::Cross { index: None, part: CrossPart::Center, x: 0.0, y: 0.0 } };
        }
        if corner_r.dragged()
            && let Drag::Cross { index: None, part, .. } = self.canvas.drag
            && let Some(p) = pointer
        {
            let raw = self.canvas.view.to_page(center, (p.x, p.y));
            let (s, _) = self.snap(raw);
            self.canvas.drag = Drag::Cross { index: None, part, x: s.0, y: s.1 };
        }
        if corner_r.drag_stopped() {
            let on_canvas = pointer.is_some_and(|p| canvas.contains(p));
            match self.canvas.drag {
                Drag::Zero => {
                    if let Some(p) = pointer
                        && on_canvas
                    {
                        let raw = self.canvas.view.to_page(center, (p.x, p.y));
                        let (s, _) = self.snap(raw);
                        self.page.ruler.zero_mm = (self.page.to_drawing(s.0), self.page.to_drawing(s.1));
                    }
                    self.canvas.drag = Drag::None;
                }
                Drag::Cross { index: None, .. } => self.finish_cross_drag(on_canvas),
                _ => self.canvas.drag = Drag::None,
            }
        }

        // Painting.
        let painter = ui.painter();
        let bg = Color32::from_rgb(246, 246, 246);
        let tick = Color32::from_gray(110);
        let text = Color32::from_gray(70);
        painter.rect_filled(top, 0.0, bg);
        painter.rect_filled(left, 0.0, bg);
        painter.rect_filled(corner, 0.0, Color32::from_rgb(232, 232, 232));
        painter.line_segment([top.left_bottom(), top.right_bottom()], Stroke::new(1.0, Color32::from_gray(180)));
        painter.line_segment([left.right_top(), left.right_bottom()], Stroke::new(1.0, Color32::from_gray(180)));
        // Corner symbol: a small crosshair.
        let cc = corner.center();
        painter.line_segment([cc - vec2(5.0, 0.0), cc + vec2(5.0, 0.0)], Stroke::new(1.0, tick));
        painter.line_segment([cc - vec2(0.0, 5.0), cc + vec2(0.0, 5.0)], Stroke::new(1.0, tick));

        let v = self.canvas.view;
        let label = self.ruler_label_step(v.zoom);
        let minor = self.ruler_minor_step(v.zoom);
        let parts = (label / minor).round().max(1.0) as i64;
        let (zx, zy) = self.page.ruler_zero_page();
        let font = FontId::proportional(9.5);
        let value = |i: i64| -> String {
            let page_mm = i as f32 * minor;
            page::trim_num(self.page.to_drawing(page_mm) / self.page.unit.mm())
        };

        // Top ruler (x).
        let lo = v.to_page(center, (top.left(), 0.0)).0;
        let hi = v.to_page(center, (top.right(), 0.0)).0;
        if let Some((a, b)) = page::line_range(zx, minor, lo, hi, 4000) {
            let top_clip = painter.with_clip_rect(top);
            for i in a..=b {
                let x = v.to_screen(center, (zx + i as f32 * minor, 0.0)).0;
                let major = i.rem_euclid(parts) == 0;
                let half = parts % 2 == 0 && i.rem_euclid(parts) == parts / 2;
                let len = if major { 12.0 } else if half { 7.0 } else { 4.0 };
                top_clip.line_segment([pos2(x, top.bottom() - len), pos2(x, top.bottom())], Stroke::new(1.0, tick));
                if major {
                    top_clip.text(pos2(x + 2.0, top.top() + 1.0), Align2::LEFT_TOP, value(i), font.clone(), text);
                }
            }
        }
        // Left ruler (y, upwards), labels turned.
        let lo = v.to_page(center, (0.0, left.bottom())).1;
        let hi = v.to_page(center, (0.0, left.top())).1;
        if let Some((a, b)) = page::line_range(zy, minor, lo, hi, 4000) {
            let left_clip = painter.with_clip_rect(left);
            for i in a..=b {
                let y = v.to_screen(center, (0.0, zy + i as f32 * minor)).1;
                let major = i.rem_euclid(parts) == 0;
                let half = parts % 2 == 0 && i.rem_euclid(parts) == parts / 2;
                let len = if major { 12.0 } else if half { 7.0 } else { 4.0 };
                left_clip.line_segment([pos2(left.right() - len, y), pos2(left.right(), y)], Stroke::new(1.0, tick));
                if major {
                    let galley = left_clip.layout_no_wrap(value(i), font.clone(), text);
                    let shape = egui::epaint::TextShape::new(pos2(left.left() + 1.0, y - 2.0), galley, text).with_angle(-std::f32::consts::FRAC_PI_2);
                    left_clip.add(shape);
                }
            }
        }
        // Pointer marks.
        if let Some(c) = self.canvas.cursor {
            let s = v.to_screen(center, c);
            let mark = Stroke::new(1.0, accent());
            if top.x_range().contains(s.0) {
                painter.line_segment([pos2(s.0, top.top()), pos2(s.0, top.bottom())], mark);
            }
            if left.y_range().contains(s.1) {
                painter.line_segment([pos2(left.left(), s.1), pos2(left.right(), s.1)], mark);
            }
        }
        // Zero point being dragged: crosshair over the canvas.
        if self.canvas.drag == Drag::Zero
            && let Some(p) = pointer
            && canvas.contains(p)
        {
            let clip = painter.with_clip_rect(canvas);
            let stroke = Stroke::new(1.0, accent());
            clip.line_segment([pos2(canvas.left(), p.y), pos2(canvas.right(), p.y)], stroke);
            clip.line_segment([pos2(p.x, canvas.top()), pos2(p.x, canvas.bottom())], stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.canvas.view = View { center: (100.0, 100.0), zoom: 4.0, turn: 0 };
        a.canvas.center = (400.0, 300.0);
        a
    }

    #[test]
    fn snaps_to_grid_within_reach() {
        let a = app();
        // Variable grid at zoom 4, normal density: 5 mm steps; reach 10 pt = 2.5 mm.
        let ((x, y), (sx, sy)) = a.snap((12.0, 23.9));
        assert!(sx && sy);
        assert!((x - 10.0).abs() < 1e-4 && (y - 25.0).abs() < 1e-4);
    }

    #[test]
    fn no_snap_when_switched_off() {
        let mut a = app();
        a.run("snap.enabled");
        let (p, f) = a.snap((12.0, 23.9));
        assert_eq!((p, f), ((12.0, 23.9), (false, false)));
    }

    #[test]
    fn snaps_to_guides() {
        let mut a = app();
        a.toggles.remove("snap.to_grid");
        a.toggles.remove("snap.to_ruler");
        a.toggles.insert("snap.to_guides".into());
        a.toggles.insert("view.guides".into());
        a.page.guides.push(page::Guide { vertical: true, pos: 50.0 });
        let ((x, y), (sx, sy)) = a.snap((51.0, 23.9));
        assert!(sx && !sy);
        assert_eq!((x, y), (50.0, 23.9));
    }

    #[test]
    fn guide_drag_adds_moves_and_removes() {
        let mut a = app();
        a.canvas.drag = Drag::Guide { vertical: false, index: None, pos: 30.0 };
        a.finish_guide_drag(true);
        assert_eq!(a.page.guides.len(), 1);
        a.canvas.drag = Drag::Guide { vertical: false, index: Some(0), pos: 40.0 };
        a.finish_guide_drag(true);
        assert_eq!(a.page.guides[0].pos, 40.0);
        a.canvas.drag = Drag::Guide { vertical: false, index: Some(0), pos: 40.0 };
        a.finish_guide_drag(false);
        assert!(a.page.guides.is_empty());
        assert_eq!(a.canvas.drag, Drag::None);
    }
}
