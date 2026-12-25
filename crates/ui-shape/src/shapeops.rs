//! Shape operations and tools of 1.5: union, combine, fragment, intersect, subtract, join, trim,
//! offset; turning by an angle and with the rotate tool; freehand and pencil drawing; the stamp;
//! copying in a series (grid or circle).

use egui::{Color32, Pos2, RichText, Stroke};

use crate::ops::{self, Area, Op, Ring};
use crate::shapes::{self, Kind, P, Shape};
use crate::stencil::Master;
use crate::{ShapeApp, tr};

/// A tool of this module on the drawing area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpTool {
    Rotate,
    Freeform,
    Pencil,
    Stamp,
}

/// The windows and tools of this module.
#[derive(Clone, Debug, Default)]
pub struct OpsUi {
    pub tool: Option<OpTool>,
    /// Freehand or pencil: the points drawn so far.
    drawn: Vec<P>,
    /// Rotate tool: the pivot, and while dragging where it started and the shapes then.
    pivot: Option<P>,
    turn: Option<(P, Vec<Shape>, f64)>,
    /// The pencil's last shape (a new stroke at its end goes on with it).
    pencil_last: Option<u64>,
    /// The master the stamp sets.
    pub stamp: Option<Master>,
    /// Open windows.
    offset: Option<OffsetDlg>,
    rotate: Option<RotateDlg>,
    series: Option<SeriesDlg>,
}

#[derive(Clone, Debug, PartialEq)]
struct OffsetDlg {
    dist: f64,
    side: Side,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Out,
    In,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
struct RotateDlg {
    angle: f64,
    around_point: bool,
    point: P,
}

#[derive(Clone, Debug, PartialEq)]
struct SeriesDlg {
    circle: bool,
    rows: u32,
    cols: u32,
    dx: f64,
    dy: f64,
    count: u32,
    total: f64,
    center: P,
    turn: bool,
}

/// The areas of a shape (rings: outline and holes), if it is a closed area.
fn rings(s: &Shape) -> Option<Vec<Ring>> {
    if s.is_open() || s.link.is_some() || s.kind == Kind::Text || s.kind == Kind::Group {
        return None;
    }
    let mut v = vec![s.outline()];
    v.extend(s.hole_paths());
    Some(v)
}

/// A line of a shape for the line operations: its points and whether it is closed.
fn line_of(s: &Shape) -> Option<(Vec<P>, bool)> {
    if s.kind == Kind::Group || s.kind == Kind::Text || s.link.is_some() {
        return None;
    }
    let o = s.outline();
    (o.len() >= 2).then(|| (o, !s.is_open()))
}

/// The operands: the selection in the order it was picked, groups taken apart.
fn operands(app: &ShapeApp) -> Vec<Shape> {
    let mut v = Vec::new();
    for id in &app.sel {
        if let Some(s) = app.shapes.iter().find(|s| s.id == *id) {
            if s.kind == Kind::Group {
                v.extend(s.leaves());
            } else {
                v.push(s.clone());
            }
        }
    }
    v
}

/// A new shape for an area, with the look and text of `from`.
fn area_shape(a: &Area, from: &Shape) -> Shape {
    let mut s = Shape::poly_with_holes(0, &a.outer, &a.holes);
    s.style = from.style.clone();
    s.style.begin = Default::default();
    s.style.end = Default::default();
    s
}

/// A new line with the look of `from`. An open line keeps the fill of `from`: it is not
/// painted while the line is open, but comes back when the pieces are closed again.
fn line_shape(pts: &[P], closed: bool, from: &Shape) -> Shape {
    let mut s = Shape::poly(0, pts, closed);
    s.style = from.style.clone();
    s
}

/// An open line that can take part in an area operation.
fn open_line(s: &Shape) -> bool {
    s.is_open() && s.link.is_none() && s.kind != Kind::Group && s.kind != Kind::Text && s.outline().len() >= 2
}

impl ShapeApp {
    /// Swap the selected shapes for `results` (where the first of them was), select those.
    fn replace_selection(&mut self, results: Vec<Shape>, keep_old: bool) {
        if results.is_empty() {
            self.set_status(self.t("ops.nothing"));
            return;
        }
        self.remember();
        let at = self.shapes.iter().position(|s| self.sel.contains(&s.id)).unwrap_or(self.shapes.len());
        if !keep_old {
            let sel = self.sel.clone();
            self.shapes.retain(|s| !sel.contains(&s.id));
        }
        let at = if keep_old { self.shapes.len() } else { at.min(self.shapes.len()) };
        let mut ids = Vec::new();
        for (k, mut s) in results.into_iter().enumerate() {
            s.id = self.new_id();
            ids.push(s.id);
            self.shapes.insert((at + k).min(self.shapes.len()), s);
        }
        self.sel = ids;
    }

    /// Run a command of this module; false if it is not one.
    pub(crate) fn run_op(&mut self, id: &str) -> bool {
        let area = |op| Some(op);
        match id {
            "ops.union" | "ops.combine" | "ops.intersect" | "ops.subtract" | "ops.fragment" => {
                let op = match id {
                    "ops.union" => area(Op::Union),
                    "ops.combine" => area(Op::Combine),
                    "ops.intersect" => area(Op::Intersect),
                    "ops.subtract" => area(Op::Subtract),
                    _ => None,
                };
                self.area_op(op);
            }
            "ops.join" => self.join_op(),
            "ops.trim" => self.trim_op(),
            "ops.offset" => {
                if self.sel.is_empty() {
                    self.set_status(self.t("ops.need_one"));
                } else {
                    self.opsui.offset = Some(OffsetDlg { dist: 5.0, side: Side::Both });
                }
            }
            "shape.rotate_angle" => {
                if self.sel.is_empty() {
                    self.set_status(self.t("ops.need_one"));
                } else {
                    let c = self.sel_center().unwrap_or((0.0, 0.0));
                    self.opsui.rotate = Some(RotateDlg { angle: 0.0, around_point: false, point: c });
                }
            }
            "edit.series" => {
                let Some(b) = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).fold(None, |b: Option<(f64, f64, f64, f64)>, s| {
                    let q = s.bounds();
                    Some(b.map_or(q, |b| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.2), b.3.max(q.3))))
                }) else {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                };
                let (w, h) = (b.2 - b.0, b.3 - b.1);
                let c = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
                self.opsui.series = Some(SeriesDlg { circle: false, rows: 1, cols: 3, dx: w + 5.0, dy: h + 5.0, count: 6, total: 360.0, center: (c.0, c.1 - (h + 30.0)), turn: true });
            }
            "tool.rotate" | "draw.freeform" | "draw.pencil" | "tool.stamp" => {
                let tool = match id {
                    "tool.rotate" => OpTool::Rotate,
                    "draw.freeform" => OpTool::Freeform,
                    "draw.pencil" => OpTool::Pencil,
                    _ => OpTool::Stamp,
                };
                let on = self.opsui.tool == Some(tool);
                self.set_draw_tool(None);
                if !on {
                    self.opsui.tool = Some(tool);
                    self.opsui.pivot = None;
                    self.set_status(self.t(match tool {
                        OpTool::Rotate => "ops.rotate_hint",
                        OpTool::Freeform => "ops.free_hint",
                        OpTool::Pencil => "ops.pencil_hint",
                        OpTool::Stamp => "ops.stamp_hint",
                    }));
                }
            }
            _ => return false,
        }
        true
    }

    /// Union, combine, intersect, subtract (`Some`) or fragment (`None`) the selected areas.
    fn area_op(&mut self, op: Option<Op>) {
        let all = operands(self);
        // Open lines whose ends meet (up to 0.5 mm) are joined into areas first, e.g. the
        // pieces left by a trim. If any of them stays open, the lines are left out entirely.
        let lines: Vec<&Shape> = all.iter().filter(|s| open_line(s)).collect();
        let pts: Vec<Vec<P>> = lines.iter().map(|s| s.outline()).collect();
        let joined = ops::join(&pts, 0.5);
        let lines_open = joined.iter().any(|(p, closed)| !*closed || p.len() < 3);
        let use_lines = !lines.is_empty() && !lines_open;
        let line_rings: Vec<Vec<Ring>> = if use_lines { joined.into_iter().map(|(p, _)| vec![p]).collect() } else { Vec::new() };
        let ops_in: Vec<&Shape> = all.iter().filter(|s| rings(s).is_some()).collect();
        // The first picked operand gives the look; joined lines stand where their first line was.
        let line_at = all.iter().position(|s| open_line(s));
        let area_at = all.iter().position(|s| rings(s).is_some());
        let lines_first = use_lines && line_at.is_some_and(|l| area_at.is_none_or(|a| l < a));
        let mut rs: Vec<Vec<Ring>> = ops_in.iter().filter_map(|s| rings(s)).collect();
        let from_lines = line_rings.len();
        if lines_first {
            rs.splice(0..0, line_rings);
        } else {
            rs.extend(line_rings);
        }
        // Pieces of one area may be united on their own.
        let enough = rs.len() >= 2 || (from_lines > 0 && op.is_some() && !rs.is_empty());
        let line_look = lines.iter().find(|s| s.style.filled()).or(lines.first()).copied();
        let first = if lines_first { line_look } else { ops_in.first().copied() };
        let (true, Some(first)) = (enough, first) else {
            self.set_status(self.t(if lines_open { "ops.lines_open" } else { "ops.need_two" }));
            return;
        };
        let first = first.clone();
        let areas = match op {
            Some(op) => ops::boolean(op, &rs),
            None => ops::fragment(&rs),
        };
        let mut out: Vec<Shape> = areas.iter().map(|a| area_shape(a, &first)).collect();
        // The text goes with the first result (the largest for a fragment), as in Visio.
        if let Some(s) = out.iter_mut().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h))) {
            s.text = first.text.clone();
        }
        // Only shapes that took part go: connectors, texts and lines left out stay.
        let used: Vec<u64> = self.sel.iter().copied().filter(|id| self.shapes.iter().any(|s| s.id == *id && (s.kind == Kind::Group || rings(s).is_some() || (use_lines && open_line(s))))).collect();
        self.sel = used;
        self.replace_selection(out, false);
        if lines_open {
            self.set_status(self.t("ops.lines_open"));
        }
    }

    fn join_op(&mut self) {
        let lines: Vec<Shape> = operands(self).into_iter().filter(|s| s.is_open() && s.link.is_none()).collect();
        if lines.len() < 2 {
            self.set_status(self.t("ops.need_two_lines"));
            return;
        }
        let pts: Vec<Vec<P>> = lines.iter().map(|s| s.outline()).collect();
        let first = &lines[0];
        let out: Vec<Shape> = ops::join(&pts, 0.5).into_iter().map(|(p, closed)| line_shape(&p, closed, first)).collect();
        let used: Vec<u64> = self.sel.iter().copied().filter(|id| self.shapes.iter().any(|s| s.id == *id && (s.kind == Kind::Group || (s.is_open() && s.link.is_none())))).collect();
        self.sel = used;
        self.replace_selection(out, false);
    }

    /// Cut the selected shapes at their crossings: an area cut by a line (or the selected
    /// construction line) into closed parts, lines and areas alone into pieces of line. What
    /// nothing cuts stays as it is.
    fn trim_op(&mut self) {
        // The selected shapes, groups taken apart; pictures and dimensions are not cut.
        let units: Vec<(u64, Vec<Shape>)> = self
            .sel
            .iter()
            .filter_map(|id| self.shapes.iter().find(|s| s.id == *id))
            .map(|s| (s.id, if s.kind == Kind::Group { if s.dim.is_some() { Vec::new() } else { s.leaves() } } else { vec![s.clone()] }))
            .collect();
        let cuttable = |s: &Shape| line_of(s).filter(|_| s.image.is_none() && s.viewport.is_none());
        let all: Vec<&Shape> = units.iter().flat_map(|u| &u.1).collect();
        if !all.iter().any(|s| cuttable(s).is_some()) {
            self.set_status(self.t("ops.need_one"));
            return;
        }
        let mut lines: Vec<(Vec<P>, bool)> = all.iter().map(|s| cuttable(s).unwrap_or_default()).collect();
        // The construction line, as long as it takes to pass everything.
        if let Some(crate::canvas::Sel::CLine(i)) = self.canvas.selected
            && let Some(c) = self.page.clines.get(i)
        {
            let at = (f64::from(c.point.0), f64::from(c.point.1));
            let far = lines.iter().flat_map(|l| &l.0).map(|p| (p.0 - at.0).hypot(p.1 - at.1)).fold(1.0, f64::max) + 10.0;
            let (sin, cos) = f64::from(c.angle).to_radians().sin_cos();
            lines.push((vec![(at.0 - cos * far, at.1 - sin * far), (at.0 + cos * far, at.1 + sin * far)], false));
        }
        let cutters: Vec<Vec<P>> = lines.iter().filter(|(p, closed)| !closed && p.len() >= 2).map(|l| l.0.clone()).collect();
        let pieces = ops::trim(&lines);
        let mut out: Vec<Shape> = Vec::new();
        let mut used: Vec<u64> = Vec::new();
        let mut k = 0;
        for (id, parts) in &units {
            let mut mine = Vec::new();
            let mut cut = false;
            for s in parts {
                let at = k;
                k += 1;
                let new: Vec<Shape> = match (cuttable(s), rings(s)) {
                    (None, _) => Vec::new(),
                    (Some(_), Some(r)) if !cutters.is_empty() => {
                        let mut v: Vec<Shape> = ops::split(&r, &cutters).unwrap_or_default().iter().map(|a| Shape { layers: s.layers.clone(), ..area_shape(a, s) }).collect();
                        // Text, name and shape data stay with the largest part.
                        if let Some(n) = v.iter_mut().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h))) {
                            n.text = s.text.clone();
                            n.rich = s.rich.clone();
                            n.name = s.name.clone();
                            n.data = s.data.clone();
                            n.row = s.row.clone();
                        }
                        v
                    }
                    (Some((_, closed)), _) => pieces
                        .iter()
                        .filter(|(i, _)| *i == at)
                        .map(|(_, p)| {
                            // Pieces of an area keep its fill (for joining them again), pieces of a line have none.
                            let mut n = line_shape(p, false, s);
                            if !closed {
                                n.style.clear_fill();
                            }
                            n
                        })
                        .collect(),
                };
                if new.is_empty() {
                    mine.push(s.clone());
                } else {
                    cut = true;
                    mine.extend(new);
                }
            }
            if cut {
                used.push(*id);
                out.extend(mine);
            }
        }
        if used.is_empty() {
            self.set_status(self.t("ops.no_cross"));
            return;
        }
        self.sel = used;
        self.replace_selection(out, false);
    }

    fn offset_apply(&mut self, d: &OffsetDlg) {
        let mut out = Vec::new();
        for s in operands(self) {
            let Some((pts, closed)) = line_of(&s) else { continue };
            // Outwards is right of a counter-clockwise outline.
            let ccw = ops::signed_area(&pts) > 0.0;
            let out_sign = if closed && !ccw { 1.0 } else { -1.0 };
            let dists: Vec<f64> = match d.side {
                Side::Out => vec![out_sign * d.dist],
                Side::In => vec![-out_sign * d.dist],
                Side::Both => vec![out_sign * d.dist, -out_sign * d.dist],
            };
            for dd in dists {
                let o = ops::offset(&pts, closed, dd);
                if o.len() >= 2 {
                    let mut n = line_shape(&o, closed, &s);
                    n.style.fill = None;
                    out.push(n);
                }
            }
        }
        self.replace_selection(out, true);
    }

    fn turn_selection_about(&mut self, deg: f64, about: P) {
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            s.turn_about(deg, about);
        }
        self.glue_moved(&sel);
    }

    fn series_apply(&mut self, d: &SeriesDlg) {
        let originals = self.selected_shapes();
        if originals.is_empty() {
            return;
        }
        let c0 = self.sel_center().unwrap_or((0.0, 0.0));
        let mut copies = Vec::new();
        if d.circle {
            let n = d.count.clamp(2, 500);
            let full = (d.total - 360.0).abs() < 1e-9;
            let step = if full { d.total / f64::from(n) } else { d.total / f64::from(n - 1) };
            for k in 1..n {
                let a = step * f64::from(k);
                for s in &originals {
                    let mut c = s.clone();
                    if d.turn {
                        c.turn_about(a, d.center);
                    } else {
                        let v = shapes::rot((c0.0 - d.center.0, c0.1 - d.center.1), a);
                        let to = (d.center.0 + v.0, d.center.1 + v.1);
                        c.shift((to.0 - c0.0, to.1 - c0.1));
                    }
                    copies.push(c);
                }
            }
        } else {
            for r in 0..d.rows.clamp(1, 200) {
                for col in 0..d.cols.clamp(1, 200) {
                    if r == 0 && col == 0 {
                        continue;
                    }
                    for s in &originals {
                        let mut c = s.clone();
                        c.shift((d.dx * f64::from(col), -d.dy * f64::from(r)));
                        copies.push(c);
                    }
                }
            }
        }
        if copies.is_empty() {
            return;
        }
        self.remember();
        let mut next = self.next_id + 1;
        let mut ids = self.sel.clone();
        for mut s in copies {
            s.link = None;
            s.stuck.clear();
            s.renumber(&mut next);
            ids.push(s.id);
            self.shapes.push(s);
        }
        self.next_id = next - 1;
        self.sel = ids;
    }

    /// The windows of this module.
    pub(crate) fn ops_frame(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        if let Some(mut d) = self.opsui.offset.clone() {
            let (mut ok, mut cancel, mut open) = (false, false, true);
            egui::Window::new(tr(lang, "ops.offset_title")).id(egui::Id::new("sp_ops_offset")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "ops.distance"));
                    ui.add(egui::DragValue::new(&mut d.dist).range(0.01..=1000.0).speed(0.1).max_decimals(2).suffix(" mm"));
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.side, Side::Out, tr(lang, "ops.out"));
                    ui.radio_value(&mut d.side, Side::In, tr(lang, "ops.in"));
                    ui.radio_value(&mut d.side, Side::Both, tr(lang, "ops.both"));
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.button(tr(lang, "dlg.ok")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
            if ok {
                self.offset_apply(&d);
            }
            self.opsui.offset = if ok || cancel || !open { None } else { Some(d) };
        }
        if let Some(mut d) = self.opsui.rotate.clone() {
            let (mut ok, mut cancel, mut open) = (false, false, true);
            egui::Window::new(tr(lang, "ops.rotate_title")).id(egui::Id::new("sp_ops_rotate")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "ops.angle"));
                    ui.add(egui::DragValue::new(&mut d.angle).range(-360.0..=360.0).speed(0.5).max_decimals(3).suffix(" °"));
                });
                ui.label(RichText::new(tr(lang, "ops.angle_hint")).small().weak());
                ui.radio_value(&mut d.around_point, false, tr(lang, "ops.about_center"));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.around_point, true, tr(lang, "ops.about_point"));
                    ui.add_enabled(d.around_point, egui::DragValue::new(&mut d.point.0).speed(0.5).max_decimals(2).prefix("X ").suffix(" mm"));
                    ui.add_enabled(d.around_point, egui::DragValue::new(&mut d.point.1).speed(0.5).max_decimals(2).prefix("Y ").suffix(" mm"));
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.button(tr(lang, "dlg.ok")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
            if ok && d.angle.is_finite() && d.angle.abs() > 1e-9 {
                self.remember();
                let about = if d.around_point { d.point } else { self.sel_center().unwrap_or(d.point) };
                self.turn_selection_about(d.angle, about);
            }
            self.opsui.rotate = if ok || cancel || !open { None } else { Some(d) };
        }
        if let Some(mut d) = self.opsui.series.clone() {
            let (mut ok, mut cancel, mut open) = (false, false, true);
            egui::Window::new(tr(lang, "ops.series_title")).id(egui::Id::new("sp_ops_series")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.circle, false, tr(lang, "ops.grid"));
                    ui.radio_value(&mut d.circle, true, tr(lang, "ops.circle"));
                });
                ui.separator();
                egui::Grid::new("sp_series").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    if d.circle {
                        ui.label(tr(lang, "ops.count"));
                        ui.add(egui::DragValue::new(&mut d.count).range(2..=500));
                        ui.end_row();
                        ui.label(tr(lang, "ops.total"));
                        ui.add(egui::DragValue::new(&mut d.total).range(-360.0..=360.0).speed(1.0).max_decimals(2).suffix(" °"));
                        ui.end_row();
                        ui.label(tr(lang, "ops.center"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut d.center.0).speed(0.5).max_decimals(2).prefix("X ").suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut d.center.1).speed(0.5).max_decimals(2).prefix("Y ").suffix(" mm"));
                        });
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut d.turn, tr(lang, "ops.turn_copies"));
                        ui.end_row();
                    } else {
                        ui.label(tr(lang, "ops.rows"));
                        ui.add(egui::DragValue::new(&mut d.rows).range(1..=200));
                        ui.end_row();
                        ui.label(tr(lang, "ops.cols"));
                        ui.add(egui::DragValue::new(&mut d.cols).range(1..=200));
                        ui.end_row();
                        ui.label(tr(lang, "ops.spacing"));
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut d.dx).speed(0.5).max_decimals(2).prefix("X ").suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut d.dy).speed(0.5).max_decimals(2).prefix("Y ").suffix(" mm"));
                        });
                        ui.end_row();
                    }
                });
                ui.label(RichText::new(tr(lang, if d.circle { "ops.circle_hint" } else { "ops.grid_hint" })).small().weak());
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.button(tr(lang, "dlg.ok")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
            if ok {
                self.series_apply(&d);
            }
            self.opsui.series = if ok || cancel || !open { None } else { Some(d) };
        }
    }

    /// Mouse work of the tools of this module; true when the pointer was taken.
    pub(crate) fn op_tool_input(&mut self, ctx: &egui::Context, resp: &egui::Response, raw: Option<P>, press_raw: Option<P>, mods: egui::Modifiers) -> bool {
        let Some(tool) = self.opsui.tool else { return false };
        let cursor = self.canvas.cursor.map(|c| (f64::from(c.0), f64::from(c.1)));
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        match tool {
            OpTool::Stamp => {
                if resp.clicked()
                    && let Some(c) = cursor
                {
                    match self.opsui.stamp.clone() {
                        Some(m) => self.place_master(&m, c),
                        None => self.set_status(self.t("ops.stamp_hint")),
                    }
                }
            }
            OpTool::Rotate => {
                if self.sel.is_empty() && resp.clicked() {
                    self.sel = raw.and_then(|r| self.shapes.iter().rev().find(|s| s.hit(r, 1.0)).map(|s| s.id)).into_iter().collect();
                    return resp.hovered();
                }
                if resp.clicked()
                    && let Some(c) = cursor
                {
                    self.opsui.pivot = Some(c);
                }
                if resp.drag_started_by(egui::PointerButton::Primary)
                    && let Some(p) = press_raw
                    && !self.sel.is_empty()
                {
                    let c = self.sel_center().unwrap_or(p);
                    if self.opsui.pivot.is_none() {
                        self.opsui.pivot = Some(c);
                    }
                    self.opsui.turn = Some((p, self.shapes.clone(), 0.0));
                }
                if let (Some((start, orig, _)), Some(r), Some(pivot)) = (self.opsui.turn.clone(), raw, self.opsui.pivot) {
                    let a0 = (start.1 - pivot.1).atan2(start.0 - pivot.0);
                    let a1 = (r.1 - pivot.1).atan2(r.0 - pivot.0);
                    let mut deg = (a1 - a0).to_degrees();
                    if !mods.shift {
                        let step = f64::from(self.rot_step.max(0.1));
                        deg = (deg / step).round() * step;
                    }
                    self.shapes = orig.clone();
                    let sel = self.sel.clone();
                    for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
                        s.turn_about(deg, pivot);
                    }
                    self.opsui.turn = Some((start, orig.clone(), deg));
                    self.set_status(format!("{}: {deg:.1}°", self.t("ops.angle").trim_end_matches(':')));
                    if resp.drag_stopped() {
                        self.opsui.turn = None;
                        if orig != self.shapes {
                            self.remember_these(orig);
                            self.glue_moved(&sel);
                        }
                    }
                }
            }
            OpTool::Freeform | OpTool::Pencil => {
                if resp.drag_started_by(egui::PointerButton::Primary)
                    && let Some(p) = press_raw
                {
                    let (s, _, _) = self.snap_full((p.0 as f32, p.1 as f32), &[]);
                    self.opsui.drawn = vec![(f64::from(s.0), f64::from(s.1))];
                }
                if resp.dragged()
                    && let Some(r) = raw
                    && !self.opsui.drawn.is_empty()
                {
                    self.opsui.drawn.push(r);
                }
                if resp.drag_stopped() && self.opsui.drawn.len() >= 2 {
                    let mut pts = std::mem::take(&mut self.opsui.drawn);
                    // The end snaps too.
                    if let Some(last) = pts.last_mut() {
                        let (s, _, _) = self.snap_full((last.0 as f32, last.1 as f32), &[]);
                        *last = (f64::from(s.0), f64::from(s.1));
                    }
                    if tool == OpTool::Freeform {
                        self.finish_freeform(&pts);
                    } else {
                        self.finish_pencil(&pts);
                    }
                }
            }
        }
        resp.hovered()
    }

    /// How near (mm) a stroke must start or end at a point to join it.
    fn join_reach(&self) -> f64 {
        f64::from(8.0 / self.canvas.view.zoom.max(crate::page::ZOOM_MIN))
    }

    fn finish_freeform(&mut self, pts: &[P]) {
        let reach = self.join_reach();
        let (Some(a), Some(b)) = (pts.first(), pts.last()) else { return };
        let closed = pts.len() > 4 && (a.0 - b.0).hypot(a.1 - b.1) <= reach;
        let tol = (0.4 / f64::from(self.canvas.view.zoom.max(0.05))).clamp(0.05, 2.0) * 1.5;
        let mut v = ops::smooth(pts, tol, closed);
        if closed {
            v.pop();
        }
        if v.len() < 2 {
            return;
        }
        self.add_shape(Shape::poly(0, &v, closed && v.len() >= 3), false);
    }

    fn finish_pencil(&mut self, pts: &[P]) {
        let piece = ops::pencil(pts);
        let reach = self.join_reach();
        let near = |p: P, q: P| (p.0 - q.0).hypot(p.1 - q.1) <= reach;
        let (Some(&a), Some(&b)) = (piece.first(), piece.last()) else { return };
        let along = |piece: &[P]| -> Vec<P> {
            match piece {
                [p, m, q] => shapes::arc_points(*p, *m, *q, 24),
                _ => piece.to_vec(),
            }
        };
        // Starting at the end of the last pencil line: it goes on.
        if let Some(id) = self.opsui.pencil_last
            && let Some(i) = self.shapes.iter().position(|s| s.id == id && s.is_open())
        {
            let line = self.shapes[i].outline();
            if let (Some(&first), Some(&end)) = (line.first(), line.last())
                && near(a, end)
            {
                let mut v = line.clone();
                let mut more = along(&piece);
                if let Some(p0) = more.first_mut() {
                    *p0 = end;
                }
                v.extend(more.into_iter().skip(1));
                let closed = near(b, first) && v.len() >= 4;
                if closed {
                    v.pop();
                }
                self.remember();
                let old = self.shapes[i].clone();
                let mut n = Shape::poly(old.id, &v, closed);
                n.style = old.style.clone();
                n.text = old.text.clone();
                self.shapes[i] = n;
                self.sel = vec![old.id];
                if closed {
                    self.opsui.pencil_last = None;
                }
                return;
            }
        }
        let s = match piece.as_slice() {
            [p, m, q] => Shape::arc(0, *p, *m, *q),
            _ => Shape::line(0, a, b),
        };
        self.add_shape(s, false);
        self.opsui.pencil_last = self.sel.first().copied();
    }

    /// Lines of the tools: the stroke being drawn, the pivot.
    pub(crate) fn paint_op_tool(&self, painter: &egui::Painter, to: &dyn Fn(P) -> Pos2) {
        let accent = crate::widgets::accent();
        if self.opsui.drawn.len() >= 2 {
            let pts: Vec<Pos2> = self.opsui.drawn.iter().map(|p| to(*p)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(1.5, accent)));
        }
        if self.opsui.tool == Some(OpTool::Rotate)
            && let Some(p) = self.opsui.pivot
        {
            let q = to(p);
            painter.circle_stroke(q, 6.0, Stroke::new(2.0, accent));
            painter.line_segment([q - egui::vec2(9.0, 0.0), q + egui::vec2(9.0, 0.0)], Stroke::new(1.0, accent));
            painter.line_segment([q - egui::vec2(0.0, 9.0), q + egui::vec2(0.0, 9.0)], Stroke::new(1.0, accent));
            if let Some((_, _, deg)) = &self.opsui.turn {
                painter.text(q + egui::vec2(12.0, -12.0), egui::Align2::LEFT_BOTTOM, format!("{deg:.1}°"), egui::FontId::proportional(13.0), Color32::from_rgb(0, 90, 170));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with(shapes: Vec<Shape>) -> (ShapeApp, Vec<u64>) {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let mut ids = Vec::new();
        for s in shapes {
            a.add_shape(s, false);
            ids.push(a.shapes.last().map_or(0, |s| s.id));
        }
        (a, ids)
    }

    #[test]
    fn area_operations_on_the_page() {
        let (mut a, ids) = app_with(vec![Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (20.0, 20.0)), Shape::from_drag(0, Kind::Ellipse, (5.0, 5.0), (15.0, 15.0))]);
        let n = a.shapes.len();
        a.sel = ids.clone();
        a.run("ops.subtract");
        assert_eq!(a.shapes.len(), n - 1, "two became one");
        let s = a.shapes.iter().find(|s| a.sel.contains(&s.id)).cloned().unwrap_or_default();
        assert_eq!(s.hole_paths().len(), 1, "the circle is a hole");
        assert!(!s.hit((10.0, 10.0), 0.1) && s.hit((2.0, 2.0), 0.1));
        a.undo();
        assert_eq!(a.shapes.len(), n);
        a.sel = ids;
        a.run("ops.fragment");
        assert_eq!(a.sel.len(), 2, "the ring and the circle");
    }

    #[test]
    fn trimmed_pieces_unite_again() {
        let circle = Shape::from_drag(0, Kind::Ellipse, (0.0, 0.0), (20.0, 20.0));
        let (mut a, ids) = app_with(vec![circle, Shape::line(0, (-5.0, 12.0), (25.0, 12.0))]);
        if let Some(c) = a.shapes.iter_mut().find(|s| s.kind == Kind::Ellipse) {
            c.style.fill = Some([200, 30, 30]);
        }
        a.sel = ids;
        a.run("ops.trim");
        let pieces: Vec<Shape> = a.shapes.iter().filter(|s| a.sel.contains(&s.id)).cloned().collect();
        let parts: Vec<u64> = pieces.iter().filter(|s| !s.is_open() && s.style.fill == Some([200, 30, 30])).map(|s| s.id).collect();
        assert_eq!((pieces.len(), parts.len()), (5, 2), "two closed parts and three pieces of the line");
        a.sel = parts;
        a.run("ops.union");
        assert_eq!(a.sel.len(), 1, "one area again");
        let s = a.shapes.iter().find(|s| s.id == a.sel[0]).cloned().unwrap_or_default();
        assert!(!s.is_open() && s.hit((10.0, 5.0), 0.1) && s.hit((10.0, 15.0), 0.1));
        // A line that does not close is reported and left alone.
        let (mut a, ids) = app_with(vec![Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), Shape::from_drag(0, Kind::Rect, (5.0, 5.0), (15.0, 15.0)), Shape::line(0, (30.0, 0.0), (40.0, 0.0))]);
        a.sel = ids;
        a.run("ops.union");
        assert_eq!(a.shapes.len(), 2, "union plus the line");
    }

    /// A rectangle and a construction line (finding 7 of 1.22.8): closed parts, never a shape taken apart for nothing.
    #[test]
    fn a_construction_line_cuts_an_area_into_closed_parts() {
        let mut r = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 25.0));
        r.text = "Raum".into();
        let (mut a, ids) = app_with(vec![r.clone()]);
        r.style.set_pattern(Some("t_concrete"));
        a.shapes[0].style = r.style.clone();
        a.shapes[0].layers = vec![0];
        a.shapes[0].data = vec![shapes::DataField { name: "nr".into(), ..Default::default() }];
        a.sel = ids.clone();
        // Nothing crosses it: it stays, however often.
        for _ in 0..2 {
            a.run("ops.trim");
            assert!(a.shapes.len() == 1 && a.shapes[0].id == ids[0] && a.shapes[0].kind == Kind::Rect);
        }
        a.page.clines.push(crate::page::CLine::new((0.0, 5.0), 30.0));
        a.canvas.selected = Some(crate::canvas::Sel::CLine(0));
        a.run("ops.trim");
        assert_eq!((a.shapes.len(), a.page.clines.len()), (2, 1));
        let area: f64 = a.shapes.iter().map(|s| ops::signed_area(&s.outline()).abs()).sum();
        assert!((area - 1000.0).abs() < 1e-6 && a.shapes.iter().all(|s| !s.is_open() && s.style.pattern.is_some() && s.style.fill == r.style.fill));
        assert_eq!(a.shapes.iter().filter(|s| s.text == "Raum" && s.data.len() == 1).count(), 1);
        assert!(a.shapes.iter().all(|s| s.layers == [0]));
        // A line that ends inside does not divide it.
        let (mut a, ids) = app_with(vec![r, Shape::line(0, (-5.0, 10.0), (20.0, 10.0))]);
        a.sel = ids.clone();
        a.run("ops.trim");
        assert!(a.shapes.iter().any(|s| s.id == ids[0] && s.kind == Kind::Rect));
        assert_eq!(a.shapes.len(), 3, "the line in two pieces");
    }

    #[test]
    fn lines_join_trim_offset_and_series() {
        let (mut a, ids) = app_with(vec![Shape::line(0, (0.0, 0.0), (10.0, 0.0)), Shape::line(0, (10.0, 0.0), (10.0, 10.0))]);
        a.sel = ids;
        a.run("ops.join");
        assert_eq!(a.sel.len(), 1);
        let joined = a.shapes.iter().find(|s| s.id == a.sel[0]).map(|s| s.outline().len());
        assert_eq!(joined, Some(3));
        let (mut a, ids) = app_with(vec![Shape::line(0, (0.0, 5.0), (10.0, 5.0)), Shape::line(0, (5.0, 0.0), (5.0, 10.0))]);
        a.sel = ids.clone();
        a.run("ops.trim");
        assert_eq!(a.sel.len(), 4);
        let (mut a, ids) = app_with(vec![Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0))]);
        a.sel = ids.clone();
        a.offset_apply(&OffsetDlg { dist: 2.0, side: Side::Both });
        assert_eq!(a.sel.len(), 2, "outside and inside");
        let sizes: Vec<f64> = a.shapes.iter().filter(|s| a.sel.contains(&s.id)).map(|s| s.w).collect();
        assert!(sizes.iter().any(|w| (w - 14.0).abs() < 1e-6) && sizes.iter().any(|w| (w - 6.0).abs() < 1e-6), "{sizes:?}");
        a.sel = ids;
        let before = a.shapes.len();
        a.series_apply(&SeriesDlg { circle: false, rows: 2, cols: 3, dx: 15.0, dy: 15.0, count: 6, total: 360.0, center: (0.0, 0.0), turn: true });
        assert_eq!(a.shapes.len(), before + 5);
        a.series_apply(&SeriesDlg { circle: true, rows: 1, cols: 1, dx: 0.0, dy: 0.0, count: 4, total: 360.0, center: (50.0, 50.0), turn: true });
        assert_eq!(a.shapes.len(), before + 5 + 6 * 3, "the six selected, three more times");
    }

    #[test]
    fn pencil_draws_on() {
        let (mut a, _) = app_with(vec![]);
        a.run("draw.pencil");
        assert_eq!(a.opsui.tool, Some(OpTool::Pencil));
        a.finish_pencil(&[(0.0, 0.0), (5.0, 0.0), (10.0, 0.0)]);
        let n = a.shapes.len();
        a.finish_pencil(&[(10.0, 0.0), (10.0, 5.0), (10.0, 10.0)]);
        assert_eq!(a.shapes.len(), n, "goes on with the same shape");
        let last = a.shapes.last().map(|s| s.outline().len());
        assert_eq!(last, Some(3));
        a.run("tool.pointer");
        assert_eq!(a.opsui.tool, None);
    }
}
