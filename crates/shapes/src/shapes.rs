//! Shapes on a page: rectangle, ellipse, line and text, each a box (or, for a line, a length)
//! around a pin point, turned by an angle; their geometry for drawing, picking, handles and
//! snapping; and the undo history.
//!
//! Coordinates are page mm (origin bottom left, y up) in `f64`, angles in degrees counter-clockwise.

use serde::{Deserialize, Serialize};

use crate::style::Style;

/// The kinds of shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Rect,
    Ellipse,
    /// A line from the start (pin − w/2 along the angle) to the end (pin + w/2); `h` is 0.
    Line,
    /// Text only, in a box.
    Text,
}

/// A point in page mm.
pub type P = (f64, f64);

/// One shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub id: u64,
    pub kind: Kind,
    /// Centre of the shape (Visio: PinX/PinY).
    pub pin: P,
    pub w: f64,
    pub h: f64,
    /// Turn around the pin, degrees counter-clockwise.
    pub angle: f64,
    #[serde(default)]
    pub text: String,
    /// Reference point (−1, 0, 1 across and up in the shape's box): shown in Size & Position,
    /// the point that snaps when the shape is moved and the centre it turns around.
    #[serde(default)]
    pub refp: (i8, i8),
    /// Fill, line, corners and text format.
    #[serde(default)]
    pub style: Style,
}

/// The kind of a snap point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKind {
    /// End of a line or corner of a box.
    End,
    /// Middle of a line or an edge.
    Mid,
    /// Centre of a shape.
    Center,
    /// Where two shapes cross.
    Intersection,
}

/// A handle of a selected shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Size handle: (−1, 0 or 1) across, (−1, 0 or 1) up, in the shape's own directions.
    Size(i8, i8),
    /// End of a line: 0 start, 1 end.
    LineEnd(u8),
    /// Turning handle above the top edge.
    Rotate,
}

fn rot(v: P, deg: f64) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Distance from `p` to the segment `a`–`b`.
pub fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 <= 1e-12 {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
    dist(p, (a.0 + t * dx, a.1 + t * dy))
}

/// Where two segments cross, if they do.
pub fn seg_cross(a: P, b: P, c: P, d: P) -> Option<P> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (d.0 - c.0, d.1 - c.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let q = (c.0 - a.0, c.1 - a.1);
    let t = (q.0 * s.1 - q.1 * s.0) / den;
    let u = (q.0 * r.1 - q.1 * r.0) / den;
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some((a.0 + t * r.0, a.1 + t * r.1))
}

impl Shape {
    /// A shape spanning from `a` to `b` (two corners; for a line its two ends).
    pub fn from_drag(id: u64, kind: Kind, a: P, b: P) -> Shape {
        match kind {
            Kind::Line => Shape::line(id, a, b),
            _ => Shape {
                id,
                kind,
                pin: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
                w: (b.0 - a.0).abs(),
                h: (b.1 - a.1).abs(),
                angle: 0.0,
                text: String::new(),
                refp: (0, 0),
                style: Style::default(),
            },
        }
    }

    /// A line from `a` to `b`.
    pub fn line(id: u64, a: P, b: P) -> Shape {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        Shape {
            id,
            kind: Kind::Line,
            pin: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
            w: dx.hypot(dy),
            h: 0.0,
            angle: if dx == 0.0 && dy == 0.0 { 0.0 } else { dy.atan2(dx).to_degrees() },
            text: String::new(),
            refp: (0, 0),
            style: Style::default(),
        }
    }

    /// A point given in the shape's own coordinates (from the pin, before turning) on the page.
    pub fn to_page(&self, local: P) -> P {
        let v = rot(local, self.angle);
        (self.pin.0 + v.0, self.pin.1 + v.1)
    }

    /// A page point in the shape's own coordinates.
    pub fn to_local(&self, p: P) -> P {
        rot((p.0 - self.pin.0, p.1 - self.pin.1), -self.angle)
    }

    /// Start and end of a line.
    pub fn ends(&self) -> (P, P) {
        (self.to_page((-self.w / 2.0, 0.0)), self.to_page((self.w / 2.0, 0.0)))
    }

    /// The four corners of the box (bottom left, bottom right, top right, top left).
    pub fn corners(&self) -> [P; 4] {
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        [self.to_page((-a, -b)), self.to_page((a, -b)), self.to_page((a, b)), self.to_page((-a, b))]
    }

    /// The outline as a closed polygon (ellipses as 72 points); a line gives its two ends.
    pub fn outline(&self) -> Vec<P> {
        match self.kind {
            Kind::Line => {
                let (a, b) = self.ends();
                vec![a, b]
            }
            Kind::Ellipse => (0..72)
                .map(|i| {
                    let t = (i as f64) * std::f64::consts::TAU / 72.0;
                    self.to_page((self.w / 2.0 * t.cos(), self.h / 2.0 * t.sin()))
                })
                .collect(),
            Kind::Rect if self.corner_radius() > 1e-9 => self.rounded(self.corner_radius()),
            Kind::Rect | Kind::Text => self.corners().to_vec(),
        }
    }

    /// The corner radius in effect: at most half the shorter side.
    pub fn corner_radius(&self) -> f64 {
        if self.kind == Kind::Rect { self.style.radius.min(self.w / 2.0).min(self.h / 2.0).max(0.0) } else { 0.0 }
    }

    /// Outline of the box with rounded corners of radius `r` (9 points per corner).
    fn rounded(&self, r: f64) -> Vec<P> {
        let (a, b) = (self.w / 2.0 - r, self.h / 2.0 - r);
        let mut v = Vec::with_capacity(36);
        for (k, (cx, cy)) in [(a, -b), (a, b), (-a, b), (-a, -b)].into_iter().enumerate() {
            let start = -90.0 + 90.0 * k as f64;
            for i in 0..9 {
                let t = (start + 90.0 * f64::from(i) / 8.0).to_radians();
                v.push(self.to_page((cx + r * t.cos(), cy + r * t.sin())));
            }
        }
        v
    }

    /// The edges of the outline as segments.
    pub fn segments(&self) -> Vec<(P, P)> {
        let o = self.outline();
        if self.kind == Kind::Line {
            return vec![(o[0], o[1])];
        }
        (0..o.len()).map(|i| (o[i], o[(i + 1) % o.len()])).collect()
    }

    /// Axis-aligned bounds (x0, y0, x1, y1).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let o = self.outline();
        o.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)))
    }

    /// Whether `p` hits the shape: inside a filled box or ellipse, near a line, within `tol` mm.
    pub fn hit(&self, p: P, tol: f64) -> bool {
        match self.kind {
            Kind::Line => {
                let (a, b) = self.ends();
                seg_dist(p, a, b) <= tol
            }
            // Without fill only the outline (and the text) can be picked, like Visio.
            Kind::Rect | Kind::Ellipse if self.style.fill.is_none() && self.text.trim().is_empty() => self.segments().iter().any(|(a, b)| seg_dist(p, *a, *b) <= tol),
            Kind::Rect | Kind::Text => {
                let l = self.to_local(p);
                l.0.abs() <= self.w / 2.0 + tol && l.1.abs() <= self.h / 2.0 + tol
            }
            Kind::Ellipse => {
                let l = self.to_local(p);
                let (a, b) = (self.w / 2.0 + tol, self.h / 2.0 + tol);
                a > 0.0 && b > 0.0 && (l.0 / a).powi(2) + (l.1 / b).powi(2) <= 1.0
            }
        }
    }

    /// Points to snap to, with their kind.
    pub fn snap_points(&self) -> Vec<(P, PointKind)> {
        match self.kind {
            Kind::Line => {
                let (a, b) = self.ends();
                vec![(a, PointKind::End), (b, PointKind::End), (self.pin, PointKind::Mid)]
            }
            Kind::Rect | Kind::Text => {
                let (a, b) = (self.w / 2.0, self.h / 2.0);
                let mut v: Vec<(P, PointKind)> = self.corners().iter().map(|c| (*c, PointKind::End)).collect();
                for m in [(0.0, -b), (a, 0.0), (0.0, b), (-a, 0.0)] {
                    v.push((self.to_page(m), PointKind::Mid));
                }
                v.push((self.pin, PointKind::Center));
                v
            }
            Kind::Ellipse => {
                let (a, b) = (self.w / 2.0, self.h / 2.0);
                let mut v: Vec<(P, PointKind)> = [(a, 0.0), (0.0, b), (-a, 0.0), (0.0, -b)].iter().map(|m| (self.to_page(*m), PointKind::Mid)).collect();
                v.push((self.pin, PointKind::Center));
                v
            }
        }
    }

    /// Handles of the shape as selected alone: positions on the page. `rot_mm` is how far above
    /// the top edge the turning handle sits.
    pub fn handles(&self, rot_mm: f64) -> Vec<(Handle, P)> {
        if self.kind == Kind::Line {
            let (a, b) = self.ends();
            return vec![(Handle::LineEnd(0), a), (Handle::LineEnd(1), b)];
        }
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        let mut v = Vec::new();
        for (x, y) in [(-1i8, -1i8), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)] {
            v.push((Handle::Size(x, y), self.to_page((a * f64::from(x), b * f64::from(y)))));
        }
        v.push((Handle::Rotate, self.to_page((0.0, b + rot_mm))));
        v
    }

    /// Drag size handle (`hx`, `hy`) to page point `p`: the opposite side stays put. With `keep`
    /// the proportions stay (corner handles).
    pub fn resize(&mut self, hx: i8, hy: i8, p: P, keep: bool) {
        let l = self.to_local(p);
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        // The fixed point in local coordinates.
        let fx = -a * f64::from(hx);
        let fy = -b * f64::from(hy);
        let mut nw = if hx != 0 { (l.0 - fx) * f64::from(hx) } else { self.w };
        let mut nh = if hy != 0 { (l.1 - fy) * f64::from(hy) } else { self.h };
        nw = nw.max(0.0);
        nh = nh.max(0.0);
        if keep && hx != 0 && hy != 0 && self.w > 1e-9 && self.h > 1e-9 {
            let s = (nw / self.w).max(nh / self.h);
            nw = self.w * s;
            nh = self.h * s;
        }
        // New centre: from the fixed point half the new size towards the handle.
        let cx = if hx != 0 { fx + nw / 2.0 * f64::from(hx) } else { 0.0 };
        let cy = if hy != 0 { fy + nh / 2.0 * f64::from(hy) } else { 0.0 };
        self.pin = self.to_page((cx, cy));
        self.w = nw;
        self.h = nh;
    }

    /// Move end `which` (0 start, 1 end) of a line to `p`.
    pub fn move_end(&mut self, which: u8, p: P) {
        let (a, b) = self.ends();
        let (a, b) = if which == 0 { (p, b) } else { (a, p) };
        let text = std::mem::take(&mut self.text);
        let refp = self.refp;
        let style = std::mem::take(&mut self.style);
        *self = Shape { text, refp, style, ..Shape::line(self.id, a, b) };
    }

    /// Turn so that the turning handle points at `p`; with `step` (degrees) in steps.
    pub fn rotate_to(&mut self, p: P, step: Option<f64>) {
        let (dx, dy) = (p.0 - self.pin.0, p.1 - self.pin.1);
        if dx.hypot(dy) < 1e-9 {
            return;
        }
        let mut a = dy.atan2(dx).to_degrees() - 90.0;
        if let Some(s) = step.filter(|s| *s > 0.0) {
            a = (a / s).round() * s;
        }
        self.angle = norm_angle(a);
    }

    /// The shape's own reference point on the page.
    pub fn ref_point(&self) -> P {
        self.reference(self.refp)
    }

    /// Turn to `angle` degrees around the reference point.
    pub fn turn_about_ref(&mut self, angle: f64) {
        let r = self.ref_point();
        self.angle = norm_angle(angle);
        self.set_reference(self.refp, r);
    }

    /// Move by (dx, dy).
    pub fn shift(&mut self, d: P) {
        self.pin = (self.pin.0 + d.0, self.pin.1 + d.1);
    }

    /// The point of reference `r` (−1, 0, 1 across and up) of the box on the page.
    pub fn reference(&self, r: (i8, i8)) -> P {
        self.to_page((self.w / 2.0 * f64::from(r.0), self.h / 2.0 * f64::from(r.1)))
    }

    /// Put reference point `r` at `p`.
    pub fn set_reference(&mut self, r: (i8, i8), p: P) {
        let now = self.reference(r);
        self.shift((p.0 - now.0, p.1 - now.1));
    }

    /// Bring values into safe ranges (they may come from a file).
    pub fn sanitize(&mut self) {
        let fin = |v: f64| if v.is_finite() { v.clamp(-1e9, 1e9) } else { 0.0 };
        self.pin = (fin(self.pin.0), fin(self.pin.1));
        self.w = fin(self.w).abs();
        self.h = if self.kind == Kind::Line { 0.0 } else { fin(self.h).abs() };
        self.angle = norm_angle(fin(self.angle));
        self.text.truncate(10_000);
        self.refp = (self.refp.0.clamp(-1, 1), self.refp.1.clamp(-1, 1));
        self.style.sanitize();
    }
}

/// An angle in −180° < a ≤ 180°.
pub fn norm_angle(a: f64) -> f64 {
    if !a.is_finite() {
        return 0.0;
    }
    let r = (a + 180.0).rem_euclid(360.0) - 180.0;
    if r <= -180.0 + 1e-12 { 180.0 } else { r }
}

/// Intersections of the outlines of two shapes.
pub fn crossings(a: &Shape, b: &Shape) -> Vec<P> {
    let mut out = Vec::new();
    for (p, q) in a.segments() {
        for (r, s) in b.segments() {
            if let Some(x) = seg_cross(p, q, r, s) {
                out.push(x);
            }
        }
    }
    out
}

/// Undo and redo for the shapes of a page: whole states, at most `MAX` back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    undo: Vec<Vec<Shape>>,
    redo: Vec<Vec<Shape>>,
}

impl History {
    pub const MAX: usize = 200;

    /// Remember `before` as the state before a change.
    pub fn push(&mut self, before: Vec<Shape>) {
        self.undo.push(before);
        if self.undo.len() > Self::MAX {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Go back: returns the state to show, given the current one.
    pub fn undo(&mut self, now: Vec<Shape>) -> Option<Vec<Shape>> {
        let prev = self.undo.pop()?;
        self.redo.push(now);
        Some(prev)
    }

    pub fn redo(&mut self, now: Vec<Shape>) -> Option<Vec<Shape>> {
        let next = self.redo.pop()?;
        self.undo.push(now);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: P, b: P) -> bool {
        dist(a, b) < 1e-6
    }

    #[test]
    fn rect_from_drag_and_corners() {
        let s = Shape::from_drag(1, Kind::Rect, (10.0, 40.0), (50.0, 20.0));
        assert!(near(s.pin, (30.0, 30.0)));
        assert_eq!((s.w, s.h), (40.0, 20.0));
        assert!(near(s.corners()[0], (10.0, 20.0)) && near(s.corners()[2], (50.0, 40.0)));
        assert!(s.hit((11.0, 21.0), 0.0) && !s.hit((9.0, 21.0), 0.5));
    }

    #[test]
    fn line_ends_and_hit() {
        let l = Shape::line(2, (0.0, 0.0), (30.0, 40.0));
        assert!((l.w - 50.0).abs() < 1e-9);
        let (a, b) = l.ends();
        assert!(near(a, (0.0, 0.0)) && near(b, (30.0, 40.0)));
        assert!(l.hit((15.0, 20.5), 1.0));
        assert!(!l.hit((15.0, 25.0), 1.0));
        let mut m = l.clone();
        m.move_end(1, (0.0, 10.0));
        assert!(near(m.ends().1, (0.0, 10.0)) && near(m.ends().0, (0.0, 0.0)));
    }

    #[test]
    fn turned_box() {
        let mut s = Shape::from_drag(3, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.angle = 90.0;
        // Now 10 wide and 20 high around (10, 5).
        let (x0, y0, x1, y1) = s.bounds();
        assert!((x1 - x0 - 10.0).abs() < 1e-9 && (y1 - y0 - 20.0).abs() < 1e-9);
        assert!(s.hit((10.0, 14.0), 0.0) && !s.hit((19.0, 5.0), 0.0));
    }

    #[test]
    fn resize_keeps_the_opposite_side() {
        let mut s = Shape::from_drag(4, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.resize(1, 1, (30.0, 20.0), false);
        assert!(near(s.corners()[0], (0.0, 0.0)) && near(s.corners()[2], (30.0, 20.0)));
        s.resize(-1, 0, (-10.0, 99.0), false);
        assert!((s.w - 40.0).abs() < 1e-9 && (s.h - 20.0).abs() < 1e-9);
        assert!(near(s.corners()[1], (30.0, 0.0)));
        // Turned shape: resizing works along its own axes.
        let mut t = Shape::from_drag(5, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        t.angle = 90.0;
        let fixed = t.corners()[0];
        let p = t.to_page((20.0, 10.0));
        t.resize(1, 1, p, false);
        assert!(near(t.corners()[0], fixed));
        assert!((t.w - 30.0).abs() < 1e-9 && (t.h - 15.0).abs() < 1e-9);
        // Proportional.
        let mut k = Shape::from_drag(6, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        k.resize(1, 1, (40.0, 12.0), true);
        assert!((k.w - 40.0).abs() < 1e-9 && (k.h - 20.0).abs() < 1e-9);
    }

    #[test]
    fn rotate_and_reference() {
        let mut s = Shape::from_drag(7, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.rotate_to((0.0, 5.0), None);
        assert!((s.angle - 90.0).abs() < 1e-9);
        s.rotate_to((10.0 + 10.0, 5.0 + 9.0), Some(15.0));
        assert!((s.angle - -45.0).abs() < 1e-9);
        let mut r = Shape::from_drag(8, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        assert!(near(r.reference((-1, -1)), (0.0, 0.0)));
        r.set_reference((-1, -1), (5.0, 5.0));
        assert!(near(r.pin, (15.0, 10.0)));
        assert_eq!(norm_angle(270.0), -90.0);
        assert_eq!(norm_angle(-180.0), 180.0);
    }

    #[test]
    fn turning_about_the_reference_point() {
        let mut s = Shape::from_drag(13, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.refp = (-1, -1);
        s.turn_about_ref(90.0);
        // The bottom left corner stayed where it was.
        assert!(near(s.ref_point(), (0.0, 0.0)));
        assert!(near(s.pin, (-5.0, 10.0)));
        let mut l = Shape::line(14, (0.0, 0.0), (10.0, 0.0));
        l.refp = (1, 0);
        l.move_end(0, (2.0, 0.0));
        assert_eq!(l.refp, (1, 0), "moving an end keeps the reference point");
    }

    #[test]
    fn snap_points_and_crossings() {
        let s = Shape::from_drag(9, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        let pts = s.snap_points();
        assert_eq!(pts.iter().filter(|p| p.1 == PointKind::End).count(), 4);
        assert!(pts.iter().any(|p| p.1 == PointKind::Center && near(p.0, (10.0, 5.0))));
        let l = Shape::line(10, (-5.0, 5.0), (25.0, 5.0));
        let x = crossings(&s, &l);
        assert_eq!(x.len(), 2);
        assert!(x.iter().any(|p| near(*p, (0.0, 5.0))) && x.iter().any(|p| near(*p, (20.0, 5.0))));
        assert!(seg_cross((0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)).is_none());
        let e = Shape::from_drag(11, Kind::Ellipse, (0.0, 0.0), (20.0, 10.0));
        assert!(e.hit((10.0, 5.0), 0.0) && !e.hit((0.5, 0.5), 0.0));
    }

    #[test]
    fn rounded_corners_and_unfilled_pick() {
        let mut s = Shape::from_drag(15, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.style.radius = 50.0;
        assert_eq!(s.corner_radius(), 5.0, "at most half the shorter side");
        let o = s.outline();
        assert_eq!(o.len(), 36);
        assert!(o.iter().all(|p| p.0 >= -1e-9 && p.0 <= 20.0 + 1e-9 && p.1 >= -1e-9 && p.1 <= 10.0 + 1e-9));
        assert!(!o.iter().any(|p| near(*p, (0.0, 0.0))), "the corner is cut");
        s.style.fill = None;
        assert!(!s.hit((10.0, 5.0), 0.5), "no fill: the inside does not pick");
        assert!(s.hit((10.0, 0.2), 0.5));
        s.text = "A".into();
        assert!(s.hit((10.0, 5.0), 0.5), "with text it does");
        let mut l = Shape::line(16, (0.0, 0.0), (10.0, 0.0));
        l.style.end.kind = crate::style::EndKind::Filled;
        l.move_end(1, (20.0, 0.0));
        assert_eq!(l.style.end.kind, crate::style::EndKind::Filled, "moving an end keeps the format");
    }

    #[test]
    fn history_undo_redo() {
        let mut h = History::default();
        let a = vec![];
        let b = vec![Shape::line(1, (0.0, 0.0), (1.0, 0.0))];
        h.push(a.clone());
        assert_eq!(h.undo(b.clone()), Some(a.clone()));
        assert_eq!(h.redo(a.clone()), Some(b.clone()));
        assert!(h.can_undo() && !h.can_redo());
        h.push(b);
        assert!(!h.can_redo());
    }

    #[test]
    fn json_round_trip_and_sanitize() {
        let s = Shape { text: "Pumpe".into(), ..Shape::from_drag(12, Kind::Ellipse, (0.0, 0.0), (5.0, 3.0)) };
        let back: Shape = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let mut bad = Shape { w: f64::NAN, angle: 720.0, ..s };
        bad.sanitize();
        assert_eq!((bad.w, bad.angle), (0.0, 0.0));
    }
}
