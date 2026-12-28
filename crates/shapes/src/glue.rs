//! Gluing: connectors whose ends stick to connection points of shapes, and shapes snapped point
//! to point onto other shapes (a switch into a cabinet), which then follow them.
//!
//! A connector is an open polyline with a [`Link`]: how it runs and which connection points its
//! ends are glued to. A shape with [`Stick`]s sits with its own connection points on points of
//! other shapes (its carriers). After every change [`resolve`] brings everything back onto its
//! points: when a carrier or glued shape moved, the follower moves (and turns) with it; when the
//! follower itself was moved away, it comes loose.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::page::PageSettings;
use crate::shapes::{P, Shape};

/// Points closer than this (mm) are the same point.
pub const EPS: f64 = 1e-4;

/// Distance of the bend in front of a point when both ends leave in the same direction (mm).
pub const STUB: f64 = 10.0;

/// How much a new curved connector bulges, as a part of the distance between its ends.
pub const BULGE: f64 = 0.25;

/// Own point index meaning "the reference point" (a shape without connection points on a line).
pub const REF_POINT: usize = usize::MAX;

/// How a connector runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    /// Only horizontal and vertical pieces.
    #[default]
    Ortho,
    /// Straight from end to end.
    Straight,
    /// A curve (Bogen), bent by its middle handle.
    Curve,
}

/// A guide, an arm of a guide cross or a construction line of the page, by its place in the
/// page's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineRef {
    Guide(usize),
    /// Cross number, vertical arm (true) or horizontal one.
    Cross(usize, bool),
    CLine(usize),
}

/// An endless line: a point on it and its angle in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Endless {
    pub at: P,
    pub angle: f64,
}

/// The guides, cross arms and construction lines of a page.
pub type Lines = Vec<(LineRef, Endless)>;

fn is_false(b: &bool) -> bool {
    !*b
}

/// Where a connector end is glued: connection point `point` of shape `shape`; with `dynamic` to
/// the shape as a whole (the point nearest the other end is taken each time, `point` is the one
/// taken last, [`REF_POINT`] for the centre); with `line` to a guide or construction line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glue {
    #[serde(default)]
    pub shape: u64,
    #[serde(default)]
    pub point: usize,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dynamic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<LineRef>,
    /// Glued onto connector `shape` itself: the place along its way, counted in pieces (2.5 is
    /// the middle of the third piece, a whole number a corner).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<f64>,
    /// Glued to a place of the shape that is no connection point (a corner, a handle, anywhere on
    /// its outline): from its middle along its own axes, in parts of half its width and height.
    /// `point` is [`REF_POINT`] then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<P>,
    /// The place lies on the outline and stays on it when the outline changes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub edge: bool,
    /// Glued to a pipe: the place slides along it so that the connector stands square on it;
    /// `at` is where it was last.
    #[serde(default, skip_serializing_if = "is_false")]
    pub slide: bool,
}

impl Glue {
    /// Glued to the place `q` (on the page) of shape `s`; with `edge` always on its outline.
    pub fn place(s: &Shape, q: P, edge: bool) -> Glue {
        let l = s.to_local(q);
        let part = |v: f64, half: f64| if half > 1e-9 { v / half } else { 0.0 };
        Glue { at: Some((part(l.0, s.w / 2.0), part(l.1, s.h / 2.0))), edge, ..Glue::point(s.id, REF_POINT) }
    }

    /// Glued to pipe `s`, sliding along it; the other end is at `toward`.
    pub fn sliding(s: &Shape, toward: P) -> Glue {
        Glue { at: Some(slide_at(s, toward, None)), slide: true, ..Glue::point(s.id, REF_POINT) }
    }

    /// Mirror the place when its shape is mirrored.
    pub fn flip(&mut self, horizontal: bool) {
        if let Some(p) = &mut self.at {
            *p = if horizontal { (-p.0, p.1) } else { (p.0, -p.1) };
        }
    }

    /// Glued to connection point `point` of shape `shape`.
    pub fn point(shape: u64, point: usize) -> Glue {
        Glue { shape, point, dynamic: false, line: None, on: None, at: None, edge: false, slide: false }
    }

    /// Glued to a guide or construction line.
    pub fn line(line: LineRef) -> Glue {
        Glue { shape: 0, point: 0, dynamic: false, line: Some(line), on: None, at: None, edge: false, slide: false }
    }

    /// Glued to the shape `shape` as a whole (the point nearest the other end is taken).
    pub fn dynamic(shape: u64, point: usize) -> Glue {
        Glue { shape, point, dynamic: true, line: None, on: None, at: None, edge: false, slide: false }
    }

    /// Glued onto connector `shape` at place `on` along its way.
    pub fn on_link(shape: u64, on: f64) -> Glue {
        Glue { shape, point: 0, dynamic: false, line: None, on: Some(on), at: None, edge: false, slide: false }
    }
}

/// What makes a shape a connector; `mid` is where the middle piece of a right-angled connector
/// was moved to (x of a vertical, y of a horizontal piece), `bulge` how much a curve bends (a
/// part of the distance between the ends, to the left of the way from begin to end).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub route: Route,
    pub begin: Option<Glue>,
    pub end: Option<Glue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mid: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bulge: Option<f64>,
    /// Corners set by hand (between the ends), and where the ends were then: the way stays as set
    /// (the corners next to the ends follow them); empty: found automatically.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<P>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<(P, P)>,
    /// Runs around shapes: as the page says, always, never.
    #[serde(default, skip_serializing_if = "crate::route::Tri::is_page")]
    pub avoid: crate::route::Tri,
    /// Jumps over crossing lines: as the page says, always, never.
    #[serde(default, skip_serializing_if = "crate::route::Tri::is_page")]
    pub jumps: crate::route::Tri,
    /// Sprungverbinder: only a short piece at each end is drawn, the way between stays hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hop: Option<Hop>,
}

/// One drawn piece of a Sprungverbinder: how long it is (mm), its line ends (`begin` at the
/// shape, `end` outside) and the text at its outer end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HopPiece {
    pub len: f64,
    pub begin: crate::style::LineEnd,
    pub end: crate::style::LineEnd,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

impl Default for HopPiece {
    fn default() -> Self {
        HopPiece { len: 8.0, begin: crate::style::LineEnd::default(), end: crate::style::LineEnd::default(), text: String::new() }
    }
}

/// The two pieces of a Sprungverbinder: at its begin and at its end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hop {
    pub pieces: [HopPiece; 2],
}

impl Default for Hop {
    /// Arrows in the direction of the flow: away at the begin, onto the shape at the end.
    fn default() -> Self {
        let arrow = crate::style::LineEnd { kind: crate::style::EndKind::Filled, ..Default::default() };
        Hop { pieces: [HopPiece { end: arrow, ..HopPiece::default() }, HopPiece { begin: arrow, ..HopPiece::default() }] }
    }
}

/// Longest a piece of a Sprungverbinder may be (mm).
pub const HOP_MAX: f64 = 1000.0;

/// The drawn pieces of Sprungverbinder `s` (from the end at the shape outwards), with their
/// settings; `None` for any other shape.
pub fn hop_pieces(s: &Shape) -> Option<[(P, P, &HopPiece); 2]> {
    let hop = s.link.as_ref()?.hop.as_ref()?;
    // (A plain line keeps no points of its own: its outline has them.)
    let p = if s.pts.is_empty() { s.outline() } else { s.path() };
    if p.len() < 2 {
        return None;
    }
    let piece = |ends: &[P], h: &HopPiece| -> Option<(P, P)> {
        let a = *ends.first()?;
        // The first point away from the end gives the direction.
        let b = *ends.iter().find(|q| (q.0 - a.0).hypot(q.1 - a.1) > 1e-6)?;
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        let len = if h.len.is_finite() { h.len.clamp(0.5, HOP_MAX) } else { 8.0 };
        Some((a, (a.0 + (b.0 - a.0) / l * len, a.1 + (b.1 - a.1) / l * len)))
    };
    let back: Vec<P> = p.iter().rev().copied().collect();
    let (a0, b0) = piece(&p, &hop.pieces[0])?;
    let (a1, b1) = piece(&back, &hop.pieces[1])?;
    Some([(a0, b0, &hop.pieces[0]), (a1, b1, &hop.pieces[1])])
}

/// Connection point `own` of this shape sits on point `point` of shape `to`; `turn` is this
/// shape's angle against the carrier's when it snapped on (kept when the carrier turns). With
/// `line` the point (or with [`REF_POINT`] the reference point) sits on that line instead.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stick {
    pub own: usize,
    #[serde(default)]
    pub to: u64,
    #[serde(default)]
    pub point: usize,
    #[serde(default)]
    pub turn: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<LineRef>,
}

impl Stick {
    /// Point `own` of the shape on the line.
    pub fn on_line(own: usize, line: LineRef) -> Stick {
        Stick { own, to: 0, point: 0, turn: 0.0, line: Some(line) }
    }
}

fn near(a: P, b: P) -> bool {
    (a.0 - b.0).abs() <= EPS && (a.1 - b.1).abs() <= EPS
}

/// The direction a connector leaves point `p` of shape `s`: away from its centre along the
/// nearer axis; `None` at the centre.
pub fn exit_dir(s: &Shape, p: P) -> Option<P> {
    // On another connector: no side to leave from.
    if s.link.is_some() {
        return None;
    }
    // Out of the side the point lies on: measured against the half size, so a point on the side
    // of a tall shape goes sideways even far above its middle.
    let l = s.to_local(p);
    let (hw, hh) = (s.w / 2.0, s.h / 2.0);
    let v = if hw > 1e-6 && hh > 1e-6 {
        let (rx, ry) = (l.0 / hw, l.1 / hh);
        if rx.abs() < 1e-9 && ry.abs() < 1e-9 {
            return None;
        }
        let d = if rx.abs() >= ry.abs() { (rx.signum(), 0.0) } else { (0.0, ry.signum()) };
        let q = s.to_page(d);
        let o = s.to_page((0.0, 0.0));
        (q.0 - o.0, q.1 - o.1)
    } else {
        (p.0 - s.pin.0, p.1 - s.pin.1)
    };
    if v.0.abs() < 1e-9 && v.1.abs() < 1e-9 {
        return None;
    }
    Some(if v.0.abs() >= v.1.abs() { (v.0.signum(), 0.0) } else { (0.0, v.1.signum()) })
}

/// Drop repeated points and middle points on a straight run; the ends stay.
/// Drop doubled points and points in the middle of a straight piece.
pub fn tidy_path(v: &mut Vec<P>) {
    tidy(v);
}

fn tidy(v: &mut Vec<P>) {
    v.dedup_by(|b, a| near(*a, *b));
    let mut i = 1;
    while i + 1 < v.len() {
        let (a, b, c) = (v[i - 1], v[i], v[i + 1]);
        let cross = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        let ahead = (b.0 - a.0) * (c.0 - b.0) + (b.1 - a.1) * (c.1 - b.1) >= 0.0;
        if cross.abs() < 1e-9 && ahead {
            v.remove(i);
        } else {
            i += 1;
        }
    }
    if v.len() == 1 {
        let p = v[0];
        v.push(p);
    }
}

/// The points of a connector from `a` to `b`; `da`/`db` are the directions in which it leaves
/// glued ends (see [`exit_dir`]).
pub fn route_points(a: P, b: P, route: Route, da: Option<P>, db: Option<P>) -> Vec<P> {
    let mut v = match route {
        Route::Curve => return curve_points(a, b, BULGE),
        Route::Straight => vec![a, b],
        Route::Ortho => {
            let horiz = |d: Option<P>| d.map(|d| d.0 != 0.0);
            let ha = horiz(da).or(horiz(db)).unwrap_or((b.0 - a.0).abs() >= (b.1 - a.1).abs());
            let hb = horiz(db).unwrap_or(ha);
            match (ha, hb) {
                (true, true) => {
                    // Both leave the same way: the bend lies beyond the farther point.
                    let x = match (da, db) {
                        (Some(p), Some(q)) if p == q && p.0 > 0.0 => a.0.max(b.0) + STUB,
                        (Some(p), Some(q)) if p == q => a.0.min(b.0) - STUB,
                        _ => (a.0 + b.0) / 2.0,
                    };
                    vec![a, (x, a.1), (x, b.1), b]
                }
                (false, false) => {
                    let y = match (da, db) {
                        (Some(p), Some(q)) if p == q && p.1 > 0.0 => a.1.max(b.1) + STUB,
                        (Some(p), Some(q)) if p == q => a.1.min(b.1) - STUB,
                        _ => (a.1 + b.1) / 2.0,
                    };
                    vec![a, (a.0, y), (b.0, y), b]
                }
                (true, false) => vec![a, (b.0, a.1), b],
                (false, true) => vec![a, (a.0, b.1), b],
            }
        }
    };
    tidy(&mut v);
    v
}

/// A quadratic curve from `a` to `b` bending by `bulge` (part of the distance) to the left.
pub fn curve_points(a: P, b: P, bulge: f64) -> Vec<P> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return vec![a, b];
    }
    let n = (-dy / len, dx / len);
    let h = bulge * len;
    let c = ((a.0 + b.0) / 2.0 + n.0 * h, (a.1 + b.1) / 2.0 + n.1 * h);
    (0..=24)
        .map(|i| {
            let t = f64::from(i) / 24.0;
            let u = 1.0 - t;
            (u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1)
        })
        .collect()
}

/// The points of connector `l` from `a` to `b` with its own changes (moved middle piece, bend).
pub fn link_points(a: P, b: P, l: &Link, da: Option<P>, db: Option<P>) -> Vec<P> {
    if !l.points.is_empty() && l.route != Route::Curve {
        return manual_points(a, b, l);
    }
    match l.route {
        Route::Curve => curve_points(a, b, l.bulge.unwrap_or(BULGE)),
        Route::Straight => route_points(a, b, Route::Straight, da, db),
        Route::Ortho => {
            let mut v = route_points(a, b, Route::Ortho, da, db);
            if let (Some(m), 4) = (l.mid, v.len()) {
                if (v[1].0 - v[2].0).abs() < 1e-9 {
                    v[1].0 = m;
                    v[2].0 = m;
                } else {
                    v[1].1 = m;
                    v[2].1 = m;
                }
                tidy(&mut v);
            }
            v
        }
    }
}

/// The way of a connector set by hand, its ends now at `a` and `b`: a corner next to an end
/// follows it where the piece between them ran straight across or up.
fn manual_points(a: P, b: P, l: &Link) -> Vec<P> {
    let (a0, b0) = l.ends.unwrap_or((a, b));
    let follow = |p: &mut P, old: P, new: P| {
        let (x, y) = ((p.0 - old.0).abs() < 1e-6, (p.1 - old.1).abs() < 1e-6);
        if x {
            p.0 = new.0;
        }
        if y {
            p.1 = new.1;
        }
    };
    let mut v = l.points.clone();
    if let Some(p) = v.first_mut() {
        follow(p, a0, a);
    }
    if let Some(p) = v.last_mut() {
        follow(p, b0, b);
    }
    let mut out = vec![a];
    out.extend(v);
    out.push(b);
    tidy(&mut out);
    out
}

/// Keep `v` as the way of connector `s`, set by hand.
fn set_manual(s: &mut Shape, v: &[P]) {
    let mut v = v.to_vec();
    tidy(&mut v);
    let (Some(a), Some(b)) = (v.first().copied(), v.last().copied()) else { return };
    if let Some(l) = s.link.as_mut() {
        l.points = v.get(1..v.len().saturating_sub(1)).unwrap_or(&[]).to_vec();
        l.ends = Some((a, b));
        l.mid = None;
    }
    set_path(s, &v);
}

/// Move piece `k` of connector `s` (from corner `k` to `k + 1` of its way) across, to `at`; a
/// piece at an end gets a new short piece from that end, so the end stays. The way stays as set.
pub fn move_piece(s: &mut Shape, k: usize, at: P) {
    let p = s.path();
    let n = p.len();
    let (Some(&u), Some(&w)) = (p.get(k), p.get(k + 1)) else { return };
    let d = (w.0 - u.0, w.1 - u.1);
    let len = d.0.hypot(d.1);
    if len < 1e-9 {
        return;
    }
    let nrm = (-d.1 / len, d.0 / len);
    let off = (at.0 - u.0) * nrm.0 + (at.1 - u.1) * nrm.1;
    let shift = |q: P| (q.0 + nrm.0 * off, q.1 + nrm.1 * off);
    let mut v = p.clone();
    if k + 2 == n {
        v.insert(k + 1, shift(w));
    } else if let Some(q) = v.get_mut(k + 1) {
        *q = shift(w);
    }
    if k == 0 {
        v.insert(1, shift(u));
    } else if let Some(q) = v.get_mut(k) {
        *q = shift(u);
    }
    set_manual(s, &v);
}

/// Move corner `k` of connector `s` (not an end) to `at`: with `free` alone (the pieces next to
/// it run slanted), else the two pieces at it move across with it.
pub fn move_corner(s: &mut Shape, k: usize, at: P, free: bool) {
    let p = s.path();
    if k == 0 || k + 1 >= p.len() {
        return;
    }
    if free {
        let mut v = p;
        if let Some(q) = v.get_mut(k) {
            *q = at;
        }
        set_manual(s, &v);
        return;
    }
    move_piece(s, k - 1, at);
    // The corner, now: the inner point nearest `at` (a new piece in front moved it one on).
    let q = s.path();
    let d = |x: &P| (x.0 - at.0).hypot(x.1 - at.1);
    let Some(j) = q.iter().enumerate().skip(1).take(q.len().saturating_sub(2)).min_by(|x, y| d(x.1).total_cmp(&d(y.1))).map(|(i, _)| i) else { return };
    move_piece(s, j, at);
}

/// The pieces (middle) and inner corners of a straight or right-angled connector, for handles.
pub fn way_handles(s: &Shape) -> (Vec<(usize, P)>, Vec<(usize, P)>) {
    let Some(l) = s.link.as_ref() else { return (Vec::new(), Vec::new()) };
    if l.route == Route::Curve {
        return (Vec::new(), Vec::new());
    }
    let p = s.path();
    let pieces = p.windows(2).enumerate().filter(|(_, w)| (w[0].0 - w[1].0).hypot(w[0].1 - w[1].1) > 1.0).map(|(i, w)| (i, ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0))).collect();
    let corners = p.iter().enumerate().skip(1).take(p.len().saturating_sub(2)).map(|(i, q)| (i, *q)).collect();
    (pieces, corners)
}

/// A new connector from `a` to `b`.
pub fn connector(id: u64, a: P, b: P, route: Route) -> Shape {
    let l = Link { route, ..Link::default() };
    let mut s = Shape::poly(id, &link_points(a, b, &l, None, None), false);
    s.link = Some(l);
    s
}

/// Where the handle of a connector's middle sits: the middle piece of a right-angled connector
/// with three pieces, the top of a curve.
pub fn bend_handle(s: &Shape) -> Option<P> {
    let l = s.link.as_ref()?;
    let p = s.path();
    match l.route {
        Route::Ortho if p.len() == 4 => Some(((p[1].0 + p[2].0) / 2.0, (p[1].1 + p[2].1) / 2.0)),
        Route::Curve if p.len() > 2 => p.get(p.len() / 2).copied(),
        _ => None,
    }
}

/// Drag the middle handle of connector `s` to `at`: the middle piece moves across, a curve
/// bends through `at`.
pub fn bend_to(s: &mut Shape, at: P, da: Option<P>, db: Option<P>) {
    let Some((a, b)) = link_ends(s) else { return };
    let p = s.path();
    let Some(l) = s.link.as_mut() else { return };
    match l.route {
        Route::Ortho if p.len() == 4 => l.mid = Some(if (p[1].0 - p[2].0).abs() < 1e-9 { at.0 } else { at.1 }),
        Route::Curve => {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy);
            if len > 1e-9 {
                let n = (-dy / len, dx / len);
                let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let h = 2.0 * ((at.0 - m.0) * n.0 + (at.1 - m.1) * n.1);
                l.bulge = Some((h / len).clamp(-5.0, 5.0));
            }
        }
        _ => return,
    }
    reroute(s, a, b, da, db);
}

/// The two ends of a connector (or of any open shape) on the page.
pub fn link_ends(s: &Shape) -> Option<(P, P)> {
    let p = s.path();
    Some((*p.first()?, *p.last()?))
}

/// Run connector `s` anew from `a` to `b`; everything but its geometry stays.
pub fn reroute(s: &mut Shape, a: P, b: P, da: Option<P>, db: Option<P>) {
    let l = s.link.clone().unwrap_or_default();
    set_path(s, &link_points(a, b, &l, da, db));
}

/// Give connector `s` the points `pts`; everything but its geometry stays.
pub fn set_path(s: &mut Shape, pts: &[P]) {
    let n = Shape::poly(s.id, pts, false);
    s.kind = n.kind;
    s.pin = n.pin;
    s.w = n.w;
    s.h = n.h;
    s.angle = 0.0;
    s.pts = n.pts;
    s.base = n.base;
    s.closed = false;
    s.children.clear();
}

/// The place of glue point `g` (glued to a shape) and the shape it belongs to.
pub fn glue_pos<'a>(shapes: &'a [Shape], g: &Glue) -> Option<(&'a Shape, P)> {
    if g.line.is_some() {
        return None;
    }
    let s = shapes.iter().find(|s| s.id == g.shape)?;
    if let Some(on) = g.on {
        return s.link.as_ref().map(|_| (s, point_on(&s.path(), on)));
    }
    if let Some(f) = g.at {
        let p = s.to_page((f.0 * s.w / 2.0, f.1 * s.h / 2.0));
        let foot = if g.edge { s.edge_foot(p).map(|e| e.at) } else { None };
        // On the outline already: exactly there.
        return Some((s, foot.filter(|q| (q.0 - p.0).hypot(q.1 - p.1) > 1e-6).unwrap_or(p)));
    }
    let p = match s.conn_points().get(g.point) {
        Some(p) => *p,
        None if g.dynamic => s.pin,
        None => return None,
    };
    Some((s, p))
}

/// Where a connector to `toward` stands square on pipe `s` (see [`Glue::at`]); from inside the
/// pipe on the side it was on (`was`).
fn slide_at(s: &Shape, toward: P, was: Option<P>) -> P {
    let l = s.to_local(toward);
    let reach = s.pipe_reach();
    let x = if s.w > 1e-9 { l.0.clamp(-reach, reach) / (s.w / 2.0) } else { 0.0 };
    let y = if l.1.abs() > s.h / 2.0 + EPS { l.1 } else { was.map_or(l.1, |w| w.1) };
    (x, if y < 0.0 { -1.0 } else { 1.0 })
}

/// The pipe (not in `skip`) a connector end at `p` goes to, `reach` mm around it; `None` when
/// another shape lies over it there.
pub fn pipe_at<'a>(shapes: &'a [Shape], p: P, reach: f64, skip: &[u64]) -> Option<&'a Shape> {
    shapes
        .iter()
        .rev()
        .filter(|s| s.link.is_none() && s.frame.is_none() && s.dim.is_none() && !skip.contains(&s.id))
        .find(|s| {
            let l = s.to_local(p);
            let r = if s.is_pipe() { reach } else { 0.0 };
            l.0.abs() <= s.w / 2.0 + r && l.1.abs() <= s.h / 2.0 + r
        })
        .filter(|s| s.is_pipe())
}

/// The place `on` (counted in pieces) along the polyline `path`.
pub fn point_on(path: &[P], on: f64) -> P {
    let Some(first) = path.first().copied() else { return (0.0, 0.0) };
    if path.len() < 2 || !on.is_finite() {
        return first;
    }
    let last = (path.len() - 2) as f64;
    let on = on.clamp(0.0, last + 1.0);
    let k = on.floor().min(last);
    let f = on - k;
    let i = k as usize;
    let (a, b) = (path[i], path[i + 1]);
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

/// Where along the polyline `path` it comes nearest `p` within `reach`: a corner (or end) first,
/// else the foot on a piece; the place counted in pieces and the point.
pub fn place_on(path: &[P], p: P, reach: f64) -> Option<(f64, P)> {
    let d = |q: P| (q.0 - p.0).hypot(q.1 - p.1);
    let corner = path.iter().enumerate().map(|(i, q)| (i as f64, *q, d(*q))).filter(|c| c.2 <= reach).min_by(|a, b| a.2.total_cmp(&b.2));
    if let Some((i, q, _)) = corner {
        return Some((i, q));
    }
    let mut best: Option<(f64, P, f64)> = None;
    for (i, w) in path.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let v = (b.0 - a.0, b.1 - a.1);
        let len2 = v.0 * v.0 + v.1 * v.1;
        if len2 < 1e-12 {
            continue;
        }
        let f = (((p.0 - a.0) * v.0 + (p.1 - a.1) * v.1) / len2).clamp(0.0, 1.0);
        let q = (a.0 + v.0 * f, a.1 + v.1 * f);
        let dq = d(q);
        if dq <= reach && best.is_none_or(|x| dq < x.2) {
            best = Some((i as f64 + f, q, dq));
        }
    }
    best.map(|x| (x.0, x.1))
}

/// Whether connector `a` hangs (directly or through others) on connector `b` with its ends.
pub fn link_hangs_on(shapes: &[Shape], a: u64, b: u64) -> bool {
    let mut todo = vec![a];
    let mut seen = Vec::new();
    while let Some(x) = todo.pop() {
        if x == b {
            return true;
        }
        if seen.contains(&x) || seen.len() > 10_000 {
            continue;
        }
        seen.push(x);
        if let Some(l) = shapes.iter().find(|s| s.id == x).and_then(|s| s.link.as_ref()) {
            todo.extend([&l.begin, &l.end].into_iter().flatten().filter(|g| g.on.is_some()).map(|g| g.shape));
        }
    }
    false
}

/// The place on another connector (not `me`, not in `skip`, none hanging on `me`) within `reach`
/// of `p` where an end of connector `me` can glue on: corners first, then pieces.
pub fn link_at(shapes: &[Shape], p: P, reach: f64, me: u64, skip: &[u64]) -> Option<(Glue, P)> {
    let mut best: Option<(Glue, P, f64)> = None;
    for t in shapes.iter().rev().filter(|t| t.link.is_some() && t.id != me && !skip.contains(&t.id)) {
        let (x0, y0, x1, y1) = t.bounds();
        if p.0 < x0 - reach || p.0 > x1 + reach || p.1 < y0 - reach || p.1 > y1 + reach {
            continue;
        }
        let Some((on, q)) = place_on(&t.path(), p, reach) else { continue };
        if link_hangs_on(shapes, t.id, me) {
            continue;
        }
        let d = (q.0 - p.0).hypot(q.1 - p.1);
        if best.as_ref().is_none_or(|b| d < b.2) {
            best = Some((Glue::on_link(t.id, on), q, d));
        }
    }
    best.map(|b| (b.0, b.1))
}

/// Connection point `idx` of shape `id` was deleted: what was glued or stuck to it comes loose,
/// what was on a later point keeps its point (whose number moves down by one).
pub fn point_removed(shapes: &mut [Shape], id: u64, idx: usize) {
    for s in shapes.iter_mut() {
        if let Some(l) = s.link.as_mut() {
            for g in [&mut l.begin, &mut l.end] {
                let Some(x) = g.as_mut() else { continue };
                if x.shape != id || x.line.is_some() || x.on.is_some() || x.point == REF_POINT {
                    continue;
                }
                if x.point == idx && !x.dynamic {
                    *g = None;
                } else if x.point > idx {
                    x.point -= 1;
                }
            }
        }
        let own = s.id == id;
        s.stuck.retain_mut(|st| {
            if own && st.own != REF_POINT {
                if st.own == idx {
                    return false;
                }
                if st.own > idx {
                    st.own -= 1;
                }
            }
            if st.line.is_none() && st.to == id {
                if st.point == idx {
                    return false;
                }
                if st.point > idx {
                    st.point -= 1;
                }
            }
            true
        });
    }
}

/// The connection point of `s` nearest `toward` (its index), or its centre when it has none.
pub fn nearest_point(s: &Shape, toward: P) -> (P, usize) {
    // Near, and leaving toward the other end: a point whose side faces away costs a detour.
    let d = |p: &P| {
        let v = (toward.0 - p.0, toward.1 - p.1);
        let away = exit_dir(s, *p).map_or(0.0, |e| (e.0 * v.0 + e.1 * v.1).min(0.0).abs());
        v.0.hypot(v.1) + 2.0 * away
    };
    s.conn_points().into_iter().enumerate().min_by(|a, b| d(&a.1).total_cmp(&d(&b.1))).map_or((s.pin, REF_POINT), |(i, p)| (p, i))
}

/// The connection point at `p` of the topmost shape that is no connector and not in `skip`.
pub fn glue_at(shapes: &[Shape], p: P, skip: &[u64]) -> Option<Glue> {
    shapes.iter().rev().filter(|s| s.link.is_none() && !skip.contains(&s.id)).find_map(|s| s.conn_points().iter().position(|q| near(*q, p)).map(|i| Glue::point(s.id, i)))
}

/// What a connector end may glue to besides connection points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub vertices: bool,
    pub handles: bool,
    pub edges: bool,
}

/// The place of a shape (no connector, frame or dimension, not in `skip`) within `reach` of `p`
/// where a connector end glues: corners and handles first, then the outline.
pub fn place_at(shapes: &[Shape], p: P, reach: f64, which: Places, skip: &[u64]) -> Option<(Glue, P)> {
    if which == Places::default() {
        return None;
    }
    let mut spot: Option<(Glue, f64)> = None;
    let mut edge: Option<(Glue, f64)> = None;
    let d = |q: P| (q.0 - p.0).hypot(q.1 - p.1);
    for s in shapes.iter().rev().filter(|s| s.link.is_none() && s.frame.is_none() && s.dim.is_none() && !skip.contains(&s.id)) {
        let (x0, y0, x1, y1) = s.bounds();
        if p.0 < x0 - reach || p.0 > x1 + reach || p.1 < y0 - reach || p.1 > y1 + reach {
            continue;
        }
        if which.vertices {
            for (q, _) in s.snap_points().into_iter().filter(|x| x.1 == crate::shapes::PointKind::End) {
                if d(q) <= reach && spot.as_ref().is_none_or(|b| d(q) < b.1) {
                    spot = Some((Glue::place(s, q, true), d(q)));
                }
            }
        }
        if which.handles {
            for q in s.box_handles() {
                if d(q) <= reach && spot.as_ref().is_none_or(|b| d(q) < b.1) {
                    spot = Some((Glue::place(s, q, false), d(q)));
                }
            }
        }
        if which.edges
            && let Some(f) = s.edge_foot(p)
            && d(f.at) <= reach
            && edge.as_ref().is_none_or(|b| d(f.at) < b.1)
        {
            edge = Some((Glue::place(s, f.at, true), d(f.at)));
        }
    }
    let g = spot.or(edge)?.0;
    let q = glue_pos(shapes, &g)?.1;
    Some((g, q))
}

/// The nearest shape of `shapes` for a place at `q` (its outline decides), as glue there.
pub fn place_near<'a>(shapes: impl Iterator<Item = &'a Shape>, q: P, edge: bool) -> Option<Glue> {
    shapes
        .filter(|s| s.link.is_none())
        .filter_map(|s| s.edge_foot(q).map(|f| (s, (f.at.0 - q.0).hypot(f.at.1 - q.1))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(s, _)| Glue::place(s, q, edge))
}

/// `shapes` with every glued place made a connection point of its shape, for formats that glue
/// to connection points only; `None` if there is none.
pub fn places_as_points(shapes: &[Shape]) -> Option<Vec<Shape>> {
    let has = |g: &Option<Glue>| g.as_ref().is_some_and(|g| g.at.is_some());
    if !shapes.iter().any(|s| s.link.as_ref().is_some_and(|l| has(&l.begin) || has(&l.end))) {
        return None;
    }
    let mut v = shapes.to_vec();
    for i in 0..v.len() {
        for end in 0..2 {
            let Some(g) = v[i].link.as_ref().and_then(|l| if end == 0 { l.begin.clone() } else { l.end.clone() }).filter(|g| g.at.is_some()) else { continue };
            let Some((_, q)) = glue_pos(&v, &g) else { continue };
            let Some(j) = v.iter().position(|s| s.id == g.shape) else { continue };
            let n = match v[j].conn_points().iter().position(|x| near(*x, q)) {
                Some(n) => n,
                None => {
                    let mut own = v[j].own_conn_points();
                    let n = own.len();
                    own.push(q);
                    v[j].set_conn_page(&own);
                    // The points of a group's members come after its own: they move up.
                    for s in &mut v {
                        if let Some(l) = s.link.as_mut() {
                            for x in [&mut l.begin, &mut l.end].into_iter().flatten() {
                                if x.shape == g.shape && x.line.is_none() && x.on.is_none() && x.at.is_none() && x.point >= n && x.point != REF_POINT {
                                    x.point += 1;
                                }
                            }
                        }
                        for st in &mut s.stuck {
                            if st.line.is_none() && st.to == g.shape && st.point >= n && st.point != REF_POINT {
                                st.point += 1;
                            }
                        }
                    }
                    n
                }
            };
            if let Some(l) = v[i].link.as_mut() {
                let new = Some(Glue::point(g.shape, n));
                if end == 0 {
                    l.begin = new;
                } else {
                    l.end = new;
                }
            }
        }
    }
    Some(v)
}

/// The topmost shape (no connector, not in `skip`) whose box holds `p`.
pub fn shape_over(shapes: &[Shape], p: P, skip: &[u64]) -> Option<u64> {
    shapes
        .iter()
        .rev()
        .filter(|s| s.link.is_none() && !skip.contains(&s.id))
        .find(|s| {
            let l = s.to_local(p);
            l.0.abs() <= s.w / 2.0 + EPS && l.1.abs() <= s.h / 2.0 + EPS
        })
        .map(|s| s.id)
}

/// Whether shape `a` hangs (directly or through others) on shape `b`.
pub fn hangs_on(shapes: &[Shape], a: u64, b: u64) -> bool {
    let mut todo = vec![a];
    let mut seen = Vec::new();
    while let Some(x) = todo.pop() {
        if x == b {
            return true;
        }
        if seen.contains(&x) || seen.len() > 10_000 {
            continue;
        }
        seen.push(x);
        if let Some(s) = shapes.iter().find(|s| s.id == x) {
            todo.extend(s.stuck.iter().filter(|st| st.line.is_none()).map(|st| st.to));
        }
    }
    false
}

/// Where shape `s` sits with its connection points on points of other shapes (not connectors,
/// not in `skip`, not hanging on `s`).
pub fn sticks_for(s: &Shape, shapes: &[Shape], skip: &[u64]) -> Vec<Stick> {
    // Walls meet, but one does not drag or turn the others along.
    if s.plan.is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (own, p) in s.conn_points().into_iter().enumerate() {
        for c in shapes.iter().rev().filter(|c| c.id != s.id && c.link.is_none() && !skip.contains(&c.id)) {
            let Some(point) = c.conn_points().iter().position(|q| near(*q, p)) else { continue };
            if hangs_on(shapes, c.id, s.id) {
                continue;
            }
            out.push(Stick { own, to: c.id, point, turn: s.angle - c.angle, line: None });
            break;
        }
    }
    out
}

/// The shapes that move along with `ids`: hanging on them (also through others) and connectors
/// glued to any of those.
pub fn followers(shapes: &[Shape], ids: &[u64]) -> Vec<u64> {
    let mut set: Vec<u64> = ids.to_vec();
    loop {
        let more: Vec<u64> = shapes.iter().filter(|s| !set.contains(&s.id) && s.stuck.iter().any(|st| st.line.is_none() && set.contains(&st.to))).map(|s| s.id).collect();
        if more.is_empty() {
            break;
        }
        set.extend(more);
    }
    let inside = crate::rack::built_in(shapes, &set);
    set.extend(inside);
    let inside = crate::plan::built_in(shapes, &set);
    set.extend(inside);
    let links: Vec<u64> = shapes
        .iter()
        .filter(|s| !set.contains(&s.id))
        .filter(|s| s.link.as_ref().is_some_and(|l| [&l.begin, &l.end].iter().any(|g| g.as_ref().is_some_and(|g| g.line.is_none() && set.contains(&g.shape)))))
        .map(|s| s.id)
        .collect();
    set.extend(links);
    set.retain(|x| !ids.contains(x));
    set
}

/// What decides whether a shape moved or changed: pin, size, angle and connection points.
pub fn placement(s: &Shape) -> Vec<f64> {
    let mut v = vec![s.pin.0, s.pin.1, s.w, s.h, s.angle];
    for p in s.conn_points() {
        v.push(p.0);
        v.push(p.1);
    }
    v
}

/// The placements of all shapes, to compare with after the next change.
pub type Seen = HashMap<u64, Vec<f64>>;

/// The placements of `shapes` now.
pub fn seen(shapes: &[Shape]) -> Seen {
    shapes.iter().map(|s| (s.id, placement(s))).collect()
}

/// Whether anything among `shapes` is glued.
pub fn any_glue(shapes: &[Shape]) -> bool {
    // (Line glue counts too: it is kept in the same places.)
    shapes.iter().any(|s| !s.stuck.is_empty() || s.link.as_ref().is_some_and(|l| l.begin.is_some() || l.end.is_some()))
}

/// Bring glued shapes and connectors back onto their points after a change; `before` are the
/// placements before it. A follower whose carrier (or glued shape) changed moves with it; one
/// that was itself moved away while its carrier stayed comes loose. Whether anything changed.
pub fn resolve(shapes: &mut [Shape], before: &Seen) -> bool {
    let changed = |s: &Shape| before.get(&s.id).is_none_or(|v| *v != placement(s));
    // Shapes by id (the order does not change here).
    let index: HashMap<u64, usize> = shapes.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut any = false;
    for _ in 0..16 {
        let mut again = false;
        // Shapes snapped onto other shapes.
        for i in 0..shapes.len() {
            if shapes[i].stuck.is_empty() {
                continue;
            }
            let mut s = shapes[i].clone();
            let moved_itself = changed(&shapes[i]);
            let mut keep = Vec::new();
            let mut placed = false;
            let mut touched = false;
            for st in &shapes[i].stuck {
                if st.line.is_some() {
                    keep.push(st.clone());
                    continue;
                }
                let Some(c) = index.get(&st.to).map(|&j| &shapes[j]) else {
                    touched = true;
                    continue;
                };
                let (Some(cp), Some(op)) = (c.conn_points().get(st.point).copied(), s.conn_points().get(st.own).copied()) else {
                    touched = true;
                    continue;
                };
                if near(cp, op) {
                    keep.push(st.clone());
                    continue;
                }
                touched = true;
                if placed || (moved_itself && !changed(c)) {
                    // Moved away (or held by another carrier): loose.
                    continue;
                }
                let turn = c.angle + st.turn - s.angle;
                if turn.abs() > 1e-9 {
                    s.turn_about(turn, op);
                }
                if let Some(now) = s.conn_points().get(st.own).copied() {
                    s.shift((cp.0 - now.0, cp.1 - now.1));
                }
                placed = true;
                keep.push(st.clone());
            }
            if touched {
                s.stuck = keep;
                shapes[i] = s;
                again = true;
            }
        }
        // Connectors.
        for i in 0..shapes.len() {
            let Some(l) = shapes[i].link.clone() else { continue };
            if l.begin.is_none() && l.end.is_none() {
                continue;
            }
            let Some((a, b)) = link_ends(&shapes[i]) else { continue };
            let moved_itself = changed(&shapes[i]);
            let mut ends = [a, b];
            let mut dirs = [None, None];
            let mut glues = [l.begin.clone(), l.end.clone()];
            let mut moved = false;
            // An end that slides along a pipe comes after the other one, which it follows.
            let slides = |g: &Option<Glue>| g.as_ref().is_some_and(|g| g.slide);
            let order = if slides(&glues[0]) && !slides(&glues[1]) { [1, 0] } else { [0, 1] };
            for k in order {
                let Some(mut g) = glues[k].clone() else { continue };
                if g.line.is_some() {
                    continue;
                }
                if g.dynamic {
                    // The point nearest the other end (or the other shape's centre).
                    let other = match &glues[1 - k] {
                        Some(o) if o.dynamic && o.line.is_none() => index.get(&o.shape).map_or(ends[1 - k], |&j| shapes[j].pin),
                        // Square above or below the shape on the pipe.
                        Some(o) if o.slide => match (index.get(&o.shape).map(|&j| &shapes[j]), index.get(&g.shape).map(|&j| shapes[j].pin)) {
                            (Some(pipe), Some(pin)) => {
                                let at = slide_at(pipe, pin, o.at);
                                pipe.to_page((at.0 * pipe.w / 2.0, at.1 * pipe.h / 2.0))
                            }
                            _ => ends[1 - k],
                        },
                        _ => ends[1 - k],
                    };
                    if let Some(&j) = index.get(&g.shape) {
                        let t = &shapes[j];
                        g.point = nearest_point(t, other).1;
                        glues[k] = Some(g.clone());
                    }
                }
                // Taken off the pipe by hand: no longer on one of its long sides.
                let mut off = true;
                if g.slide
                    && let Some(&j) = index.get(&g.shape)
                {
                    let t = &shapes[j];
                    let l = t.to_local(ends[k]);
                    off = (l.1.abs() - t.h / 2.0).abs() > 1e-3 || l.0.abs() > t.w / 2.0 + 1e-3;
                    let at = slide_at(t, ends[1 - k], g.at);
                    if g.at.is_none_or(|w| (w.0 - at.0).abs() > 1e-9 || (w.1 - at.1).abs() > 1e-9) && !(off && moved_itself && !changed(t)) {
                        g.at = Some(at);
                        glues[k] = Some(g.clone());
                    }
                }
                let found = index.get(&g.shape).map(|&j| &shapes[j]).and_then(|t| glue_pos(std::slice::from_ref(t), &g));
                match found {
                    None => glues[k] = None,
                    Some((t, tp)) => {
                        dirs[k] = exit_dir(t, tp);
                        if near(tp, ends[k]) {
                            continue;
                        }
                        if off && moved_itself && !changed(t) {
                            glues[k] = None;
                        } else {
                            ends[k] = tp;
                            moved = true;
                        }
                    }
                }
            }
            let [begin, end] = glues;
            if moved {
                reroute(&mut shapes[i], ends[0], ends[1], dirs[0], dirs[1]);
                again = true;
            }
            if begin != l.begin || end != l.end {
                if let Some(x) = shapes[i].link.as_mut() {
                    x.begin = begin;
                    x.end = end;
                }
                again = true;
            }
        }
        if !again {
            break;
        }
        any = true;
    }
    any
}

// ---- Gluing to guides and construction lines ----

/// The guides, guide cross arms and construction lines of page `p`.
pub fn page_lines(p: &PageSettings) -> Lines {
    let mut v = Lines::new();
    let f = |x: f32| f64::from(x);
    for (i, g) in p.guides.iter().enumerate() {
        let e = if g.vertical { Endless { at: (f(g.pos), 0.0), angle: 90.0 } } else { Endless { at: (0.0, f(g.pos)), angle: 0.0 } };
        v.push((LineRef::Guide(i), e));
    }
    for (i, c) in p.crosses.iter().enumerate() {
        v.push((LineRef::Cross(i, true), Endless { at: (f(c.x), f(c.y)), angle: 90.0 }));
        v.push((LineRef::Cross(i, false), Endless { at: (f(c.x), f(c.y)), angle: 0.0 }));
    }
    for (i, c) in p.clines.iter().enumerate() {
        v.push((LineRef::CLine(i), Endless { at: (f(c.point.0), f(c.point.1)), angle: f(c.angle) }));
    }
    v
}

/// The point of line `l` nearest `p`.
pub fn foot(l: &Endless, p: P) -> P {
    let (s, c) = l.angle.to_radians().sin_cos();
    let t = (p.0 - l.at.0) * c + (p.1 - l.at.1) * s;
    (l.at.0 + t * c, l.at.1 + t * s)
}

/// Lines are kept in f32: a point within this distance (mm) lies on the line.
const LINE_EPS: f64 = 2e-3;

fn on(l: &Endless, p: P) -> bool {
    let f = foot(l, p);
    (f.0 - p.0).hypot(f.1 - p.1) <= LINE_EPS
}

/// The same line (geometrically) as `l`.
fn same(a: &Endless, b: &Endless) -> bool {
    on(a, b.at) && ((a.angle - b.angle).rem_euclid(180.0).min((b.angle - a.angle).rem_euclid(180.0)) < 1e-3)
}

/// The line `p` lies on, if any.
pub fn line_at(lines: &Lines, p: P) -> Option<LineRef> {
    lines.iter().find(|(_, l)| on(l, p)).map(|(r, _)| *r)
}

/// The point of `s` that sticks with `own` ([`REF_POINT`]: the reference point).
fn own_point(s: &Shape, own: usize) -> Option<P> {
    if own == REF_POINT { Some(s.ref_point()) } else { s.conn_points().get(own).copied() }
}

/// The points of `s` lying on lines: its connection points, or its reference point if it has none.
pub fn line_sticks(s: &Shape, lines: &Lines) -> Vec<Stick> {
    let pts = s.conn_points();
    let own: Vec<(usize, P)> = if pts.is_empty() { vec![(REF_POINT, s.ref_point())] } else { pts.into_iter().enumerate().collect() };
    let mut out: Vec<Stick> = Vec::new();
    for (i, p) in own {
        if let Some(r) = line_at(lines, p)
            && !out.iter().any(|x| x.line == Some(r))
        {
            out.push(Stick::on_line(i, r));
        }
    }
    out
}

/// After lines were added or removed: line glue follows its line to its new place in the lists
/// (found by its geometry, also when a cross was split into guides); glue to a removed line goes.
pub fn remap_lines(shapes: &mut [Shape], before: &Lines, now: &Lines) {
    let map = |r: LineRef| -> Option<LineRef> {
        let (_, l) = before.iter().find(|(x, _)| *x == r)?;
        now.iter().find(|(_, m)| same(l, m)).map(|(x, _)| *x)
    };
    for s in shapes.iter_mut() {
        s.stuck.retain_mut(|st| match st.line {
            Some(r) => match map(r) {
                Some(n) => {
                    st.line = Some(n);
                    true
                }
                None => false,
            },
            None => true,
        });
        if let Some(l) = s.link.as_mut() {
            for g in [&mut l.begin, &mut l.end] {
                if let Some(r) = g.as_ref().and_then(|x| x.line) {
                    *g = map(r).map(Glue::line);
                }
            }
        }
    }
}

/// Bring what is glued to lines back onto them: when a line moved, the shape or connector end
/// moves across onto it; when the shape (or connector) itself moved away, it comes loose.
/// `before` are the shape placements, `lines_before` the lines before the change (the same
/// lists as `lines`). Whether anything changed.
pub fn resolve_lines(shapes: &mut [Shape], before: &Seen, lines_before: &Lines, lines: &Lines) -> bool {
    let changed = |s: &Shape| before.get(&s.id).is_none_or(|v| *v != placement(s));
    let line_moved = |r: LineRef| -> bool {
        match (lines_before.iter().find(|(x, _)| *x == r), lines.iter().find(|(x, _)| *x == r)) {
            (Some((_, a)), Some((_, b))) => a != b,
            _ => true,
        }
    };
    let get = |r: LineRef| lines.iter().find(|(x, _)| *x == r).map(|(_, l)| *l);
    let mut any = false;
    for i in 0..shapes.len() {
        if shapes[i].stuck.iter().any(|st| st.line.is_some()) {
            let mut s = shapes[i].clone();
            let moved_itself = changed(&s);
            let mut keep = Vec::new();
            let mut touched = false;
            for st in shapes[i].stuck.clone() {
                let Some(r) = st.line else {
                    keep.push(st);
                    continue;
                };
                let (Some(l), Some(p)) = (get(r), own_point(&s, st.own)) else {
                    touched = true;
                    continue;
                };
                if on(&l, p) {
                    keep.push(st);
                    continue;
                }
                touched = true;
                if moved_itself && !line_moved(r) {
                    continue;
                }
                let f = foot(&l, p);
                s.shift((f.0 - p.0, f.1 - p.1));
                keep.push(st);
            }
            if touched {
                s.stuck = keep;
                shapes[i] = s;
                any = true;
            }
        }
        let Some(link) = shapes[i].link.clone() else { continue };
        if ![&link.begin, &link.end].iter().any(|g| g.as_ref().is_some_and(|g| g.line.is_some())) {
            continue;
        }
        let Some((a, b)) = link_ends(&shapes[i]) else { continue };
        let moved_itself = changed(&shapes[i]);
        let mut ends = [a, b];
        let mut glues = [link.begin.clone(), link.end.clone()];
        let mut moved = false;
        for k in 0..2 {
            let Some(r) = glues[k].as_ref().and_then(|g| g.line) else { continue };
            let Some(l) = get(r) else {
                glues[k] = None;
                continue;
            };
            if on(&l, ends[k]) {
                continue;
            }
            if moved_itself && !line_moved(r) {
                glues[k] = None;
            } else {
                ends[k] = foot(&l, ends[k]);
                moved = true;
            }
        }
        // Ends glued to shapes keep the direction in which they leave them.
        let dir = |g: &Option<Glue>| g.as_ref().and_then(|g| glue_pos(shapes, g)).and_then(|(t, p)| exit_dir(t, p));
        let (da, db) = (dir(&glues[0]), dir(&glues[1]));
        let [begin, end] = glues;
        let s = &mut shapes[i];
        if begin != link.begin || end != link.end {
            if let Some(x) = s.link.as_mut() {
                x.begin = begin;
                x.end = end;
            }
            any = true;
        }
        if moved {
            reroute(s, ends[0], ends[1], da, db);
            any = true;
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Kind;

    fn rect(id: u64, x: f64, y: f64, w: f64, h: f64) -> Shape {
        Shape::from_drag(id, Kind::Rect, (x, y), (x + w, y + h))
    }

    #[test]
    fn routes_run_horizontally_and_vertically() {
        let v = route_points((0.0, 0.0), (20.0, 10.0), Route::Ortho, Some((1.0, 0.0)), Some((-1.0, 0.0)));
        assert_eq!(v, vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (20.0, 10.0)]);
        let v = route_points((0.0, 0.0), (20.0, 10.0), Route::Ortho, Some((1.0, 0.0)), Some((0.0, -1.0)));
        assert_eq!(v, vec![(0.0, 0.0), (20.0, 0.0), (20.0, 10.0)]);
        let v = route_points((0.0, 0.0), (20.0, 0.0), Route::Ortho, None, None);
        assert_eq!(v, vec![(0.0, 0.0), (20.0, 0.0)], "in line: straight");
        let v = route_points((0.0, 0.0), (20.0, 10.0), Route::Ortho, Some((1.0, 0.0)), Some((1.0, 0.0)));
        assert_eq!(v[1], (30.0, 0.0), "both to the right: bend beyond");
        assert_eq!(route_points((0.0, 0.0), (5.0, 5.0), Route::Straight, None, None).len(), 2);
    }

    #[test]
    fn connectors_follow_their_shapes_and_come_loose_when_moved() {
        let a = rect(1, 0.0, 0.0, 20.0, 10.0);
        let b = rect(2, 60.0, 30.0, 20.0, 10.0);
        // Right middle of a to left middle of b.
        let (pa, pb) = (a.conn_points()[1], b.conn_points()[3]);
        assert_eq!((pa, pb), ((20.0, 5.0), (60.0, 35.0)));
        let mut c = connector(3, pa, pb, Route::Ortho);
        c.link = Some(Link { route: Route::Ortho, begin: glue_at(&[a.clone()], pa, &[]), end: Some(Glue::point(2, 3)), ..Link::default() });
        let mut v = vec![a, b, c];
        let before = seen(&v);
        v[1].shift((0.0, 20.0));
        assert!(resolve(&mut v, &before));
        assert_eq!(link_ends(&v[2]), Some(((20.0, 5.0), (60.0, 55.0))), "the end follows");
        assert!(v[2].path().windows(2).all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1), "only straight pieces");
        // Moving the connector itself makes it loose.
        let before = seen(&v);
        v[2].shift((5.0, 5.0));
        resolve(&mut v, &before);
        assert_eq!(v[2].link.as_ref().map(|l| (l.begin.is_some(), l.end.is_some())), Some((false, false)));
    }

    #[test]
    fn shapes_snapped_on_follow_their_carrier_and_come_loose_when_pulled_away() {
        // A cabinet with a point at its top left, a device with one at its top left.
        let mut cab = rect(1, 0.0, 0.0, 50.0, 100.0);
        cab.set_conn_page(&[(0.0, 90.0)]);
        let mut dev = rect(2, 0.0, 80.0, 40.0, 10.0);
        dev.set_conn_page(&[(0.0, 90.0)]);
        let mut v = vec![cab, dev];
        let st = sticks_for(&v[1], &v, &[]);
        assert_eq!(st, vec![Stick { own: 0, to: 1, point: 0, turn: 0.0, line: None }]);
        v[1].stuck = st;
        assert!(sticks_for(&v[0], &v, &[]).is_empty(), "no stick back to a shape that hangs on it");
        let before = seen(&v);
        v[0].shift((100.0, 0.0));
        resolve(&mut v, &before);
        assert_eq!(v[1].pin, (120.0, 85.0), "the device follows");
        let before = seen(&v);
        v[0].turn_about(90.0, (100.0, 0.0));
        resolve(&mut v, &before);
        assert!((v[1].angle - 90.0).abs() < 1e-9, "and turns with it");
        assert!(near(v[1].conn_points()[0], v[0].conn_points()[0]));
        let before = seen(&v);
        v[1].shift((300.0, 0.0));
        resolve(&mut v, &before);
        assert!(v[1].stuck.is_empty(), "pulled away: loose");
        assert_eq!(followers(&v, &[1]), Vec::<u64>::new());
    }

    #[test]
    fn chains_follow_and_followers_are_found() {
        let mut a = rect(1, 0.0, 0.0, 10.0, 10.0);
        a.set_conn_page(&[(10.0, 10.0)]);
        let mut b = rect(2, 10.0, 10.0, 10.0, 10.0);
        b.set_conn_page(&[(10.0, 10.0), (20.0, 20.0)]);
        let mut c = rect(3, 20.0, 20.0, 10.0, 10.0);
        c.set_conn_page(&[(20.0, 20.0)]);
        b.stuck = vec![Stick { own: 0, to: 1, point: 0, turn: 0.0, line: None }];
        c.stuck = vec![Stick { own: 0, to: 2, point: 1, turn: 0.0, line: None }];
        let mut v = vec![c, b, a];
        assert_eq!(followers(&v, &[1]), vec![2, 3]);
        let before = seen(&v);
        v[2].shift((5.0, 0.0));
        resolve(&mut v, &before);
        assert_eq!(v[0].pin, (30.0, 25.0), "two steps down the chain");
    }

    #[test]
    fn a_hop_connector_draws_two_short_pieces() {
        let mut c = connector(1, (0.0, 0.0), (40.0, -30.0), Route::Ortho);
        assert!(hop_pieces(&c).is_none());
        c.link.as_mut().map(|l| l.hop = Some(Hop::default()));
        let path = c.path();
        let v = hop_pieces(&c).map(|p| p.map(|x| (x.0, x.1)));
        let (a, b) = (path[0], path[path.len() - 1]);
        let first = path[1];
        let l = (first.0 - a.0).hypot(first.1 - a.1);
        let d = ((first.0 - a.0) / l * 8.0, (first.1 - a.1) / l * 8.0);
        assert_eq!(v.map(|p| p[0]), Some((a, (a.0 + d.0, a.1 + d.1))), "{path:?}");
        assert_eq!(v.map(|p| p[1].0), Some(b));
        let back = hop_pieces(&c).map(|p| p[1].1).unwrap_or_default();
        assert!(((back.0 - b.0).hypot(back.1 - b.1) - 8.0).abs() < 1e-9);
        assert_eq!(Hop::default().pieces[0].end.kind, crate::style::EndKind::Filled);
    }

    #[test]
    fn deleting_a_point_keeps_the_others_glued() {
        let mut a = rect(1, 0.0, 0.0, 20.0, 10.0);
        a.set_conn_page(&[(0.0, 5.0), (10.0, 10.0), (20.0, 5.0)]);
        let mut c1 = connector(2, (10.0, 10.0), (10.0, 40.0), Route::Ortho);
        c1.link.as_mut().map(|l| l.begin = Some(Glue::point(1, 1)));
        let mut c2 = connector(3, (20.0, 5.0), (50.0, 5.0), Route::Ortho);
        c2.link.as_mut().map(|l| l.begin = Some(Glue::point(1, 2)));
        let mut v = vec![a, c1, c2];
        let before = seen(&v);
        v[0].set_conn_page(&[(0.0, 5.0), (20.0, 5.0)]);
        point_removed(&mut v, 1, 1);
        resolve(&mut v, &before);
        assert_eq!(v[1].link.as_ref().and_then(|l| l.begin.clone()), None, "the one on the deleted point is loose");
        assert_eq!(link_ends(&v[1]).map(|e| e.0), Some((10.0, 10.0)), "and stays where it was");
        assert_eq!(v[2].link.as_ref().and_then(|l| l.begin.clone()), Some(Glue::point(1, 1)));
        assert_eq!(link_ends(&v[2]).map(|e| e.0), Some((20.0, 5.0)), "the other keeps its point");
    }

    #[test]
    fn connectors_glue_onto_connectors_and_follow_them() {
        let a = rect(1, 0.0, 0.0, 20.0, 10.0);
        let mut main = connector(2, (20.0, 5.0), (80.0, 5.0), Route::Straight);
        main.link.as_mut().map(|l| l.begin = Some(Glue::point(1, 1)));
        let mut v = vec![a, main];
        // A branch glued onto the middle of the main line.
        let (g, q) = link_at(&v, (50.0, 6.0), 2.0, 3, &[]).unwrap_or((Glue::point(0, 0), (0.0, 0.0)));
        assert_eq!(q, (50.0, 5.0));
        assert_eq!(g.on, Some(0.5));
        let mut br = connector(3, q, (50.0, 40.0), Route::Ortho);
        br.link.as_mut().map(|l| l.begin = Some(g));
        v.push(br);
        assert!(link_at(&v, (50.0, 20.0), 2.0, 2, &[]).is_none(), "the main line cannot glue back onto its branch");
        let before = seen(&v);
        v[0].shift((0.0, 10.0));
        resolve(&mut v, &before);
        assert_eq!(link_ends(&v[2]).map(|e| e.0), Some((50.0, 10.0)), "the branch follows the main line");
        assert_eq!(point_on(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], 1.0), (10.0, 0.0));
    }

    /// A pipe from (0, 47) to (120, 53) and a device above it, joined with a sliding line.
    fn on_pipe() -> Vec<Shape> {
        let mut p = crate::form::pipe(120.0, 6.0, [0, 0, 200], [0, 0, 0], "LAN");
        p.id = 1;
        p.shift((60.0, 50.0));
        let d = rect(2, 20.0, 80.0, 10.0, 10.0);
        let (q, i) = nearest_point(&d, (25.0, 50.0));
        let g = Glue::sliding(&p, q);
        let mut c = connector(3, (25.0, 53.0), q, Route::Ortho);
        c.link = Some(Link { begin: Some(g), end: Some(Glue::dynamic(2, i)), ..c.link.clone().unwrap_or_default() });
        vec![p, d, c]
    }

    #[test]
    fn a_line_on_a_pipe_slides_and_stays_square() {
        let ends = |v: &[Shape]| link_ends(&v[2]).unwrap_or_default();
        let is = |a: (P, P), b: (P, P)| near(a.0, b.0) && near(a.1, b.1);
        let mut v = on_pipe();
        let before = seen(&v);
        resolve(&mut v, &before);
        assert!(is(ends(&v), ((25.0, 53.0), (25.0, 80.0))), "{:?}", ends(&v));
        assert!(v[2].path().len() == 2 || v[2].path().iter().all(|p| (p.0 - 25.0).abs() < 1e-6));
        // The device moves along, then below the pipe.
        for (d, want) in [((40.0, 5.0), ((65.0, 53.0), (65.0, 85.0))), ((0.0, -70.0), ((65.0, 47.0), (65.0, 25.0)))] {
            let before = seen(&v);
            v[1].shift(d);
            resolve(&mut v, &before);
            assert!(is(ends(&v), want), "{:?}", ends(&v));
            let l = v[2].link.clone().unwrap_or_default();
            assert!(l.begin.is_some_and(|g| g.slide) && l.end.is_some_and(|g| g.dynamic), "still glued at both ends");
        }
        // The pipe moves: the line stays with the device.
        let before = seen(&v);
        v[0].shift((-30.0, 10.0));
        resolve(&mut v, &before);
        assert!(is(ends(&v), ((65.0, 57.0), (65.0, 25.0))), "{:?}", ends(&v));
        // Beyond the end of the pipe the line stays on its last place.
        let before = seen(&v);
        v[1].shift((100.0, 0.0));
        resolve(&mut v, &before);
        let x = ends(&v).0.0;
        assert!(x < 90.0 && x > 85.0 && (ends(&v).0.1 - 57.0).abs() < 1e-3, "{x}");
        // Nothing left to do: it does not wander.
        let s = seen(&v);
        assert!(!resolve(&mut v, &s));
        // Pulled off by hand: loose.
        let before = seen(&v);
        let (a, b) = ends(&v);
        reroute(&mut v[2], (a.0, a.1 - 10.0), b, None, None);
        resolve(&mut v, &before);
        assert!(v[2].link.as_ref().is_some_and(|l| l.begin.is_none()));
        // For Visio the place is a connection point.
        let w = on_pipe();
        let e = places_as_points(&w).unwrap_or_default();
        assert!(e[2].link.as_ref().and_then(|l| l.begin.clone()).is_some_and(|g| !g.slide && e[0].conn_points().get(g.point).is_some_and(|p| near(*p, (25.0, 53.0)))));
    }

    #[test]
    fn a_pipe_is_found_under_the_pointer_unless_something_lies_over_it() {
        let v = on_pipe();
        assert_eq!(pipe_at(&v, (80.0, 54.0), 2.0, &[]).map(|s| s.id), Some(1));
        assert!(pipe_at(&v, (80.0, 60.0), 2.0, &[]).is_none());
        let mut w = v.clone();
        w.push(rect(9, 75.0, 45.0, 10.0, 10.0));
        assert!(pipe_at(&w, (80.0, 50.0), 2.0, &[]).is_none());
    }

    #[test]
    fn dynamic_ends_take_the_nearest_point() {
        let a = rect(1, 0.0, 0.0, 20.0, 10.0);
        let b = rect(2, 60.0, 0.0, 20.0, 10.0);
        let mut c = connector(3, (20.0, 5.0), (60.0, 5.0), Route::Ortho);
        let dynamic = |shape| Some(Glue::dynamic(shape, 0));
        c.link = Some(Link { begin: dynamic(1), end: dynamic(2), ..Link::default() });
        let mut v = vec![a, b, c];
        let before = seen(&v);
        // b goes above a: the ends switch to the top of a and the bottom of b.
        v[1].shift((-60.0, 50.0));
        resolve(&mut v, &before);
        assert_eq!(link_ends(&v[2]), Some(((10.0, 10.0), (10.0, 50.0))));
    }

    #[test]
    fn pieces_and_corners_move_by_hand_and_stay() {
        // An L: right, then down.
        let mut c = connector(1, (0.0, 0.0), (40.0, -30.0), Route::Ortho);
        c.link.as_mut().map(|l| l.points = vec![(40.0, 0.0)]);
        c.link.as_mut().map(|l| l.ends = Some(((0.0, 0.0), (40.0, -30.0))));
        let pts = link_points((0.0, 0.0), (40.0, -30.0), c.link.as_ref().unwrap_or(&Link::default()), None, None);
        set_path(&mut c, &pts);
        assert_eq!(c.path(), vec![(0.0, 0.0), (40.0, 0.0), (40.0, -30.0)]);
        // The first piece (at the start) moves down: a short new piece from the start.
        move_piece(&mut c, 0, (20.0, -10.0));
        assert_eq!(c.path(), vec![(0.0, 0.0), (0.0, -10.0), (40.0, -10.0), (40.0, -30.0)]);
        // The ends move: the corners next to them follow, the way stays.
        reroute(&mut c, (5.0, 0.0), (50.0, -30.0), None, None);
        assert_eq!(c.path(), vec![(5.0, 0.0), (5.0, -10.0), (50.0, -10.0), (50.0, -30.0)]);
        // A corner moved freely makes a slant.
        move_corner(&mut c, 2, (60.0, -20.0), true);
        assert_eq!(c.path()[2], (60.0, -20.0));
        let (pieces, corners) = way_handles(&c);
        assert_eq!((pieces.len(), corners.len()), (3, 2));
    }

    #[test]
    fn a_point_on_the_side_of_a_tall_shape_leaves_sideways() {
        let tall = Shape::from_drag(1, crate::shapes::Kind::Rect, (0.0, 0.0), (10.0, 200.0));
        // On the right side, far above the middle.
        assert_eq!(exit_dir(&tall, (10.0, 180.0)), Some((1.0, 0.0)));
        assert_eq!(exit_dir(&tall, (5.0, 200.0)), Some((0.0, 1.0)));
        assert!(crate::sheet::Behavior::default().handles && crate::sheet::Behavior::default().group_text);
    }

    #[test]
    fn middle_pieces_and_curves_bend() {
        let mut c = connector(1, (0.0, 0.0), (40.0, 20.0), Route::Ortho);
        assert_eq!(c.path().len(), 4);
        bend_to(&mut c, (30.0, 7.0), None, None);
        assert_eq!(c.path()[1], (30.0, 0.0), "the vertical piece moved to x = 30");
        assert_eq!(bend_handle(&c), Some((30.0, 10.0)));
        let mut k = connector(2, (0.0, 0.0), (40.0, 0.0), Route::Curve);
        let top = bend_handle(&k).unwrap_or_default();
        assert!((top.1 - 5.0).abs() < 1e-9, "a quarter of the length, half of it at the top: {top:?}");
        bend_to(&mut k, (20.0, -8.0), None, None);
        assert!((bend_handle(&k).unwrap_or_default().1 + 8.0).abs() < 1e-9);
    }

    #[test]
    fn glue_to_lines_follows_moves_and_removals() {
        let mut page = PageSettings::default();
        page.guides.push(crate::page::Guide { vertical: true, pos: 50.0 });
        page.guides.push(crate::page::Guide { vertical: false, pos: 80.0 });
        let lines = page_lines(&page);
        let mut r = rect(1, 50.0, 10.0, 20.0, 10.0);
        r.set_conn_page(&[(50.0, 15.0)]);
        r.stuck = line_sticks(&r, &lines);
        assert_eq!(r.stuck, vec![Stick::on_line(0, LineRef::Guide(0))]);
        let mut c = connector(2, (0.0, 80.0), (30.0, 30.0), Route::Straight);
        c.link = Some(Link { route: Route::Straight, begin: Some(Glue::line(LineRef::Guide(1))), ..Link::default() });
        let mut v = vec![r, c];
        let before = seen(&v);
        let mut moved = page.clone();
        moved.guides[0].pos = 70.0;
        moved.guides[1].pos = 90.0;
        resolve_lines(&mut v, &before, &lines, &page_lines(&moved));
        let q = v[0].conn_points()[0];
        assert!((q.0 - 70.0).abs() < 1e-9 && (q.1 - 15.0).abs() < 1e-9, "the shape went with the guide: {q:?}");
        assert_eq!(link_ends(&v[1]).map(|e| e.0), Some((0.0, 90.0)), "the end too");
        // The first guide is removed: the shape lets go, the end keeps its (renumbered) guide.
        let mut fewer = moved.clone();
        fewer.guides.remove(0);
        remap_lines(&mut v, &page_lines(&moved), &page_lines(&fewer));
        assert!(v[0].stuck.is_empty());
        assert_eq!(v[1].link.as_ref().and_then(|l| l.begin.as_ref()).and_then(|g| g.line), Some(LineRef::Guide(0)));
    }
}
