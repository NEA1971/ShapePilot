//! Dimensions (Bemaßung, 1.22): a group whose members – extension lines, dimension line, arrows
//! and text – are drawn from a [`Dim`]: what is measured, where the dimension line runs and how
//! it looks. Being a group of plain shapes it is painted, printed and exported like any other.
//!
//! The measured points can hang on shapes ([`On`]); [`follow`] redraws a dimension after its
//! shapes moved or changed, after it was dragged itself, or when the scale or the look changed.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::page::Unit;
use crate::shapes::{Kind, P, Shape, circle3, norm_angle, rot, seg_dist};
use crate::sheet::{Behavior, DoubleClick, GroupSelect};
use crate::style::{BLACK, Rgb, Style, TextStyle};

/// Points closer than this (mm) are the same.
const EPS: f64 = 1e-6;
/// How near a picked point must be to a point of a shape to hang on it (the pointer works in
/// single precision).
const TOUCH: f64 = 0.02;
/// Most measured points a dimension can have.
const MAX_PTS: usize = 3;

/// What is measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DimKind {
    /// Across or up (see [`Dim::vertical`]).
    #[default]
    Linear,
    /// Along the line through both points.
    Aligned,
    /// Vertex, point on one leg, point on the other.
    Angle,
    /// Centre and a point on the circle.
    Radius,
    Diameter,
}

/// How a dimension line ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrow {
    #[default]
    Filled,
    Open,
    /// A stroke at 45°.
    Slash,
}

impl Arrow {
    pub const ALL: [Arrow; 3] = [Arrow::Filled, Arrow::Open, Arrow::Slash];
}

/// How dimensions look: the drawing's settings, or a dimension's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DimStyle {
    pub font: String,
    pub size_pt: f64,
    pub color: Rgb,
    /// Line width, mm.
    pub line_w: f64,
    pub arrow: Arrow,
    /// Length of the arrows, mm.
    pub arrow_len: f64,
    pub decimals: u8,
    pub unit: Unit,
    /// Write the unit behind the value.
    pub show_unit: bool,
    /// Extension lines: how far from the point they start, how far they go over the line, mm.
    pub gap: f64,
    pub over: f64,
    /// Distance between the lines of a baseline dimension, mm.
    pub step: f64,
}

impl Default for DimStyle {
    fn default() -> Self {
        DimStyle {
            font: String::new(),
            size_pt: 10.0,
            color: BLACK,
            line_w: 0.18,
            arrow: Arrow::Filled,
            arrow_len: 3.0,
            decimals: 0,
            unit: Unit::Mm,
            show_unit: false,
            gap: 0.0,
            over: 2.0,
            step: 8.0,
        }
    }
}

impl DimStyle {
    pub fn is_default(&self) -> bool {
        *self == DimStyle::default()
    }

    pub fn sanitize(&mut self) {
        let d = DimStyle::default();
        let f = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.size_pt = f(self.size_pt, 1.0, 200.0, d.size_pt);
        self.line_w = f(self.line_w, 0.01, 10.0, d.line_w);
        self.arrow_len = f(self.arrow_len, 0.2, 50.0, d.arrow_len);
        self.gap = f(self.gap, 0.0, 100.0, d.gap);
        self.over = f(self.over, 0.0, 100.0, d.over);
        self.step = f(self.step, 1.0, 200.0, d.step);
        self.decimals = self.decimals.min(6);
        self.font = self.font.chars().take(200).collect();
    }
}

/// Where a measured point hangs: on point `point` of the shape's snap points (of `count`), else
/// at a part of its box.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct On {
    pub shape: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<usize>,
    pub count: usize,
    pub part: P,
}

/// A measured point, in the dimension's own coordinates (as the members of a group).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Anchor {
    pub at: P,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<On>,
}

impl Anchor {
    pub fn free(at: P) -> Anchor {
        Anchor { at, to: None }
    }
}

/// What makes a group a dimension.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dim {
    pub kind: DimKind,
    pub pts: Vec<Anchor>,
    /// A point the dimension line runs through (radius, diameter: where the text is).
    pub pos: P,
    /// [`DimKind::Linear`]: measures up instead of across.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub vertical: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// Written instead of the measured value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Its own look instead of the drawing's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<DimStyle>,
}

impl Dim {
    pub fn sanitize(&mut self) {
        let fin = |v: f64| if v.is_finite() { v.clamp(-1e9, 1e9) } else { 0.0 };
        self.pts.truncate(MAX_PTS);
        for a in &mut self.pts {
            a.at = (fin(a.at.0), fin(a.at.1));
            if let Some(o) = &mut a.to {
                o.part = (fin(o.part.0), fin(o.part.1));
            }
        }
        self.pos = (fin(self.pos.0), fin(self.pos.1));
        for t in [&mut self.before, &mut self.after] {
            *t = t.chars().take(200).collect();
        }
        if let Some(t) = &mut self.text {
            *t = t.chars().take(200).collect();
        }
        if let Some(l) = &mut self.look {
            l.sanitize();
        }
    }

    /// How many points it needs.
    pub fn wants(kind: DimKind) -> usize {
        if kind == DimKind::Angle { 3 } else { 2 }
    }

    /// Mirror the own coordinates.
    pub(crate) fn flip(&mut self, horizontal: bool) {
        let m = |p: P| if horizontal { (-p.0, p.1) } else { (p.0, -p.1) };
        for a in &mut self.pts {
            a.at = m(a.at);
        }
        self.pos = m(self.pos);
    }
}

/// What a dimension depends on besides its points.
#[derive(Clone, Debug, PartialEq)]
pub struct Env {
    pub style: DimStyle,
    /// Page mm per mm of the real thing.
    pub ratio: f64,
    /// Decimal comma.
    pub comma: bool,
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn add(a: P, b: P, k: f64) -> P {
    (a.0 + b.0 * k, a.1 + b.1 * k)
}

fn len(v: P) -> f64 {
    v.0.hypot(v.1)
}

fn unit(v: P) -> P {
    let l = len(v);
    if l > 1e-12 { (v.0 / l, v.1 / l) } else { (1.0, 0.0) }
}

fn deg(v: P) -> f64 {
    v.1.atan2(v.0).to_degrees()
}

/// The angle of a text along direction `a` that is read from below or from the right.
fn readable(a: f64) -> f64 {
    let a = norm_angle(a);
    if a > 90.0 + 1e-6 {
        a - 180.0
    } else if a <= -90.0 + 1e-6 {
        a + 180.0
    } else {
        a
    }
}

/// The sector of an angle dimension that holds `pos`: where it starts and how far it goes (degrees,
/// counter-clockwise).
fn sector(v: P, a: P, b: P, pos: P) -> (f64, f64) {
    let (da, db, dp) = (deg(sub(a, v)), deg(sub(b, v)), deg(sub(pos, v)));
    let ab = (db - da).rem_euclid(360.0);
    if (dp - da).rem_euclid(360.0) <= ab { (da, ab) } else { (db, 360.0 - ab) }
}

/// Place of the dimension line relative to the points.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// Distance from the first point, across the dimension line.
    Off(f64),
    /// Radius of the arc, and whether it runs from the first leg to the second.
    Arc(f64, bool),
    /// Direction from the centre and distance from the circle.
    Ray(f64, f64),
}

/// Direction of the dimension line.
fn along(kind: DimKind, vertical: bool, p: &[P]) -> P {
    match (kind, p) {
        (DimKind::Aligned, [a, b, ..]) => unit(sub(*b, *a)),
        _ if vertical => (0.0, 1.0),
        _ => (1.0, 0.0),
    }
}

fn place_of(d: &Dim, p: &[P], pos: P) -> Option<Place> {
    match (d.kind, p) {
        (DimKind::Linear | DimKind::Aligned, [a, _, ..]) => {
            let u = along(d.kind, d.vertical, p);
            let v = sub(pos, *a);
            Some(Place::Off(v.1 * u.0 - v.0 * u.1))
        }
        (DimKind::Angle, [v, a, b]) => {
            let from_a = (deg(sub(*b, *v)) - deg(sub(*a, *v))).rem_euclid(360.0);
            let at = (deg(sub(pos, *v)) - deg(sub(*a, *v))).rem_euclid(360.0);
            Some(Place::Arc(len(sub(pos, *v)), at <= from_a))
        }
        (DimKind::Radius | DimKind::Diameter, [c, r, ..]) => {
            let v = sub(pos, *c);
            Some(Place::Ray(deg(v), len(v) - len(sub(*r, *c))))
        }
        _ => None,
    }
}

fn pos_at(d: &Dim, p: &[P], at: Place) -> Option<P> {
    match (at, p) {
        (Place::Off(o), [a, b, ..]) => {
            let u = along(d.kind, d.vertical, p);
            let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let v = sub(m, *a);
            let t = v.0 * u.0 + v.1 * u.1;
            Some(add(add(*a, u, t), (-u.1, u.0), o))
        }
        (Place::Arc(r, ab), [v, a, b]) => {
            let (da, db) = (deg(sub(*a, *v)), deg(sub(*b, *v)));
            let w = (db - da).rem_euclid(360.0);
            let mid = if ab { da + w / 2.0 } else { db + (360.0 - w) / 2.0 };
            Some(add(*v, rot((1.0, 0.0), mid), r))
        }
        (Place::Ray(dir, o), [c, r, ..]) => Some(add(*c, rot((1.0, 0.0), dir), (len(sub(*r, *c)) + o).max(0.0))),
        _ => None,
    }
}

/// The measured value of a dimension with points `p` (page mm): degrees, or mm of the real thing.
fn measure(d: &Dim, p: &[P], pos: P, ratio: f64) -> f64 {
    let k = if ratio.is_finite() && ratio > 0.0 { 1.0 / ratio } else { 1.0 };
    match (d.kind, p) {
        (DimKind::Linear | DimKind::Aligned, [a, b, ..]) => {
            let u = along(d.kind, d.vertical, p);
            let v = sub(*b, *a);
            (v.0 * u.0 + v.1 * u.1).abs() * k
        }
        (DimKind::Angle, [v, a, b]) => sector(*v, *a, *b, pos).1,
        (DimKind::Radius, [c, r, ..]) => len(sub(*r, *c)) * k,
        (DimKind::Diameter, [c, r, ..]) => len(sub(*r, *c)) * 2.0 * k,
        _ => 0.0,
    }
}

/// The text of a dimension.
fn label(d: &Dim, p: &[P], pos: P, env: &Env) -> String {
    let s = d.look.as_ref().unwrap_or(&env.style);
    let v = measure(d, p, pos, env.ratio);
    let value = match &d.text {
        Some(t) => t.clone(),
        None => {
            let v = if d.kind == DimKind::Angle { v } else { v / f64::from(s.unit.mm()) };
            let f = 10f64.powi(i32::from(s.decimals));
            // A little up: 12.5 measured as 12.4999999 is still 12.5.
            let v = (v * f + 1e-5).round() / f;
            let mut t = format!("{v:.*}", usize::from(s.decimals));
            if env.comma {
                t = t.replace('.', ",");
            }
            match d.kind {
                DimKind::Angle => t.push('°'),
                _ if s.show_unit => {
                    t.push(' ');
                    t.push_str(s.unit.symbol());
                }
                _ => {}
            }
            match d.kind {
                DimKind::Radius => format!("R{t}"),
                DimKind::Diameter => format!("Ø{t}"),
                _ => t,
            }
        }
    };
    format!("{}{value}{}", d.before, d.after)
}

/// The members of a dimension on the page.
fn draw(d: &Dim, p: &[P], pos: P, env: &Env) -> Vec<Shape> {
    let s = d.look.as_ref().unwrap_or(&env.style);
    let style = Style {
        fill: None,
        line: Some(s.color),
        line_w: s.line_w,
        text: TextStyle { font: s.font.clone(), size_pt: s.size_pt, color: s.color, margin: 0.0, wrap: false, ..TextStyle::default() },
        ..Style::default()
    };
    let text = label(d, p, pos, env);
    let em = style.text.size_mm();
    // The width is an estimate: enough to tell whether it fits between the arrows.
    let tw = text.chars().count() as f64 * em * 0.56 + 1.0;
    let th = em * 1.25;
    let mut out: Vec<Shape> = Vec::new();
    let line = |out: &mut Vec<Shape>, a: P, b: P| {
        if len(sub(b, a)) > EPS {
            out.push(Shape { style: style.clone(), ..Shape::line(0, a, b) });
        }
    };
    // An arrow with its tip at `t` pointing in direction `v`.
    let arrow = |out: &mut Vec<Shape>, t: P, v: P| {
        let l = s.arrow_len;
        let n = (-v.1, v.0);
        let back = add(t, v, -l);
        match s.arrow {
            Arrow::Filled => {
                let mut a = Shape::poly(0, &[t, add(back, n, l / 6.0), add(back, n, -l / 6.0)], true);
                a.style = Style { fill: Some(s.color), line_w: s.line_w.min(0.1), ..style.clone() };
                out.push(a);
            }
            Arrow::Open => out.push(Shape { style: style.clone(), ..Shape::poly(0, &[add(back, n, l / 5.0), t, add(back, n, -l / 5.0)], false) }),
            Arrow::Slash => {
                let k = rot(v, 45.0);
                out.push(Shape {
                    style: Style { line_w: s.line_w * 2.0, ..style.clone() },
                    ..Shape::line(0, add(t, k, -l / 2.0), add(t, k, l / 2.0))
                });
            }
        }
    };
    // The text above a line through `c` at `angle`.
    let mut at_text = (pos, 0.0);
    let above = |c: P, angle: f64| {
        let a = readable(angle);
        (add(c, rot((0.0, 1.0), a), th / 2.0 + 0.3), a)
    };
    let l = s.arrow_len;
    match (d.kind, p) {
        (DimKind::Linear | DimKind::Aligned, [a, b, ..]) => {
            let u = along(d.kind, d.vertical, p);
            let foot = |q: P| {
                let v = sub(q, pos);
                add(pos, u, v.0 * u.0 + v.1 * u.1)
            };
            let (mut fa, mut fb) = (foot(*a), foot(*b));
            for (q, f) in [(*a, fa), (*b, fb)] {
                let v = sub(f, q);
                if len(v) > s.gap + EPS {
                    let k = unit(v);
                    line(&mut out, add(q, k, s.gap), add(f, k, s.over));
                }
            }
            // From left to right (or upwards) whatever was clicked first.
            let v = sub(fb, fa);
            if v.0 * u.0 + v.1 * u.1 < 0.0 {
                std::mem::swap(&mut fa, &mut fb);
            }
            let w = len(sub(fb, fa));
            let angle = deg(u);
            let inside = w >= 3.0 * l || s.arrow == Arrow::Slash;
            let fits = tw <= if inside && s.arrow != Arrow::Slash { w - 2.0 * l } else { w };
            let (mut from, mut to) = (fa, fb);
            if inside {
                arrow(&mut out, fa, (-u.0, -u.1));
                arrow(&mut out, fb, u);
            } else {
                arrow(&mut out, fa, u);
                arrow(&mut out, fb, (-u.0, -u.1));
                from = add(fa, u, -2.0 * l);
                to = add(fb, u, 2.0 * l);
            }
            let mid = ((fa.0 + fb.0) / 2.0, (fa.1 + fb.1) / 2.0);
            if fits {
                at_text = above(mid, angle);
            } else {
                // Behind the end, over the prolonged line.
                let start = if inside { l } else { 2.0 * l };
                to = add(fb, u, start + tw);
                at_text = above(add(fb, u, start + tw / 2.0), angle);
            }
            line(&mut out, from, to);
        }
        (DimKind::Angle, [v, a, b]) => {
            let r = len(sub(pos, *v)).max(0.1);
            let (start, sweep) = sector(*v, *a, *b, pos);
            let dir = |w: f64| rot((1.0, 0.0), w);
            let on = |w: f64| add(*v, dir(w), r);
            for q in [*a, *b] {
                let far = len(sub(q, *v));
                if r > far + s.gap + EPS {
                    let k = unit(sub(q, *v));
                    line(&mut out, add(*v, k, far + s.gap), add(*v, k, r + s.over));
                }
            }
            if sweep > 1e-6 {
                let arc = |from: f64, w: f64| Shape { style: style.clone(), ..Shape::arc(0, on(from), on(from + w / 2.0), on(from + w)) };
                // Turn of an arrow's length along the arc: the arrow lies on its chord.
                let step = (l / r).to_degrees().min(90.0);
                let inside = sweep.to_radians() * r >= 3.0 * l || s.arrow == Arrow::Slash;
                if sweep < 359.99 {
                    out.push(arc(start, sweep));
                }
                let tangent = |w: f64, turn: f64| rot((0.0, 1.0), w + turn);
                if inside {
                    let t = tangent(start, step / 2.0);
                    arrow(&mut out, on(start), (-t.0, -t.1));
                    arrow(&mut out, on(start + sweep), tangent(start + sweep, -step / 2.0));
                } else {
                    arrow(&mut out, on(start), tangent(start, -step / 2.0));
                    let t = tangent(start + sweep, step / 2.0);
                    arrow(&mut out, on(start + sweep), (-t.0, -t.1));
                    out.push(arc(start - 2.0 * step, 2.0 * step));
                    out.push(arc(start + sweep, 2.0 * step));
                }
            }
            let mid = start + sweep / 2.0;
            at_text = above(on(mid), mid - 90.0);
        }
        (DimKind::Radius | DimKind::Diameter, [c, q, ..]) => {
            let r = len(sub(*q, *c));
            let u = if len(sub(pos, *c)) > EPS { unit(sub(pos, *c)) } else { unit(sub(*q, *c)) };
            let tip = add(*c, u, r);
            let far = add(*c, u, -r);
            let both = d.kind == DimKind::Diameter;
            let width = if both { 2.0 * r } else { r };
            let inside = len(sub(pos, *c)) <= r && tw + if both { 2.0 * l } else { l } <= width;
            let from = if both { far } else { *c };
            if inside {
                arrow(&mut out, tip, u);
                if both {
                    arrow(&mut out, far, (-u.0, -u.1));
                }
                line(&mut out, from, tip);
                // The radius keeps its text clear of the arrow.
                let mid = if both { *c } else { add(*c, u, (r - l) / 2.0) };
                at_text = above(mid, deg(u));
            } else {
                // Outside: the arrow points at the circle from there, the text over its line.
                let end = len(sub(pos, *c)).max(r + 1.5 * l + tw);
                if both && 2.0 * r >= 3.0 * l {
                    arrow(&mut out, tip, u);
                    arrow(&mut out, far, (-u.0, -u.1));
                    line(&mut out, far, add(*c, u, end));
                } else {
                    arrow(&mut out, tip, (-u.0, -u.1));
                    line(&mut out, tip, add(*c, u, end));
                }
                at_text = above(add(*c, u, end - tw / 2.0), deg(u));
            }
        }
        _ => {}
    }
    let (c, angle) = at_text;
    let mut t = Shape::from_drag(0, Kind::Text, (c.0 - tw / 2.0, c.1 - th / 2.0), (c.0 + tw / 2.0, c.1 + th / 2.0));
    t.style = style.for_text();
    t.angle = angle;
    t.text = text;
    out.push(t);
    for m in &mut out {
        m.conn = Some(Vec::new());
    }
    out
}

/// The dimension `d` with measured points `p` and line position `pos` (page mm) as a shape.
fn build(id: u64, d: &Dim, p: &[P], pos: P, env: &Env) -> Shape {
    // In the middle of its line, wherever along it was clicked.
    let pos = match place_of(d, p, pos) {
        Some(at @ Place::Off(_)) => pos_at(d, p, at).unwrap_or(pos),
        _ => pos,
    };
    let mut g = Shape::group(id, draw(d, p, pos, env));
    let mut d = d.clone();
    for (a, q) in d.pts.iter_mut().zip(p) {
        a.at = sub(*q, g.pin);
    }
    d.pos = sub(pos, g.pin);
    g.dim = Some(Box::new(d));
    g.conn = Some(Vec::new());
    g.behavior = Behavior {
        handles: false,
        group_select: GroupSelect::GroupOnly,
        group_text: false,
        double_click: DoubleClick::Nothing,
        ..Behavior::default()
    };
    g.lock.format = true;
    g.lock.text = true;
    g.base_size = Some((g.w, g.h));
    g
}

/// A new dimension; `pts` and `pos` on the page. `None` when the points do not make one.
pub fn make(id: u64, kind: DimKind, vertical: bool, pts: &[Anchor], pos: P, env: &Env) -> Option<Shape> {
    if pts.len() != Dim::wants(kind) || pts.iter().any(|a| !a.at.0.is_finite() || !a.at.1.is_finite()) || !pos.0.is_finite() || !pos.1.is_finite() {
        return None;
    }
    let p: Vec<P> = pts.iter().map(|a| a.at).collect();
    let first = p.first()?;
    if p.iter().skip(1).any(|q| len(sub(*q, *first)) < 1e-3) {
        return None;
    }
    let d = Dim { kind, vertical: vertical && kind == DimKind::Linear, pts: pts.to_vec(), ..Dim::default() };
    Some(build(id, &d, &p, pos, env))
}

/// The dimension `d` (its points and `pos` on the page) with all it says about texts and look.
pub fn make_from(id: u64, d: &Dim, pos: P, env: &Env) -> Option<Shape> {
    make(id, d.kind, d.vertical, &d.pts, pos, env)?;
    let p: Vec<P> = d.pts.iter().map(|a| a.at).collect();
    Some(build(id, d, &p, pos, env))
}

/// The measured points of a dimension and where its line runs, on the page.
pub fn on_page(s: &Shape) -> Option<(Vec<P>, P)> {
    let d = s.dim.as_deref()?;
    Some((d.pts.iter().map(|a| s.inner_to_page(a.at)).collect(), s.inner_to_page(d.pos)))
}

/// What a dimension measures: mm of the real thing, or degrees.
pub fn value(s: &Shape, ratio: f64) -> Option<f64> {
    let (p, pos) = on_page(s)?;
    Some(measure(s.dim.as_deref()?, &p, pos, ratio))
}

/// Whether a dimension of `a` and `b` with its line through `pos` measures up instead of across:
/// the line lies above or below the points, or beside them.
pub fn is_vertical(a: P, b: P, pos: P) -> bool {
    if (a.1 - b.1).abs() < 1e-3 {
        return false;
    }
    if (a.0 - b.0).abs() < 1e-3 {
        return true;
    }
    let out = |v: f64, x: f64, y: f64| (x.min(y) - v).max(v - x.max(y));
    out(pos.0, a.0, b.0) > out(pos.1, a.1, b.1)
}

/// `pos` moved on by one line distance, away from the measured points (baseline dimensions).
pub fn next_line(vertical: bool, a: P, pos: P, step: f64) -> P {
    if vertical { (pos.0 + step.copysign(pos.0 - a.0), pos.1) } else { (pos.0, pos.1 + step.copysign(pos.1 - a.1)) }
}

/// `pos` at distance `off` (mm) from the points, on the side where it is.
pub fn at_distance(kind: DimKind, vertical: bool, pts: &[Anchor], pos: P, off: f64) -> Option<P> {
    let p: Vec<P> = pts.iter().map(|a| a.at).collect();
    let d = Dim { kind, vertical, ..Dim::default() };
    let at = match place_of(&d, &p, pos)? {
        Place::Off(o) => {
            // From the point nearest to the line, as it is seen on paper.
            let u = along(kind, vertical, &p);
            let v = sub(*p.get(1)?, *p.first()?);
            let h = v.1 * u.0 - v.0 * u.1;
            Place::Off(if o >= h / 2.0 { h.max(0.0) + off.abs() } else { h.min(0.0) - off.abs() })
        }
        Place::Arc(_, ab) => Place::Arc(off.abs(), ab),
        Place::Ray(dir, _) => Place::Ray(dir, off),
    };
    pos_at(&d, &p, at)
}

/// Centre and radius when `s` is a circle or an arc.
pub fn circle_of(s: &Shape) -> Option<(P, f64)> {
    match s.kind {
        Kind::Ellipse if s.w > EPS && (s.w - s.h).abs() < 1e-3 * s.w => Some((s.pin, s.w / 2.0)),
        Kind::Arc => match s.pts.as_slice() {
            [a, m, b] => {
                let at = |p: &P| s.inner_to_page(*p);
                circle3(at(a), at(m), at(b))
            }
            _ => None,
        },
        _ => None,
    }
}

/// What a dimension can hang on: the shape itself, or the members of a group.
fn each_leaf(s: &Shape, f: &mut dyn FnMut(&Shape)) {
    if s.dim.is_some() || s.hidden || s.frame.is_some() {
        return;
    }
    if s.kind == Kind::Group {
        for m in s.members() {
            each_leaf(&m, f);
        }
    } else {
        f(s);
    }
}

/// The point at `p` as a measured point: hung on the shape whose point or outline is there, the
/// upper one of several.
pub fn anchor_at<'a>(shapes: impl DoubleEndedIterator<Item = &'a Shape>, p: P) -> Anchor {
    let mut best: Option<(f64, Anchor)> = None;
    for s in shapes.rev() {
        let (x0, y0, x1, y1) = s.bounds();
        // The centre of an arc may lie outside its box.
        let m = if s.kind == Kind::Arc { circle_of(s).map_or(TOUCH, |c| c.1 + TOUCH) } else { TOUCH };
        if p.0 < x0 - m || p.0 > x1 + m || p.1 < y0 - m || p.1 > y1 + m {
            continue;
        }
        each_leaf(s, &mut |l| {
            if l.link.is_some() {
                return;
            }
            let pts = l.snap_points();
            for (i, (q, _)) in pts.iter().enumerate() {
                let far = len(sub(*q, p));
                if far <= TOUCH && best.as_ref().is_none_or(|b| far < b.0 - 1e-4) {
                    best = Some((far, Anchor { at: *q, to: Some(On { shape: l.id, point: Some(i), count: pts.len(), part: l.page_to_part(*q) }) }));
                }
            }
            if best.is_none() && l.segments().iter().any(|(a, b)| seg_dist(p, *a, *b) <= TOUCH) {
                // On the outline: worth less than any point.
                best = Some((TOUCH * 2.0, Anchor { at: p, to: Some(On { shape: l.id, point: None, count: 0, part: l.page_to_part(p) }) }));
            }
        });
    }
    best.map_or_else(|| Anchor::free(p), |b| b.1)
}

/// The circle or arc under `p`, as centre and a point on it for a radius or diameter: the one
/// whose line is nearest, or the smallest one around `p`.
pub fn circle_at<'a>(shapes: impl DoubleEndedIterator<Item = &'a Shape>, p: P, tol: f64) -> Option<[Anchor; 2]> {
    let mut best: Option<(f64, [Anchor; 2])> = None;
    for s in shapes.rev() {
        each_leaf(s, &mut |l| {
            let Some((c, r)) = circle_of(l) else { return };
            let d = len(sub(p, c));
            let rank = if l.segments().iter().any(|(a, b)| seg_dist(p, *a, *b) <= tol) {
                0.0
            } else if l.kind == Kind::Ellipse && d <= r {
                r
            } else {
                return;
            };
            if best.as_ref().is_none_or(|b| rank < b.0) {
                let on = |q: P| Anchor { at: q, to: Some(On { shape: l.id, point: None, count: 0, part: l.page_to_part(q) }) };
                best = Some((rank, [on(c), on(add(c, (1.0, 0.0), r))]));
            }
        });
    }
    best.map(|b| b.1)
}

/// The shape with this id as it lies on the page, in groups too.
fn find_deep(shapes: &[Shape], id: u64) -> Option<Shape> {
    fn holds(s: &Shape, id: u64) -> bool {
        s.children.iter().any(|c| c.id == id || holds(c, id))
    }
    if let Some(s) = shapes.iter().find(|s| s.id == id) {
        return Some(s.clone());
    }
    let g = shapes.iter().find(|s| s.dim.is_none() && holds(s, id))?;
    find_deep(&g.members(), id)
}

/// Where measured point `i` of `d` is on its shape now.
fn resolve(d: &Dim, i: usize, on: &On, s: &Shape, old: P) -> P {
    if matches!(d.kind, DimKind::Radius | DimKind::Diameter)
        && let Some((c, r)) = circle_of(s)
    {
        return if i == 0 { c } else { add(c, (1.0, 0.0), r) };
    }
    if let Some(k) = on.point {
        let pts = s.snap_points();
        if pts.len() == on.count
            && let Some(q) = pts.get(k)
        {
            return q.0;
        }
        // Points were added or taken away: the one nearest to where it was.
        if let Some(q) = pts.iter().map(|q| q.0).min_by(|a, b| len(sub(*a, old)).total_cmp(&len(sub(*b, old)))) {
            return q;
        }
    }
    s.part_to_page(on.part)
}

fn geo_hash(s: &Shape, h: &mut impl Hasher) {
    for v in [s.pin.0, s.pin.1, s.w, s.h, s.angle, s.base.0, s.base.1] {
        v.to_bits().hash(h);
    }
    for p in &s.pts {
        p.0.to_bits().hash(h);
        p.1.to_bits().hash(h);
    }
}

/// What one dimension looked like after the last [`follow`].
#[derive(Clone, Debug, PartialEq)]
struct Was {
    targets: u64,
    pin: P,
    size: P,
    angle: f64,
    dim: Dim,
}

/// What [`follow`] keeps between two runs on the same page.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    env: Option<Env>,
    dims: HashMap<u64, Was>,
    /// Sizes of groups with dimensions in them.
    groups: HashMap<u64, (P, P)>,
}

fn targets_hash(d: &Dim, shapes: &[Shape]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for a in &d.pts {
        if let Some(o) = &a.to {
            o.shape.hash(&mut h);
            match shapes.iter().find(|s| s.id == o.shape) {
                Some(s) => geo_hash(s, &mut h),
                None => {
                    if let Some(s) = find_deep(shapes, o.shape) {
                        geo_hash(&s, &mut h);
                    }
                }
            }
        }
    }
    h.finish()
}

/// Whether two drawings of a dimension are the same but for rounding.
fn same(a: &Shape, b: &Shape) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() < 1e-6;
    near(a.pin.0, b.pin.0)
        && near(a.pin.1, b.pin.1)
        && near(a.w, b.w)
        && near(a.h, b.h)
        && near(a.angle, b.angle)
        && a.text == b.text
        && a.style == b.style
        && a.children.len() == b.children.len()
        && a.children.iter().zip(&b.children).all(|(x, y)| same(x, y))
}

/// Whether there is a dimension among `shapes` or in their groups.
pub fn any(shapes: &[Shape]) -> bool {
    shapes.iter().any(|s| s.dim.is_some() || any(&s.children))
}

/// Whether a dimension hangs on a shape that is gone.
pub fn is_lost(d: &Dim, shapes: &[Shape]) -> bool {
    d.pts.iter().filter_map(|a| a.to.as_ref()).any(|o| find_deep(shapes, o.shape).is_none())
}

/// Bring the dimensions of a page up to date: they follow the shapes they hang on, keep their
/// points when they are dragged (only the line moves), and take a new scale or look. `before`
/// are the shapes as they were when a drag began, while one is going on. Whether anything changed.
pub fn follow(shapes: &mut [Shape], seen: &mut Seen, env: &Env, before: Option<&[Shape]>) -> bool {
    let fresh = seen.env.as_ref() != Some(env);
    seen.env = Some(env.clone());
    let mut changed = false;
    let mut dims = HashMap::new();
    let mut groups = HashMap::new();
    for i in 0..shapes.len() {
        let Some(s) = shapes.get(i) else { continue };
        let Some(d) = s.dim.as_deref() else {
            if s.kind == Kind::Group && any(&s.children) {
                let key = ((s.w, s.h), s.base);
                if fresh || seen.groups.get(&s.id) != Some(&key) {
                    let page = s.clone();
                    if let Some(s) = shapes.get_mut(i) {
                        changed |= relabel(s, &page, env);
                    }
                }
                groups.insert(page_id(shapes, i), key);
            }
            continue;
        };
        let targets = targets_hash(d, shapes);
        let was = seen.dims.get(&s.id);
        let now = Was { targets, pin: s.pin, size: (s.w, s.h), angle: s.angle, dim: d.clone() };
        if !fresh && before.is_none() && was == Some(&now) {
            dims.insert(s.id, now);
            continue;
        }
        // Did the shapes move, or the dimension?
        let moved = match before.and_then(|b| b.iter().find(|x| x.id == s.id && x.dim.is_some()).map(|_| b)) {
            Some(b) => targets_hash(d, b) != targets,
            None => was.is_none_or(|w| w.targets != targets),
        };
        let shown: Vec<P> = d.pts.iter().map(|a| s.inner_to_page(a.at)).collect();
        let old_pos = s.inner_to_page(d.pos);
        let found: Vec<Option<P>> = d
            .pts
            .iter()
            .zip(&shown)
            .enumerate()
            .map(|(k, (a, q))| a.to.as_ref().and_then(|o| find_deep(shapes, o.shape).map(|t| resolve(d, k, o, &t, *q))))
            .collect();
        // Dragged off its shapes: points that hang nowhere stay where they were, too.
        let slip = if moved { None } else { shown.iter().zip(&found).find_map(|(q, f)| f.map(|f| sub(*q, f))) };
        let p: Vec<P> = shown.iter().zip(&found).map(|(q, f)| f.unwrap_or_else(|| slip.map_or(*q, |v| sub(*q, v)))).collect();
        let mut d = d.clone();
        // Turned by a right angle, across becomes up.
        if d.kind == DimKind::Linear && found.iter().all(Option::is_none) && ((s.angle.abs() - 90.0).abs() < 1e-6) {
            d.vertical = !d.vertical;
        }
        let pos = if moved { place_of(&d, &shown, old_pos).and_then(|at| pos_at(&d, &p, at)).unwrap_or(old_pos) } else { old_pos };
        for (a, q) in d.pts.iter_mut().zip(&p) {
            if let Some(o) = &mut a.to
                && let Some(t) = find_deep(shapes, o.shape)
            {
                // Points were added or taken away: hang on the one taken now.
                if o.point.is_some() {
                    let pts = t.snap_points();
                    if pts.len() != o.count {
                        o.count = pts.len();
                        o.point = pts.iter().position(|x| len(sub(x.0, *q)) < EPS);
                    }
                    o.part = t.page_to_part(*q);
                }
            }
        }
        let new = build(s.id, &d, &p, pos, env);
        if let Some(s) = shapes.get_mut(i) {
            if !same(&new, s)
                || !matches!(&s.dim, Some(x) if x.pts.iter().zip(&new.dim.as_deref().map(|d| d.pts.clone()).unwrap_or_default()).all(|(a, b)| a.to == b.to))
            {
                s.pin = new.pin;
                s.w = new.w;
                s.h = new.h;
                s.angle = 0.0;
                s.base = new.base;
                s.base_size = new.base_size;
                s.children = new.children;
                s.dim = new.dim;
                changed = true;
            }
            if let Some(d) = s.dim.as_deref() {
                dims.insert(s.id, Was { targets, pin: s.pin, size: (s.w, s.h), angle: s.angle, dim: d.clone() });
            }
        }
    }
    seen.dims = dims;
    seen.groups = groups;
    changed
}

fn page_id(shapes: &[Shape], i: usize) -> u64 {
    shapes.get(i).map_or(0, |s| s.id)
}

/// Dimensions inside a group are drawn as part of it; their value is what they measure at the
/// size the group has now. `page` is the group as it lies on the page.
fn relabel(s: &mut Shape, page: &Shape, env: &Env) -> bool {
    let mut changed = false;
    for (c, m) in s.children.iter_mut().zip(page.members()) {
        if let Some(d) = m.dim.as_deref() {
            let p: Vec<P> = d.pts.iter().map(|a| m.inner_to_page(a.at)).collect();
            let text = label(d, &p, m.inner_to_page(d.pos), env);
            if let Some(t) = c.children.iter_mut().rev().find(|t| t.kind == Kind::Text)
                && t.text != text
            {
                t.text = text;
                changed = true;
            }
        } else if c.kind == Kind::Group {
            changed |= relabel(c, &m, env);
        }
    }
    changed
}

/// New ids for copies of `shapes`: dimensions hang on the copies of their shapes, and let go of
/// shapes that were not copied (unless `keep`).
pub fn renumber_all(shapes: &mut [Shape], next: &mut u64, keep: bool) -> HashMap<u64, u64> {
    fn pairs(old: &Shape, new: &Shape, map: &mut HashMap<u64, u64>) {
        map.insert(old.id, new.id);
        for (a, b) in old.children.iter().zip(&new.children) {
            pairs(a, b, map);
        }
    }
    let mut map = HashMap::new();
    for s in shapes.iter_mut() {
        let old = s.clone();
        s.renumber(next);
        pairs(&old, s, &mut map);
    }
    rehang(shapes, &map, keep);
    map
}

/// Hang dimensions on the new ids in `map`; `keep`: others stay as they are.
pub fn rehang(shapes: &mut [Shape], map: &HashMap<u64, u64>, keep: bool) {
    for s in shapes {
        if let Some(d) = s.dim.as_deref_mut() {
            for a in &mut d.pts {
                if let Some(o) = &mut a.to {
                    match map.get(&o.shape) {
                        Some(id) => o.shape = *id,
                        None if keep => {}
                        None => a.to = None,
                    }
                }
            }
        }
        rehang(&mut s.children, map, keep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env { style: DimStyle::default(), ratio: 1.0, comma: true }
    }

    fn text(s: &Shape) -> String {
        s.children.last().map(|t| t.text.clone()).unwrap_or_default()
    }

    fn rect(id: u64, a: P, b: P) -> Shape {
        Shape::from_drag(id, Kind::Rect, a, b)
    }

    /// A page with a rectangle 40 × 20 at (10, 10) and a dimension of its lower side at y = 0.
    fn page() -> (Vec<Shape>, Seen) {
        let mut v = vec![rect(1, (10.0, 10.0), (50.0, 30.0))];
        let pts = [anchor_at(v.iter(), (10.0, 10.0)), anchor_at(v.iter(), (50.0, 10.0))];
        assert!(pts.iter().all(|a| a.to.as_ref().is_some_and(|o| o.shape == 1 && o.point.is_some())));
        v.push(make(2, DimKind::Linear, false, &pts, (30.0, 0.0), &env()).expect("dimension"));
        let mut seen = Seen::default();
        assert!(!follow(&mut v, &mut seen, &env(), None), "nothing to do at first");
        (v, seen)
    }

    fn line_y(s: &Shape) -> f64 {
        let d = s.dim.as_deref().expect("dim");
        s.inner_to_page(d.pos).1
    }

    #[test]
    fn values_and_texts() {
        let e = env();
        let f = Anchor::free;
        let mk = |k, v, p: &[P], pos| text(&make(1, k, v, &p.iter().map(|q| f(*q)).collect::<Vec<_>>(), pos, &e).expect("dimension"));
        assert_eq!(mk(DimKind::Linear, false, &[(0.0, 0.0), (30.0, 40.0)], (15.0, 50.0)), "30");
        assert_eq!(mk(DimKind::Linear, true, &[(0.0, 0.0), (30.0, 40.0)], (50.0, 20.0)), "40");
        assert_eq!(mk(DimKind::Aligned, false, &[(0.0, 0.0), (30.0, 40.0)], (0.0, 40.0)), "50");
        assert_eq!(mk(DimKind::Radius, false, &[(0.0, 0.0), (12.0, 0.0)], (5.0, 5.0)), "R12");
        assert_eq!(mk(DimKind::Diameter, false, &[(0.0, 0.0), (12.0, 0.0)], (50.0, 5.0)), "Ø24");
        // The side of the angle where the arc is.
        let a = [(0.0, 0.0), (20.0, 0.0), (0.0, 20.0)];
        assert_eq!(mk(DimKind::Angle, false, &a, (10.0, 10.0)), "90°");
        assert_eq!(mk(DimKind::Angle, false, &a, (-10.0, -10.0)), "270°");
        // Scale, unit, decimals, own texts.
        let pts = [f((0.0, 0.0)), f((12.34, 0.0))];
        let style = DimStyle { unit: Unit::M, decimals: 3, show_unit: true, ..DimStyle::default() };
        let mut s = make(1, DimKind::Linear, false, &pts, (5.0, 10.0), &Env { style, ratio: 0.01, comma: true }).expect("dimension");
        assert_eq!(text(&s), "1,234 m");
        let d = s.dim.as_deref_mut().expect("dim");
        d.before = "ca. ".into();
        d.text = Some("120".into());
        let mut v = vec![s];
        follow(&mut v, &mut Seen::default(), &e, None);
        assert_eq!(text(&v[0]), "ca. 120");
        // Nothing to measure, and nonsense.
        assert!(make(1, DimKind::Linear, false, &[f((1.0, 1.0)), f((1.0, 1.0))], (0.0, 0.0), &e).is_none());
        assert!(make(1, DimKind::Linear, false, &[f((1.0, f64::NAN)), f((1.0, 1.0))], (0.0, 0.0), &e).is_none());
    }

    #[test]
    fn it_follows_its_shape() {
        let (mut v, mut seen) = page();
        // Moved: line and text go along at the same distance.
        v[0].shift((5.0, 7.0));
        assert!(follow(&mut v, &mut seen, &env(), None));
        assert_eq!(text(&v[1]), "40");
        assert!((line_y(&v[1]) - 7.0).abs() < 1e-9);
        // Made wider.
        v[0].resize(1, 0, (75.0, 27.0), false);
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[1]), "60");
        // Turned: across is still across.
        let c = v[0].pin;
        v[0].turn_about(90.0, c);
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[1]), "0");
        // Gone, then back again.
        let r = v.remove(0);
        follow(&mut v, &mut seen, &env(), None);
        assert!(is_lost(v[0].dim.as_deref().expect("dim"), &v));
        assert_eq!(text(&v[0]), "0", "it stays");
        v.insert(0, Shape { angle: 0.0, ..r });
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[1]), "60");
        assert!(!is_lost(v[1].dim.as_deref().expect("dim"), &v));
    }

    #[test]
    fn dragged_only_its_line_moves() {
        let (mut v, mut seen) = page();
        v[1].shift((13.0, -6.0));
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[1]), "40");
        assert!((line_y(&v[1]) + 6.0).abs() < 1e-9);
        let d = v[1].dim.as_deref().expect("dim");
        let p = v[1].inner_to_page(d.pts[0].at);
        assert!((p.0 - 10.0).abs() < 1e-9 && (p.1 - 10.0).abs() < 1e-9, "still at the corner");
        // Sizing the group by hand does not stick.
        let w = v[1].w;
        v[1].w *= 2.0;
        follow(&mut v, &mut seen, &env(), None);
        assert!((v[1].w - w).abs() < 1e-9);
        // While its shape is dragged the page starts from the beginning in every step.
        let orig = v.clone();
        for step in [3.0, 3.0, 8.0] {
            v = orig.clone();
            v[0].shift((0.0, step));
            follow(&mut v, &mut seen, &env(), Some(&orig));
            assert!((line_y(&v[1]) + 6.0 - step).abs() < 1e-9);
        }
        // Both together.
        v = orig.clone();
        v[0].shift((0.0, 5.0));
        v[1].shift((0.0, 5.0));
        follow(&mut v, &mut seen, &env(), Some(&orig));
        assert!((line_y(&v[1]) + 1.0).abs() < 1e-9);
    }

    #[test]
    fn free_dimensions_move_and_turn_as_a_whole() {
        let pts = [Anchor::free((0.0, 0.0)), Anchor::free((30.0, 0.0))];
        let mut v = vec![make(1, DimKind::Linear, false, &pts, (15.0, 10.0), &env()).expect("dimension")];
        let mut seen = Seen::default();
        follow(&mut v, &mut seen, &env(), None);
        v[0].shift((5.0, 5.0));
        follow(&mut v, &mut seen, &env(), None);
        assert!((line_y(&v[0]) - 15.0).abs() < 1e-9);
        let c = v[0].pin;
        v[0].turn_about(90.0, c);
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!((text(&v[0]).as_str(), v[0].dim.as_deref().is_some_and(|d| d.vertical)), ("30", true));
        v[0].flip(true, (0.0, 0.0));
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[0]), "30");
        // The text can be read from below or from the right.
        assert!((v[0].children.last().map_or(0.0, |t| t.angle) - 90.0).abs() < 1e-6);
    }

    #[test]
    fn scale_look_and_groups() {
        let (mut v, mut seen) = page();
        let half = Env { ratio: 0.5, ..env() };
        assert!(follow(&mut v, &mut seen, &half, None));
        assert_eq!(text(&v[1]), "80");
        // In a group it is scaled with it and tells the new size.
        follow(&mut v, &mut seen, &env(), None);
        let mut g = vec![Shape::group(9, v)];
        g[0].w *= 2.0;
        follow(&mut g, &mut Seen::default(), &env(), None);
        assert_eq!(text(&g[0].children[1]), "80");
        // Taken apart it hangs on the member again, under its new id.
        let mut m = g[0].members();
        let mut next = 100;
        renumber_all(&mut m, &mut next, false);
        let to = m[1].dim.as_deref().and_then(|d| d.pts[0].to.clone()).expect("hangs");
        assert_eq!(to.shape, m[0].id);
        follow(&mut m, &mut Seen::default(), &env(), None);
        assert_eq!(text(&m[1]), "80");
        // A copy alone lets go.
        let mut one = vec![m[1].clone()];
        renumber_all(&mut one, &mut next, false);
        assert!(one[0].dim.as_deref().is_some_and(|d| d.pts.iter().all(|a| a.to.is_none())));
    }

    #[test]
    fn a_shape_in_a_group_can_be_measured() {
        let mut v = vec![Shape::group(5, vec![rect(1, (0.0, 0.0), (20.0, 10.0)), rect(2, (30.0, 0.0), (40.0, 10.0))])];
        let pts = [anchor_at(v.iter(), (20.0, 0.0)), anchor_at(v.iter(), (30.0, 0.0))];
        assert_eq!(pts.iter().filter_map(|a| a.to.as_ref()).map(|o| o.shape).collect::<Vec<_>>(), [1, 2]);
        v.push(make(6, DimKind::Linear, false, &pts, (25.0, -10.0), &env()).expect("dimension"));
        let mut seen = Seen::default();
        follow(&mut v, &mut seen, &env(), None);
        v[0].w *= 3.0;
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[1]), "30");
    }

    #[test]
    fn circles_and_arcs() {
        let mut v = vec![Shape::from_drag(1, Kind::Ellipse, (0.0, 0.0), (20.0, 20.0)), Shape::arc(2, (100.0, 0.0), (110.0, 10.0), (120.0, 0.0))];
        assert!(circle_at(v.iter(), (50.0, 50.0), 1.0).is_none());
        let c = circle_at(v.iter(), (10.0, 5.0), 0.5).expect("circle");
        v.push(make(3, DimKind::Diameter, false, &c, (10.0, 10.0), &env()).expect("dimension"));
        let c = circle_at(v.iter(), (110.0, 10.0), 0.5).expect("arc");
        v.push(make(4, DimKind::Radius, false, &c, (125.0, 20.0), &env()).expect("dimension"));
        let mut seen = Seen::default();
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!((text(&v[2]).as_str(), text(&v[3]).as_str()), ("Ø20", "R10"));
        v[0].resize(1, 1, (30.0, 30.0), false);
        follow(&mut v, &mut seen, &env(), None);
        assert_eq!(text(&v[2]), "Ø30");
    }

    #[test]
    fn lines_at_a_typed_distance_and_steps() {
        let p = [Anchor::free((0.0, 0.0)), Anchor::free((30.0, 10.0))];
        assert_eq!(at_distance(DimKind::Linear, false, &p, (10.0, 40.0), 8.0).map(|p| p.1), Some(18.0), "from the upper point");
        assert_eq!(at_distance(DimKind::Linear, false, &p, (10.0, -40.0), 8.0).map(|p| p.1), Some(-8.0));
        assert!(is_vertical((0.0, 0.0), (30.0, 10.0), (50.0, 5.0)));
        assert!(!is_vertical((0.0, 0.0), (30.0, 10.0), (15.0, 30.0)));
        assert_eq!(next_line(false, (0.0, 0.0), (5.0, -10.0), 8.0), (5.0, -18.0));
        assert_eq!(next_line(true, (0.0, 0.0), (10.0, 3.0), 8.0), (18.0, 3.0));
    }

    #[test]
    fn it_goes_to_visio_and_drawio_as_lines_and_text() {
        use crate::visio_out::{OutPage, export_vsdx};
        let (shapes, _) = page();
        let set = crate::page::PageSettings::default();
        let pages = [OutPage { name: "Seite-1", settings: &set, shapes: &shapes, background: None }];
        let Ok((bytes, _)) = export_vsdx(&pages, &[], &|_| None) else { panic!("exported") };
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &set, "Bild") else { panic!("imported") };
        let leaves: Vec<Shape> = d.pages[0].shapes.iter().flat_map(|s| if s.kind == Kind::Group { s.leaves() } else { vec![s.clone()] }).collect();
        assert!(leaves.iter().any(|s| s.text.trim() == "40"));
        assert!(leaves.len() >= 6, "{}", leaves.len());
        let (xml, _) = crate::drawio::write(&[crate::drawio::DrawioPage { name: "Seite-1".into(), settings: set.clone(), shapes }], &|_| None);
        assert!(xml.contains("40"));
    }

    #[test]
    fn it_is_saved_with_its_points() {
        let (v, _) = page();
        let t = serde_json::to_string(&v).expect("json");
        let mut w: Vec<Shape> = serde_json::from_str(&t).expect("read");
        w.iter_mut().for_each(Shape::sanitize);
        assert_eq!(w[1].dim, v[1].dim);
        assert!(!follow(&mut w, &mut Seen::default(), &env(), None), "opening changes nothing");
    }
}
