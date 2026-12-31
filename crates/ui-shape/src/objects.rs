//! Shapes in the drawing: the drawing tools, selecting, moving, copying, resizing, turning,
//! editing text, undo/redo, snapping to shapes, and painting them.

use egui::{Align, Color32, CursorIcon, FontId, PointerButton, Pos2, Rect, Shape as EShape, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::form::Grip;
use crate::shapes::{self, Handle, Kind, PointKind, Shape};
use crate::widgets::accent;
use crate::{ShapeApp, page, tr};

/// Pick distance for shapes and handles, in screen points.
const PICK_PX: f32 = 5.0;
const HANDLE_PX: f32 = 7.0;
/// Distance of the turning handle above the top edge, in screen points.
const ROT_PX: f32 = 22.0;

/// What the mouse is doing with shapes.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjDrag {
    /// Drawing a new shape from `a` to `b`.
    Draw { kind: Kind, a: shapes::P, b: shapes::P },
    /// Moving the selection; `orig` is the state before, `grab` where it was taken, `base` the
    /// grabbed shape's reference point (which snaps), `at` where that point is now.
    Move { grab: shapes::P, base: shapes::P, at: shapes::P, orig: Vec<Shape>, copy: bool },
    /// Changing one shape with a handle; `start` is where the handle was taken.
    Handle { id: u64, handle: Handle, orig: Vec<Shape>, start: shapes::P },
    /// Selecting with a rectangle.
    Rubber { a: shapes::P, b: shapes::P },
    /// Moving connection point `idx` of shape `id` (taken out of the shape meanwhile, so it does
    /// not snap to itself) to `at`.
    Conn { id: u64, idx: usize, orig: Vec<Shape>, at: shapes::P },
    /// Moving, sizing or turning the text block of shape `id`, from `start`, grabbed at `grab`.
    TextBlock { id: u64, orig: Vec<Shape>, mode: TbMode, start: shapes::TextFrame, grab: shapes::P },
    /// Moving edit point `idx` (Form bearbeiten); `start` are the points when it was taken.
    EditPt { idx: usize, orig: Vec<Shape>, start: Vec<shapes::P> },
    /// Drawing a connector from `a` to `b`.
    /// `pipe`: pulled out of this pipe with its yellow handle.
    Link { a: shapes::P, b: shapes::P, pipe: Option<u64> },
    /// Dragging control handle `idx` of shape `id`.
    Control { id: u64, idx: usize, orig: Vec<Shape> },
    /// Dragging yellow handle `grip` of the form of shape `id`.
    Grip { id: u64, grip: Grip, orig: Vec<Shape> },
}

impl ObjDrag {
    /// The shapes as they were when the drag began.
    pub(crate) fn orig(&self) -> Option<&[Shape]> {
        match self {
            ObjDrag::Move { orig, .. } | ObjDrag::Handle { orig, .. } | ObjDrag::Conn { orig, .. } | ObjDrag::TextBlock { orig, .. } | ObjDrag::EditPt { orig, .. } | ObjDrag::Control { orig, .. } | ObjDrag::Grip { orig, .. } => Some(orig),
            ObjDrag::Draw { .. } | ObjDrag::Rubber { .. } | ObjDrag::Link { .. } => None,
        }
    }
}

/// What a drag with the text block tool does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TbMode {
    Move,
    /// A handle: −1, 0 or 1 across and up.
    Size(i8, i8),
    Turn,
}

/// A yellow diamond: something to drag.
fn yellow(painter: &egui::Painter, c: Pos2) {
    let r = HANDLE_PX - 1.0;
    let pts = vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)];
    painter.add(egui::Shape::convex_polygon(pts, Color32::from_rgb(255, 214, 0), Stroke::new(1.0, Color32::from_rgb(120, 90, 0))));
}

fn p64(p: (f32, f32)) -> shapes::P {
    (f64::from(p.0), f64::from(p.1))
}

fn p32(p: shapes::P) -> (f32, f32) {
    (p.0 as f32, p.1 as f32)
}

/// The text id for a kind of snap point.
pub fn kind_text(k: PointKind) -> &'static str {
    match k {
        PointKind::End => "snapk.end",
        PointKind::Mid => "snapk.mid",
        PointKind::Center => "snapk.center",
        PointKind::Intersection => "snapk.cross",
        PointKind::Conn => "snapk.conn",
        PointKind::Edge => "snapk.edge",
        PointKind::BoxCorner | PointKind::BoxSide => "snapk.box",
        PointKind::Handle => "snapk.handle",
        PointKind::Extension => "snapk.ext",
        PointKind::Tangent => "snapk.tangent",
    }
}

/// Whether page point `p` lies inside the frame of `s` (its box, turned with it; a line's ends
/// count with a little room).
/// Colour of the picked connection point.
pub(crate) fn conn_red() -> Color32 {
    Color32::from_rgb(220, 30, 30)
}

pub(crate) fn in_frame(s: &Shape, p: shapes::P) -> bool {
    let l = s.to_local(p);
    let room = 1.0;
    l.0.abs() <= s.w / 2.0 + room && l.1.abs() <= s.h / 2.0 + room
}

/// The text block after a drag from `grab` to `at`: moved, sized from the opposite side, or turned
/// (Shift: in steps of 15°).
pub(crate) fn tb_dragged(start: &shapes::TextFrame, mode: TbMode, grab: shapes::P, at: shapes::P, shift: Option<f64>) -> shapes::TextFrame {
    let mut f = *start;
    match mode {
        TbMode::Move => f.c = (start.c.0 + at.0 - grab.0, start.c.1 + at.1 - grab.1),
        TbMode::Size(hx, hy) => {
            let l = start.to_local(at);
            let (mut cx, mut cy) = (0.0, 0.0);
            if hx != 0 {
                let opp = -f64::from(hx) * start.w / 2.0;
                f.w = (l.0 - opp).abs();
                cx = (l.0 + opp) / 2.0;
            }
            if hy != 0 {
                let opp = -f64::from(hy) * start.h / 2.0;
                f.h = (l.1 - opp).abs();
                cy = (l.1 + opp) / 2.0;
            }
            f.c = start.to_page((cx, cy));
        }
        TbMode::Turn => {
            let d = (at.0 - start.c.0, at.1 - start.c.1);
            if d.0.hypot(d.1) > 1e-9 {
                let a = d.1.atan2(d.0).to_degrees() - 90.0;
                let step = shift.filter(|s| *s > 0.0).unwrap_or(1.0);
                f.angle = shapes::norm_angle((a / step).round() * step);
            }
        }
    }
    f
}

impl ShapeApp {
    pub(crate) fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Remember the shapes as they are before a change (for undo).
    pub(crate) fn remember(&mut self) {
        self.forget_page_transfer();
        let now = self.closed_shapes();
        self.history.push(now);
    }

    /// Remember shapes taken earlier (while the groups were open as now) for undo.
    pub(crate) fn remember_these(&mut self, shapes: Vec<Shape>) {
        self.forget_page_transfer();
        let closed = self.closed_form(shapes);
        self.history.push(closed);
    }

    pub(crate) fn undo(&mut self) {
        // Right after Verschieben/Kopieren nach …, undo takes the page transfer back.
        if self.undo_page_transfer() {
            return;
        }
        self.close_all_groups();
        if let Some(s) = self.history.undo(self.shapes.clone()) {
            self.shapes = s;
            self.tsheet.fresh = true;
            self.keep_selection_valid();
        }
    }

    pub(crate) fn redo(&mut self) {
        if self.redo_page_transfer() {
            return;
        }
        self.close_all_groups();
        if let Some(s) = self.history.redo(self.shapes.clone()) {
            self.shapes = s;
            self.tsheet.fresh = true;
            self.keep_selection_valid();
        }
    }

    pub(crate) fn keep_selection_valid(&mut self) {
        let ids: Vec<u64> = self.shapes.iter().map(|s| s.id).collect();
        self.sel.retain(|id| ids.contains(id));
    }

    /// Choose a drawing tool (`None` = pointer).
    pub(crate) fn set_draw_tool(&mut self, kind: Option<Kind>) {
        // Ending a tool also takes its hint out of the status bar.
        let was = self.draw_tool.is_some() || self.link_tool || self.conn_tool || self.tb_tool || self.pts_tool || self.opsui.tool.is_some();
        if was && kind.is_none() {
            self.status = None;
        }
        self.end_cline_tool();
        self.dims.tool = None;
        self.cad.tool = None;
        self.cad.first = None;
        self.draw_tool = kind;
        self.link_tool = false;
        self.link_hop = false;
        self.link_iface = false;
        self.conn_tool = false;
        self.tb_tool = false;
        self.pts_tool = false;
        self.pt_sel = None;
        self.pt_member = None;
        self.pt_menu = None;
        self.conn_sel = None;
        self.obj_drag = None;
        self.click_pts.clear();
        self.opsui.tool = None;
        match kind {
            Some(Kind::Poly) => self.set_status(self.t("draw.poly_hint")),
            Some(Kind::Arc) => self.set_status(self.t("draw.arc_hint")),
            _ => {}
        }
    }

    /// End the polyline being clicked (`closed`: a polygon); an arc needs its three points.
    pub(crate) fn finish_click_tool(&mut self, closed: bool) {
        let pts = std::mem::take(&mut self.click_pts);
        match self.draw_tool {
            Some(Kind::Poly) if pts.len() >= 2 => {
                let closed = closed && pts.len() >= 3;
                self.add_shape(Shape::poly(0, &pts, closed), false);
            }
            Some(Kind::Arc) if pts.len() == 3 => self.add_shape(Shape::arc(0, pts[0], pts[2], pts[1]), false),
            _ => {}
        }
    }

    /// A click with the polyline or arc tool at page point `c`.
    fn click_tool(&mut self, kind: Kind, c: shapes::P, double: bool) {
        let reach = f64::from(self.snap_px / self.canvas.view.zoom.max(page::ZOOM_MIN));
        if kind == Kind::Poly {
            if double {
                // The first click of the double click put the point already.
                self.finish_click_tool(false);
                return;
            }
            if self.click_pts.len() >= 3 && self.click_pts.first().is_some_and(|f| (f.0 - c.0).hypot(f.1 - c.1) <= reach) {
                self.finish_click_tool(true);
                return;
            }
            if self.click_pts.last().is_some_and(|l| (l.0 - c.0).hypot(l.1 - c.1) < 1e-6) {
                return;
            }
            self.click_pts.push(c);
        } else {
            if self.click_pts.last().is_some_and(|l| (l.0 - c.0).hypot(l.1 - c.1) < 1e-6) {
                return;
            }
            self.click_pts.push(c);
            if self.click_pts.len() == 3 {
                self.finish_click_tool(false);
            }
        }
    }

    pub(crate) fn delete_selected_shapes(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        let ok = self.deletable();
        if ok.is_empty() {
            return;
        }
        self.remember();
        let sel = std::mem::take(&mut self.sel);
        self.shapes.retain(|s| !(sel.contains(&s.id) && ok.contains(&s.id)));
        self.sel = sel.into_iter().filter(|id| !ok.contains(id)).collect();
    }

    pub(crate) fn select_all_shapes(&mut self) {
        // Not the frame: it is selected by clicking its band.
        self.sel = self.shapes.iter().filter(|s| self.pickable(s) && s.frame.is_none()).map(|s| s.id).collect();
    }

    /// Move the selection by `d` page mm (arrow keys).
    pub(crate) fn nudge(&mut self, d: shapes::P) {
        if self.sel.is_empty() {
            return;
        }
        self.remember();
        for s in &mut self.shapes {
            if self.sel.contains(&s.id) {
                s.shift(d);
            }
        }
    }

    /// The single selected shape.
    pub(crate) fn selected_shape(&self) -> Option<&Shape> {
        match self.sel.as_slice() {
            [id] => self.shapes.iter().find(|s| s.id == *id),
            _ => None,
        }
    }

    /// Shapes left out of snapping while they are moved or changed.
    pub(crate) fn snap_exclude(&self) -> Vec<u64> {
        match &self.obj_drag {
            Some(ObjDrag::Move { .. }) => {
                // What hangs on the moved shapes moves along: no snapping to it either.
                let mut v = self.sel.clone();
                v.extend(crate::glue::followers(&self.shapes, &self.sel));
                v
            }
            Some(ObjDrag::Handle { id, .. } | ObjDrag::Grip { id, .. }) => vec![*id],
            Some(ObjDrag::EditPt { .. }) => self.sel.clone(),
            _ => Vec::new(),
        }
    }

    /// The best shape snap point near `raw` within `reach` mm: corners/ends (snap.to_vertices),
    /// middles and centres (snap.to_geometry), crossings (snap.to_intersections), box corners,
    /// handles and the points of shape extensions. Edges: [`ShapeApp::snap_along`].
    pub(crate) fn snap_to_shapes(&self, raw: (f32, f32), reach: f32, exclude: &[u64]) -> Option<((f32, f32), PointKind)> {
        // Dimensions are measured between points of shapes: these always count then.
        let dim = self.dims.tool.is_some();
        let ends = dim || self.toggles.contains("snap.to_vertices");
        let geo = dim || self.toggles.contains("snap.to_geometry");
        let cross = self.toggles.contains("snap.to_intersections");
        let conn = self.toggles.contains("snap.to_connection_points");
        let r = p64(raw);
        let reach = f64::from(reach);
        let near: Vec<&Shape> = self
            .shapes
            .iter()
            .filter(|s| s.dim.is_none() && !exclude.contains(&s.id) && self.page.layers.snaps(&s.layers) && self.page.layers.visible(&s.layers))
            .filter(|s| {
                let (x0, y0, x1, y1) = s.bounds();
                r.0 >= x0 - reach && r.0 <= x1 + reach && r.1 >= y0 - reach && r.1 <= y1 + reach
            })
            .collect();
        let mut best: Option<(shapes::P, PointKind, f64)> = None;
        let mut offer = |p: shapes::P, k: PointKind| {
            let d = (p.0 - r.0).hypot(p.1 - r.1);
            if d <= reach && best.is_none_or(|b| d < b.2) {
                best = Some((p, k, d));
            }
        };
        for s in &near {
            for (p, k) in s.snap_points() {
                let on = match k {
                    PointKind::End => ends,
                    PointKind::Mid | PointKind::Center => geo,
                    PointKind::Intersection => cross,
                    _ => conn,
                };
                if on {
                    offer(p, k);
                }
            }
            if conn {
                for p in s.conn_points() {
                    offer(p, PointKind::Conn);
                }
            }
        }
        if cross {
            for (i, a) in near.iter().enumerate() {
                for b in near.iter().skip(i + 1) {
                    for p in shapes::crossings(a, b) {
                        offer(p, PointKind::Intersection);
                    }
                }
            }
        }
        self.offer_more_points(r, reach, exclude, &mut offer);
        best.map(|(p, k, _)| (p32(p), k))
    }

    /// The own connection point (shape id, index) under screen position `p`.
    fn conn_at(&self, center: (f32, f32), p: Pos2) -> Option<(u64, usize)> {
        let reach = HANDLE_PX + 1.0;
        self.shapes.iter().rev().filter(|s| self.sel == [s.id]).find_map(|s| {
            s.own_conn_points().into_iter().position(|q| {
                let sp = self.canvas.view.to_screen(center, p32(q));
                (sp.0 - p.x).abs() <= reach && (sp.1 - p.y).abs() <= reach
            }).map(|i| (s.id, i))
        })
    }

    /// Add a connection point to shape `id` at page point `at`.
    pub(crate) fn add_conn_point(&mut self, id: u64, at: shapes::P) {
        self.remember();
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            let mut pts = s.own_conn_points();
            pts.push(at);
            s.set_conn_page(&pts);
            self.conn_sel = Some((id, pts.len() - 1));
            self.sel = vec![id];
        }
    }

    /// Delete the picked connection point.
    pub(crate) fn delete_conn_point(&mut self) {
        let Some((id, idx)) = self.conn_sel.take() else { return };
        let Some(pos) = self.shapes.iter().position(|s| s.id == id) else { return };
        let mut pts = self.shapes[pos].own_conn_points();
        if idx >= pts.len() {
            return;
        }
        self.remember();
        pts.remove(idx);
        self.shapes[pos].set_conn_page(&pts);
        // Connectors on later points keep them; those on this one come loose.
        crate::glue::point_removed(&mut self.shapes, id, idx);
    }

    /// The text block of the selected shape with the text block tool: a green frame with handles
    /// and a turn handle, on top of everything.
    pub(crate) fn paint_text_block(&self, painter: &egui::Painter, center: (f32, f32)) {
        if !self.tb_tool {
            return;
        }
        let Some(s) = self.selected_shape() else { return };
        let v = self.canvas.view;
        let to = |p: shapes::P| {
            let q = v.to_screen(center, p32(p));
            pos2(q.0, q.1)
        };
        let green = Color32::from_rgb(20, 150, 70);
        let f = s.text_frame();
        let flat = f.h <= 1e-9;
        let hh = if flat { f64::from(6.0 / v.zoom) } else { f.h / 2.0 };
        let corners: Vec<Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, y)| to(f.to_page((x * f.w / 2.0, y * hh)))).collect();
        painter.add(EShape::convex_polygon(corners.clone(), green.gamma_multiply(0.10), Stroke::NONE));
        for i in 0..4 {
            painter.extend(EShape::dashed_line(&[corners[i], corners[(i + 1) % 4]], Stroke::new(1.6, green), 6.0, 3.0));
        }
        if s.text.trim().is_empty() {
            painter.text(to(f.c), egui::Align2::CENTER_CENTER, self.t("tb.empty"), egui::FontId::proportional(11.0), green);
        }
        let (hs, turn) = self.tb_handles(center, s);
        for (q, _, hy) in hs {
            if flat && hy != 0 {
                continue;
            }
            painter.rect(Rect::from_center_size(q, vec2(8.0, 8.0)), 1.0, green, Stroke::new(1.2, Color32::WHITE), StrokeKind::Middle);
        }
        let top = to(f.to_page((0.0, if flat { 0.0 } else { f.h / 2.0 })));
        painter.line_segment([top, turn], Stroke::new(1.2, green));
        painter.circle(turn, 5.0, green, Stroke::new(1.2, Color32::WHITE));
    }

    /// Switch the text block tool on or off.
    pub(crate) fn set_tb_tool(&mut self, on: bool) {
        self.set_draw_tool(None);
        self.tb_tool = on;
        if on {
            self.set_status(self.t("tb.hint"));
        }
    }

    /// Screen points of the text block frame: corners and side middles (with their handle), and
    /// the turn handle above the top side.
    fn tb_handles(&self, center: (f32, f32), s: &Shape) -> (Vec<(Pos2, i8, i8)>, Pos2) {
        let f = s.text_frame();
        let to = |l: shapes::P| {
            let q = self.canvas.view.to_screen(center, p32(f.to_page(l)));
            pos2(q.0, q.1)
        };
        let mut v = Vec::new();
        for hy in [-1i8, 0, 1] {
            for hx in [-1i8, 0, 1] {
                if hx != 0 || hy != 0 {
                    v.push((to((f64::from(hx) * f.w / 2.0, f64::from(hy) * f.h / 2.0)), hx, hy));
                }
            }
        }
        let top = to((0.0, f.h / 2.0));
        let mid = to((0.0, 0.0));
        let up = top - mid;
        let dir = if up.length() > 1.0 { up.normalized() } else {
            let a = (f.angle as f32).to_radians();
            vec2(-a.sin(), -a.cos())
        };
        (v, top + dir * 22.0)
    }

    /// What a press at screen position `p` grabs of the text block of `s`.
    fn tb_grab(&self, center: (f32, f32), s: &Shape, p: Pos2) -> Option<TbMode> {
        let (hs, turn) = self.tb_handles(center, s);
        if (turn - p).length() <= HANDLE_PX + 1.0 {
            return Some(TbMode::Turn);
        }
        let f = s.text_frame();
        let flat = f.h <= 1e-9;
        if let Some((_, hx, hy)) = hs.into_iter().find(|(q, hx, hy)| (*q - p).length() <= HANDLE_PX + 1.0 && !(flat && *hy != 0 && *hx == 0)) {
            return Some(TbMode::Size(hx, if flat { 0 } else { hy }));
        }
        let pp = self.canvas.view.to_page(center, (p.x, p.y));
        let l = f.to_local(p64(pp));
        let reach = f64::from(HANDLE_PX / self.canvas.view.zoom);
        (l.0.abs() <= f.w / 2.0 + reach && l.1.abs() <= f.h / 2.0 + reach).then_some(TbMode::Move)
    }

    /// Switch the connection point tool on or off.
    pub(crate) fn set_conn_tool(&mut self, on: bool) {
        self.set_draw_tool(None);
        self.conn_tool = on;
        if on {
            self.set_status(self.t("conn.hint"));
        }
    }

    /// The topmost shape under page point `p`.
    /// All shapes under page point `p`, the topmost first.
    pub(crate) fn shapes_at(&self, p: shapes::P) -> Vec<u64> {
        let tol = f64::from(PICK_PX / self.canvas.view.zoom.max(page::ZOOM_MIN));
        self.shapes.iter().rev().filter(|s| s.hit(p, tol)).map(|s| s.id).collect()
    }

    /// The link under screen point `p` and its shape: a linked word (also of text along an
    /// outline, wherever it runs), else the first link of the topmost shape with links whose box
    /// holds the point (its own links first, then those on its words).
    pub(crate) fn link_under(&self, painter: &egui::Painter, center: (f32, f32), p: Pos2) -> Option<(u64, crate::rich::Hyperlink)> {
        let v = self.canvas.view;
        let to = |q: shapes::P| {
            let s = v.to_screen(center, p32(q));
            pos2(s.0, s.1)
        };
        let raw = p64(v.to_page(center, (p.x, p.y)));
        let tol = f64::from(PICK_PX / v.zoom.max(page::ZOOM_MIN));
        for s in self.shapes.iter().rev() {
            let parts: Vec<Shape> = std::iter::once(s.clone()).chain(if s.kind == Kind::Group { s.leaves() } else { Vec::new() }).collect();
            for part in &parts {
                if let Some((_, l)) = crate::richtext::word_links(painter, part, &to, v.zoom, &self.fonts).into_iter().find(|(q, _)| crate::richtext::inside_quad(q, p)) {
                    return Some((s.id, l));
                }
            }
            let (x0, y0, x1, y1) = s.bounds();
            let in_box = raw.0 >= x0 - tol && raw.0 <= x1 + tol && raw.1 >= y0 - tol && raw.1 <= y1 + tol;
            if !in_box && !s.hit(raw, tol) {
                continue;
            }
            if let Some(l) = self.shape_links(s.id).into_iter().next() {
                return Some((s.id, l));
            }
        }
        None
    }

    /// How far from a shape (mm) a click still hits it.
    pub(crate) fn pick_tol(&self) -> f64 {
        f64::from(PICK_PX / self.canvas.view.zoom.max(page::ZOOM_MIN))
    }

    pub(crate) fn shape_at(&self, p: shapes::P) -> Option<u64> {
        let tol = self.pick_tol();
        self.shapes.iter().rev().find(|s| self.pickable(s) && s.hit(p, tol)).map(|s| s.id)
    }

    /// The handle of the single selected shape under screen position `p`.
    /// The control handle (Steuergriff) of the selected shape under screen point `p`.
    fn control_at(&self, center: (f32, f32), p: Pos2) -> Option<(u64, usize)> {
        let s = self.selected_shape().filter(|s| !s.controls.is_empty() && !s.hidden)?;
        (0..s.controls.len()).find_map(|i| {
            let q = s.control_page(i)?;
            let sp = self.canvas.view.to_screen(center, p32(q));
            ((sp.0 - p.x).abs() <= HANDLE_PX + 1.0 && (sp.1 - p.y).abs() <= HANDLE_PX + 1.0).then_some((s.id, i))
        })
    }

    /// The yellow handle of the form of the selected shape under screen point `p`.
    fn grip_at(&self, center: (f32, f32), p: Pos2) -> Option<(u64, Grip, shapes::P)> {
        let s = self.selected_shape().filter(|s| !s.hidden && !self.viewing())?;
        s.grips().into_iter().find_map(|(g, q)| {
            let sp = self.canvas.view.to_screen(center, p32(q));
            ((sp.0 - p.x).abs() <= HANDLE_PX + 1.0 && (sp.1 - p.y).abs() <= HANDLE_PX + 1.0).then_some((s.id, g, q))
        })
    }

    fn handle_at(&self, center: (f32, f32), p: Pos2) -> Option<(u64, Handle)> {
        let s = self.selected_shape().filter(|s| s.behavior.handles)?;
        let rot_mm = f64::from(ROT_PX / self.canvas.view.zoom.max(page::ZOOM_MIN));
        s.handles(rot_mm).into_iter().find_map(|(h, q)| {
            let sp = self.canvas.view.to_screen(center, p32(q));
            ((sp.0 - p.x).abs() <= HANDLE_PX && (sp.1 - p.y).abs() <= HANDLE_PX).then_some((s.id, h))
        })
    }

    /// Mouse work with shapes. Returns true when it took the pointer (so guides do not).
    pub(crate) fn object_input(&mut self, ui: &mut Ui, resp: &egui::Response, center: (f32, f32), pointer: Option<Pos2>, over_line: bool) -> bool {
        if self.canvas.tool.is_some() || self.text_edit.is_some() && resp.clicked() && self.finish_text_edit() {
            return false;
        }
        let mods = ui.input(|i| i.modifiers);
        let raw = pointer.map(|p| p64(self.canvas.view.to_page(center, (p.x, p.y))));
        // A drag is only recognised after the pointer has moved a few points: what it starts
        // from is where the button went down.
        let press = ui.input(|i| i.pointer.press_origin());
        let press_raw = press.map(|p| self.canvas.view.to_page(center, (p.x, p.y)));
        let cursor = self.canvas.cursor.map(p64);
        let ctx = ui.ctx().clone();

        if self.cmd_input(&ctx, resp) {
            return true;
        }
        if self.cad_input(&ctx, resp, raw) {
            return true;
        }
        if self.dim_input(&ctx, resp) {
            return true;
        }

        // Reihe: the dialog waits for a click on the centre or the path.
        if self.array.as_ref().is_some_and(|a| a.pick.is_some()) {
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
            if resp.clicked()
                && let Some(r) = raw
            {
                self.array_pick(r, cursor.unwrap_or(r));
            }
            return resp.hovered();
        }

        // A link under the pointer (a linked word, also of text along an outline outside the
        // shape, else the shape's first link).
        let free = self.draw_tool.is_none() && self.obj_drag.is_none() && self.text_edit.is_none() && resp.hovered();
        let link = if free { pointer.and_then(|p| self.link_under(ui.painter(), center, p)) } else { None };
        // The name of the shape under the pointer (and its links) as tooltip, at the pointer.
        // Over a control handle: a hand and its tip.
        let over_control = if free { pointer.and_then(|p| self.control_at(center, p)) } else { None };
        if let Some((id, i)) = over_control {
            ctx.set_cursor_icon(CursorIcon::Grab);
            let tip = self.shapes.iter().find(|s| s.id == id).and_then(|s| s.controls.get(i)).map(|c| if c.tip.trim().is_empty() { c.name.clone() } else { c.tip.clone() });
            if let Some(t) = tip {
                resp.clone().on_hover_text_at_pointer(t);
            }
        }
        let over_grip = if free && over_control.is_none() { pointer.and_then(|p| self.grip_at(center, p)) } else { None };
        if let Some((_, g, _)) = over_grip {
            ctx.set_cursor_icon(CursorIcon::Grab);
            resp.clone().on_hover_text_at_pointer(self.t(g.text_id()));
        }
        let tip = link.as_ref().map(|(id, _)| *id).or_else(|| if free && over_control.is_none() && over_grip.is_none() { raw.and_then(|p| self.shape_at(p)) } else { None });
        if let Some(id) = tip
            && let Some(s) = self.shapes.iter().find(|s| s.id == id)
        {
            let name = if s.special.help.trim().is_empty() { self.shape_name(s) } else { format!("{}\n{}", self.shape_name(s), s.special.help.trim()) };
            let links = self.shape_links(id);
            if links.is_empty() {
                resp.clone().on_hover_text_at_pointer(name);
            } else {
                let lang = self.lang;
                resp.clone().on_hover_ui_at_pointer(|ui| {
                    ui.label(name);
                    for l in &links {
                        ui.label(egui::RichText::new(format!("🔗 {}", l.label())).color(crate::richtext::LINK_BLUE));
                        let to = if l.address.trim().is_empty() { l.page.clone() } else { l.address.clone() };
                        if to != l.label() {
                            ui.label(egui::RichText::new(to).small().weak());
                        }
                    }
                    ui.label(egui::RichText::new(tr(lang, "hl.ctrl_click")).small().weak());
                });
            }
        }
        // Over a link: a chain beside the pointer, with Ctrl a hand (both painted at the end of
        // the frame, over everything); Ctrl+click opens it.
        self.tui.link_hover = None;
        if let (Some((_, l)), Some(p)) = (link, pointer) {
            let ctrl = mods.command || mods.ctrl;
            self.tui.link_hover = Some((p, ctrl));
            if ctrl && (resp.clicked() || ui.input(|i| i.pointer.primary_clicked())) {
                self.follow_link(&l);
                return true;
            }
        }

        // Eyedropper and Format Painter take the clicks while they are on.
        if self.fmt.pipette.is_some() || self.fmt.painter.is_some() {
            let hit = raw.and_then(|p| self.shape_at(p));
            return self.format_tools_input(ui, resp, hit);
        }

        // Rotate, freehand, pencil and stamp tools.
        if self.opsui.tool.is_some() {
            return self.op_tool_input(&ctx, resp, raw, press_raw.map(p64), mods);
        }

        // A shape being drawn, moved, changed or a selection rectangle.
        if let Some(d) = self.obj_drag.clone() {
            match d {
                ObjDrag::Draw { kind, a, .. } => {
                    if let Some(c) = cursor {
                        let b = match kind {
                            _ if mods.shift => constrain(kind, a, c),
                            Kind::Line => self.keep_direction(a, c),
                            _ => c,
                        };
                        self.obj_drag = Some(ObjDrag::Draw { kind, a, b });
                    }
                }
                ObjDrag::Move { grab, base, ref orig, .. } => {
                    // Ctrl held when the shapes are let go makes a copy (as in Visio).
                    let copy = mods.command || mods.ctrl;
                    if let Some(r) = raw {
                        // The reference point follows the pointer and snaps; the shapes follow it.
                        let moved = (base.0 + r.0 - grab.0, base.1 + r.1 - grab.1);
                        let raw_delta = (r.0 - grab.0, r.1 - grab.1);
                        // A connection point of the moved shapes landing on one of another shape
                        // snaps on (and sticks there when dropped); otherwise the reference point snaps.
                        // `free`: it landed on a point of a shape, which goes before Ortho and Polar.
                        let (delta, free) = match self.snap_on_delta(orig, &self.sel, raw_delta, self.snap_reach()) {
                            Some((d, on_shape)) => (d, on_shape),
                            None => {
                                let (sp, _, kind, rays) = self.snap_all(p32(moved), &self.snap_exclude());
                                self.canvas.snap_rays = rays;
                                let at = p64(sp);
                                ((at.0 - base.0, at.1 - base.1), kind.is_some_and(PointKind::is_point))
                            }
                        };
                        // Shift: only across or only up, as the pointer went most.
                        let delta = if mods.shift {
                            if raw_delta.0.abs() >= raw_delta.1.abs() { (delta.0, 0.0) } else { (0.0, delta.1) }
                        } else {
                            match self.direction_step() {
                                Some(step) if !free => in_steps(delta, raw_delta, step),
                                _ => delta,
                            }
                        };
                        let at = (base.0 + delta.0, base.1 + delta.1);
                        // Only the moved shapes change here; what is glued to them follows after the frame.
                        let mut now = self.shapes.clone();
                        for s in &mut now {
                            if self.sel.contains(&s.id)
                                && let Some(o) = orig.iter().find(|o| o.id == s.id)
                            {
                                *s = o.clone();
                                s.shift(delta);
                            }
                        }
                        self.shapes = now;
                        self.obj_drag = Some(ObjDrag::Move { grab, base, at, orig: orig.clone(), copy });
                    }
                }
                ObjDrag::Handle { id, handle, ref orig, start } => {
                    if let (Some(c), Some(r), Some(o)) = (cursor, raw, orig.iter().find(|s| s.id == id)) {
                        let mut s = o.clone();
                        match handle {
                            Handle::Size(x, y) if self.crop.as_ref().is_some_and(|(id, _)| *id == s.id) => s.crop_to(x, y, c),
                            // Pictures keep their proportions at the corners (Shift: freely).
                            Handle::Size(x, y) => s.resize(x, y, c, mods.shift != s.image.is_some()),
                            Handle::LineEnd(e) if o.link.is_some() => self.drag_link_end(&mut s, e, c),
                            Handle::Bend => self.bend_link(&mut s, c),
                            Handle::Piece(k) => crate::glue::move_piece(&mut s, usize::from(k), c),
                            Handle::Corner(k) => crate::glue::move_corner(&mut s, usize::from(k), c, mods.command || mods.ctrl),
                            Handle::LineEnd(e) => {
                                // From the end that stays.
                                let (a, b) = o.ends();
                                let from = if e == 0 { b } else { a };
                                let to = if mods.shift { constrain(Kind::Line, from, c) } else { self.keep_direction(from, c) };
                                s.move_end(e, to);
                            }
                            Handle::Rotate => {
                                // Turn around the reference point by as much as the pointer turned
                                // around it since the handle was taken.
                                let c = o.ref_point();
                                let a0 = (start.1 - c.1).atan2(start.0 - c.0);
                                let a1 = (r.1 - c.1).atan2(r.0 - c.0);
                                let mut ang = o.angle + (a1 - a0).to_degrees();
                                if mods.shift {
                                    let step = f64::from(self.rot_step.max(0.5));
                                    ang = (ang / step).round() * step;
                                }
                                s.turn_about_ref(ang);
                            }
                        }
                        if let Some(x) = self.shapes.iter_mut().find(|x| x.id == id) {
                            *x = s;
                        }
                    }
                }
                ObjDrag::Rubber { a, .. } => {
                    if let Some(r) = raw {
                        self.obj_drag = Some(ObjDrag::Rubber { a, b: r });
                    }
                }
                ObjDrag::Link { a, pipe, .. } => {
                    if let Some(c) = cursor {
                        self.obj_drag = Some(ObjDrag::Link { a, b: c, pipe });
                    }
                }
                ObjDrag::Conn { id, idx, orig, .. } => {
                    if let Some(c) = cursor {
                        self.obj_drag = Some(ObjDrag::Conn { id, idx, orig, at: c });
                    }
                }
                ObjDrag::Control { id, idx, orig } => {
                    // Snapped like any point; with Alt where the pointer is.
                    let at = if mods.alt { raw } else { cursor.or(raw) };
                    if let Some(p) = at
                        && let Some(s) = self.shapes.iter_mut().find(|s| s.id == id)
                    {
                        s.drag_control(idx, p);
                    }
                    self.obj_drag = Some(ObjDrag::Control { id, idx, orig });
                }
                ObjDrag::Grip { id, grip, orig } => {
                    let at = if mods.alt { raw } else { cursor.or(raw) };
                    // A wall like a line: Ortho and Polar hold its direction, Shift 45° steps.
                    let from = orig.iter().find(|s| s.id == id).and_then(|s| s.wall_other_end(grip));
                    let at = match (from, at) {
                        (Some(f), Some(p)) if mods.shift => Some(constrain(Kind::Line, f, p)),
                        (Some(f), Some(p)) => Some(self.keep_direction(f, p)),
                        _ => at,
                    };
                    if let Some(p) = at
                        && let Some(s) = self.shapes.iter_mut().find(|s| s.id == id)
                    {
                        s.drag_grip(grip, p);
                    }
                    self.obj_drag = Some(ObjDrag::Grip { id, grip, orig });
                }
                ObjDrag::EditPt { idx, ref start, .. } => {
                    if let Some(c) = cursor {
                        let at = self.pt_constrain(start, idx, c, mods.shift);
                        let mut pts = start.clone();
                        if let Some(q) = pts.get_mut(idx) {
                            *q = at;
                            self.set_target_points(&pts);
                        }
                    }
                }
                ObjDrag::TextBlock { id, mode, start, grab, .. } => {
                    if let Some(c) = cursor {
                        let shift = ctx.input(|i| i.modifiers.shift);
                        let f = tb_dragged(&start, mode, grab, c, shift.then_some(f64::from(self.rot_step)));
                        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                            s.set_text_frame(&f);
                        }
                    }
                }
            }
            // Copying shows a plus at the pointer.
            ctx.set_cursor_icon(if matches!(self.obj_drag, Some(ObjDrag::Move { copy: true, .. })) { CursorIcon::Copy } else { CursorIcon::Grabbing });
            if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                // Shapes dropped on an own stencil become a master there; they stay on the page.
                let zone = ui.input(|i| i.pointer.latest_pos()).and_then(|p| self.stencil_zone_at(p));
                if let (Some(z), Some(ObjDrag::Move { orig, .. })) = (zone, self.obj_drag.clone()) {
                    self.obj_drag = None;
                    let picked: Vec<Shape> = orig.iter().filter(|s| self.sel.contains(&s.id)).cloned().collect();
                    self.shapes = orig;
                    self.shapes_to_stencil(z, &picked);
                } else {
                    self.finish_obj_drag(mods.shift || mods.ctrl || mods.command);
                }
            }
            return true;
        }

        // Form bearbeiten: the points of the selected shape (or group member).
        if self.pts_tool {
            return self.pts_tool_input(&ctx, resp, center, press, pointer, raw);
        }

        // Connection point tool: a click on a shape adds a point there, a point can be picked,
        // dragged and deleted (Del).
        if self.conn_tool {
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
            if resp.drag_started_by(PointerButton::Primary)
                && let Some((id, idx)) = press.and_then(|p| self.conn_at(center, p))
            {
                let orig = self.shapes.clone();
                if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                    let mut pts = s.own_conn_points();
                    if idx < pts.len() {
                        let at = pts.remove(idx);
                        s.set_conn_page(&pts);
                        self.conn_sel = Some((id, idx));
                        self.fmt.conn_show = true;
                        self.sel = vec![id];
                        self.obj_drag = Some(ObjDrag::Conn { id, idx, orig, at });
                    }
                }
            } else if resp.clicked() {
                if let Some(hit) = pointer.and_then(|p| self.conn_at(center, p)) {
                    self.conn_sel = Some(hit);
                    self.fmt.conn_show = true;
                    self.sel = vec![hit.0];
                } else if let (Some(r), Some(c)) = (raw, cursor) {
                    // A point is only set on the shape that is selected; a click on another shape selects it.
                    let active = self.selected_shape().map(|s| s.id);
                    match self.shape_at(r) {
                        Some(id) if Some(id) == active => self.add_conn_point(id, c),
                        Some(id) => {
                            self.sel = vec![id];
                            self.conn_sel = None;
                        }
                        // Anywhere inside the selected shape's frame (also between a group's members).
                        None => match self.selected_shape().filter(|s| in_frame(s, r)).map(|s| s.id) {
                            Some(id) => self.add_conn_point(id, c),
                            None => {
                                self.conn_sel = None;
                                self.sel.clear();
                            }
                        },
                    }
                }
            }
            return resp.hovered();
        }
        // Any other click on the page lets go of a point picked in the list.
        if self.conn_sel.is_some() && (resp.clicked() || resp.drag_started()) {
            self.conn_sel = None;
        }

        // Text block tool: select a shape, then move, size and turn its text block.
        if self.tb_tool {
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
            if resp.drag_started_by(PointerButton::Primary)
                && let (Some(p), Some(c)) = (press, cursor)
                && let Some(s) = self.selected_shape().cloned()
                && let Some(mode) = self.tb_grab(center, &s, p)
            {
                let start = s.text_frame();
                self.obj_drag = Some(ObjDrag::TextBlock { id: s.id, orig: self.shapes.clone(), mode, start, grab: c });
            } else if resp.double_clicked()
                && let Some(p) = pointer
                && let Some(s) = self.selected_shape().cloned()
                && self.tb_grab(center, &s, p) == Some(TbMode::Move)
            {
                self.start_text_edit(s.id);
            } else if resp.clicked()
                && let Some(r) = raw
            {
                match self.shape_at(r) {
                    Some(id) => self.sel = vec![id],
                    None => {
                        let inside = self.selected_shape().is_some_and(|s| {
                            let f = s.text_frame();
                            let l = f.to_local(r);
                            l.0.abs() <= f.w / 2.0 && l.1.abs() <= f.h.max(1.0) / 2.0
                        });
                        if !inside {
                            self.sel.clear();
                        }
                    }
                }
            }
            return resp.hovered();
        }

        // Connector tool: drag from point to point; a click picks a shape.
        if self.link_tool {
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
            if resp.drag_started_by(PointerButton::Primary)
                && let Some(pr) = press_raw
            {
                let (a, _, _) = self.snap_full(pr, &[]);
                let a = p64(a);
                self.obj_drag = Some(ObjDrag::Link { a, b: cursor.unwrap_or(a), pipe: None });
            } else if resp.clicked()
                && let Some(r) = raw
            {
                self.sel = self.shape_at(r).into_iter().collect();
            }
            return resp.hovered();
        }

        // Drawing tool: drag to draw, a click with the text tool makes a text box.
        if let Some(kind) = self.draw_tool {
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
            if matches!(kind, Kind::Poly | Kind::Arc) {
                if resp.clicked()
                    && let Some(c) = cursor
                {
                    // Shift: 45° steps from the last point.
                    let c = match self.click_pts.last() {
                        Some(l) if mods.shift => constrain(Kind::Line, *l, c),
                        Some(l) if kind == Kind::Poly => self.keep_direction(*l, c),
                        _ => c,
                    };
                    self.click_tool(kind, c, resp.double_clicked());
                }
                return resp.hovered();
            }
            if resp.drag_started_by(PointerButton::Primary)
                && let Some(pr) = press_raw
            {
                let (a, _, _) = self.snap_full(pr, &[]);
                let a = p64(a);
                let b = cursor.unwrap_or(a);
                self.obj_drag = Some(ObjDrag::Draw { kind, a, b });
            } else if resp.clicked()
                && kind == Kind::Text
                && let Some(c) = cursor
            {
                self.add_click_text(c);
            }
            return resp.hovered();
        }

        let Some(p) = pointer else { return false };
        let Some(r) = raw else { return false };
        let handle = self.handle_at(center, p);
        if handle.is_none() && over_line {
            return false;
        }
        let hit = self.shape_at(r);
        if self.canvas.drag == crate::canvas::Drag::None {
            match handle {
                Some((_, Handle::Rotate)) => ctx.set_cursor_icon(CursorIcon::Alias),
                Some((_, Handle::Bend | Handle::Corner(_))) => ctx.set_cursor_icon(CursorIcon::Move),
                Some((_, Handle::Piece(_))) => ctx.set_cursor_icon(CursorIcon::Move),
                Some((_, Handle::LineEnd(_))) => ctx.set_cursor_icon(CursorIcon::Crosshair),
                Some((_, Handle::Size(x, y))) => ctx.set_cursor_icon(match (x, y) {
                    (0, _) => CursorIcon::ResizeVertical,
                    (_, 0) => CursorIcon::ResizeHorizontal,
                    (a, b) if a == b => CursorIcon::ResizeNeSw,
                    _ => CursorIcon::ResizeNwSe,
                }),
                None if hit.is_some() => ctx.set_cursor_icon(CursorIcon::Move),
                None => {}
            }
        }
        if resp.drag_started_by(PointerButton::Primary) {
            // Handle, shape or empty space where the button went down.
            let start = press.unwrap_or(p);
            let start_raw = press_raw.map_or(r, p64);
            // Bereich aufziehen for a view: a rectangle, wherever it starts.
            if self.view_pick {
                self.obj_drag = Some(ObjDrag::Rubber { a: start_raw, b: r });
                return true;
            }
            // A control handle of the selected shape comes first.
            if let Some((id, idx)) = self.control_at(center, start) {
                self.obj_drag = Some(ObjDrag::Control { id, idx, orig: self.shapes.clone() });
                return true;
            }
            if let Some((id, grip, at)) = self.grip_at(center, start) {
                self.obj_drag = Some(match grip {
                    Grip::Tap => ObjDrag::Link { a: at, b: cursor.unwrap_or(r), pipe: Some(id) },
                    _ => ObjDrag::Grip { id, grip, orig: self.shapes.clone() },
                });
                return true;
            }
            let handle = self.handle_at(center, start);
            let mut hit = if handle.is_some() { None } else { self.pick_through_groups(start_raw, false) };
            // Members first: moving starts with the member under the pointer.
            if let Some(id) = hit
                && !self.sel.contains(&id)
                && let Some(m) = self.group_member_pick(id, start_raw, true)
            {
                hit = Some(m);
                self.sel.clear();
            }
            if let Some((id, h)) = handle {
                self.obj_drag = Some(ObjDrag::Handle { id, handle: h, orig: self.shapes.clone(), start: start_raw });
            } else if let Some(id) = hit {
                if !self.sel.contains(&id) {
                    if mods.shift || mods.ctrl || mods.command {
                        self.sel.push(id);
                    } else {
                        self.sel = vec![id];
                    }
                }
                self.drop_line_selection(mods.shift || mods.ctrl || mods.command);
                // The grabbed shape's reference point is what snaps while moving.
                let base = self.shapes.iter().find(|s| s.id == id).map_or(start_raw, crate::wired::anchor);
                self.obj_drag = Some(ObjDrag::Move { grab: start_raw, base, at: base, orig: self.shapes.clone(), copy: mods.command || mods.ctrl });
            } else {
                self.obj_drag = Some(ObjDrag::Rubber { a: start_raw, b: r });
            }
            return true;
        }
        if resp.double_clicked()
            && let Some(id) = hit
        {
            // A viewport: to the page and part it shows.
            if let Some(v) = self.shapes.iter().find(|s| s.id == id).and_then(|s| s.viewport.as_ref()).map(|v| v.view) {
                self.jump_to_view(v);
                return true;
            }
            // A dimension: its texts and look.
            if self.shapes.iter().any(|s| s.id == id && s.dim.is_some()) {
                self.sel = vec![id];
                self.dims.open = true;
                return true;
            }
            // A frame: its settings.
            if self.shapes.iter().any(|s| s.id == id && s.frame.is_some()) {
                self.sel = vec![id];
                self.open_setup(false);
                return true;
            }
            if !self.double_click(id) {
                // A double click takes the whole text (F2 puts the caret at its end).
                self.start_text_edit(id);
                if let Some((eid, t, _)) = &self.text_edit
                    && *eid == id
                {
                    let n = t.chars().count();
                    self.tui.sel = (0, n);
                    self.tui.caret = Some((0, n));
                }
            }
            return true;
        }
        if resp.clicked() {
            let add = mods.shift || mods.ctrl || mods.command;
            // Open groups: a click beside the members closes them; a click on a group may open
            // it and pick the member there (by its behaviour).
            let mut hit = if self.open_groups.is_empty() { hit } else { self.pick_through_groups(r, !add) };
            if !add
                && let Some(id) = hit
                && let Some(m) = self.group_member_pick(id, r, false)
            {
                hit = Some(m);
            }
            match hit {
                Some(id) => {
                    if add {
                        // Shapes lying on top of each other: the topmost one not yet selected is
                        // added; when all are selected, the topmost is taken out again.
                        let stack = self.shapes_at(r);
                        if let Some(next) = stack.iter().find(|x| !self.sel.contains(x)) {
                            self.sel.push(*next);
                        } else if let Some(i) = self.sel.iter().position(|x| *x == id) {
                            self.sel.remove(i);
                        }
                    } else {
                        self.sel = vec![id];
                    }
                    self.drop_line_selection(add);
                    return true;
                }
                None => {
                    if !add {
                        self.sel.clear();
                    }
                }
            }
        }
        handle.is_some() || hit.is_some() && !over_line
    }

    /// End a mouse action on shapes.
    fn finish_obj_drag(&mut self, shift: bool) {
        let Some(d) = self.obj_drag.take() else { return };
        match d {
            ObjDrag::Draw { kind, a, b } => {
                let small = (b.0 - a.0).abs() < 0.5 && (b.1 - a.1).abs() < 0.5;
                if small {
                    if kind == Kind::Text {
                        self.add_click_text(a);
                    }
                    return;
                }
                self.add_shape(Shape::from_drag(0, kind, a, b), kind == Kind::Text);
            }
            ObjDrag::Move { orig, copy, .. } => {
                if orig == self.shapes {
                    return;
                }
                if copy {
                    // The originals stay, the moved ones become new shapes.
                    let mut moved: Vec<Shape> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).cloned().collect();
                    self.shapes = orig.clone();
                    self.fresh_copy_names(&mut moved);
                    let mut new_sel = Vec::new();
                    let mut map = std::collections::HashMap::new();
                    for s in &mut moved {
                        let id = self.new_id();
                        map.insert(s.id, id);
                        s.id = id;
                        new_sel.push(id);
                    }
                    crate::dim::rehang(&mut moved, &map, true);
                    self.shapes.extend(moved);
                    self.sel = new_sel;
                }
                // Moved shapes stick where their connection points lie on others; connectors glue.
                let moved = self.sel.clone();
                self.glue_moved(&moved);
                self.remember_these(orig);
            }
            ObjDrag::Handle { id, handle, orig, .. } => {
                if let Handle::LineEnd(e) = handle
                    && self.shapes.iter().any(|s| s.id == id && s.link.is_some())
                {
                    self.glue_link_ends(id, Some(e), true);
                }
                if orig != self.shapes {
                    self.remember_these(orig);
                }
            }
            ObjDrag::Link { a, b, pipe } => {
                if let Some(id) = pipe {
                    self.add_tap(id, a, b);
                } else if (b.0 - a.0).hypot(b.1 - a.1) >= 0.5 {
                    self.add_connector(a, b);
                }
            }
            ObjDrag::TextBlock { orig, .. } | ObjDrag::EditPt { orig, .. } | ObjDrag::Control { orig, .. } | ObjDrag::Grip { orig, .. } => {
                if orig != self.shapes {
                    self.remember_these(orig);
                }
            }
            ObjDrag::Conn { id, idx, orig, at } => {
                if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                    let mut pts = s.own_conn_points();
                    let i = idx.min(pts.len());
                    pts.insert(i, at);
                    s.set_conn_page(&pts);
                    self.conn_sel = Some((id, i));
                }
                if orig != self.shapes {
                    self.remember_these(orig);
                }
            }
            ObjDrag::Rubber { a, b } if self.view_pick => self.view_picked(a, b),
            ObjDrag::Rubber { a, b } => {
                let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
                let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
                let inside: Vec<u64> = self
                    .shapes
                    .iter()
                    .filter(|s| {
                        let (bx0, by0, bx1, by1) = s.bounds();
                        bx0 >= x0 && bx1 <= x1 && by0 >= y0 && by1 <= y1 && self.pickable(s) && s.frame.is_none()
                    })
                    .map(|s| s.id)
                    .collect();
                if shift {
                    for id in inside {
                        if !self.sel.contains(&id) {
                            self.sel.push(id);
                        }
                    }
                } else {
                    self.sel = inside;
                }
            }
        }
    }

    /// Add a new shape (undoable), select it; back to the pointer unless the tool stays.
    pub(crate) fn add_shape(&mut self, mut s: Shape, edit_text: bool) {
        self.remember();
        s.id = self.new_id();
        s.style = if s.kind == Kind::Text { self.default_style.for_text() } else { self.default_style.clone() };
        self.on_active_layer(&mut s);
        s.sanitize();
        if s.base_size.is_none() {
            s.base_size = Some((s.w, s.h));
        }
        let id = s.id;
        self.shapes.push(s);
        self.sel = vec![id];
        if !self.keep_tool {
            self.draw_tool = None;
        }
        if edit_text {
            self.start_text_edit(id);
        }
    }

    pub(crate) fn start_text_edit(&mut self, id: u64) {
        if self.shapes.iter().any(|s| s.id == id && s.lock.text) {
            self.set_status(self.t("lock.no_text"));
            return;
        }
        if self.shapes.iter().any(|s| s.id == id && s.card.is_some()) {
            self.sel = vec![id];
            self.open_card();
            return;
        }
        if self.revision_cell(id) {
            self.open_versions();
            self.set_status(self.t("head.from_versions"));
            return;
        }
        if let Some(s) = self.shapes.iter().find(|s| s.id == id).cloned() {
            self.text_edit = Some((id, s.text.clone(), true));
            self.sel = vec![id];
            self.text_begin(&s);
        }
    }

    /// Take over the edited text and its formats; true if an edit was open.
    pub(crate) fn finish_text_edit(&mut self) -> bool {
        let Some((id, text, _)) = self.text_edit.take() else { return false };
        if self.shapes.iter().any(|s| s.id == id && (s.text != text || s.rich.runs != self.tui.rich.runs || s.rich.paras != self.tui.rich.paras)) {
            self.remember();
            if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                s.text = text;
            }
            self.text_end(id);
        } else {
            self.tui.rich = crate::rich::Rich::default();
            self.tui.typing = None;
        }
        true
    }

    /// A text box made by a click: it grows with its text.
    pub(crate) fn add_click_text(&mut self, c: shapes::P) {
        self.add_shape(Shape::from_drag(0, Kind::Text, (c.0 - 2.5, c.1 - 3.0), (c.0 + 2.5, c.1 + 3.0)), false);
        if let Some(s) = self.shapes.last_mut() {
            s.style.text.wrap = false;
            let id = s.id;
            self.start_text_edit(id);
        }
    }

    /// Paint all shapes of the page.
    pub(crate) fn paint_shapes(&self, painter: &egui::Painter, center: (f32, f32)) {
        let v = self.canvas.view;
        let zoom = v.zoom;
        let to = |p: shapes::P| {
            let s = v.to_screen(center, p32(p));
            pos2(s.0, s.1)
        };
        let routing = self.page.routing;
        let jumps = crate::route::jumps(&self.shapes, &routing);
        let info = self.page_info();
        // Gruppe öffnen: the rest of the page pale behind the group's members.
        let pale = self.open_groups.last().filter(|og| og.explicit).map(|_| self.open_members());
        let (back, front): (Vec<&Shape>, Vec<&Shape>) = match &pale {
            Some(ids) => self.shapes.iter().partition(|s| !ids.contains(&s.id)),
            None => (self.shapes.iter().collect(), Vec::new()),
        };
        let n_back = back.len();
        // Only what can be seen is painted (1.15.5: very high zoom stays quick): the page area
        // on the screen, with room for line ends and texts reaching out of their shapes.
        let clip = painter.clip_rect();
        let (lo, hi) = v.page_bounds(center, (clip.left(), clip.top(), clip.right(), clip.bottom()));
        let seen = |s: &Shape| {
            let (x0, y0, x1, y1) = s.bounds();
            let t = &s.style.text;
            let chars = s.text.chars().count().min(4000) as f64;
            let text = if s.text.trim().is_empty() {
                0.0
            } else if t.wrap && s.w > 1.0 {
                // Wrapped in its box: it can only run out above and below.
                t.size_mm() * 1.3 * (chars * 0.6 * t.size_mm() / s.w).ceil()
            } else {
                t.size_mm() * (1.0 + 0.8 * chars)
            };
            let m = text + s.style.line_w * 6.0 + 4.0 + 12.0 / f64::from(zoom.max(1e-3));
            x1 + m >= f64::from(lo.0) && x0 - m <= f64::from(hi.0) && y1 + m >= f64::from(lo.1) && y0 - m <= f64::from(hi.1)
        };
        for (k, s) in back.into_iter().chain(front).enumerate() {
            if k == n_back && pale.is_some() {
                let (pw, ph) = self.page.size_mm();
                let r = egui::Rect::from_two_pos(to((0.0, 0.0)), to((f64::from(pw), f64::from(ph))));
                painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 175));
            }
            if !self.page.layers.visible(&s.layers) {
                continue;
            }
            // A frame with its zones, marks and texts.
            if let Some(t) = &s.frame {
                let o = (s.pin.0 - s.w / 2.0, s.pin.1 - s.h / 2.0);
                let to32 = |p: (f32, f32)| to((f64::from(p.0) + o.0, f64::from(p.1) + o.1));
                crate::pages::paint_frame_on(painter, t, (s.w as f32, s.h as f32), &self.doc, &info, zoom, to32, self.doc_lang());
                continue;
            }
            // Logo placeholders show the drawing's logo; without one a dashed box on screen. The
            // texts of a title block fit into their cells.
            let with_logo;
            let mut dashed = None;
            let s = if (s.card.is_some() || s.unit.is_some()) && seen(s) {
                let mut c = s.clone();
                if self.text_edit.as_ref().is_none_or(|t| t.0 != s.id) {
                    crate::headui::fitted(painter.ctx(), &self.fonts, &mut c);
                }
                with_logo = c;
                &with_logo
            } else if crate::frames::has_logo(s) || s.dock.is_some() {
                let mut c = s.clone();
                crate::head::logo_room(&mut c);
                if self.doc.logo.is_empty() {
                    dashed = Some(c.clone());
                }
                crate::frames::put_logo(&mut c, &self.doc.logo, self.doc.logo_px);
                if self.text_edit.as_ref().is_none_or(|t| t.0 != s.id) {
                    crate::headui::fitted(painter.ctx(), &self.fonts, &mut c);
                }
                with_logo = c;
                &with_logo
            } else {
                s
            };
            if !seen(s) {
                continue;
            }
            let editing = self.text_edit.as_ref().is_some_and(|t| t.0 == s.id);
            let j = jumps.get(&s.id).map(|list| crate::format::Jumps { list, routing: &routing });
            let coloured = self.layer_colored(s);
            let shown = coloured.as_ref().unwrap_or(s);
            crate::format::paint_shape_jumping(painter, shown, &to, zoom, &self.fonts, editing, false, j);
            // On top: a filled title block would hide them.
            if let Some(c) = &dashed {
                self.paint_logo_boxes(painter, c, &to);
            }
            // A number that is also used between other systems: framed in red, on the screen only.
            if self.cards.is_double(s) {
                for b in crate::iface::tags(s) {
                    let (x0, y0, x1, y1) = b.bounds();
                    painter.rect_stroke(Rect::from_two_pos(to((x0, y0)), to((x1, y1))).expand(2.0), 1.0, Stroke::new(2.0, Color32::from_rgb(215, 40, 40)), StrokeKind::Outside);
                }
            }
            // An EMF/WMF picture with parts that could not be shown: a note on the screen only.
            if shown.foreign.is_some() && crate::emfview::metafile(shown).is_some_and(|m| m.partial) {
                let (x0, y0, _, _) = shown.bounds();
                let at = to((x0, y0)) + egui::vec2(3.0, -3.0);
                let font = egui::FontId::proportional(10.0);
                let g = painter.layout_no_wrap(self.t("emf.partial"), font, Color32::from_rgb(150, 90, 0));
                let r = egui::Rect::from_min_size(at - egui::vec2(0.0, g.size().y), g.size()).expand(2.0);
                painter.rect_filled(r, 2.0, Color32::from_white_alpha(220));
                painter.galley(r.min + egui::vec2(2.0, 2.0), g, Color32::from_rgb(150, 90, 0));
            }
            // A viewport: what it shows, then its line again on top.
            if shown.viewport.is_some() {
                self.paint_viewport(painter, shown, &to, zoom, None, false, self.current, 0);
                let mut edge = shown.clone();
                edge.style.fill = None;
                edge.style.gradient = None;
                edge.style.pattern = None;
                edge.text.clear();
                crate::format::paint_shape_jumping(painter, &edge, &to, zoom, &self.fonts, false, false, None);
            }
        }
    }

    /// The logo placeholders in `s` as dashed boxes with "Logo" (screen only, never printed).
    fn paint_logo_boxes(&self, painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2) {
        // Where they are on the page, not in the group's own coordinates (1.22.25).
        for c in &s.members_full() {
            self.paint_logo_boxes(painter, c, to);
        }
        if !s.logo {
            return;
        }
        let grey = Color32::from_rgb(150, 150, 150);
        let pts: Vec<Pos2> = s.outline().iter().map(|p| to(*p)).collect();
        if pts.len() < 2 {
            return;
        }
        let mut ring = pts.clone();
        ring.push(pts[0]);
        painter.extend(egui::Shape::dashed_line(&ring, Stroke::new(1.0, grey), 4.0, 3.0));
        let r = egui::Rect::from_points(&pts);
        let size = (r.height() * 0.35).clamp(6.0, 40.0);
        painter.text(r.center(), egui::Align2::CENTER_CENTER, self.t("logo.placeholder"), egui::FontId::proportional(size), grey);
    }

    /// Selection marks, handles, the selection rectangle and the shape being drawn.
    pub(crate) fn paint_selection(&self, painter: &egui::Painter, center: (f32, f32)) {
        let v = self.canvas.view;
        let to = |p: shapes::P| {
            let s = v.to_screen(center, p32(p));
            pos2(s.0, s.1)
        };
        let blue = Color32::from_rgb(30, 120, 230);
        // The viewer: only an orange box round what was clicked, no handles (1.19.2).
        if self.viewing() {
            for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
                let (x0, y0, x1, y1) = s.bounds();
                if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
                    continue;
                }
                let r = egui::Rect::from_two_pos(to((x0, y0)), to((x1, y1))).expand(3.0);
                painter.rect_stroke(r, 2.0, Stroke::new(2.0, crate::viewer::ORANGE), egui::StrokeKind::Outside);
            }
            return;
        }
        // Control handles of the selected shape: yellow diamonds.
        if let Some(s) = self.selected_shape().filter(|s| !s.controls.is_empty() && !s.hidden) {
            for i in 0..s.controls.len() {
                let Some(q) = s.control_page(i) else { continue };
                yellow(painter, to(q));
            }
        }
        // Connection points: small blue crosses; the picked one and the one being moved larger.
        if self.toggles.contains("view.connection_points") || self.conn_tool {
            let cross = |q: Pos2, r: f32, c: Color32, w: f32| {
                painter.line_segment([q + vec2(-r, -r), q + vec2(r, r)], Stroke::new(w, c));
                painter.line_segment([q + vec2(-r, r), q + vec2(r, -r)], Stroke::new(w, c));
            };
            let conn_blue = Color32::from_rgb(0, 90, 220);
            for s in &self.shapes {
                for p in s.conn_points() {
                    cross(to(p), 3.0, conn_blue, 1.2);
                }
            }
            if let Some(ObjDrag::Conn { at, .. }) = &self.obj_drag {
                cross(to(*at), 4.5, conn_red(), 2.0);
            }
        }
        // The picked connection point (on the page or in the list of the object properties): red.
        if let Some((id, idx)) = self.conn_sel
            && self.sel == [id]
            && !matches!(self.obj_drag, Some(ObjDrag::Conn { .. }))
            && let Some(p) = self.shapes.iter().find(|s| s.id == id).and_then(|s| s.own_conn_points().get(idx).copied())
        {
            let q = to(p);
            let r = 4.5;
            for (a, b) in [(vec2(-r, -r), vec2(r, r)), (vec2(-r, r), vec2(r, -r))] {
                painter.line_segment([q + a, q + b], Stroke::new(2.2, conn_red()));
            }
            painter.circle_stroke(q, 6.5, Stroke::new(1.2, conn_red()));
        }
        // The polyline or arc being clicked, to the pointer.
        if !self.click_pts.is_empty() {
            let mut pts = self.click_pts.clone();
            if let Some(c) = self.canvas.cursor.map(p64) {
                // As the click will put it.
                let c = match pts.last() {
                    Some(l) if painter.ctx().input(|i| i.modifiers.shift) => constrain(Kind::Line, *l, c),
                    Some(l) if self.draw_tool == Some(Kind::Poly) => self.keep_direction(*l, c),
                    _ => c,
                };
                pts.push(c);
            }
            let line: Vec<Pos2> = match (self.draw_tool, pts.as_slice()) {
                (Some(Kind::Arc), [a, b, m]) => shapes::arc_points(*a, *m, *b, 48).into_iter().map(to).collect(),
                _ => pts.iter().map(|p| to(*p)).collect(),
            };
            painter.add(EShape::line(line, Stroke::new(1.5, accent())));
            for p in &self.click_pts {
                painter.circle_filled(to(*p), 3.0, accent());
            }
        }
        // A master dragged over the page: its outline where it would land.
        if let (Some(m), Some(c)) = (&self.drop_hover, self.canvas.cursor) {
            let mut s = m.instance(p64(c));
            crate::plan::at_scale(&mut s, self.page_scale());
            let mut pts: Vec<Pos2> = if s.is_open() { s.outline().into_iter().map(to).collect() } else { s.corners().iter().map(|p| to(*p)).collect() };
            if !s.is_open() && let Some(f) = pts.first().copied() {
                pts.push(f);
            }
            painter.extend(EShape::dashed_line(&pts, Stroke::new(1.5, accent()), 5.0, 3.0));
        }
        for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
            let along = s.kind == Kind::Line || s.link.is_some();
            let pts: Vec<Pos2> = if along { s.outline().into_iter().map(to).collect() } else { s.corners().iter().map(|p| to(*p)).collect() };
            let mut closed = pts.clone();
            if !along && let Some(f) = pts.first() {
                closed.push(*f);
            }
            painter.extend(EShape::dashed_line(&closed, Stroke::new(1.0, blue), 5.0, 3.0));
        }
        // Reference points of the selected shapes: a filled dot, unless a handle sits there
        // (then that handle is filled, below).
        let single = self.selected_shape().map(|s| s.id);
        for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id) && !self.tb_tool && !self.pts_tool) {
            let on_handle = Some(s.id) == single && s.refp != (0, 0) && !(s.kind == Kind::Line && s.refp.0 == 0);
            if !on_handle {
                painter.circle(to(s.ref_point()), 3.5, accent(), Stroke::new(1.0, Color32::WHITE));
            }
        }
        // With the text block tool the shape's own handles give way to those of its text block.
        if let Some(s) = self.selected_shape().filter(|s| !self.tb_tool && !self.pts_tool && s.behavior.handles) {
            let rot_mm = f64::from(ROT_PX / v.zoom.max(page::ZOOM_MIN));
            // The tip of an arrow has its yellow handle there.
            let grips: Vec<Pos2> = s.grips().iter().map(|g| to(g.1)).collect();
            for (h, p) in s.handles(rot_mm) {
                let q = to(p);
                if grips.iter().any(|g| (*g - q).length() < 2.0) {
                    continue;
                }
                match h {
                    Handle::Rotate => {
                        painter.line_segment([to(s.reference((0, 1))), q], Stroke::new(1.0, blue));
                        painter.circle(q, 4.5, Color32::WHITE, Stroke::new(1.5, blue));
                    }
                    _ => {
                        // The handle at the reference point is filled.
                        let is_ref = match h {
                            Handle::Size(x, y) => (x, y) == s.refp,
                            Handle::LineEnd(e) => s.refp.0 == if e == 0 { -1 } else { 1 },
                            Handle::Rotate | Handle::Bend | Handle::Piece(_) | Handle::Corner(_) => false,
                        };
                        match h {
                            // The way of a connector: small handles in the middle of each piece,
                            // round ones at its corners.
                            Handle::Piece(_) => {
                                let r = Rect::from_center_size(q, vec2(5.0, 5.0));
                                painter.rect(r, 0.5, Color32::WHITE, Stroke::new(1.0, blue), StrokeKind::Middle);
                            }
                            Handle::Corner(_) => {
                                painter.circle(q, 3.0, Color32::WHITE, Stroke::new(1.0, blue));
                            }
                            _ => {
                                let r = Rect::from_center_size(q, vec2(7.0, 7.0));
                                painter.rect(r, 1.0, if is_ref { blue } else { Color32::WHITE }, Stroke::new(1.2, blue), StrokeKind::Middle);
                            }
                        }
                    }
                }
            }
        }
        if let Some(s) = self.selected_shape().filter(|s| !s.hidden && !self.tb_tool && !self.pts_tool) {
            for (_, q) in s.grips() {
                yellow(painter, to(q));
            }
        }
        self.paint_op_tool(painter, &to);
        match &self.obj_drag {
            Some(ObjDrag::Move { base, at, .. }) => {
                let q = to(*at);
                painter.circle_stroke(q, 6.0, Stroke::new(2.0, accent()));
                painter.line_segment([to(*base), q], Stroke::new(1.0, accent().gamma_multiply(0.5)));
            }
            Some(ObjDrag::Rubber { a, b }) => {
                let r = Rect::from_two_pos(to(*a), to(*b));
                painter.rect(r, 0.0, blue.gamma_multiply(0.08), Stroke::new(1.0, blue), StrokeKind::Middle);
            }
            Some(ObjDrag::Draw { kind, a, b }) => {
                let s = Shape::from_drag(0, *kind, *a, *b);
                let pts: Vec<Pos2> = s.outline().into_iter().map(to).collect();
                let st = Stroke::new(1.5, accent());
                if *kind == Kind::Line {
                    if let [p, q] = pts[..] {
                        painter.line_segment([p, q], st);
                    }
                } else {
                    let mut closed = pts.clone();
                    if let Some(f) = pts.first() {
                        closed.push(*f);
                    }
                    painter.add(EShape::line(closed, st));
                }
            }
            _ => {}
        }
        self.paint_glue(painter, &crate::connect::screen(v, center));
        // Helper lines the pointer snapped to.
        for (a, b) in &self.canvas.snap_rays {
            let line = [*a, *b].map(|p| {
                let s = v.to_screen(center, p32(p));
                pos2(s.0, s.1)
            });
            painter.extend(EShape::dashed_line(&line, Stroke::new(1.2, Color32::from_rgb(200, 70, 30)), 6.0, 4.0));
        }
        // Kind of snap point next to the pointer.
        if let (Some(k), Some(c)) = (self.canvas.snap_kind, self.canvas.cursor) {
            let s = v.to_screen(center, c);
            let p = pos2(s.0 + 12.0, s.1 + 12.0);
            let galley = painter.layout_no_wrap(tr(self.lang, kind_text(k)).to_string(), FontId::proportional(11.0), Color32::WHITE);
            painter.rect_filled(Rect::from_min_size(p, galley.size()).expand(3.0), 3.0, Color32::from_rgb(200, 70, 30));
            painter.galley(p, galley, Color32::WHITE);
        }
    }
}

impl ShapeApp {
    /// The step of the directions allowed by Ortho (F8) or else Polar (F10), in degrees.
    pub(crate) fn direction_step(&self) -> Option<f64> {
        if self.toggles.contains("draw.ortho") {
            Some(90.0)
        } else if self.toggles.contains("draw.polar") {
            Some(f64::from(self.polar_step.max(1)))
        } else {
            None
        }
    }

    /// Where a line from `from` towards the pointer at `c` goes by Ortho and Polar. A point of a
    /// shape the pointer snaps to goes first.
    pub(crate) fn keep_direction(&self, from: shapes::P, c: shapes::P) -> shapes::P {
        match self.direction_step() {
            Some(step) if !self.canvas.snap_kind.is_some_and(PointKind::is_point) => {
                let d = (c.0 - from.0, c.1 - from.1);
                let v = in_steps(d, d, step);
                (from.0 + v.0, from.1 + v.1)
            }
            _ => c,
        }
    }
}

/// The part of `d` in the direction nearest to that of `by` out of steps of `step` degrees.
fn in_steps(d: shapes::P, by: shapes::P, step: f64) -> shapes::P {
    let u = crate::cmdwords::along((0.0, 0.0), 1.0, (by.1.atan2(by.0).to_degrees() / step).round() * step);
    let len = d.0 * u.0 + d.1 * u.1;
    (len * u.0, len * u.1)
}

/// Square/circle or 45° steps with Shift while drawing.
fn constrain(kind: Kind, a: shapes::P, b: shapes::P) -> shapes::P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if kind == Kind::Line {
        let len = dx.hypot(dy);
        let ang = (dy.atan2(dx).to_degrees() / 45.0).round() * 45.0;
        let (s, c) = ang.to_radians().sin_cos();
        return (a.0 + len * c, a.1 + len * s);
    }
    let m = dx.abs().max(dy.abs());
    (a.0 + m * dx.signum(), a.1 + m * dy.signum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;
    use crate::page::View;

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.canvas.view = View { center: (100.0, 100.0), zoom: 4.0, turn: 0 };
        a.canvas.center = (400.0, 300.0);
        a
    }

    #[test]
    fn draw_undo_redo_delete() {
        let mut a = app();
        a.set_draw_tool(Some(Kind::Rect));
        a.obj_drag = Some(ObjDrag::Draw { kind: Kind::Rect, a: (10.0, 10.0), b: (50.0, 30.0) });
        a.finish_obj_drag(false);
        assert_eq!(a.shapes.len(), 1);
        assert_eq!(a.sel.len(), 1);
        assert_eq!(a.draw_tool, None, "back to the pointer");
        a.undo();
        assert!(a.shapes.is_empty() && a.sel.is_empty());
        a.redo();
        assert_eq!(a.shapes.len(), 1);
        a.select_all_shapes();
        a.delete_selected_shapes();
        assert!(a.shapes.is_empty());
        a.undo();
        assert_eq!(a.shapes.len(), 1);
    }

    #[test]
    fn copy_by_moving_with_ctrl() {
        let mut a = app();
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        let orig = a.shapes.clone();
        for s in &mut a.shapes {
            s.shift((20.0, 0.0));
        }
        a.obj_drag = Some(ObjDrag::Move { grab: (5.0, 5.0), base: (5.0, 5.0), at: (25.0, 5.0), orig, copy: true });
        a.finish_obj_drag(false);
        assert_eq!(a.shapes.len(), 2);
        assert!((a.shapes[0].pin.0 - 5.0).abs() < 1e-9 && (a.shapes[1].pin.0 - 25.0).abs() < 1e-9);
        assert_eq!(a.sel, vec![a.shapes[1].id]);
    }

    #[test]
    fn rubber_band_selects_inside() {
        let mut a = app();
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (20.0, 0.0), (30.0, 10.0)), false);
        a.obj_drag = Some(ObjDrag::Rubber { a: (-1.0, -1.0), b: (15.0, 15.0) });
        a.finish_obj_drag(false);
        assert_eq!(a.sel, vec![a.shapes[0].id]);
    }

    #[test]
    fn snaps_to_shape_points() {
        let mut a = app();
        a.add_shape(Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (50.0, 30.0)), false);
        a.toggles.insert("snap.to_vertices".into());
        a.toggles.insert("snap.to_geometry".into());
        let (p, k) = a.snap_to_shapes((50.5, 29.6), 2.5, &[]).unwrap();
        assert_eq!(k, PointKind::End);
        assert!((p.0 - 50.0).abs() < 1e-4 && (p.1 - 30.0).abs() < 1e-4);
        let (_, k) = a.snap_to_shapes((30.4, 20.3), 2.5, &[]).unwrap();
        assert_eq!(k, PointKind::Center);
        let id = a.shapes[0].id;
        assert!(a.snap_to_shapes((50.5, 29.6), 2.5, &[id]).is_none());
    }

    #[test]
    fn shift_constrains() {
        let b = constrain(Kind::Rect, (0.0, 0.0), (10.0, -4.0));
        assert_eq!(b, (10.0, -10.0));
        let l = constrain(Kind::Line, (0.0, 0.0), (10.0, 1.0));
        assert!((l.1).abs() < 1e-9);
    }

    #[test]
    fn text_edit_is_undoable() {
        let mut a = app();
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        let id = a.shapes[0].id;
        a.start_text_edit(id);
        if let Some(t) = a.text_edit.as_mut() {
            t.1 = "Pumpe".into();
        }
        assert!(a.finish_text_edit());
        assert_eq!(a.shapes[0].text, "Pumpe");
        a.undo();
        assert_eq!(a.shapes[0].text, "");
    }
}
