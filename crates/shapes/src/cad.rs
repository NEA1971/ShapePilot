//! Editing as in a CAD program (1.22.1): parallel copies, trimming and extending at the next
//! crossing, corners rounded or cut off one by one, two lines joined with such a corner.
//!
//! Everything works on page mm and gives new shapes back; nothing is changed in place. What goes
//! wrong is told as the id of a text.

use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

use crate::shapes::{self, Kind, P, Shape, arc_points, circle3, seg_dist};

/// How a single corner of a polyline or polygon is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cut {
    /// Rounded with this radius; 0 is a sharp corner (in a shape whose other corners are round).
    Round(f64),
    /// Cut off: this far back on the edge before and on the edge after the corner.
    Bevel(f64, f64),
}

impl Cut {
    fn turned(self) -> Cut {
        match self {
            Cut::Bevel(a, b) => Cut::Bevel(b, a),
            r => r,
        }
    }

    /// A cut from the style (negative) as one of its own.
    fn own(self) -> Cut {
        match self {
            Cut::Round(r) => Cut::Round(r.abs()),
            Cut::Bevel(a, b) => Cut::Bevel(a.abs(), b.abs()),
        }
    }

    fn is_none(self) -> bool {
        match self {
            Cut::Round(r) => r <= EPS,
            Cut::Bevel(a, b) => a <= EPS && b <= EPS,
        }
    }

    pub(crate) fn sanitize(&mut self) {
        let f = |v: &mut f64| *v = if v.is_finite() { v.clamp(0.0, 1e7) } else { 0.0 };
        match self {
            Cut::Round(r) => f(r),
            Cut::Bevel(a, b) => {
                f(a);
                f(b);
            }
        }
    }
}

/// Corner `at` (its point in [`Shape::pts`]) has a cut of its own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    pub at: usize,
    pub cut: Cut,
}

/// What the style gives to every corner without a cut of its own: size, and whether the corner is cut
/// off (a chamfer) instead of rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rest {
    pub r: f64,
    pub bevel: bool,
}

impl Rest {
    const NONE: Rest = Rest { r: 0.0, bevel: false };

    pub(crate) fn of(s: &crate::style::Style) -> Rest {
        Rest { r: s.radius, bevel: s.bevel }
    }

    /// Of a box, whose size is limited by its sides.
    fn of_box(s: &Shape) -> Rest {
        Rest { r: s.corner_radius(), bevel: s.style.bevel }
    }

    /// As the cut of a corner: marked by a negative size.
    fn cut(self) -> Cut {
        if self.bevel { Cut::Bevel(-self.r, -self.r) } else { Cut::Round(-self.r) }
    }
}

/// The id of a text saying why something cannot be done.
pub type Res<T> = Result<T, &'static str>;

const EPS: f64 = 1e-6;

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn add(a: P, v: P, t: f64) -> P {
    (a.0 + v.0 * t, a.1 + v.1 * t)
}

fn len(v: P) -> f64 {
    v.0.hypot(v.1)
}

fn dot(a: P, b: P) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn cross(a: P, b: P) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn unit(v: P) -> Option<P> {
    let l = len(v);
    (l > 1e-9).then(|| (v.0 / l, v.1 / l))
}

/// The cut of each of `n` corners: its own, else `rest` for all.
fn cuts_of(n: usize, corners: &[Corner], rest: Rest) -> Vec<Option<Cut>> {
    let mut v = vec![None; n];
    for c in corners {
        if let Some(x) = v.get_mut(c.at) {
            *x = Some(c.cut);
        }
    }
    if rest.r > EPS {
        for x in v.iter_mut().filter(|x| x.is_none()) {
            *x = Some(rest.cut());
        }
    }
    v
}

/// How far from each corner its cut begins, on the edge before and the edge after, as asked for
/// (not yet fitted to the edges), and the opening angle there.
fn setbacks(v: &[P], closed: bool, cuts: &[Option<Cut>]) -> Vec<(f64, f64, f64)> {
    let n = v.len();
    (0..n)
        .map(|i| {
            let none = (0.0, 0.0, 0.0);
            if n < 3 || (!closed && (i == 0 || i + 1 == n)) {
                return none;
            }
            let (Some(p), Some(a), Some(b), Some(Some(cut))) = (v.get(i), v.get((i + n - 1) % n), v.get((i + 1) % n), cuts.get(i)) else {
                return none;
            };
            let (la, lb) = (len(sub(*a, *p)), len(sub(*b, *p)));
            let (Some(u), Some(w)) = (unit(sub(*a, *p)), unit(sub(*b, *p))) else { return none };
            let ang = dot(u, w).clamp(-1.0, 1.0).acos();
            if ang < 1e-3 || PI - ang < 1e-3 {
                return none;
            }
            match cut {
                Cut::Round(r) if *r < 0.0 => {
                    let t = (-r / (ang / 2.0).tan()).min(la / 2.0).min(lb / 2.0);
                    (t, t, ang)
                }
                Cut::Round(r) => {
                    let t = r / (ang / 2.0).tan();
                    (t, t, ang)
                }
                Cut::Bevel(r, _) if *r < 0.0 => {
                    let t = (-r).min(la / 2.0).min(lb / 2.0);
                    (t, t, ang)
                }
                Cut::Bevel(a, b) => (*a, *b, ang),
            }
        })
        .collect()
}

/// The same, made smaller where two corners share an edge that is too short for both.
fn fitted(v: &[P], closed: bool, cuts: &[Option<Cut>]) -> Vec<(f64, f64, f64)> {
    let want = setbacks(v, closed, cuts);
    let n = v.len();
    let at = |i: usize| want.get(i % n.max(1)).copied().unwrap_or_default();
    let edge = |i: usize| match (v.get(i % n.max(1)), v.get((i + 1) % n.max(1))) {
        (Some(a), Some(b)) => len(sub(*b, *a)),
        _ => 0.0,
    };
    let room = |i: usize| {
        let need = at(i).1 + at(i + 1).0;
        if need > edge(i) && need > 0.0 { edge(i) / need } else { 1.0 }
    };
    (0..n)
        .map(|i| {
            let f = room((i + n - 1) % n).min(room(i));
            let w = at(i);
            (w.0 * f, w.1 * f, w.2)
        })
        .collect()
}

/// The drawn points of a path through `v` with its corners cut, each with the corner it belongs to.
fn drawn(v: &[P], closed: bool, cuts: &[Option<Cut>]) -> Vec<(P, usize)> {
    let n = v.len();
    let back = fitted(v, closed, cuts);
    let mut out = Vec::with_capacity(n * 4);
    for (i, p) in v.iter().enumerate() {
        let (ta, tb, ang) = back.get(i).copied().unwrap_or_default();
        let (Some(a), Some(b)) = (v.get((i + n - 1) % n), v.get((i + 1) % n)) else { continue };
        let (Some(u), Some(w), true) = (unit(sub(*a, *p)), unit(sub(*b, *p)), ta > EPS || tb > EPS) else {
            out.push((*p, i));
            continue;
        };
        let (from, to) = (add(*p, u, ta), add(*p, w, tb));
        if matches!(cuts.get(i), Some(Some(Cut::Bevel(..)))) {
            out.push((from, i));
            out.push((to, i));
            continue;
        }
        let r = ta * (ang / 2.0).tan();
        // The point of the arc nearest the corner.
        let Some(m) = unit((u.0 + w.0, u.1 + w.1)) else { continue };
        let mid = add(*p, m, r / (ang / 2.0).sin() - r);
        // Fine enough that the chords stay within 0.01 mm.
        let step = 2.0 * (1.0 - (0.01 / r.max(0.02))).clamp(-1.0, 1.0).acos();
        let k = ((PI - ang) / step.max(1e-3)).ceil().clamp(4.0, 90.0) as usize;
        out.extend(arc_points(from, mid, to, k).into_iter().map(|q| (q, i)));
    }
    out
}

/// The outline of a path whose corners have cuts of their own; the others get `rest`.
pub(crate) fn outline(v: &[P], closed: bool, corners: &[Corner], rest: Rest) -> Vec<P> {
    drawn(v, closed, &cuts_of(v.len(), corners, rest)).into_iter().map(|p| p.0).collect()
}

/// The corners of a box, polyline or polygon with their cuts as a CAD program writes them: points,
/// each with the bulge of the piece that starts there (tangent of a quarter of the arc's angle,
/// positive counter-clockwise), and whether it is closed. `None` for other kinds.
pub fn bulged(s: &Shape) -> Option<(Vec<(P, f64)>, bool)> {
    let (v, cuts, closed) = match s.kind {
        Kind::Rect => (s.corners().to_vec(), cuts_of(4, &[], Rest::of_box(s)), true),
        Kind::Poly => (s.path(), cuts_of(s.pts.len(), &s.corners, Rest::of(&s.style)), s.closed),
        _ => return None,
    };
    let n = v.len();
    let back = fitted(&v, closed, &cuts);
    let mut out = Vec::with_capacity(n * 2);
    for (i, p) in v.iter().enumerate() {
        let (ta, tb, ang) = back.get(i).copied().unwrap_or_default();
        let (Some(a), Some(b)) = (v.get((i + n - 1) % n), v.get((i + 1) % n)) else { continue };
        let (Some(u), Some(w), true) = (unit(sub(*a, *p)), unit(sub(*b, *p)), ta > EPS || tb > EPS) else {
            out.push((*p, 0.0));
            continue;
        };
        let bulge = match cuts.get(i) {
            Some(Some(Cut::Round(_))) => ((PI - ang) / 4.0).tan() * cross(w, u).signum(),
            _ => 0.0,
        };
        out.push((add(*p, u, ta), bulge));
        out.push((add(*p, w, tb), 0.0));
    }
    Some((out, closed))
}

// ---- What can be worked on ----

/// The way of a shape: points with their corners, or a piece of a circle.
#[derive(Clone, Debug)]
enum Way {
    Line {
        /// The corners.
        v: Vec<P>,
        cuts: Vec<Option<Cut>>,
        closed: bool,
        /// The points as drawn, with their corner.
        pts: Vec<(P, usize)>,
    },
    /// From angle `a` on by `sweep` (counter-clockwise when positive); a whole circle: 2π.
    Arc { c: P, r: f64, a: f64, sweep: f64 },
}

fn on_circle(c: P, r: f64, a: f64) -> P {
    (c.0 + r * a.cos(), c.1 + r * a.sin())
}

/// The angle from `a` to the direction of `p`, going the way of `sweep`: 0…2π.
fn turn_to(c: P, a: f64, sweep: f64, p: P) -> f64 {
    let t = (p.1 - c.1).atan2(p.0 - c.0) - a;
    if sweep >= 0.0 { t.rem_euclid(TAU) } else { (-t).rem_euclid(TAU) }
}

fn arc_of(a: P, m: P, b: P) -> Option<Way> {
    let (c, r) = circle3(a, m, b)?;
    let ang = |p: P| (p.1 - c.1).atan2(p.0 - c.0);
    let ccw = (ang(b) - ang(a)).rem_euclid(TAU);
    let mid = (ang(m) - ang(a)).rem_euclid(TAU);
    Some(Way::Arc { c, r, a: ang(a), sweep: if mid <= ccw { ccw } else { ccw - TAU } })
}

/// Whether the shape is a plain line or outline that can be worked on.
fn plain(s: &Shape) -> bool {
    s.link.is_none()
        && s.dim.is_none()
        && s.image.is_none()
        && s.foreign.is_none()
        && s.frame.is_none()
        && s.viewport.is_none()
        && s.dock.is_none()
        && !s.logo
        && !s.hidden
        && !matches!(s.kind, Kind::Text | Kind::Group)
}

impl Way {
    fn of(s: &Shape) -> Option<Way> {
        if !plain(s) {
            return None;
        }
        let line = |v: Vec<P>, cuts: Vec<Option<Cut>>, closed: bool| {
            let pts = drawn(&v, closed, &cuts);
            (pts.len() >= 2).then_some(Way::Line { v, cuts, closed, pts })
        };
        match s.kind {
            Kind::Line => {
                let (a, b) = s.ends();
                (len(sub(b, a)) > EPS).then(|| line(vec![a, b], vec![None, None], false)).flatten()
            }
            Kind::Arc => match s.edit_points().as_slice() {
                [a, m, b] => arc_of(*a, *m, *b).or_else(|| line(vec![*a, *b], vec![None, None], false)),
                _ => None,
            },
            Kind::Ellipse => match crate::dim::circle_of(s) {
                Some((c, r)) => Some(Way::Arc { c, r, a: s.angle.to_radians(), sweep: TAU }),
                None => {
                    let o = s.outline();
                    let n = o.len();
                    line(o, vec![None; n], true)
                }
            },
            Kind::Rect => line(s.corners().to_vec(), cuts_of(4, &[], Rest::of_box(s)), true),
            Kind::Poly => {
                let v = s.path();
                let n = v.len();
                (n >= 2).then(|| line(v, cuts_of(n, &s.corners, Rest::of(&s.style)), s.closed)).flatten()
            }
            Kind::Text | Kind::Group => None,
        }
    }

    fn closed(&self) -> bool {
        match self {
            Way::Line { closed, .. } => *closed,
            Way::Arc { sweep, .. } => sweep.abs() >= TAU - 1e-9,
        }
    }

    /// The largest place on the way (places go from 0: pieces of a line, or the angle).
    fn end(&self) -> f64 {
        match self {
            Way::Line { pts, closed, .. } => (if *closed { pts.len() } else { pts.len() - 1 }) as f64,
            Way::Arc { sweep, .. } => sweep.abs(),
        }
    }

    /// The straight pieces of a line.
    fn pieces(&self) -> Vec<(P, P)> {
        match self {
            Way::Line { pts, closed, .. } => {
                let mut o: Vec<(P, P)> = pts.windows(2).filter_map(|w| Some((w.first()?.0, w.get(1)?.0))).collect();
                if *closed && let (Some(a), Some(b)) = (pts.last(), pts.first()) {
                    o.push((a.0, b.0));
                }
                o
            }
            Way::Arc { .. } => Vec::new(),
        }
    }

    fn at(&self, u: f64) -> P {
        match self {
            Way::Arc { c, r, a, sweep } => on_circle(*c, *r, a + u * sweep.signum()),
            Way::Line { pts, .. } => {
                let n = pts.len();
                let i = u.floor().max(0.0);
                let (k, t) = (i as usize, u - i);
                match (pts.get(k % n.max(1)), pts.get((k + 1) % n.max(1))) {
                    (Some(a), Some(b)) if t > 0.0 => add(a.0, sub(b.0, a.0), t),
                    (Some(a), _) => a.0,
                    _ => (0.0, 0.0),
                }
            }
        }
    }

    /// The place nearest to `p`, and how far it is.
    fn nearest(&self, p: P) -> (f64, f64) {
        match self {
            Way::Arc { c, r, a, sweep } => {
                let t = turn_to(*c, *a, *sweep, p);
                let e = self.end();
                if t <= e {
                    (t, (len(sub(p, *c)) - r).abs())
                } else {
                    let (d0, d1) = (len(sub(p, self.at(0.0))), len(sub(p, self.at(e))));
                    if d0 <= d1 { (0.0, d0) } else { (e, d1) }
                }
            }
            Way::Line { .. } => {
                let mut best = (0.0, f64::INFINITY);
                for (i, (a, b)) in self.pieces().into_iter().enumerate() {
                    let d = seg_dist(p, a, b);
                    if d < best.1 {
                        let v = sub(b, a);
                        let t = if dot(v, v) > 1e-18 { (dot(sub(p, a), v) / dot(v, v)).clamp(0.0, 1.0) } else { 0.0 };
                        best = (i as f64 + t, d);
                    }
                }
                best
            }
        }
    }

    /// How long the way is up to place `u`.
    fn length(&self, u: f64) -> f64 {
        match self {
            Way::Arc { r, .. } => r * u,
            Way::Line { .. } => self.pieces().iter().enumerate().map(|(i, (a, b))| (u - i as f64).clamp(0.0, 1.0) * len(sub(*b, *a))).sum(),
        }
    }

    /// The places where an edge crosses or touches the way, in order.
    fn crossings(&self, edges: &[Edge]) -> Vec<f64> {
        let mut u = Vec::new();
        match self {
            Way::Arc { c, r, a, sweep } => {
                for e in edges {
                    for p in e.on_circle(*c, *r) {
                        let t = turn_to(*c, *a, *sweep, p);
                        if t <= self.end() + 1e-9 {
                            u.push(t);
                        } else if TAU - t < 1e-9 {
                            u.push(0.0);
                        }
                    }
                }
            }
            Way::Line { closed, .. } => {
                let own = self.pieces();
                let n = own.len();
                for (i, (a, b)) in own.iter().enumerate() {
                    let v = sub(*b, *a);
                    let l = len(v);
                    if l < 1e-9 {
                        continue;
                    }
                    let mut put = |t: f64| {
                        if t > -EPS / l && t < 1.0 + EPS / l {
                            u.push(i as f64 + t.clamp(0.0, 1.0));
                        }
                    };
                    for e in edges {
                        e.on_ray(*a, v).into_iter().for_each(&mut put);
                    }
                    // Where the way crosses itself.
                    for (j, (c, d)) in own.iter().enumerate() {
                        let beside = i == j || i + 1 == j || j + 1 == i || (*closed && (i + 1 == n && j == 0 || j + 1 == n && i == 0));
                        if !beside {
                            Edge::Seg(*c, *d).on_ray(*a, v).into_iter().for_each(&mut put);
                        }
                    }
                }
            }
        }
        let e = self.end();
        if self.closed() {
            for x in &mut u {
                if (*x - e).abs() < 1e-9 {
                    *x = 0.0;
                }
            }
        }
        u.sort_by(f64::total_cmp);
        // The same point twice (at a corner, or two shapes crossing there).
        let mut out: Vec<f64> = Vec::new();
        for x in u {
            if out.last().is_none_or(|y| self.length(x) - self.length(*y) > 1e-5) {
                out.push(x);
            }
        }
        if self.closed()
            && out.len() > 1
            && out.first().zip(out.last()).is_some_and(|(a, b)| self.length(e) - self.length(*b) + self.length(*a) < 1e-5)
        {
            out.pop();
        }
        out
    }

    /// The points from place `a` to place `b` (beyond the end of a closed way: over its start).
    fn between(&self, a: f64, b: f64) -> Vec<P> {
        match self {
            Way::Arc { r, .. } => {
                let k = ((b - a) * r.sqrt() * 6.0).ceil().clamp(8.0, 180.0) as usize;
                (0..=k).map(|i| self.at(a + (b - a) * i as f64 / k as f64)).collect()
            }
            Way::Line { .. } => {
                let mut o = vec![self.at(a)];
                let mut k = a.floor() + 1.0;
                while k < b {
                    o.push(self.at(k));
                    k += 1.0;
                }
                o.push(self.at(b));
                o
            }
        }
    }

    /// The part from place `a` to place `b` as a shape; corners that are whole stay corners.
    fn part(&self, a: f64, b: f64, rest: Rest) -> Shape {
        let Way::Line { v, cuts, closed, pts } = self else {
            return Shape::arc(0, self.at(a), self.at((a + b) / 2.0), self.at(b));
        };
        let n = pts.len();
        let mut out: Vec<(P, Option<Cut>)> = vec![(self.at(a), None)];
        let mut k = if a.fract() > 1e-9 { a.floor() as usize + 1 } else { a.round() as usize };
        let last = if b.fract() > 1e-9 { b.floor() as usize } else { b.round() as usize };
        while k <= last {
            let Some((p, c)) = pts.get(k % n) else { break };
            // All points of this corner, in one go?
            let size = pts.iter().filter(|q| q.1 == *c).count();
            let first = pts.get((k + n - 1) % n).is_none_or(|q| q.1 != *c || size == n);
            let whole = size > 1 && first && k + size - 1 <= last;
            if let (true, Some(corner)) = (whole, v.get(*c)) {
                out.push((*corner, cuts.get(*c).copied().flatten()));
                k += size;
            } else {
                out.push((*p, None));
                k += 1;
            }
        }
        out.push((self.at(b), None));
        let _ = closed;
        // The ends may fall on points.
        let mut w: Vec<(P, Option<Cut>)> = Vec::with_capacity(out.len());
        for (p, c) in out {
            match w.last_mut() {
                Some(q) if len(sub(q.0, p)) < 1e-6 => q.1 = q.1.or(c),
                _ => w.push((p, c)),
            }
        }
        from_corners(&w, false, rest)
    }
}

/// A line, polyline or polygon through corners with their cuts; `rest` is what its style
/// gives to all others.
fn from_corners(w: &[(P, Option<Cut>)], closed: bool, rest: Rest) -> Shape {
    let pts: Vec<P> = w.iter().map(|x| x.0).collect();
    if let ([a, b], false) = (pts.as_slice(), closed) {
        return Shape::line(0, *a, *b);
    }
    let mut s = Shape::poly(0, &pts, closed);
    let n = w.len();
    for (i, (_, c)) in w.iter().enumerate() {
        let end = !closed && (i == 0 || i + 1 == n);
        let cut = match c {
            // The one all have: nothing to say.
            Some(c) if rest.r > EPS && *c == rest.cut() => continue,
            Some(c) => c.own(),
            None => Cut::Round(0.0),
        };
        if !end && (!cut.is_none() || rest.r > EPS) {
            s.corners.push(Corner { at: i, cut });
        }
    }
    s
}

/// Give `s` the geometry of `g`; look, text, data and name stay.
fn reshaped(s: &Shape, g: Shape) -> Shape {
    Shape {
        kind: g.kind,
        pin: g.pin,
        w: g.w,
        h: g.h,
        angle: g.angle,
        pts: g.pts,
        base: g.base,
        closed: g.closed,
        corners: g.corners,
        holes: Vec::new(),
        base_size: None,
        conn: None,
        stuck: Vec::new(),
        ..s.clone()
    }
}

// ---- Edges to cut or extend to ----

/// What cuts a line, or what it is extended to.
#[derive(Clone, Copy, Debug)]
pub enum Edge {
    Seg(P, P),
    /// Part of a circle: centre, radius, start angle, sweep.
    Arc(P, f64, f64, f64),
    /// A construction line: a point and its direction.
    Endless(P, P),
}

impl Edge {
    /// Where the line from `a` along `v` meets the edge, as multiples of `v`.
    fn on_ray(&self, a: P, v: P) -> Vec<f64> {
        match self {
            Edge::Seg(c, d) => {
                let w = sub(*d, *c);
                let den = cross(v, w);
                let l = len(w);
                if den.abs() < 1e-12 * len(v).max(1e-12) * l.max(1e-12) || l < 1e-9 {
                    return Vec::new();
                }
                let k = cross(sub(*c, a), v) / den;
                if k < -EPS / l || k > 1.0 + EPS / l { Vec::new() } else { vec![cross(sub(*c, a), w) / den] }
            }
            Edge::Endless(c, w) => {
                let den = cross(v, *w);
                if den.abs() < 1e-9 * len(v) * len(*w) { Vec::new() } else { vec![cross(sub(*c, a), *w) / den] }
            }
            Edge::Arc(c, r, ..) => {
                let f = sub(a, *c);
                let (qa, qb, qc) = (dot(v, v), 2.0 * dot(f, v), dot(f, f) - r * r);
                if qa < 1e-18 {
                    return Vec::new();
                }
                let disc = qb * qb - 4.0 * qa * qc;
                // Just touching counts as well.
                if disc < -1e-9 * qa * r.max(1.0) {
                    return Vec::new();
                }
                let q = disc.max(0.0).sqrt();
                let mut t = vec![(-qb - q) / (2.0 * qa), (-qb + q) / (2.0 * qa)];
                t.retain(|t| self.has(add(a, v, *t)));
                t
            }
        }
    }

    /// Whether point `p` of the arc's circle lies on the arc.
    fn has(&self, p: P) -> bool {
        match self {
            Edge::Arc(c, r, a, sweep) => {
                let t = turn_to(*c, *a, *sweep, p);
                let e = EPS / r.max(EPS);
                t <= sweep.abs() + e || TAU - t < e
            }
            _ => true,
        }
    }

    /// Where the edge meets a circle.
    fn on_circle(&self, c: P, r: f64) -> Vec<P> {
        let whole = Edge::Arc(c, r, 0.0, TAU);
        match self {
            Edge::Seg(a, b) => {
                let v = sub(*b, *a);
                let l = len(v).max(1e-12);
                whole.on_ray(*a, v).into_iter().filter(|t| *t > -EPS / l && *t < 1.0 + EPS / l).map(|t| add(*a, v, t)).collect()
            }
            Edge::Endless(a, v) => whole.on_ray(*a, *v).into_iter().map(|t| add(*a, *v, t)).collect(),
            Edge::Arc(c2, r2, ..) => {
                let v = sub(*c2, c);
                let d = len(v);
                if d < 1e-9 || d > r + r2 + EPS || d < (r - r2).abs() - EPS {
                    return Vec::new();
                }
                let x = (d * d + r * r - r2 * r2) / (2.0 * d);
                let y = (r * r - x * x).max(0.0).sqrt();
                let u = (v.0 / d, v.1 / d);
                let m = add(c, u, x);
                [add(m, (-u.1, u.0), y), add(m, (u.1, -u.0), y)].into_iter().filter(|p| self.has(*p)).collect()
            }
        }
    }
}

/// The edges of a shape (those of a group's members), for [`trim`] and [`extend`].
pub fn edges(s: &Shape, out: &mut Vec<Edge>) {
    if s.link.is_some() || s.dim.is_some() || s.frame.is_some() || s.hidden || s.kind == Kind::Text {
        return;
    }
    if s.kind == Kind::Group {
        for m in s.members() {
            edges(&m, out);
        }
        return;
    }
    match Way::of(s) {
        Some(Way::Arc { c, r, a, sweep }) => out.push(Edge::Arc(c, r, a, sweep)),
        Some(w) => {
            out.extend(w.pieces().into_iter().map(|(a, b)| Edge::Seg(a, b)));
            for h in s.hole_paths() {
                out.extend((0..h.len()).filter_map(|i| Some(Edge::Seg(*h.get(i)?, *h.get((i + 1) % h.len())?))));
            }
        }
        None => out.extend(s.segments().into_iter().map(|(a, b)| Edge::Seg(a, b))),
    }
}

// ---- The operations ----

/// How far `p` is from the line of `s` (`None`: nothing to work on).
pub fn distance(s: &Shape, p: P) -> Option<f64> {
    Way::of(s).map(|w| w.nearest(p).1)
}

/// What [`trim`] and [`extend`] give.
#[derive(Clone, Debug)]
pub struct Trimmed {
    /// What is left, the first one in place of the shape.
    pub parts: Vec<Shape>,
    /// The points taken away or added, to show them.
    pub piece: Vec<P>,
    /// The ends that moved: from, to.
    pub moved: Vec<(P, P)>,
    /// A closed outline was opened: its fill and text go.
    pub opened: bool,
}

/// Take away the piece of `s` at `p`, up to the next crossing on both sides.
pub fn trim(s: &Shape, p: P, edges: &[Edge]) -> Res<Trimmed> {
    if s.holes.iter().any(|h| h.len() >= 3) {
        return Err("cad.e_holes");
    }
    let w = Way::of(s).ok_or("cad.e_nothing")?;
    let (u, _) = w.nearest(p);
    let e = w.end();
    let all = w.crossings(edges);
    let r = Rest::of(&s.style);
    if w.closed() {
        if all.len() < 2 {
            return Err(if all.is_empty() { "cad.e_no_cross" } else { "cad.e_one_cross" });
        }
        let lo = all.iter().rev().find(|x| **x <= u).copied().unwrap_or_else(|| all.last().map_or(0.0, |x| x - e));
        let hi = all.iter().find(|x| **x > u).copied().unwrap_or_else(|| all.first().map_or(e, |x| x + e));
        // What stays runs from the far cut over the start to the near one.
        let (a, b) = if lo < 0.0 {
            (hi, lo + e)
        } else if hi >= e {
            (hi - e, lo)
        } else {
            (hi, lo + e)
        };
        let mut part = reshaped(s, w.part(a, b, r));
        part.text = String::new();
        part.rich = Default::default();
        part.tb = None;
        let shift = if lo < 0.0 { e } else { 0.0 };
        return Ok(Trimmed { parts: vec![part], piece: w.between(lo + shift, hi + shift), moved: Vec::new(), opened: true });
    }
    // Crossings at the very ends cut nothing off.
    let inner: Vec<f64> = all.into_iter().filter(|x| w.length(*x) > 1e-4 && w.length(e) - w.length(*x) > 1e-4).collect();
    let lo = inner.iter().rev().find(|x| **x <= u).copied();
    let hi = inner.iter().find(|x| **x > u).copied();
    let mut parts = Vec::new();
    let mut moved = Vec::new();
    match (lo, hi) {
        (None, None) => return Err("cad.e_no_cross"),
        (Some(a), None) => {
            parts.push(reshaped(s, w.part(0.0, a, r)));
            moved.push((w.at(e), w.at(a)));
        }
        (None, Some(b)) => {
            parts.push(reshaped(s, w.part(b, e, r)));
            moved.push((w.at(0.0), w.at(b)));
        }
        (Some(a), Some(b)) => {
            parts.push(reshaped(s, w.part(0.0, a, r)));
            // The second piece has the look, not the text and data.
            let mut two = w.part(b, e, r);
            two.style = s.style.clone();
            two.styles = s.styles.clone();
            two.layers = s.layers.clone();
            parts.push(two);
        }
    }
    // A piece in the middle leaves two ends without a line end sign.
    if let [one, two] = parts.as_mut_slice() {
        one.style.end = Default::default();
        two.style.begin = Default::default();
    }
    Ok(Trimmed { parts, piece: w.between(lo.unwrap_or(0.0), hi.unwrap_or(e)), moved, opened: false })
}

/// Lengthen the open line `s` at the end nearer to `p`, up to the next edge.
pub fn extend(s: &Shape, p: P, edges: &[Edge]) -> Res<Trimmed> {
    let w = Way::of(s).ok_or("cad.e_nothing")?;
    if w.closed() {
        return Err("cad.e_closed");
    }
    let e = w.end();
    let at_start = w.length(w.nearest(p).0) < w.length(e) / 2.0;
    let (g, piece, to) = match &w {
        Way::Arc { c, r, a, sweep } => {
            let (from, way) = if at_start { (*a, -*sweep) } else { (a + sweep, *sweep) };
            let free = TAU - sweep.abs();
            let t = edges
                .iter()
                .flat_map(|x| x.on_circle(*c, *r))
                .map(|q| turn_to(*c, from, way, q))
                .filter(|t| t * r > 1e-4 && *t < free - 1e-6)
                .min_by(f64::total_cmp)
                .ok_or("cad.e_nothing_ahead")?;
            let step = t * way.signum();
            let (a2, s2) = if at_start { (a + step, sweep - step) } else { (*a, sweep + step) };
            let grown = Way::Arc { c: *c, r: *r, a: a2, sweep: s2 };
            let added = Way::Arc { c: *c, r: *r, a: from, sweep: step };
            let to = added.at(t);
            (grown.part(0.0, s2.abs(), Rest::NONE), added.between(0.0, t), to)
        }
        Way::Line { v, cuts, .. } => {
            let mut v = v.clone();
            let n = v.len();
            let (i, j) = if at_start { (0, 1) } else { (n - 1, n - 2) };
            let (Some(end), Some(before)) = (v.get(i).copied(), v.get(j).copied()) else { return Err("cad.e_nothing") };
            let d = unit(sub(end, before)).ok_or("cad.e_nothing")?;
            let t =
                edges.iter().flat_map(|x| x.on_ray(end, d)).filter(|t| *t > 1e-4 && *t < 1e6).min_by(f64::total_cmp).ok_or("cad.e_nothing_ahead")?;
            let to = add(end, d, t);
            if let Some(x) = v.get_mut(i) {
                *x = to;
            }
            let corners: Vec<(P, Option<Cut>)> = v.iter().copied().zip(cuts.iter().copied()).collect();
            (from_corners(&corners, false, Rest::of(&s.style)), vec![end, to], to)
        }
    };
    let from = w.at(if at_start { 0.0 } else { e });
    Ok(Trimmed { parts: vec![reshaped(s, g)], piece, moved: vec![(from, to)], opened: false })
}

/// A parallel of `s` at distance `d`, on the side of `p`; with the line's look, nothing else.
pub fn parallel(s: &Shape, d: f64, p: P) -> Res<Shape> {
    let w = Way::of(s).ok_or("cad.e_nothing")?;
    if !(d.is_finite() && d > EPS) {
        return Err("cad.e_distance");
    }
    let mut radius = s.style.radius;
    let g = match &w {
        Way::Arc { c, r, a, sweep } => {
            let r2 = if len(sub(p, *c)) > *r { r + d } else { r - d };
            if r2 < 1e-3 {
                return Err("cad.e_too_far");
            }
            if w.closed() {
                Shape::from_drag(0, Kind::Ellipse, (c.0 - r2, c.1 - r2), (c.0 + r2, c.1 + r2))
            } else {
                Way::Arc { c: *c, r: r2, a: *a, sweep: *sweep }.part(0.0, sweep.abs(), Rest::NONE)
            }
        }
        Way::Line { v, cuts, closed, .. } => {
            let out = *closed && !shapes::inside(p, &s.outline());
            if s.kind == Kind::Rect {
                // A box stays a box.
                let k = if out { d } else { -d };
                let (bw, bh) = (s.w + 2.0 * k, s.h + 2.0 * k);
                if bw < 1e-3 || bh < 1e-3 {
                    return Err("cad.e_too_far");
                }
                let mut g = Shape::from_drag(0, Kind::Rect, (s.pin.0 - bw / 2.0, s.pin.1 - bh / 2.0), (s.pin.0 + bw / 2.0, s.pin.1 + bh / 2.0));
                g.angle = s.angle;
                if s.corner_radius() > EPS {
                    // A chamfer moved aside grows less than a radius.
                    let grow = if s.style.bevel { k * (2.0 - std::f64::consts::SQRT_2) } else { k };
                    radius = (s.corner_radius() + grow).max(0.0);
                }
                g
            } else {
                let left = if *closed {
                    // Inside is on the left of a counter-clockwise outline.
                    (crate::ops::signed_area(v) > 0.0) != out
                } else {
                    side(&w, p)
                };
                let k = if left { d } else { -d };
                let moved = beside(v, *closed, cuts, k)?;
                radius = 0.0;
                from_corners(&moved, *closed, Rest::NONE)
            }
        }
    };
    let mut n = g;
    n.style = s.style.clone();
    n.style.radius = radius;
    n.style.fill = None;
    n.layers = s.layers.clone();
    Ok(n)
}

/// Whether `p` is on the left of an open line.
fn side(w: &Way, p: P) -> bool {
    let mut best = (f64::INFINITY, 0.0f64);
    for (a, b) in w.pieces() {
        let Some(u) = unit(sub(b, a)) else { continue };
        let (d, off) = (seg_dist(p, a, b), cross(u, sub(p, a)));
        // Off a corner two pieces are equally near: the one `p` is more beside of tells.
        if d < best.0 - 1e-6 || (d < best.0 + 1e-6 && off.abs() > best.1.abs()) {
            best = (d.min(best.0), off);
        }
    }
    best.1 >= 0.0
}

/// A path moved by `d` to its left; pieces that vanish are left out.
fn beside(v: &[P], closed: bool, cuts: &[Option<Cut>], d: f64) -> Res<Vec<(P, Option<Cut>)>> {
    // Cut-off corners are edges of their own here; radii as drawn.
    let fit = fitted(v, closed, cuts);
    let n = v.len();
    let mut w: Vec<(P, f64)> = Vec::new();
    for (i, p) in v.iter().enumerate() {
        let (ta, tb, ang) = fit.get(i).copied().unwrap_or_default();
        let (Some(a), Some(b)) = (v.get((i + n - 1) % n), v.get((i + 1) % n)) else { continue };
        match (cuts.get(i), unit(sub(*a, *p)), unit(sub(*b, *p))) {
            (Some(Some(Cut::Bevel(..))), Some(x), Some(y)) if ta > EPS || tb > EPS => {
                w.push((add(*p, x, ta), 0.0));
                w.push((add(*p, y, tb), 0.0));
            }
            _ => w.push((*p, if ta > EPS { ta * (ang / 2.0).tan() } else { 0.0 })),
        }
    }
    let mut q: Vec<(P, f64)> = Vec::with_capacity(w.len());
    for x in w {
        if q.last().is_none_or(|y| len(sub(x.0, y.0)) > 1e-6) {
            q.push(x);
        }
    }
    if closed && q.len() > 1 && q.first().zip(q.last()).is_some_and(|(a, b)| len(sub(a.0, b.0)) <= 1e-6) {
        q.pop();
    }
    let n = q.len();
    if n < 2 || (closed && n < 3) {
        return Err("cad.e_nothing");
    }
    /// An edge moved aside: a point, its direction, the length it had, the radius at its start.
    #[derive(Clone, Copy)]
    struct E {
        p: P,
        u: P,
        l: f64,
        r: Option<f64>,
    }
    let count = if closed { n } else { n - 1 };
    let mut e: Vec<E> = Vec::with_capacity(count);
    let mut prev: Option<P> = if closed { q.last().zip(q.first()).and_then(|(a, b)| unit(sub(b.0, a.0))) } else { None };
    for i in 0..count {
        let (Some(a), Some(b)) = (q.get(i), q.get((i + 1) % n)) else { continue };
        let Some(u) = unit(sub(b.0, a.0)) else { continue };
        // The arc's centre stays: nearer to it the radius shrinks.
        let r = (a.1 > EPS).then(|| if prev.is_some_and(|p| cross(p, u) > 0.0) { a.1 - d } else { a.1 + d }).filter(|r| *r > EPS);
        e.push(E { p: add(a.0, (-u.1, u.0), d), u, l: len(sub(b.0, a.0)), r });
        prev = Some(u);
    }
    // Where two edges meet now; parallel ones: at the start of the second.
    let meet = |a: &E, b: &E| {
        let den = cross(a.u, b.u);
        if den.abs() < 1e-9 { b.p } else { add(a.p, a.u, cross(sub(b.p, a.p), b.u) / den) }
    };
    loop {
        let m = e.len();
        if m == 0 || (closed && m < 3) {
            return Err("cad.e_too_far");
        }
        let at = |i: usize| -> P {
            match (e.get((i + m - 1) % m), e.get(i % m)) {
                (Some(a), Some(b)) if closed || (i > 0 && i < m) => meet(a, b),
                (_, Some(b)) if i == 0 => b.p,
                (Some(a), _) => add(a.p, a.u, a.l),
                _ => (0.0, 0.0),
            }
        };
        // The edge that would vanish first, if one runs backwards now.
        let gone = (0..m)
            .filter_map(|i| {
                let x = e.get(i)?;
                let now = dot(sub(at(i + 1), at(i)), x.u);
                (now < 1e-9).then(|| (i, x.l / (x.l - now).max(1e-12)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = gone else {
            let mut out: Vec<(P, Option<Cut>)> = (0..if closed { m } else { m + 1 })
                .map(|i| (at(i), e.get(i).filter(|_| closed || i > 0).and_then(|x| x.r).map(Cut::Round)))
                .collect();
            if closed {
                // Turned inside out: nothing is left.
                let (was, now): (Vec<P>, Vec<P>) = (q.iter().map(|x| x.0).collect(), out.iter().map(|x| x.0).collect());
                if crate::ops::signed_area(&was) * crate::ops::signed_area(&now) <= 0.0 {
                    return Err("cad.e_too_far");
                }
            }
            out.retain(|x| x.0.0.is_finite() && x.0.1.is_finite());
            return Ok(out);
        };
        e.remove(i);
        // The corner that comes instead is sharp.
        let k = if i < e.len() { i } else { 0 };
        if let Some(x) = e.get_mut(k) {
            x.r = None;
        }
    }
}

/// The corner of `s` nearest to `p`, within `tol`.
pub fn corner_at(s: &Shape, p: P, tol: f64) -> Option<(usize, f64)> {
    if !matches!(s.kind, Kind::Rect | Kind::Poly) {
        return None;
    }
    let Some(Way::Line { v, cuts, closed, .. }) = Way::of(s) else { return None };
    let n = v.len();
    let back = fitted(&v, closed, &cuts);
    v.iter()
        .enumerate()
        .filter(|(i, _)| closed || (*i > 0 && i + 1 < n))
        .filter_map(|(i, q)| {
            let d = len(sub(*q, p));
            // On an existing rounding, too.
            let (ta, tb, _) = back.get(i).copied().unwrap_or_default();
            let on = ta > EPS && d <= ta.max(tb) + tol && drawn(&v, closed, &cuts).iter().filter(|x| x.1 == i).any(|x| len(sub(x.0, p)) <= tol);
            (d <= tol || on).then_some((i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Round or cut corner `at` of a polyline, polygon or box (which becomes a polygon).
pub fn cut_corner(s: &Shape, at: usize, cut: Cut) -> Res<Shape> {
    let mut n = s.clone();
    if s.kind == Kind::Rect {
        // Connection points and text stay where they are: only the kind changes.
        n.conn = Some(s.conn_local());
        let (a, b) = (s.w / 2.0, s.h / 2.0);
        n.kind = Kind::Poly;
        n.closed = true;
        n.pts = vec![(-a, -b), (a, -b), (a, b), (-a, b)];
        n.base = (s.w, s.h);
        n.style.radius = s.corner_radius();
    } else if s.kind != Kind::Poly {
        return Err("cad.e_corner");
    }
    let v = n.path();
    let len_of = |i: usize, j: usize| v.get(i).zip(v.get(j)).map_or(0.0, |(a, b)| len(sub(*a, *b)));
    let c = v.len();
    if at >= c || (!n.closed && (at == 0 || at + 1 == c)) {
        return Err("cad.e_corner");
    }
    n.corners.retain(|k| k.at != at);
    // Room: what the neighbours leave of the edges.
    n.corners.push(Corner { at, cut: Cut::Round(0.0) });
    let others = fitted(&v, n.closed, &cuts_of(c, &n.corners, Rest::of(&n.style)));
    n.corners.pop();
    if !cut.is_none() {
        n.corners.push(Corner { at, cut });
        let (ta, tb, ang) = setbacks(&v, n.closed, &cuts_of(c, &n.corners, Rest::NONE)).get(at).copied().unwrap_or_default();
        if ang <= 0.0 {
            return Err("cad.e_straight");
        }
        let (i, j) = ((at + c - 1) % c, (at + 1) % c);
        let free_a = len_of(i, at) - others.get(i).map_or(0.0, |o| o.1);
        let free_b = len_of(at, j) - others.get(j).map_or(0.0, |o| o.0);
        if ta > free_a + 1e-6 || tb > free_b + 1e-6 {
            return Err("cad.e_too_big");
        }
    } else if n.style.radius > EPS {
        n.corners.push(Corner { at, cut: Cut::Round(0.0) });
    }
    n.corners.sort_by_key(|k| k.at);
    Ok(n)
}

/// The straight piece of a line or polyline nearest to `p`, by its first corner.
fn piece_at(v: &[P], closed: bool, p: P) -> usize {
    let n = v.len();
    let m = if closed { n } else { n.saturating_sub(1) };
    (0..m).filter_map(|i| Some((i, seg_dist(p, *v.get(i)?, *v.get((i + 1) % n)?)))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |x| x.0)
}

/// What clicking two pieces gives.
#[derive(Clone, Debug)]
pub struct Joined {
    pub shape: Shape,
    /// The corner's place in the new shape.
    pub corner: usize,
}

/// Let the pieces of `a` at `pa` and of `b` at `pb` meet in a corner with `cut`. Two pieces of
/// one shape are its corner; of two shapes one line is made, in place of `a`.
pub fn join(a: &Shape, pa: P, b: &Shape, pb: P, cut: Cut) -> Res<Joined> {
    let get = |s: &Shape| match Way::of(s) {
        Some(Way::Line { v, cuts, closed, .. }) if s.kind != Kind::Ellipse => Ok((v, cuts, closed)),
        Some(_) => Err("cad.e_only_straight"),
        None => Err("cad.e_nothing"),
    };
    let ((va, ca, closed_a), (vb, cb, closed_b)) = (get(a)?, get(b)?);
    let (ia, ib) = (piece_at(&va, closed_a, pa), piece_at(&vb, closed_b, pb));
    let n = va.len();
    let same = a.id == b.id;
    if same {
        if ia == ib {
            return Err("cad.e_same");
        }
        if (ia + 1) % n == ib && (closed_a || ib > ia) {
            return Ok(Joined { shape: cut_corner(a, ib, cut)?, corner: ib });
        }
        if (ib + 1) % n == ia && (closed_a || ia > ib) {
            return Ok(Joined { shape: cut_corner(a, ia, cut.turned())?, corner: ia });
        }
    }
    if closed_a || closed_b {
        return Err(if same { "cad.e_not_beside" } else { "cad.e_only_ends" });
    }
    let line = |v: &[P], i: usize| v.get(i).copied().zip(v.get(i + 1).copied()).ok_or("cad.e_nothing");
    let ((a0, a1), (b0, b1)) = (line(&va, ia)?, line(&vb, ib)?);
    let (ua, ub) = (unit(sub(a1, a0)).ok_or("cad.e_nothing")?, unit(sub(b1, b0)).ok_or("cad.e_nothing")?);
    let den = cross(ua, ub);
    if den.abs() < 1e-6 {
        return Err("cad.e_parallel");
    }
    let x = add(a0, ua, cross(sub(b0, a0), ub) / den);
    // The part of each that stays, ending next to the new corner.
    let keep = |v: &[P], c: &[Option<Cut>], i: usize, p: P, r: f64| -> Res<Vec<(P, Option<Cut>)>> {
        let mut w: Vec<(P, Option<Cut>)> =
            v.iter().copied().zip(c.iter().map(|c| c.map(Cut::own))).collect();
        let _ = r;
        let m = w.len();
        let turned = |w: &mut Vec<(P, Option<Cut>)>| {
            w.reverse();
            for q in w.iter_mut() {
                q.1 = q.1.map(Cut::turned);
            }
        };
        if m == 2 {
            // A single line: the side that was clicked stays.
            let d = |q: P| dot(sub(q, x), sub(p, x));
            if w.first().zip(w.last()).is_some_and(|(s, e)| d(e.0) > d(s.0)) {
                turned(&mut w);
            }
        } else if i == 0 {
            turned(&mut w);
        } else if i + 2 != m {
            return Err("cad.e_only_ends");
        }
        w.pop();
        // It must still run the way it did.
        let (Some(last), Some(dir)) = (w.last(), unit(sub(p, x))) else { return Err("cad.e_nothing") };
        let ahead = if m == 2 {
            dot(sub(last.0, x), dir) > 1e-4
        } else {
            let out = if i == 0 { v.first().zip(v.get(1)) } else { v.last().zip(v.get(m - 2)) };
            out.is_some_and(|(e, b)| dot(sub(*e, *b), sub(x, *b)) > 1e-4)
        };
        if ahead { Ok(w) } else { Err("cad.e_no_meet") }
    };
    if same {
        // Both ends of one polyline: it closes.
        let mut w: Vec<(P, Option<Cut>)> = va.iter().copied().zip(ca.iter().copied()).collect();
        if n < 4 || !(ia.min(ib) == 0 && ia.max(ib) + 2 == n) {
            return Err("cad.e_not_beside");
        }
        keep(&va, &ca, ia, pa, 0.0)?;
        keep(&va, &ca, ib, pb, 0.0)?;
        w.pop();
        if let Some(f) = w.first_mut() {
            *f = (x, Some(Cut::Round(0.0)));
        }
        let s = reshaped(a, from_corners(&w, true, Rest::of(&a.style)));
        let cut = if ia == 0 { cut.turned() } else { cut };
        return Ok(Joined { shape: cut_corner(&s, 0, cut)?, corner: 0 });
    }
    let mut w = keep(&va, &ca, ia, pa, a.style.radius)?;
    let mut rest = keep(&vb, &cb, ib, pb, b.style.radius)?;
    rest.reverse();
    for q in &mut rest {
        q.1 = q.1.map(Cut::turned);
    }
    let corner = w.len();
    w.push((x, Some(Cut::Round(0.0))));
    w.extend(rest);
    let mut s = reshaped(a, from_corners(&w, false, Rest::of(&a.style)));
    s.style.end = Default::default();
    s.style.begin = Default::default();
    Ok(Joined { shape: cut_corner(&s, corner, cut)?, corner })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: P, b: P) -> bool {
        len(sub(a, b)) < 1e-3
    }

    fn rect(a: P, b: P) -> Shape {
        Shape::from_drag(1, Kind::Rect, a, b)
    }

    fn of(shapes: &[Shape]) -> Vec<Edge> {
        let mut v = Vec::new();
        shapes.iter().for_each(|s| edges(s, &mut v));
        v
    }

    #[test]
    fn a_chamfer_at_all_corners() {
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (40.0, 20.0));
        s.style.radius = 4.0;
        s.style.bevel = true;
        let near = |a: &[P], b: &[P]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| len(sub(*x, *y)) < 1e-9);
        assert!(near(&s.outline(), &[(36.0, 0.0), (40.0, 4.0), (40.0, 16.0), (36.0, 20.0), (4.0, 20.0), (0.0, 16.0), (0.0, 4.0), (4.0, 0.0)]), "{:?}", s.outline());
        // As points for CAD files: no bulges.
        assert!(bulged(&s).is_some_and(|(v, closed)| closed && v.len() == 8 && v.iter().all(|x| x.1 == 0.0)));
        // Rounding one corner keeps the others chamfered.
        let p = cut_corner(&s, 0, Cut::Round(3.0)).unwrap();
        assert!(p.kind == Kind::Poly && p.corners.len() == 1 && p.style.bevel);
        let o = p.outline();
        assert!(o.iter().any(|q| len(sub(*q, (36.0, 0.0))) < 1e-9) && !o.iter().any(|q| len(sub(*q, (4.0, 0.0))) < 1e-6));
        // Too large: half the shorter side.
        s.style.radius = 100.0;
        assert_eq!(s.corner_radius(), 10.0);
        // A polyline: the same rule, its ends stay.
        let mut l = Shape::poly(2, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], false);
        l.style.radius = 2.0;
        l.style.bevel = true;
        assert!(near(&l.outline(), &[(0.0, 0.0), (8.0, 0.0), (10.0, 2.0), (10.0, 10.0)]), "{:?}", l.outline());
        // Cut to a length: what is left keeps the chamfer from its style.
        let mut e = Vec::new();
        edges(&Shape::line(3, (4.0, -5.0), (4.0, 5.0)), &mut e);
        let t = trim(&l, (1.0, 0.0), &e).unwrap();
        assert!(t.parts.len() == 1 && t.parts[0].corners.is_empty(), "{:?}", t.parts);
        assert!(near(&t.parts[0].outline(), &[(4.0, 0.0), (8.0, 0.0), (10.0, 2.0), (10.0, 10.0)]));
        // Beside a chamfered box: every edge at the same distance.
        s.style.radius = 4.0;
        let g = parallel(&s, 2.0, (100.0, 10.0)).unwrap().outline();
        let slant = |o: &[P]| (o[0].0 - o[0].1 - (s.outline()[0].0 - s.outline()[0].1)) / 2f64.sqrt();
        assert!((slant(&g) - 2.0).abs() < 1e-9, "{}", slant(&g));
    }

    #[test]
    fn a_line_is_trimmed_between_and_beside_crossings() {
        let mut l = Shape::line(7, (0.0, 0.0), (100.0, 0.0));
        l.text = "Kabel".into();
        let by = of(&[Shape::line(2, (30.0, -5.0), (30.0, 5.0)), Shape::line(3, (60.0, -5.0), (60.0, 0.0))]);
        let t = trim(&l, (40.0, 1.0), &by).expect("trimmed");
        assert_eq!(t.parts.len(), 2);
        assert!(near(t.parts[0].ends().1, (30.0, 0.0)) && near(t.parts[1].ends().0, (60.0, 0.0)), "a line only touching counts");
        assert_eq!((t.parts[0].text.as_str(), t.parts[1].text.as_str(), t.parts[0].id), ("Kabel", "", 7));
        let t = trim(&l, (90.0, 1.0), &by).expect("trimmed");
        assert_eq!(t.parts.len(), 1);
        assert!(near(t.moved[0].0, (100.0, 0.0)) && near(t.moved[0].1, (60.0, 0.0)));
        // A construction line cuts as well; nothing in the way: nothing happens.
        let t = trim(&l, (10.0, 0.0), &[Edge::Endless((50.0, 80.0), (0.0, 1.0))]).expect("trimmed");
        assert!(near(t.parts[0].ends().0, (50.0, 0.0)));
        assert_eq!(trim(&l, (10.0, 0.0), &[]).err(), Some("cad.e_no_cross"));
        assert_eq!(trim(&l, (10.0, 0.0), &of(&[Shape::line(2, (0.0, -5.0), (0.0, 5.0))])).err(), Some("cad.e_no_cross"), "at its end");
    }

    #[test]
    fn boxes_and_circles_open_where_they_are_trimmed() {
        let mut r = rect((0.0, 0.0), (40.0, 20.0));
        r.text = "x".into();
        let cut = |x: f64| Edge::Endless((x, 0.0), (0.0, 1.0));
        // Clicked on the lower edge between the lines: the rest runs around.
        let t = trim(&r, (20.0, 0.0), &[cut(10.0), cut(30.0)]).expect("trimmed");
        let p = &t.parts[0];
        assert!(t.opened && p.is_open() && p.text.is_empty());
        assert_eq!(p.edit_points().len(), 6);
        assert!(near(p.edit_points()[0], (30.0, 0.0)) && near(p.edit_points()[5], (10.0, 0.0)), "{:?}", p.edit_points());
        // Clicked at the side: it goes over the start of the outline.
        let t = trim(&r, (0.0, 10.0), &[cut(10.0), cut(30.0)]).expect("trimmed");
        assert_eq!(t.parts[0].edit_points().iter().filter(|p| p.0 < 9.9).count(), 0);
        assert_eq!(t.parts[0].edit_points().len(), 4, "{:?}", t.parts[0].edit_points());
        assert_eq!(trim(&r, (0.0, 10.0), &of(&[Shape::line(2, (20.0, -5.0), (20.0, 5.0))])).err(), Some("cad.e_one_cross"));

        let c = Shape::from_drag(1, Kind::Ellipse, (-10.0, -10.0), (10.0, 10.0));
        let t = trim(&c, (10.0, 0.0), &[cut(0.0)]).expect("trimmed");
        let a = &t.parts[0];
        assert_eq!(a.kind, Kind::Arc);
        let o = a.outline();
        assert!(o.iter().all(|p| p.0 < 1e-3 && (len(*p) - 10.0).abs() < 1e-3), "the left half stays");
        // The arc grows again up to a line, and around a circle's edge.
        let t = extend(a, o[0], &[cut(5.0)]).expect("extended");
        let far = t.parts[0].outline().iter().map(|p| p.0).fold(f64::MIN, f64::max);
        assert!((far - 5.0).abs() < 1e-3, "{far}");
    }

    #[test]
    fn rounded_corners_stay_corners() {
        let mut r = rect((0.0, 0.0), (40.0, 20.0));
        r.style.radius = 3.0;
        let t = trim(&r, (20.0, 0.0), &[Edge::Endless((10.0, 0.0), (0.0, 1.0)), Edge::Endless((30.0, 0.0), (0.0, 1.0))]).expect("trimmed");
        assert_eq!((t.parts[0].edit_points().len(), t.parts[0].corners.len()), (6, 0), "round by the style");
        let b = t.parts[0].bounds();
        assert!((b.0 - 0.0).abs() < 0.02 && (b.2 - 40.0).abs() < 0.02, "{b:?}");
        // Cut within the rounding: the points of the arc's rest.
        let t = trim(&r, (20.0, 0.0), &[Edge::Endless((1.0, 0.0), (0.0, 1.0)), Edge::Endless((30.0, 0.0), (0.0, 1.0))]).expect("trimmed");
        let p = &t.parts[0];
        assert!(p.edit_points().len() > 6 && p.outline().iter().all(|q| q.0 > -1e-6 && q.1 > -1e-6), "{:?}", p.corners);
    }

    #[test]
    fn lines_are_extended_to_the_next_edge() {
        let l = Shape::line(1, (0.0, 0.0), (10.0, 0.0));
        let by = of(&[rect((20.0, -5.0), (30.0, 5.0))]);
        let t = extend(&l, (9.0, 0.0), &by).expect("extended");
        assert!(near(t.parts[0].ends().1, (20.0, 0.0)));
        assert_eq!(extend(&l, (1.0, 0.0), &by).err(), Some("cad.e_nothing_ahead"));
        // A polyline runs on in the direction of its last piece.
        let z = Shape::poly(1, &[(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)], false);
        let t = extend(&z, (10.0, 5.0), &[Edge::Endless((0.0, 0.0), (1.0, 1.0))]).expect("extended");
        assert!(near(t.parts[0].edit_points()[2], (10.0, 10.0)));
        assert_eq!(extend(&rect((0.0, 0.0), (1.0, 1.0)), (0.0, 0.0), &by).err(), Some("cad.e_closed"));
    }

    #[test]
    fn parallels() {
        let l = Shape::line(1, (0.0, 0.0), (10.0, 0.0));
        assert!(near(parallel(&l, 3.0, (4.0, 9.0)).expect("line").ends().0, (0.0, 3.0)));
        assert!(near(parallel(&l, 3.0, (4.0, -1.0)).expect("line").ends().0, (0.0, -3.0)));
        let mut r = rect((0.0, 0.0), (40.0, 20.0));
        (r.text, r.style.radius) = ("x".into(), 4.0);
        let o = parallel(&r, 5.0, (50.0, 10.0)).expect("outside");
        assert_eq!((o.kind, o.w, o.h, o.style.radius, o.text.as_str(), o.style.fill), (Kind::Rect, 50.0, 30.0, 9.0, "", None));
        assert_eq!(parallel(&r, 5.0, (20.0, 10.0)).expect("inside").style.radius, 0.0);
        assert_eq!(parallel(&r, 10.0, (20.0, 10.0)).err(), Some("cad.e_too_far"));
        let c = Shape::from_drag(1, Kind::Ellipse, (-10.0, -10.0), (10.0, 10.0));
        assert_eq!(parallel(&c, 4.0, (1.0, 0.0)).expect("inside").w, 12.0);
        assert_eq!(parallel(&c, 10.0, (1.0, 0.0)).err(), Some("cad.e_too_far"));
        // An L: outside its corners stay sharp, inside the short leg vanishes in time.
        let z = Shape::poly(1, &[(0.0, 0.0), (30.0, 0.0), (30.0, 4.0), (10.0, 4.0), (10.0, 30.0), (0.0, 30.0)], true);
        let o = parallel(&z, 2.0, (50.0, 0.0)).expect("outside");
        assert!(near(o.edit_points()[0], (-2.0, -2.0)) && near(o.edit_points()[3], (12.0, 6.0)), "{:?}", o.edit_points());
        let i = parallel(&z, 1.0, (5.0, 15.0)).expect("inside");
        assert!(near(i.edit_points()[3], (9.0, 3.0)));
        // An open line with a rounded corner: the centre of the arc stays.
        let v = cut_corner(&Shape::poly(1, &[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)], false), 1, Cut::Round(5.0)).expect("round");
        let inner = parallel(&v, 2.0, (10.0, 5.0)).expect("inner");
        let outer = parallel(&v, 2.0, (10.0, -5.0)).expect("outer");
        assert_eq!((inner.corners[0].cut, outer.corners[0].cut), (Cut::Round(3.0), Cut::Round(7.0)));
        assert!(near(inner.edit_points()[1], (18.0, 2.0)) && near(outer.edit_points()[1], (22.0, -2.0)));
        // Steps that vanish leave a clean line.
        let stairs = Shape::poly(1, &[(0.0, 0.0), (10.0, 0.0), (10.0, 1.0), (11.0, 1.0), (11.0, 20.0)], false);
        let p = parallel(&stairs, 5.0, (0.0, 10.0)).expect("stairs");
        assert!(p.outline().windows(2).all(|w| w[1].0 >= w[0].0 - 1e-6 && w[1].1 >= w[0].1 - 1e-6), "{:?}", p.outline());
    }

    #[test]
    fn corners_of_a_box() {
        let mut r = rect((0.0, 0.0), (40.0, 20.0));
        r.angle = 30.0;
        r.text = "Schrank".into();
        let conn = r.own_conn_points();
        let c = r.corners()[2];
        assert_eq!(corner_at(&r, add(c, (1.0, 0.0), 0.5), 1.0).map(|x| x.0), Some(2));
        let n = cut_corner(&r, 2, Cut::Round(6.0)).expect("round");
        assert_eq!((n.kind, n.closed, n.angle, n.text.as_str()), (Kind::Poly, true, 30.0, "Schrank"));
        assert!(n.own_conn_points().iter().zip(&conn).all(|(a, b)| near(*a, *b)));
        assert!(near(n.edit_points()[2], c));
        assert!(!n.outline().iter().any(|p| near(*p, c)) && n.outline().iter().filter(|p| r.corners().iter().any(|q| near(**p, *q))).count() == 3);
        // Another one beside it: only as much as is left of the edge.
        assert_eq!(cut_corner(&n, 1, Cut::Bevel(1.0, 14.5)).err(), Some("cad.e_too_big"));
        let n = cut_corner(&n, 1, Cut::Bevel(2.0, 14.0)).expect("both");
        assert_eq!(n.corners.len(), 2);
        // Clicked on the arc it is found again; radius 0 makes it sharp.
        let on = n.outline().into_iter().find(|p| len(sub(*p, c)) < 2.6).expect("a point of the arc");
        assert_eq!(corner_at(&n, on, 0.5).map(|x| x.0), Some(2));
        assert_eq!(cut_corner(&n, 2, Cut::Round(0.0)).expect("sharp").corners.len(), 1);
        // It is the same after saving, and in a group.
        let t = serde_json::to_string(&n).expect("json");
        assert_eq!(serde_json::from_str::<Shape>(&t).expect("back").outline(), n.outline());
        let g = Shape::group(9, vec![n.clone()]);
        assert!(g.leaves()[0].outline().iter().zip(n.outline()).all(|(a, b)| near(*a, b)));
        // Points added and taken away leave the corners where they are.
        let mut m = n.clone();
        assert!(m.insert_edit_point(0, m.corners()[0]) && m.corners.iter().map(|c| c.at).eq([2, 3]));
        assert!(m.remove_edit_point(1) && m.corners == n.corners);
    }

    #[test]
    fn corners_as_bulges() {
        // A right angle turned left: a quarter circle counter-clockwise.
        let v = cut_corner(&Shape::poly(1, &[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)], false), 1, Cut::Round(5.0)).expect("round");
        let (b, closed) = bulged(&v).expect("bulged");
        assert!(!closed && b.len() == 4 && near(b[1].0, (15.0, 0.0)) && near(b[2].0, (20.0, 5.0)));
        assert!((b[1].1 - (PI / 8.0).tan()).abs() < 1e-9 && b[2].1 == 0.0, "{b:?}");
    }

    #[test]
    fn two_lines_become_one_with_a_corner() {
        let a = Shape::line(1, (0.0, 0.0), (30.0, 0.0));
        let b = Shape::line(2, (20.0, 10.0), (20.0, 40.0));
        // Too long and too short: both end in the corner.
        let j = join(&a, (5.0, 0.0), &b, (20.0, 30.0), Cut::Round(5.0)).expect("joined");
        let p = j.shape.edit_points();
        assert!(near(p[0], (0.0, 0.0)) && near(p[1], (20.0, 0.0)) && near(p[2], (20.0, 40.0)), "{p:?}");
        assert_eq!((j.shape.id, j.shape.corners[0].cut), (1, Cut::Round(5.0)));
        assert!(j.shape.outline().iter().any(|q| near(*q, (15.0, 0.0))));
        // The side clicked stays; the first length is on the first line.
        let j = join(&a, (28.0, 0.0), &b, (20.0, 30.0), Cut::Bevel(2.0, 7.0)).expect("joined");
        let o = j.shape.outline();
        assert!(near(o[0], (30.0, 0.0)) && near(o[1], (22.0, 0.0)) && near(o[2], (20.0, 7.0)), "{o:?}");
        assert_eq!(join(&a, (5.0, 0.0), &Shape::line(3, (0.0, 5.0), (9.0, 5.0)), (5.0, 5.0), Cut::Round(1.0)).err(), Some("cad.e_parallel"));
        assert_eq!(join(&a, (5.0, 0.0), &b, (20.0, 30.0), Cut::Round(25.0)).err(), Some("cad.e_too_big"));
        // On to the end of the polyline, which keeps its first corner.
        let j = join(&Shape::line(1, (0.0, 0.0), (30.0, 0.0)), (5.0, 0.0), &b, (20.0, 30.0), Cut::Round(5.0)).expect("joined");
        let c = Shape::line(4, (0.0, 30.0), (50.0, 30.0));
        let k = join(&c, (45.0, 30.0), &j.shape, (20.0, 20.0), Cut::Round(2.0)).expect("joined");
        let p = k.shape.edit_points();
        assert!(near(p[0], (50.0, 30.0)) && near(p[1], (20.0, 30.0)) && near(p[2], (20.0, 0.0)) && near(p[3], (0.0, 0.0)), "{p:?}");
        assert_eq!(k.shape.corners.iter().map(|c| c.cut).collect::<Vec<_>>(), [Cut::Round(2.0), Cut::Round(5.0)]);
        // Two edges of a box are its corner, opposite ones are not.
        let r = rect((0.0, 0.0), (40.0, 20.0));
        let j = join(&r, (40.0, 10.0), &r, (30.0, 0.0), Cut::Bevel(3.0, 4.0)).expect("corner");
        assert_eq!((j.corner, j.shape.corners[0].cut), (1, Cut::Bevel(4.0, 3.0)));
        assert_eq!(join(&r, (20.0, 0.0), &r, (20.0, 20.0), Cut::Round(1.0)).err(), Some("cad.e_not_beside"));
        // Both ends of a polyline: it closes.
        let u = Shape::poly(5, &[(0.0, 0.0), (0.0, 20.0), (30.0, 20.0), (30.0, 5.0), (10.0, 5.0)], false);
        let j = join(&u, (0.0, 10.0), &u, (15.0, 5.0), Cut::Round(2.0)).expect("closed");
        assert!(j.shape.closed && near(j.shape.edit_points()[0], (0.0, 5.0)) && j.shape.edit_points().len() == 4, "{:?}", j.shape.edit_points());
    }
}
