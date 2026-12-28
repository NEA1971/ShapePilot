//! Linienführung um Shapes und Linienkreuzungen: right-angled connectors find a way around the
//! shapes of the page (keeping a distance), and connectors jump over other connectors and lines
//! where they cross (a small arc or a gap). No egui here: the interface paints the jumps.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use serde::{Deserialize, Serialize};

use crate::glue::{self, Route};
use crate::shapes::{Kind, P, Shape};

/// A connector's own choice against the page setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tri {
    /// As the page says.
    #[default]
    Page,
    Always,
    Never,
}

impl Tri {
    pub fn is_page(&self) -> bool {
        *self == Tri::Page
    }

    /// On or off with the page's setting `page`.
    pub fn with(self, page: bool) -> bool {
        match self {
            Tri::Page => page,
            Tri::Always => true,
            Tri::Never => false,
        }
    }
}

/// How crossings look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JumpStyle {
    None,
    /// A small half circle.
    #[default]
    Arc,
    /// The line is broken off.
    Gap,
}

/// Layout und Linienführung of a page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Routing {
    /// Right-angled connectors run around shapes.
    pub around: bool,
    /// Distance kept from shapes, mm.
    pub gap: f32,
    pub jump: JumpStyle,
    /// The horizontal lines jump (else the vertical ones).
    pub jump_horizontal: bool,
    /// Width of a jump or gap, mm.
    pub jump_size: f32,
}

impl Default for Routing {
    fn default() -> Self {
        Routing { around: true, gap: 5.0, jump: JumpStyle::Arc, jump_horizontal: true, jump_size: 2.0 }
    }
}

impl Routing {
    pub fn gap_mm(&self) -> f64 {
        if self.gap.is_finite() { f64::from(self.gap.clamp(0.0, 100.0)) } else { 5.0 }
    }

    pub fn jump_mm(&self) -> f64 {
        if self.jump_size.is_finite() { f64::from(self.jump_size.clamp(0.2, 50.0)) } else { 2.0 }
    }
}

// ---- Around shapes ----

/// An axis-parallel box: x0, y0, x1, y1.
pub type R = (f64, f64, f64, f64);

const TINY: f64 = 1e-6;

/// What crossing another line costs a way (as a detour this long, mm; a bend costs 12).
const CROSS_COST: f64 = 40.0;

/// Whether a shape is something connectors run around: a closed shape, a group; no lines,
/// connectors, pictures or text only.
pub fn is_obstacle(s: &Shape) -> bool {
    if s.link.is_some() || s.image.is_some() {
        return false;
    }
    match s.kind {
        Kind::Rect | Kind::Ellipse | Kind::Group => true,
        Kind::Poly => s.closed,
        Kind::Line | Kind::Text | Kind::Arc => false,
    }
}

/// The boxes of the obstacles of a page, by shape id.
pub fn obstacles(shapes: &[Shape]) -> Vec<(u64, R)> {
    shapes.iter().filter(|s| is_obstacle(s)).map(|s| (s.id, s.bounds())).filter(|(_, r)| r.2 - r.0 > TINY && r.3 - r.1 > TINY).collect()
}

fn inside(r: &R, p: P) -> bool {
    p.0 > r.0 + TINY && p.0 < r.2 - TINY && p.1 > r.1 + TINY && p.1 < r.3 - TINY
}

fn grow(r: &R, d: f64) -> R {
    (r.0 - d, r.1 - d, r.2 + d, r.3 + d)
}

/// Whether the piece from `a` to `b` runs through the inside of box `r`.
pub fn cuts(r: &R, a: P, b: P) -> bool {
    // Clip the piece to the box (Liang–Barsky) and see whether anything is left inside.
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - r.0), (dx, r.2 - a.0), (-dy, a.1 - r.1), (dy, r.3 - a.1)] {
        if p.abs() < 1e-12 {
            if q <= TINY {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }
    if t1 - t0 <= 1e-9 {
        return false;
    }
    let m = (a.0 + dx * (t0 + t1) / 2.0, a.1 + dy * (t0 + t1) / 2.0);
    inside(r, m)
}

/// Whether the path runs through one of the boxes.
pub fn path_cuts(path: &[P], boxes: &[R]) -> bool {
    path.windows(2).any(|w| boxes.iter().any(|r| cuts(r, w[0], w[1])))
}

#[derive(Clone, Copy, PartialEq)]
struct Item {
    cost: f64,
    node: usize,
}

impl Eq for Item {}

impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then_with(|| o.node.cmp(&self.node))
    }
}

impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Direction index of an axis direction: 0 right, 1 up, 2 left, 3 down.
fn dir_of(d: P) -> Option<usize> {
    if d.0 > TINY {
        Some(0)
    } else if d.1 > TINY {
        Some(1)
    } else if d.0 < -TINY {
        Some(2)
    } else if d.1 < -TINY {
        Some(3)
    } else {
        None
    }
}

fn coords(mut v: Vec<f64>) -> Vec<f64> {
    v.retain(|x| x.is_finite());
    v.sort_by(f64::total_cmp);
    v.dedup_by(|b, a| (*a - *b).abs() < 1e-6);
    v
}

/// A right-angled way from `a` to `b` around the boxes `obs`, keeping `gap` from them; it leaves
/// `a` in direction `da` and arrives at `b` against `db` (as [`glue::route_points`]). `None` when
/// there is none.
pub fn around(a: P, b: P, da: Option<P>, db: Option<P>, obs: &[R], gap: f64) -> Option<Vec<P>> {
    around_lines(a, b, da, db, obs, gap, &[])
}

/// [`around`], also avoiding to cross the lines `lines` (each crossing costs as a detour).
pub fn around_lines(a: P, b: P, da: Option<P>, db: Option<P>, obs: &[R], gap: f64, lines: &[(P, P)]) -> Option<Vec<P>> {
    let gap = gap.max(0.0);
    // Boxes an end lies in are not in the way (a free end on a shape).
    let raw: Vec<R> = obs.iter().copied().filter(|r| !inside(r, a) && !inside(r, b)).collect();
    let s = da.map_or(a, |d| (a.0 + d.0 * gap, a.1 + d.1 * gap));
    let e = db.map_or(b, |d| (b.0 + d.0 * gap, b.1 + d.1 * gap));
    // Grown boxes; where the start or end stub lies in one, the box itself counts.
    let boxes: Vec<R> = raw.iter().map(|r| if inside(&grow(r, gap), s) || inside(&grow(r, gap), e) { *r } else { grow(r, gap) }).collect();
    let span = |rs: &[R]| {
        let pad = 3.0 * gap + 20.0;
        let (mut x0, mut y0, mut x1, mut y1) = (s.0.min(e.0) - pad, s.1.min(e.1) - pad, s.0.max(e.0) + pad, s.1.max(e.1) + pad);
        for r in rs {
            x0 = x0.min(r.0 - gap - 1.0);
            y0 = y0.min(r.1 - gap - 1.0);
            x1 = x1.max(r.2 + gap + 1.0);
            y1 = y1.max(r.3 + gap + 1.0);
        }
        (x0, y0, x1, y1)
    };
    // First only the boxes near the two ends, then all of them.
    let near_box = span(&[]);
    let near: Vec<R> = boxes.iter().copied().filter(|r| r.0 < near_box.2 && r.2 > near_box.0 && r.1 < near_box.3 && r.3 > near_box.1).collect();
    let tries: Vec<Vec<R>> = if near.len() == boxes.len() { vec![near] } else { vec![near, boxes.clone()] };
    for bs in tries {
        let area = span(&bs);
        if let Some(mid) = search(s, e, da, db, &bs, area, lines, gap) {
            let mut v = vec![a];
            v.extend(mid);
            v.push(b);
            glue::tidy_path(&mut v);
            return Some(v);
        }
    }
    None
}

/// The cheapest right-angled way from `s` to `e` over the lines through the box edges (few
/// bends, short).
#[allow(clippy::too_many_arguments)]
fn search(s: P, e: P, da: Option<P>, db: Option<P>, boxes: &[R], area: R, lines: &[(P, P)], gap: f64) -> Option<Vec<P>> {
    if boxes.iter().any(|r| inside(r, s) || inside(r, e)) {
        return None;
    }
    let mut xs = vec![s.0, e.0, (s.0 + e.0) / 2.0, area.0, area.2];
    let mut ys = vec![s.1, e.1, (s.1 + e.1) / 2.0, area.1, area.3];
    for r in boxes {
        xs.extend([r.0, r.2]);
        ys.extend([r.1, r.3]);
    }
    // Ways past the ends of the lines not to cross.
    // (Only those near the two ends: enough for the usual cases, and quick.)
    let pad = 3.0 * gap + 40.0;
    let near = (s.0.min(e.0) - pad, s.1.min(e.1) - pad, s.0.max(e.0) + pad, s.1.max(e.1) + pad);
    let lines: Vec<(P, P)> = lines.iter().copied().filter(|(p, q)| p.0.max(q.0) >= near.0 && p.0.min(q.0) <= near.2 && p.1.max(q.1) >= near.1 && p.1.min(q.1) <= near.3).take(120).collect();
    let g = gap.max(2.0);
    for (p, q) in lines.iter().take(30) {
        for c in [p, q] {
            if c.0 > area.0 && c.0 < area.2 {
                xs.extend([c.0 - g, c.0 + g]);
            }
            if c.1 > area.1 && c.1 < area.3 {
                ys.extend([c.1 - g, c.1 + g]);
            }
        }
    }
    let (xs, ys) = (coords(xs), coords(ys));
    let (nx, ny) = (xs.len(), ys.len());
    if nx * ny > 250_000 {
        return None;
    }
    let find = |v: &[f64], x: f64| v.iter().position(|q| (q - x).abs() < 1e-6);
    let (Some(si), Some(sj), Some(ei), Some(ej)) = (find(&xs, s.0), find(&ys, s.1), find(&xs, e.0), find(&ys, e.1)) else { return None };
    let free = |i: usize, j: usize| !boxes.iter().any(|r| inside(r, (xs[i], ys[j])));
    // Whether the step between two neighbouring grid points is open.
    let open = |a: (usize, usize), b: (usize, usize)| {
        let (p, q) = ((xs[a.0], ys[a.1]), (xs[b.0], ys[b.1]));
        !boxes.iter().any(|r| cuts(r, p, q))
    };
    let bend = 12.0;
    let id = |i: usize, j: usize, d: usize| (j * nx + i) * 5 + d;
    let start_dir = da.and_then(dir_of).unwrap_or(4);
    let end_dir = db.and_then(dir_of).map(|d| (d + 2) % 4);
    let mut best = vec![f64::INFINITY; nx * ny * 5];
    let mut from = vec![usize::MAX; nx * ny * 5];
    let mut heap = BinaryHeap::new();
    best[id(si, sj, start_dir)] = 0.0;
    heap.push(Item { cost: 0.0, node: id(si, sj, start_dir) });
    let mut goal = None;
    while let Some(Item { cost, node }) = heap.pop() {
        if cost > best[node] + 1e-9 {
            continue;
        }
        let (cell, d) = (node / 5, node % 5);
        let (i, j) = (cell % nx, cell / nx);
        if i == ei && j == ej {
            // Arriving the wrong way costs a bend.
            let extra = match end_dir {
                Some(w) if d != w => bend,
                _ => 0.0,
            };
            let total = cost + extra;
            if goal.is_none_or(|(c, _)| total < c) {
                goal = Some((total, node));
            }
            continue;
        }
        if goal.is_some_and(|(c, _)| cost >= c) {
            break;
        }
        for nd in 0..4 {
            let (ni, nj) = match nd {
                0 if i + 1 < nx => (i + 1, j),
                1 if j + 1 < ny => (i, j + 1),
                2 if i > 0 => (i - 1, j),
                3 if j > 0 => (i, j - 1),
                _ => continue,
            };
            // No turning back on the spot.
            if d < 4 && nd == (d + 2) % 4 {
                continue;
            }
            if !free(ni, nj) || !open((i, j), (ni, nj)) {
                continue;
            }
            let len = (xs[ni] - xs[i]).abs() + (ys[nj] - ys[j]).abs();
            let (p, q) = ((xs[i], ys[j]), (xs[ni], ys[nj]));
            let crossed = lines.iter().filter(|(c, d)| crossing(p, q, *c, *d).is_some()).count() as f64;
            let c = cost + len + if d < 4 && d != nd { bend } else { 0.0 } + crossed * CROSS_COST;
            let n = id(ni, nj, nd);
            if c + 1e-9 < best[n] {
                best[n] = c;
                from[n] = node;
                heap.push(Item { cost: c, node: n });
            }
        }
    }
    let (_, mut node) = goal?;
    let mut pts = Vec::new();
    loop {
        let cell = node / 5;
        pts.push((xs[cell % nx], ys[cell / nx]));
        let prev = from[node];
        if prev == usize::MAX {
            break;
        }
        node = prev;
    }
    pts.reverse();
    Some(pts)
}

/// Whether connector `s` finds its own way around shapes on a page with `r`: right-angled, not
/// shaped by hand, and switched on for it.
pub fn goes_around(s: &Shape, r: &Routing) -> bool {
    s.link.as_ref().is_some_and(|l| l.route == Route::Ortho && l.mid.is_none() && l.points.is_empty() && l.avoid.with(r.around))
}

/// Run connector `i` around the shapes (`obs`, by id): its simple way if that is free, else a way
/// around. Returns whether its points changed.
pub fn run_around(shapes: &mut [Shape], i: usize, obs: &[(u64, R)], r: &Routing) -> bool {
    let Some(s) = shapes.get(i) else { return false };
    if !goes_around(s, r) {
        return false;
    }
    let Some((a, b)) = glue::link_ends(s) else { return false };
    let (ga, gb) = s.link.as_ref().map_or((None, None), |l| (l.begin.clone(), l.end.clone()));
    let view: &[Shape] = shapes;
    let dir = |g: Option<&glue::Glue>| g.and_then(|g| glue::glue_pos(view, g)).and_then(|(t, p)| glue::exit_dir(t, p));
    let (da, db) = (dir(ga.as_ref()), dir(gb.as_ref()));
    let boxes: Vec<R> = obs.iter().map(|(_, b)| *b).collect();
    let simple = glue::route_points(a, b, Route::Ortho, da, db);
    let free: Vec<R> = boxes.iter().copied().filter(|q| !inside(q, a) && !inside(q, b)).collect();
    let way = if path_cuts(&simple, &free) { around(a, b, da, db, &boxes, r.gap_mm()).unwrap_or(simple) } else { simple };
    // Crossing other connectors and lines: a way with fewer crossings, if one costs less.
    let me = shapes[i].id;
    let lines: Vec<(P, P)> = crossables(shapes).into_iter().filter(|(k, _)| shapes[*k].id != me).flat_map(|(_, p)| p.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()).take(4000).collect();
    let n = crossings(&way, &lines);
    let way = if n == 0 {
        way
    } else {
        match around_lines(a, b, da, db, &boxes, r.gap_mm(), &lines) {
            Some(v) if crossings(&v, &lines) < n && way_cost(&v, &lines) + 1e-6 < way_cost(&way, &lines) && !path_cuts(&v, &free) => v,
            _ => way,
        }
    };
    let s = &mut shapes[i];
    if way.len() == s.path().len() && way.iter().zip(s.path()).all(|(p, q)| (p.0 - q.0).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6) {
        return false;
    }
    glue::set_path(s, &way);
    true
}

/// How often the way `pts` crosses the lines `lines`.
fn crossings(pts: &[P], lines: &[(P, P)]) -> usize {
    pts.windows(2).map(|w| lines.iter().filter(|(c, d)| crossing(w[0], w[1], *c, *d).is_some()).count()).sum()
}

/// What a way costs: its length, its bends and its crossings.
fn way_cost(pts: &[P], lines: &[(P, P)]) -> f64 {
    let len: f64 = pts.windows(2).map(|w| (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs()).sum();
    len + 12.0 * pts.len().saturating_sub(2) as f64 + CROSS_COST * crossings(pts, lines) as f64
}

/// Run all connectors of a page around its shapes that `which` picks (by index).
pub fn run_all_around(shapes: &mut [Shape], r: &Routing, which: &dyn Fn(&Shape) -> bool) -> bool {
    let obs = obstacles(shapes);
    let mut any = false;
    for i in 0..shapes.len() {
        if which(&shapes[i]) {
            any |= run_around(shapes, i, &obs, r);
        }
    }
    any
}

// ---- Crossings ----

/// A crossing a connector jumps: the piece it lies on (index into its outline) and the point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub piece: usize,
    pub at: P,
}

/// The lines of a page others can cross: connectors and simple lines, as point lists.
fn crossables(shapes: &[Shape]) -> Vec<(usize, Vec<P>)> {
    shapes
        .iter()
        .enumerate()
        .filter(|(_, s)| s.link.is_some() || s.kind == Kind::Line || (s.kind == Kind::Poly && !s.closed) || s.kind == Kind::Arc)
        .flat_map(|(i, s)| match glue::hop_pieces(s) {
            // A Sprungverbinder only where it is drawn.
            Some(p) => p.iter().map(|x| (i, vec![x.0, x.1])).collect::<Vec<_>>(),
            None => vec![(i, s.outline())],
        })
        .filter(|(_, p)| p.len() >= 2)
        .collect()
}

fn horizontal(a: P, b: P) -> bool {
    (b.0 - a.0).abs() >= (b.1 - a.1).abs()
}

/// Where the pieces `a`–`b` and `c`–`d` cross inside both (not at their ends).
pub(crate) fn crossing(a: P, b: P, c: P, d: P) -> Option<(P, f64)> {
    let (rx, ry, sx, sy) = (b.0 - a.0, b.1 - a.1, d.0 - c.0, d.1 - c.1);
    let den = rx * sy - ry * sx;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((c.0 - a.0) * sy - (c.1 - a.1) * sx) / den;
    let u = ((c.0 - a.0) * ry - (c.1 - a.1) * rx) / den;
    let (la, lc) = (rx.hypot(ry), sx.hypot(sy));
    let (ea, ec) = (1e-3 / la.max(1e-9), 1e-3 / lc.max(1e-9));
    if t <= ea || t >= 1.0 - ea || u <= ec || u >= 1.0 - ec {
        return None;
    }
    Some(((a.0 + rx * t, a.1 + ry * t), t * la))
}

/// The jumps of every connector of a page (by shape id).
pub fn jumps(shapes: &[Shape], r: &Routing) -> HashMap<u64, Vec<Jump>> {
    let mut out: HashMap<u64, Vec<Jump>> = HashMap::new();
    let jumps_on = |s: &Shape| s.link.as_ref().is_some_and(|l| l.hop.is_none() && l.jumps.with(r.jump != JumpStyle::None));
    if !shapes.iter().any(jumps_on) {
        return out;
    }
    let lines = crossables(shapes);
    let boxes: Vec<R> = lines.iter().map(|(_, p)| crate::shapes::bounds_of(p)).collect();
    let half = r.jump_mm() / 2.0;
    for (k, (ci, cp)) in lines.iter().enumerate() {
        let c = &shapes[*ci];
        if !jumps_on(c) {
            continue;
        }
        let cb = boxes[k];
        let mut list = Vec::new();
        for (piece, w) in cp.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            if horizontal(a, b) != r.jump_horizontal {
                continue;
            }
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            for (m, (oi, op)) in lines.iter().enumerate() {
                if m == k {
                    continue;
                }
                let ob = boxes[m];
                if ob.0 > cb.2 || ob.2 < cb.0 || ob.1 > cb.3 || ob.3 < cb.1 {
                    continue;
                }
                let o = &shapes[*oi];
                for v in op.windows(2) {
                    let Some((at, along)) = crossing(a, b, v[0], v[1]) else { continue };
                    // Both run the jumping way: the upper connector jumps.
                    if horizontal(v[0], v[1]) == r.jump_horizontal && jumps_on(o) && oi > ci {
                        continue;
                    }
                    if along < half || along > len - half {
                        continue;
                    }
                    list.push(Jump { piece, at });
                }
            }
        }
        if !list.is_empty() {
            out.insert(c.id, list);
        }
    }
    out
}

/// The points of a jumping line: `pts` with each jump as a half circle (`arc`) or as a break
/// (then several pieces). Jumps closer than their size join into one.
pub fn with_jumps(pts: &[P], jumps: &[Jump], half: f64, arc: bool) -> Vec<Vec<P>> {
    let mut pieces = vec![Vec::new()];
    for (k, w) in pts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if let Some(cur) = pieces.last_mut()
            && cur.is_empty()
        {
            cur.push(a);
        }
        if len < 1e-9 {
            continue;
        }
        let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        // Spans along the piece, joined where they overlap.
        let mut spans: Vec<(f64, f64)> = jumps
            .iter()
            .filter(|j| j.piece == k)
            .map(|j| (j.at.0 - a.0) * d.0 + (j.at.1 - a.1) * d.1)
            .filter(|t| *t > half && *t < len - half)
            .map(|t| (t - half, t + half))
            .collect();
        spans.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut joined: Vec<(f64, f64)> = Vec::new();
        for s in spans {
            match joined.last_mut() {
                Some(l) if s.0 <= l.1 + half * 0.5 => l.1 = l.1.max(s.1),
                _ => joined.push(s),
            }
        }
        // The side a jump bulges to: up, or left for an upright piece.
        let mut n = (-d.1, d.0);
        if n.1 < -1e-9 || (n.1.abs() <= 1e-9 && n.0 > 0.0) {
            n = (-n.0, -n.1);
        }
        for (t0, t1) in joined {
            let p0 = (a.0 + d.0 * t0, a.1 + d.1 * t0);
            let p1 = (a.0 + d.0 * t1, a.1 + d.1 * t1);
            if let Some(cur) = pieces.last_mut() {
                cur.push(p0);
            }
            if arc {
                let (c, rad) = (((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0), (t1 - t0) / 2.0);
                if let Some(cur) = pieces.last_mut() {
                    for i in 1..12 {
                        let th = std::f64::consts::PI * f64::from(i) / 12.0;
                        let (x, y) = (-th.cos() * rad, th.sin() * rad);
                        cur.push((c.0 + d.0 * x + n.0 * y, c.1 + d.1 * x + n.1 * y));
                    }
                    cur.push(p1);
                }
            } else {
                pieces.push(vec![p1]);
            }
        }
        if let Some(cur) = pieces.last_mut() {
            cur.push(b);
        }
    }
    pieces.retain(|p| p.len() >= 2);
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(path: &[P], r: &R) -> bool {
        path_cuts(path, &[*r])
    }

    #[test]
    fn way_around_a_box() {
        // From the left to the right, a box in between.
        let obs = [(40.0, 40.0, 60.0, 60.0)];
        let v = around((0.0, 50.0), (100.0, 50.0), Some((1.0, 0.0)), Some((-1.0, 0.0)), &obs, 5.0).unwrap_or_default();
        assert!(v.len() >= 4, "{v:?}");
        assert!(!hits(&v, &grow(&obs[0], 4.9)), "keeps the distance: {v:?}");
        assert!(v.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-9 || (w[0].1 - w[1].1).abs() < 1e-9), "right angles: {v:?}");
        assert_eq!(v.first(), Some(&(0.0, 50.0)));
        assert_eq!(v.last(), Some(&(100.0, 50.0)));
    }

    #[test]
    fn fewer_crossings_when_it_costs_no_more() {
        // Another line in a hook: the plain Z way would cross it three times.
        let hook = [(30.0, -10.0), (30.0, 20.0), (70.0, 20.0), (70.0, 50.0)];
        let lines: Vec<(P, P)> = hook.windows(2).map(|w| (w[0], w[1])).collect();
        let plain = glue::route_points((0.0, 0.0), (100.0, 40.0), Route::Ortho, Some((1.0, 0.0)), Some((-1.0, 0.0)));
        assert!(crossings(&plain, &lines) >= 2, "{plain:?}");
        let v = around_lines((0.0, 0.0), (100.0, 40.0), Some((1.0, 0.0)), Some((-1.0, 0.0)), &[], 5.0, &lines).unwrap_or_default();
        assert!(crossings(&v, &lines) < crossings(&plain, &lines), "{v:?}");
        assert!(way_cost(&v, &lines) < way_cost(&plain, &lines));
        assert_eq!((v.first(), v.last()), (Some(&(0.0, 0.0)), Some(&(100.0, 40.0))));
    }

    #[test]
    fn simple_way_kept_when_free() {
        let a = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 20.0));
        let b = Shape::from_drag(2, Kind::Rect, (100.0, 0.0), (120.0, 20.0));
        let blocker = Shape::from_drag(3, Kind::Rect, (50.0, 60.0), (70.0, 80.0));
        let mut c = glue::connector(4, (20.0, 10.0), (100.0, 10.0), Route::Ortho);
        let before = c.path();
        let mut shapes = vec![a, b, blocker, c.clone()];
        let obs = obstacles(&shapes);
        assert!(!run_around(&mut shapes, 3, &obs, &Routing::default()), "nothing in the way");
        assert_eq!(shapes[3].path(), before);
        // A box in the way: around it.
        shapes[2] = Shape::from_drag(3, Kind::Rect, (50.0, 0.0), (70.0, 20.0));
        let obs = obstacles(&shapes);
        assert!(run_around(&mut shapes, 3, &obs, &Routing::default()));
        assert!(!path_cuts(&shapes[3].path(), &[(50.0, 0.0, 70.0, 20.0)]), "{:?}", shapes[3].path());
        // Shaped by hand or switched off: stays.
        c.link.as_mut().map(|l| l.avoid = Tri::Never);
        shapes[3] = c.clone();
        assert!(!run_around(&mut shapes, 3, &obs, &Routing::default()));
        let off = Routing { around: false, ..Routing::default() };
        c.link.as_mut().map(|l| l.avoid = Tri::Page);
        shapes[3] = c;
        assert!(!run_around(&mut shapes, 3, &obs, &off));
    }

    #[test]
    fn horizontal_connectors_jump() {
        let h = glue::connector(1, (0.0, 50.0), (100.0, 50.0), Route::Straight);
        let v = glue::connector(2, (50.0, 0.0), (50.0, 100.0), Route::Straight);
        let shapes = vec![h, v];
        let j = jumps(&shapes, &Routing::default());
        assert_eq!(j.get(&1).map(Vec::len), Some(1), "{j:?}");
        assert!(!j.contains_key(&2), "the upright one does not jump");
        let up = Routing { jump_horizontal: false, ..Routing::default() };
        let j = jumps(&shapes, &up);
        assert!(j.contains_key(&2) && !j.contains_key(&1));
        let none = Routing { jump: JumpStyle::None, ..Routing::default() };
        assert!(jumps(&shapes, &none).is_empty());
        // A simple line is jumped over too, but never jumps itself.
        let line = Shape::poly(3, &[(50.0, 0.0), (50.0, 100.0)], false);
        let j = jumps(&[shapes[0].clone(), line], &Routing::default());
        assert_eq!(j.len(), 1);
    }

    #[test]
    fn jump_shapes() {
        let pts = [(0.0, 0.0), (100.0, 0.0)];
        let j = [Jump { piece: 0, at: (50.0, 0.0) }];
        let arc = with_jumps(&pts, &j, 1.0, true);
        assert_eq!(arc.len(), 1);
        assert!(arc[0].iter().any(|p| (p.1 - 1.0).abs() < 1e-6), "bulges up by the half size: {:?}", arc[0]);
        let gap = with_jumps(&pts, &j, 1.0, false);
        assert_eq!(gap.len(), 2);
        assert_eq!(gap[0].last(), Some(&(49.0, 0.0)));
        assert_eq!(gap[1].first(), Some(&(51.0, 0.0)));
        // Two jumps close together become one.
        let j2 = [Jump { piece: 0, at: (50.0, 0.0) }, Jump { piece: 0, at: (51.5, 0.0) }];
        assert_eq!(with_jumps(&pts, &j2, 1.0, false).len(), 2);
    }
}
