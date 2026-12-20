//! Anordnen › Reihe…: copies of the selection (or the selected objects themselves) in a
//! rectangular grid, around a centre or along a line or curve, as in AutoCAD's arrays. The
//! copies are plain shapes (no array that stays editable as a whole).

use std::collections::HashMap;

use egui::{Color32, Stroke};

use crate::shapes::{self, Kind, P, Shape};
use crate::{ShapeApp, tr};

/// Most shapes one array may make.
const MAX_SHAPES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ArrKind {
    Rect,
    Polar,
    Path,
}

/// What a click on the page picks for the dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pick {
    Center,
    Path,
}

/// The settings of the Reihe dialog (lengths in page mm).
#[derive(Clone, Debug)]
pub(crate) struct ArrayDlg {
    pub kind: ArrKind,
    /// Vervielfältigen (copies of the selection as a unit) or Nur anordnen (the selected objects).
    pub copy: bool,
    pub cols: u32,
    pub rows: u32,
    /// Distance between columns and between rows (centre to centre); rows go up when positive.
    pub dx: f64,
    pub dy: f64,
    /// Turn of the whole grid, degrees.
    pub tilt: f64,
    /// Number of items around the centre or along the path (the original counts).
    pub count: u32,
    pub center: Option<P>,
    /// The angle is the whole angle filled (else the angle between two items).
    pub total: bool,
    pub angle: f64,
    /// The items turn with the angle (polar) or with the path (path).
    pub rotate: bool,
    pub path: Option<u64>,
    /// Along the path: spread evenly (else a fixed distance).
    pub even: bool,
    pub dist: f64,
    pub pick: Option<Pick>,
}

/// Where an item goes: its reference point (middle of its box) and its turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slot {
    pub at: P,
    pub turn: f64,
}

fn rot(v: P, deg: f64) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

/// The points of a path shape and whether it is closed.
pub(crate) fn path_points(s: &Shape) -> (Vec<P>, bool) {
    if s.kind == Kind::Line {
        let (a, b) = s.ends();
        return (vec![a, b], false);
    }
    if s.is_open() || s.link.is_some() {
        return (s.path(), false);
    }
    (s.outline(), true)
}

/// Point and direction (degrees) at distance `d` along `pts` (closed: back to the start).
fn along(pts: &[P], closed: bool, d: f64) -> Option<(P, f64)> {
    let mut v: Vec<P> = pts.to_vec();
    if closed && let Some(f) = pts.first() {
        v.push(*f);
    }
    let mut left = d.max(0.0);
    let mut last = None;
    for w in v.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if len < 1e-12 {
            continue;
        }
        let dir = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
        if left <= len {
            let t = left / len;
            return Some(((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), dir));
        }
        left -= len;
        last = Some((b, dir));
    }
    last
}

fn length(pts: &[P], closed: bool) -> f64 {
    let mut l: f64 = pts.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    if closed && let (Some(a), Some(b)) = (pts.first(), pts.last()) {
        l += (a.0 - b.0).hypot(a.1 - b.1);
    }
    l
}

/// The slots of an array: `n` items (`None`: as many as the settings say), the first one's
/// reference point at `base`; `path` the points of the path and whether it is closed.
pub(crate) fn slots(d: &ArrayDlg, n: Option<usize>, base: P, path: Option<(&[P], bool)>) -> Vec<Slot> {
    match d.kind {
        ArrKind::Rect => {
            let cols = d.cols.clamp(1, 1000) as usize;
            let n = n.unwrap_or(cols * d.rows.clamp(1, 1000) as usize).min(MAX_SHAPES);
            (0..n)
                .map(|k| {
                    let off = rot(((k % cols) as f64 * d.dx, (k / cols) as f64 * d.dy), d.tilt);
                    Slot { at: (base.0 + off.0, base.1 + off.1), turn: 0.0 }
                })
                .collect()
        }
        ArrKind::Polar => {
            let Some(c) = d.center else { return Vec::new() };
            let n = n.unwrap_or(d.count.clamp(1, 1000) as usize).min(MAX_SHAPES);
            let step = if d.total {
                if (d.angle.abs() - 360.0).abs() < 1e-9 { d.angle / n as f64 } else { d.angle / (n.max(2) - 1) as f64 }
            } else {
                d.angle
            };
            (0..n)
                .map(|k| {
                    let a = step * k as f64;
                    let v = rot((base.0 - c.0, base.1 - c.1), a);
                    Slot { at: (c.0 + v.0, c.1 + v.1), turn: if d.rotate { a } else { 0.0 } }
                })
                .collect()
        }
        ArrKind::Path => {
            let Some((pts, closed)) = path else { return Vec::new() };
            let l = length(pts, closed);
            if pts.len() < 2 || l < 1e-9 {
                return Vec::new();
            }
            let (count, gap) = if d.even {
                let c = n.unwrap_or(d.count.clamp(1, 1000) as usize).max(1);
                let parts = if closed { c } else { c.max(2) - 1 };
                (c, l / parts as f64)
            } else {
                let gap = d.dist.max(0.01);
                let fit = (l / gap).floor() as usize + 1;
                (n.unwrap_or(fit).min(fit.max(1)), gap)
            };
            let count = count.min(MAX_SHAPES);
            let first = along(pts, closed, 0.0).map_or(0.0, |(_, a)| a);
            (0..count)
                .filter_map(|k| {
                    let (p, a) = along(pts, closed, gap * k as f64)?;
                    Some(Slot { at: p, turn: if d.rotate { a - first } else { 0.0 } })
                })
                .collect()
        }
    }
}

fn bounds_of(shapes: &[Shape]) -> Option<(f64, f64, f64, f64)> {
    shapes.iter().map(Shape::bounds).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

fn middle(b: (f64, f64, f64, f64)) -> P {
    ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0)
}

/// Move `s` so that `from` comes to `slot.at`, turned by the slot's turn around it.
fn place(s: &mut Shape, from: P, slot: Slot) {
    s.shift((slot.at.0 - from.0, slot.at.1 - from.1));
    if slot.turn.abs() > 1e-9 {
        s.turn_about(slot.turn, slot.at);
    }
}

/// Fresh ids for a copy of `unit`; connectors glued inside the unit stay glued to the copies,
/// glue to anything outside is let go.
fn copy_unit(unit: &[Shape], next: &mut u64) -> Vec<Shape> {
    let mut out: Vec<Shape> = unit.to_vec();
    let mut map: HashMap<u64, u64> = HashMap::new();
    for s in &mut out {
        let old = s.id;
        s.renumber(next);
        map.insert(old, s.id);
    }
    for s in &mut out {
        if let Some(l) = s.link.as_mut() {
            for end in [&mut l.begin, &mut l.end] {
                let new = end.as_ref().and_then(|g| map.get(&g.shape).copied());
                match new {
                    Some(id) => {
                        if let Some(g) = end.as_mut() {
                            g.shape = id;
                        }
                    }
                    None => *end = None,
                }
            }
        }
    }
    out
}

/// The selected objects in the order they are placed: top to bottom (in bands of 5 mm), then left
/// to right.
pub(crate) fn reading_order(items: &mut [Shape]) {
    items.sort_by(|a, b| {
        let (ba, bb) = (a.bounds(), b.bounds());
        let (ra, rb) = ((-ba.3 / 5.0).round(), (-bb.3 / 5.0).round());
        ra.total_cmp(&rb).then(ba.0.total_cmp(&bb.0))
    });
}

/// The result of an array: shapes that change (by id) and new shapes.
#[derive(Default)]
pub(crate) struct Outcome {
    pub changed: Vec<Shape>,
    pub added: Vec<Shape>,
}

/// Work out an array on `sel` (the selected shapes) with `path` the path's points.
pub(crate) fn build(d: &ArrayDlg, sel: &[Shape], path: Option<(&[P], bool)>, next: &mut u64) -> Outcome {
    let mut out = Outcome::default();
    let Some(b) = bounds_of(sel) else { return out };
    if d.copy {
        let base = middle(b);
        let slots = slots(d, None, base, path);
        let per = sel.len().max(1);
        for (k, slot) in slots.into_iter().enumerate() {
            if out.added.len() + per > MAX_SHAPES {
                break;
            }
            // The first item is the selection itself: it stays, along a path it moves to the start.
            if k == 0 {
                if d.kind == ArrKind::Path {
                    for s in sel {
                        let mut m = s.clone();
                        place(&mut m, base, slot);
                        out.changed.push(m);
                    }
                }
                continue;
            }
            for mut c in copy_unit(sel, next) {
                place(&mut c, base, slot);
                out.added.push(c);
            }
        }
    } else {
        let mut items: Vec<Shape> = sel.to_vec();
        reading_order(&mut items);
        let first = items.first().map(|s| middle(s.bounds())).unwrap_or_default();
        let slots = slots(d, Some(items.len()), first, path);
        for (s, slot) in items.iter().zip(slots) {
            let mut m = s.clone();
            place(&mut m, middle(s.bounds()), slot);
            out.changed.push(m);
        }
    }
    out
}

impl ShapeApp {
    /// Anordnen › Reihe…
    pub(crate) fn open_array(&mut self) {
        let sel = self.selected_shapes();
        let Some(b) = bounds_of(&sel) else {
            self.set_status(self.t("arr.need_selection"));
            return;
        };
        let (w, h) = (b.2 - b.0, b.3 - b.1);
        let keep = self.array.take().or_else(|| self.array_last.clone());
        self.array = Some(ArrayDlg {
            pick: None,
            path: None,
            ..keep.unwrap_or(ArrayDlg {
                kind: ArrKind::Rect,
                copy: true,
                cols: 3,
                rows: 2,
                dx: (w + 10.0).max(5.0),
                dy: -(h + 10.0).max(5.0),
                tilt: 0.0,
                count: 6,
                center: None,
                total: true,
                angle: 360.0,
                rotate: true,
                path: None,
                even: true,
                dist: (w + 10.0).max(5.0),
                pick: None,
            })
        });
    }

    fn array_path(&self, d: &ArrayDlg) -> Option<(Vec<P>, bool)> {
        let s = self.shapes.iter().find(|s| Some(s.id) == d.path)?;
        Some(path_points(s))
    }

    /// The array as it would come out (for the preview and to apply it).
    fn array_outcome(&self, d: &ArrayDlg, next: &mut u64) -> Outcome {
        // The path itself never takes part.
        let sel: Vec<Shape> = self.selected_shapes().into_iter().filter(|s| Some(s.id) != d.path || d.kind != ArrKind::Path).collect();
        let path = self.array_path(d);
        build(d, &sel, path.as_ref().map(|(p, c)| (p.as_slice(), *c)), next)
    }

    fn apply_array(&mut self, d: &ArrayDlg) {
        let mut next = self.next_id + 1;
        let out = self.array_outcome(d, &mut next);
        if out.added.is_empty() && out.changed.is_empty() {
            self.set_status(self.t("arr.nothing"));
            return;
        }
        self.remember();
        for c in &out.changed {
            if let Some(s) = self.shapes.iter_mut().find(|s| s.id == c.id) {
                *s = c.clone();
            }
        }
        let mut added = out.added;
        self.fresh_copy_names(&mut added);
        let n = added.len();
        for s in added {
            self.sel.push(s.id);
            self.shapes.push(s);
        }
        self.next_id = next - 1;
        self.set_status(self.t("arr.done").replace("{n}", &n.to_string()));
    }

    /// A click on the page while the dialog waits for the centre or the path. True when taken.
    pub(crate) fn array_pick(&mut self, p: P, snapped: P) -> bool {
        let Some(pick) = self.array.as_ref().and_then(|a| a.pick) else { return false };
        let hit = self.shape_at(p);
        if let Some(a) = self.array.as_mut() {
            match pick {
                Pick::Center => a.center = Some(snapped),
                Pick::Path => a.path = hit,
            }
            a.pick = None;
        }
        true
    }

    /// The preview: outlines of where the shapes would go.
    pub(crate) fn paint_array_preview(&self, painter: &egui::Painter, center: (f32, f32)) {
        let Some(d) = self.array.as_ref() else { return };
        let v = self.canvas.view;
        let to = |q: P| {
            let s = v.to_screen(center, (q.0 as f32, q.1 as f32));
            egui::pos2(s.0, s.1)
        };
        let col = Color32::from_rgba_unmultiplied(30, 120, 230, 200);
        if let Some(c) = d.center.filter(|_| d.kind == ArrKind::Polar) {
            let p = to(c);
            painter.line_segment([p + egui::vec2(-6.0, 0.0), p + egui::vec2(6.0, 0.0)], Stroke::new(1.5, col));
            painter.line_segment([p + egui::vec2(0.0, -6.0), p + egui::vec2(0.0, 6.0)], Stroke::new(1.5, col));
        }
        let mut next = self.next_id + 1;
        let out = self.array_outcome(d, &mut next);
        for s in out.added.iter().chain(out.changed.iter()) {
            let parts = if s.kind == Kind::Group { s.leaves() } else { vec![s.clone()] };
            for part in parts.iter().take(200) {
                let mut pts: Vec<egui::Pos2> = part.outline().into_iter().map(to).collect();
                if pts.len() < 2 {
                    continue;
                }
                if !part.is_open()
                    && let Some(f) = pts.first().copied()
                {
                    pts.push(f);
                }
                painter.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.2, col), 5.0, 3.0));
            }
        }
    }

    /// The Reihe dialog.
    pub(crate) fn array_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.array.take() else { return };
        let lang = self.lang;
        let page = self.page.clone();
        let unit = page.unit;
        let suffix = format!(" {}", unit.symbol());
        let to_len = |v: f64| f64::from(page.to_drawing(v as f32) / unit.mm());
        let from_len = |v: f64| f64::from(page.to_page((v * f64::from(unit.mm())) as f32));
        let path_name = d.path.and_then(|id| self.shapes.iter().find(|s| s.id == id)).map(|s| self.shape_name(s));
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(tr(lang, "arr.title")).id(egui::Id::new("sp_array_window")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut d.kind, ArrKind::Rect, tr(lang, "arr.rect"));
                ui.selectable_value(&mut d.kind, ArrKind::Polar, tr(lang, "arr.polar"));
                ui.selectable_value(&mut d.kind, ArrKind::Path, tr(lang, "arr.path"));
            });
            ui.separator();
            ui.radio_value(&mut d.copy, true, tr(lang, "arr.copy"));
            ui.radio_value(&mut d.copy, false, tr(lang, "arr.arrange"));
            ui.separator();
            let len = |ui: &mut egui::Ui, v: &mut f64| {
                let mut x = to_len(*v);
                if ui.add(egui::DragValue::new(&mut x).speed(0.5).max_decimals(3).suffix(suffix.clone())).changed() && x.is_finite() {
                    *v = from_len(x);
                }
            };
            egui::Grid::new("sp_array_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| match d.kind {
                ArrKind::Rect => {
                    ui.label(tr(lang, "arr.cols"));
                    ui.add(egui::DragValue::new(&mut d.cols).range(1..=1000));
                    ui.end_row();
                    if d.copy {
                        ui.label(tr(lang, "arr.rows"));
                        ui.add(egui::DragValue::new(&mut d.rows).range(1..=1000));
                        ui.end_row();
                    }
                    ui.label(tr(lang, "arr.dx"));
                    len(ui, &mut d.dx);
                    ui.end_row();
                    ui.label(tr(lang, "arr.dy"));
                    len(ui, &mut d.dy);
                    ui.end_row();
                    ui.label(tr(lang, "arr.tilt"));
                    ui.add(egui::DragValue::new(&mut d.tilt).speed(0.5).range(-360.0..=360.0).suffix(" °"));
                    ui.end_row();
                }
                ArrKind::Polar => {
                    ui.label(tr(lang, "arr.center"));
                    ui.horizontal(|ui| {
                        match d.center {
                            Some(c) => {
                                let (x, y) = (page.show_coord(c.0 as f32, false), page.show_coord(c.1 as f32, true));
                                ui.label(format!("{} / {}{suffix}", crate::page::trim_num(x), crate::page::trim_num(y)));
                            }
                            None => {
                                ui.label("–");
                            }
                        }
                        if ui.selectable_label(d.pick == Some(Pick::Center), tr(lang, "arr.pick")).on_hover_text(tr(lang, "arr.pick_center_tip")).clicked() {
                            d.pick = if d.pick == Some(Pick::Center) { None } else { Some(Pick::Center) };
                        }
                    });
                    ui.end_row();
                    if d.copy {
                        ui.label(tr(lang, "arr.count"));
                        ui.add(egui::DragValue::new(&mut d.count).range(1..=1000));
                        ui.end_row();
                    }
                    ui.label(tr(lang, "arr.angle_is"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.total, true, tr(lang, "arr.total"));
                        ui.radio_value(&mut d.total, false, tr(lang, "arr.step"));
                    });
                    ui.end_row();
                    ui.label(tr(lang, "arr.angle"));
                    ui.add(egui::DragValue::new(&mut d.angle).speed(0.5).range(-3600.0..=3600.0).suffix(" °"));
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut d.rotate, tr(lang, "arr.rotate"));
                    ui.end_row();
                }
                ArrKind::Path => {
                    ui.label(tr(lang, "arr.path_shape"));
                    ui.horizontal(|ui| {
                        ui.label(path_name.clone().unwrap_or_else(|| "–".into()));
                        if ui.selectable_label(d.pick == Some(Pick::Path), tr(lang, "arr.pick")).on_hover_text(tr(lang, "arr.pick_path_tip")).clicked() {
                            d.pick = if d.pick == Some(Pick::Path) { None } else { Some(Pick::Path) };
                        }
                    });
                    ui.end_row();
                    ui.label(tr(lang, "arr.spread"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.even, true, tr(lang, "arr.even"));
                        ui.radio_value(&mut d.even, false, tr(lang, "arr.distance"));
                    });
                    ui.end_row();
                    if d.even {
                        if d.copy {
                            ui.label(tr(lang, "arr.count"));
                            ui.add(egui::DragValue::new(&mut d.count).range(1..=1000));
                            ui.end_row();
                        }
                    } else {
                        ui.label(tr(lang, "arr.dist"));
                        len(ui, &mut d.dist);
                        ui.end_row();
                    }
                    ui.label("");
                    ui.checkbox(&mut d.rotate, tr(lang, "arr.align"));
                    ui.end_row();
                }
            });
            if d.pick.is_some() {
                ui.label(egui::RichText::new(tr(lang, "arr.picking")).small().color(crate::widgets::accent()));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                apply = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if apply {
            self.apply_array(&d);
            d.pick = None;
            // Settings stay for the next time; the dialog closes.
            self.array_last = Some(d);
            return;
        }
        if open && !cancel {
            self.array = Some(d);
        } else {
            d.pick = None;
            self.array_last = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glue::{Glue, Link};

    fn dlg(kind: ArrKind) -> ArrayDlg {
        ArrayDlg {
            kind,
            copy: true,
            cols: 3,
            rows: 2,
            dx: 20.0,
            dy: -10.0,
            tilt: 0.0,
            count: 4,
            center: Some((0.0, 0.0)),
            total: true,
            angle: 360.0,
            rotate: true,
            path: None,
            even: true,
            dist: 5.0,
            pick: None,
        }
    }

    #[test]
    fn rectangular_slots() {
        let s = slots(&dlg(ArrKind::Rect), None, (0.0, 0.0), None);
        assert_eq!(s.len(), 6);
        assert_eq!(s[2].at, (40.0, 0.0));
        assert_eq!(s[3].at, (0.0, -10.0));
        let mut t = dlg(ArrKind::Rect);
        t.tilt = 90.0;
        let s = slots(&t, None, (0.0, 0.0), None);
        assert!(s[1].at.0.abs() < 1e-9 && (s[1].at.1 - 20.0).abs() < 1e-9, "turned grid");
    }

    #[test]
    fn polar_slots() {
        let s = slots(&dlg(ArrKind::Polar), None, (10.0, 0.0), None);
        assert_eq!(s.len(), 4);
        assert!(s[1].at.0.abs() < 1e-9 && (s[1].at.1 - 10.0).abs() < 1e-9);
        assert!((s[1].turn - 90.0).abs() < 1e-9);
        let mut half = dlg(ArrKind::Polar);
        half.angle = 180.0;
        half.count = 3;
        let s = slots(&half, None, (10.0, 0.0), None);
        assert!((s[2].at.0 + 10.0).abs() < 1e-9, "the last at the end of the angle");
    }

    #[test]
    fn path_slots() {
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let s = slots(&dlg(ArrKind::Path), None, (0.0, 0.0), Some((&pts, false)));
        assert_eq!(s.len(), 4);
        assert!((s[3].at.0 - 10.0).abs() < 1e-9 && (s[3].at.1 - 10.0).abs() < 1e-9);
        assert!((s[3].turn - 90.0).abs() < 1e-9, "turned with the path");
        let mut fixed = dlg(ArrKind::Path);
        fixed.even = false;
        let s = slots(&fixed, None, (0.0, 0.0), Some((&pts, false)));
        assert_eq!(s.len(), 5, "0, 5, 10, 15, 20");
    }

    #[test]
    fn copies_keep_their_glue_inside() {
        let a = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        let b = Shape::from_drag(2, Kind::Rect, (20.0, 0.0), (30.0, 10.0));
        let mut c = Shape::poly(3, &[(10.0, 5.0), (20.0, 5.0)], false);
        c.link = Some(Link { begin: Some(Glue::point(1, 1)), end: Some(Glue::point(9, 0)), ..Link::default() });
        let mut next = 10;
        let out = build(&dlg(ArrKind::Rect), &[a, b, c], None, &mut next);
        assert_eq!(out.added.len(), 15, "five copies of three shapes");
        let conn = out.added.iter().find(|s| s.link.is_some()).unwrap_or_else(|| panic!("connector copy"));
        let l = conn.link.as_ref().unwrap_or_else(|| panic!("link"));
        let first = out.added.iter().find(|s| s.kind == Kind::Rect).map(|s| s.id);
        assert_eq!(l.begin.as_ref().map(|g| g.shape), first, "glued to the copy");
        assert!(l.end.is_none(), "glue outside the unit is let go");
        assert!(out.added.iter().all(|s| s.id >= 10));
    }

    #[test]
    fn arranging_takes_the_reading_order() {
        let a = Shape::from_drag(1, Kind::Rect, (50.0, 0.0), (60.0, 10.0));
        let b = Shape::from_drag(2, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        let c = Shape::from_drag(3, Kind::Rect, (30.0, 40.0), (40.0, 50.0));
        let mut d = dlg(ArrKind::Rect);
        d.copy = false;
        d.cols = 3;
        let mut next = 10;
        let out = build(&d, &[a, b, c], None, &mut next);
        assert!(out.added.is_empty());
        let at = |id: u64| out.changed.iter().find(|s| s.id == id).map(|s| s.pin).unwrap_or_default();
        // Top one first, then left to right: 3 stays, 2 next to it, 1 after.
        assert_eq!(at(3), (35.0, 45.0));
        assert_eq!(at(2), (55.0, 45.0));
        assert_eq!(at(1), (75.0, 45.0));
    }
}
