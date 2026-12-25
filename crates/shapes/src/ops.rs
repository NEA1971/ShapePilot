//! Shape operations on outlines (Visio: Operationen): union, combine, fragment, intersect,
//! subtract of areas; join, trim and offset of lines; and the helpers for holes (painting a
//! polygon with holes as one outline) and for freehand drawing.
//!
//! Areas are rings of points (mm). The area operations lay all edges on top of each other, cut
//! them where they cross, and keep the pieces that lie between "inside" and "outside" of the
//! result; the kept pieces are chained into rings again. Curves come in as many points.

use std::collections::HashMap;

use crate::shapes::P;

/// A ring of points (closed, last point not repeated).
pub type Ring = Vec<P>;

/// An area: its outline and its holes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub outer: Ring,
    pub holes: Vec<Ring>,
}

/// The area operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Everything covered by one of them.
    Union,
    /// Covered an odd number of times: overlaps become holes.
    Combine,
    /// Covered by all.
    Intersect,
    /// The first less all others.
    Subtract,
}

const EPS: f64 = 1e-7;

fn area2(r: &[P]) -> f64 {
    let n = r.len();
    (0..n).map(|i| r[i].0 * r[(i + 1) % n].1 - r[(i + 1) % n].0 * r[i].1).sum()
}

/// The signed area of a ring (positive when counter-clockwise).
pub fn signed_area(r: &[P]) -> f64 {
    area2(r) / 2.0
}

fn inside_ring(p: P, poly: &[P]) -> bool {
    crate::shapes::inside(p, poly)
}

/// Whether `p` lies in a shape made of these rings (holes by the even-odd rule).
fn inside_rings(p: P, rings: &[Ring]) -> bool {
    rings.iter().filter(|r| inside_ring(p, r)).count() % 2 == 1
}

fn clean(r: &[P]) -> Ring {
    let mut v: Ring = Vec::with_capacity(r.len());
    for p in r {
        if !(p.0.is_finite() && p.1.is_finite()) {
            continue;
        }
        if v.last().is_none_or(|q: &P| (q.0 - p.0).hypot(q.1 - p.1) > 1e-6) {
            v.push(*p);
        }
    }
    while v.len() > 1 && v.first().zip(v.last()).is_some_and(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) <= 1e-6) {
        v.pop();
    }
    v
}

/// Where segment a–b crosses c–d: the parameters along both, inside or at the ends.
fn cross(a: P, b: P, c: P, d: P) -> Option<(f64, f64)> {
    let (rx, ry, sx, sy) = (b.0 - a.0, b.1 - a.1, d.0 - c.0, d.1 - c.1);
    let den = rx * sy - ry * sx;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((c.0 - a.0) * sy - (c.1 - a.1) * sx) / den;
    let u = ((c.0 - a.0) * ry - (c.1 - a.1) * rx) / den;
    if (-EPS..=1.0 + EPS).contains(&t) && (-EPS..=1.0 + EPS).contains(&u) { Some((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0))) } else { None }
}

/// The parameter of `p` along a–b if it lies on it.
fn on_segment(p: P, a: P, b: P) -> Option<f64> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-18 {
        return None;
    }
    let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let q = (a.0 + dx * t, a.1 + dy * t);
    ((q.0 - p.0).hypot(q.1 - p.1) < 1e-6).then_some(t)
}

/// A point key (rounded), so that equal points meet.
fn key(p: P) -> (i64, i64) {
    ((p.0 * 1e5).round() as i64, (p.1 * 1e5).round() as i64)
}

/// All edges of the rings, cut where they cross or touch one another; each once.
fn pieces(rings: &[Ring]) -> Vec<(P, P)> {
    cut_up(&rings.iter().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()]))).collect::<Vec<_>>())
}

/// Edges cut where they cross or touch one another; each piece once.
fn cut_up(segs: &[(P, P)]) -> Vec<(P, P)> {
    let boxes: Vec<(f64, f64, f64, f64)> = segs.iter().map(|(a, b)| (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))).collect();
    let mut cuts: Vec<Vec<f64>> = vec![vec![0.0, 1.0]; segs.len()];
    for i in 0..segs.len() {
        for j in (i + 1)..segs.len() {
            let (bi, bj) = (boxes[i], boxes[j]);
            if bi.0 > bj.2 + 1e-6 || bj.0 > bi.2 + 1e-6 || bi.1 > bj.3 + 1e-6 || bj.1 > bi.3 + 1e-6 {
                continue;
            }
            let ((a, b), (c, d)) = (segs[i], segs[j]);
            if let Some((t, u)) = cross(a, b, c, d) {
                cuts[i].push(t);
                cuts[j].push(u);
            } else {
                // Lying on each other: cut at the other's ends.
                for (p, k, t_on) in [(c, i, on_segment(c, a, b)), (d, i, on_segment(d, a, b)), (a, j, on_segment(a, c, d)), (b, j, on_segment(b, c, d))] {
                    let _ = p;
                    if let Some(t) = t_on {
                        cuts[k].push(t);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (k, (a, b)) in segs.iter().enumerate() {
        let mut ts = std::mem::take(&mut cuts[k]);
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        for w in ts.windows(2) {
            let p = (a.0 + (b.0 - a.0) * w[0], a.1 + (b.1 - a.1) * w[0]);
            let q = (a.0 + (b.0 - a.0) * w[1], a.1 + (b.1 - a.1) * w[1]);
            if (q.0 - p.0).hypot(q.1 - p.1) < 1e-6 {
                continue;
            }
            let (kp, kq) = (key(p), key(q));
            let id = if kp < kq { (kp, kq) } else { (kq, kp) };
            if seen.insert(id) {
                out.push((p, q));
            }
        }
    }
    out
}

/// Chain directed edges (the area on their left) into rings.
fn chain(edges: Vec<(P, P)>) -> Vec<Ring> {
    let mut from: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, (a, _)) in edges.iter().enumerate() {
        from.entry(key(*a)).or_default().push(i);
    }
    let mut used = vec![false; edges.len()];
    let mut rings = Vec::new();
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        let mut ring = Vec::new();
        let mut cur = start;
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > edges.len() + 2 {
                break;
            }
            used[cur] = true;
            let (a, b) = edges[cur];
            ring.push(a);
            if key(b) == key(edges[start].0) {
                break;
            }
            // Of several ways on, the one turning most to the right keeps the rings apart.
            let dir_in = (b.0 - a.0, b.1 - a.1).1.atan2(b.0 - a.0);
            let next = from.get(&key(b)).and_then(|cands| {
                cands
                    .iter()
                    .filter(|c| !used[**c])
                    .min_by(|x, y| {
                        let turn = |i: usize| {
                            let (p, q) = edges[i];
                            let d = (q.1 - p.1).atan2(q.0 - p.0);
                            let mut t = d - dir_in;
                            while t <= -std::f64::consts::PI {
                                t += std::f64::consts::TAU;
                            }
                            while t > std::f64::consts::PI {
                                t -= std::f64::consts::TAU;
                            }
                            t
                        };
                        turn(**x).total_cmp(&turn(**y))
                    })
                    .copied()
            });
            match next {
                Some(n) => cur = n,
                None => break,
            }
        }
        let ring = simplify_ring(&ring);
        if ring.len() >= 3 && area2(&ring).abs() > 1e-8 {
            rings.push(ring);
        }
    }
    rings
}

/// Drop points in the middle of straight runs.
fn simplify_ring(r: &[P]) -> Ring {
    let r = clean(r);
    let n = r.len();
    if n < 4 {
        return r;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
        let z = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        let l = (b.0 - a.0).hypot(b.1 - a.1) * (c.0 - b.0).hypot(c.1 - b.1);
        if z.abs() > 1e-9 * l.max(1e-12) || (b.0 - a.0) * (c.0 - b.0) + (b.1 - a.1) * (c.1 - b.1) < 0.0 {
            out.push(b);
        }
    }
    out
}

/// Outlines with their holes from rings (counter-clockwise outlines, clockwise holes): each
/// hole goes to the smallest outline around it.
fn areas_from(rings: Vec<Ring>) -> Vec<Area> {
    let (outers, holes): (Vec<Ring>, Vec<Ring>) = rings.into_iter().partition(|r| area2(r) > 0.0);
    let mut areas: Vec<Area> = outers.into_iter().map(|outer| Area { outer, holes: Vec::new() }).collect();
    for h in holes {
        let probe = h.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
        let probe = (probe.0 / h.len() as f64, probe.1 / h.len() as f64);
        // A point surely inside the hole's ring: near its first edge on its left side.
        let inner = edge_probe(&h).unwrap_or(probe);
        let host = areas
            .iter_mut()
            .filter(|a| inside_ring(inner, &a.outer) || h.iter().all(|p| inside_ring(*p, &a.outer) || a.outer.iter().any(|q| (q.0 - p.0).hypot(q.1 - p.1) < 1e-6)))
            .min_by(|x, y| area2(&x.outer).total_cmp(&area2(&y.outer)));
        if let Some(a) = host {
            let mut h = h;
            h.reverse();
            a.holes.push(h);
        }
    }
    areas
}

/// A point just beside the middle of the longest edge of a ring, on the outside of a clockwise
/// ring (inside the area around it).
fn edge_probe(r: &[P]) -> Option<P> {
    let n = r.len();
    let i = (0..n).max_by(|x, y| {
        let l = |i: usize| (r[(i + 1) % n].0 - r[i].0).hypot(r[(i + 1) % n].1 - r[i].1);
        l(*x).total_cmp(&l(*y))
    })?;
    let (a, b) = (r[i], r[(i + 1) % n]);
    let l = (b.0 - a.0).hypot(b.1 - a.1);
    if l < 1e-9 {
        return None;
    }
    let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let e = (l * 1e-3).min(1e-3);
    // Left of a clockwise edge is outside the hole.
    Some((m.0 - (b.1 - a.1) / l * e, m.1 + (b.0 - a.0) / l * e))
}

/// Inside on the left and on the right of each piece, for each shape.
fn sides(shapes: &[Vec<Ring>]) -> Vec<((P, P), Vec<bool>, Vec<bool>)> {
    let all: Vec<Ring> = shapes.iter().flatten().cloned().collect();
    pieces(&all)
        .into_iter()
        .filter_map(|(a, b)| {
            let l = (b.0 - a.0).hypot(b.1 - a.1);
            if l < 1e-6 {
                return None;
            }
            let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let e = (l * 1e-3).min(1e-4);
            let n = (-(b.1 - a.1) / l * e, (b.0 - a.0) / l * e);
            let left = (m.0 + n.0, m.1 + n.1);
            let right = (m.0 - n.0, m.1 - n.1);
            let li = shapes.iter().map(|s| inside_rings(left, s)).collect();
            let ri = shapes.iter().map(|s| inside_rings(right, s)).collect();
            Some(((a, b), li, ri))
        })
        .collect()
}

fn keep(op: Op, inside: &[bool]) -> bool {
    match op {
        Op::Union => inside.iter().any(|x| *x),
        Op::Combine => inside.iter().filter(|x| **x).count() % 2 == 1,
        Op::Intersect => !inside.is_empty() && inside.iter().all(|x| *x),
        Op::Subtract => inside.first().copied().unwrap_or(false) && !inside.iter().skip(1).any(|x| *x),
    }
}

/// An area operation on shapes, each given as its rings (outline and holes, even-odd).
pub fn boolean(op: Op, shapes: &[Vec<Ring>]) -> Vec<Area> {
    let shapes: Vec<Vec<Ring>> = shapes.iter().map(|s| s.iter().map(|r| clean(r)).filter(|r| r.len() >= 3).collect()).collect();
    let mut edges = Vec::new();
    for ((a, b), l, r) in sides(&shapes) {
        match (keep(op, &l), keep(op, &r)) {
            (true, false) => edges.push((a, b)),
            (false, true) => edges.push((b, a)),
            _ => {}
        }
    }
    areas_from(chain(edges))
}

/// All parts the shapes cut each other into (Visio: Fragmentieren).
pub fn fragment(shapes: &[Vec<Ring>]) -> Vec<Area> {
    let shapes: Vec<Vec<Ring>> = shapes.iter().map(|s| s.iter().map(|r| clean(r)).filter(|r| r.len() >= 3).collect()).collect();
    let sides = sides(&shapes);
    let mut sigs: Vec<Vec<bool>> = Vec::new();
    for (_, l, r) in &sides {
        for s in [l, r] {
            if s.iter().any(|x| *x) && !sigs.contains(s) {
                sigs.push(s.clone());
            }
        }
    }
    let mut out = Vec::new();
    for sig in sigs {
        let mut edges = Vec::new();
        for ((a, b), l, r) in &sides {
            match (l == &sig, r == &sig) {
                (true, false) => edges.push((*a, *b)),
                (false, true) => edges.push((*b, *a)),
                _ => {}
            }
        }
        out.extend(areas_from(chain(edges)));
    }
    out
}

/// An area (outline and holes) cut along open lines: the closed parts, or `None` if the lines do
/// not go all the way through it.
pub fn split(rings: &[Ring], cutters: &[Vec<P>]) -> Option<Vec<Area>> {
    let rings: Vec<Ring> = rings.iter().map(|r| clean(r)).filter(|r| r.len() >= 3).collect();
    let mut segs: Vec<(P, P)> = rings.iter().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()]))).collect();
    segs.extend(cutters.iter().flat_map(|c| c.windows(2).map(|w| (w[0], w[1]))));
    // Each piece in the directions that have the area on their left: the outline once, a cut twice.
    let mut edges: Vec<(P, P)> = Vec::new();
    for (a, b) in cut_up(&segs) {
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let e = (l * 1e-3).min(1e-4);
        let n = (-(b.1 - a.1) / l * e, (b.0 - a.0) / l * e);
        if inside_rings((m.0 + n.0, m.1 + n.1), &rings) {
            edges.push((a, b));
        }
        if inside_rings((m.0 - n.0, m.1 - n.1), &rings) {
            edges.push((b, a));
        }
    }
    // A cut with the same part on both sides divides nothing (a loose end, a slit to a hole).
    let faces = loop {
        let (faces, face_of) = faces(&edges);
        let place: HashMap<_, usize> = edges.iter().enumerate().map(|(i, (a, b))| ((key(*a), key(*b)), i)).collect();
        let keep: Vec<(P, P)> =
            edges.iter().enumerate().filter(|(i, (a, b))| place.get(&(key(*b), key(*a))).is_none_or(|j| face_of[*i] != face_of[*j])).map(|(_, e)| *e).collect();
        if keep.len() == edges.len() {
            break faces;
        }
        edges = keep;
    };
    let rings = faces.iter().map(|f| simplify_ring(f)).filter(|r| r.len() >= 3 && area2(r).abs() > 1e-8).collect();
    let areas = areas_from(rings);
    (areas.len() > 1).then_some(areas)
}

/// The rings that directed edges make when every turn is the sharpest one to the left, and for each
/// edge the ring it is in.
fn faces(edges: &[(P, P)]) -> (Vec<Ring>, Vec<usize>) {
    use std::f64::consts::{PI, TAU};
    let mut from: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, (a, _)) in edges.iter().enumerate() {
        from.entry(key(*a)).or_default().push(i);
    }
    let dir = |i: usize| (edges[i].1.1 - edges[i].0.1).atan2(edges[i].1.0 - edges[i].0.0);
    let mut face_of = vec![usize::MAX; edges.len()];
    let mut out: Vec<Ring> = Vec::new();
    for start in 0..edges.len() {
        if face_of[start] != usize::MAX {
            continue;
        }
        let mut ring = Vec::new();
        let mut cur = start;
        while face_of[cur] == usize::MAX {
            face_of[cur] = out.len();
            ring.push(edges[cur].0);
            // Turning back is the last choice.
            let turn = |i: usize| {
                let t = (dir(i) - dir(cur) + PI).rem_euclid(TAU) - PI;
                if t.abs() > PI - 1e-9 { -TAU } else { t }
            };
            match from.get(&key(edges[cur].1)).and_then(|v| v.iter().copied().max_by(|x, y| turn(*x).total_cmp(&turn(*y)))) {
                Some(n) => cur = n,
                None => break,
            }
        }
        out.push(ring);
    }
    (out, face_of)
}

/// One polygon for painting an area with holes: each hole is linked to the outline by a thin
/// cut, so that the inside of the result is the area.
pub fn bridged(outer: &[P], holes: &[Ring]) -> Vec<P> {
    let mut out: Vec<P> = clean(outer);
    if area2(&out) < 0.0 {
        out.reverse();
    }
    let mut hs: Vec<Ring> = holes.iter().map(|h| clean(h)).filter(|h| h.len() >= 3).collect();
    // The hole reaching furthest right first (classic bridging).
    hs.sort_by(|a, b| {
        let mx = |h: &Ring| h.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        mx(b).total_cmp(&mx(a))
    });
    for mut h in hs {
        if area2(&h) > 0.0 {
            h.reverse();
        }
        let Some(hi) = (0..h.len()).max_by(|x, y| h[*x].0.total_cmp(&h[*y].0)) else { continue };
        let hp = h[hi];
        // The nearest point of the outline that can be seen from the hole's point.
        let n = out.len();
        let blocked = |q: P, ring: &[P]| {
            let m = ring.len();
            (0..m).any(|k| {
                let (c, d) = (ring[k], ring[(k + 1) % m]);
                let touches = |p: P| (p.0 - q.0).hypot(p.1 - q.1) < 1e-9 || (p.0 - hp.0).hypot(p.1 - hp.1) < 1e-9;
                if touches(c) || touches(d) {
                    return false;
                }
                cross(hp, q, c, d).is_some_and(|(t, _)| t > 1e-9 && t < 1.0 - 1e-9)
            })
        };
        let best = (0..n)
            .filter(|&k| !blocked(out[k], &out) && !blocked(out[k], &h))
            .min_by(|x, y| {
                let d = |k: usize| (out[k].0 - hp.0).hypot(out[k].1 - hp.1);
                d(*x).total_cmp(&d(*y))
            })
            .or_else(|| (0..n).min_by(|x, y| {
                let d = |k: usize| (out[k].0 - hp.0).hypot(out[k].1 - hp.1);
                d(*x).total_cmp(&d(*y))
            }));
        let Some(oi) = best else { continue };
        let mut v = Vec::with_capacity(out.len() + h.len() + 2);
        v.extend_from_slice(&out[..=oi]);
        for k in 0..=h.len() {
            v.push(h[(hi + k) % h.len()]);
        }
        v.push(out[oi]);
        v.extend_from_slice(&out[oi + 1..]);
        out = v;
    }
    out
}

// ---- Lines ----

/// Join lines whose ends meet (within `tol`) into longer ones; a chain that closes is a ring.
/// Returns the chains and whether each is closed.
pub fn join(lines: &[Vec<P>], tol: f64) -> Vec<(Vec<P>, bool)> {
    let mut rest: Vec<Vec<P>> = lines.iter().filter(|l| l.len() >= 2).cloned().collect();
    let near = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1) <= tol;
    let mut out = Vec::new();
    while let Some(mut cur) = rest.pop() {
        loop {
            let (Some(&first), Some(&last)) = (cur.first(), cur.last()) else { break };
            let found = rest.iter().position(|l| l.first().is_some_and(|p| near(*p, last) || near(*p, first)) || l.last().is_some_and(|p| near(*p, last) || near(*p, first)));
            let Some(i) = found else { break };
            let mut l = rest.remove(i);
            let (lf, ll) = (l.first().copied().unwrap_or(first), l.last().copied().unwrap_or(first));
            if near(lf, last) {
                cur.extend(l.drain(..).skip(1));
            } else if near(ll, last) {
                l.reverse();
                cur.extend(l.drain(..).skip(1));
            } else if near(ll, first) {
                l.pop();
                l.extend(cur.drain(..));
                cur = l;
            } else {
                l.reverse();
                l.pop();
                l.extend(cur.drain(..));
                cur = l;
            }
        }
        let closed = cur.len() >= 4 && cur.first().zip(cur.last()).is_some_and(|(a, b)| near(*a, *b));
        if closed {
            cur.pop();
        }
        out.push((cur, closed));
    }
    out
}

/// Lines cut into pieces where they cross one another or themselves: for each piece the line it is
/// from. A line that nothing cuts gives none.
pub fn trim(lines: &[(Vec<P>, bool)]) -> Vec<(usize, Vec<P>)> {
    let segs: Vec<Vec<(P, P)>> = lines
        .iter()
        .map(|(l, closed)| {
            let n = l.len();
            if n < 2 {
                return Vec::new();
            }
            let last = if *closed { n } else { n - 1 };
            (0..last).map(|i| (l[i], l[(i + 1) % n])).collect()
        })
        .collect();
    let mut out = Vec::new();
    for (li, (line, closed)) in lines.iter().enumerate() {
        // Distance along the line of every crossing with another line (or with itself).
        let mut cuts: Vec<(usize, f64)> = Vec::new();
        for (si, (a, b)) in segs[li].iter().enumerate() {
            for (lj, other) in segs.iter().enumerate() {
                for (sj, (c, d)) in other.iter().enumerate() {
                    if lj == li && (sj == si || sj + 1 == si || si + 1 == sj || (*closed && (si == 0 && sj + 1 == other.len() || sj == 0 && si + 1 == other.len()))) {
                        continue;
                    }
                    if let Some((t, _)) = cross(*a, *b, *c, *d) {
                        cuts.push((si, t));
                    }
                }
            }
        }
        cuts.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
        cuts.dedup_by(|x, y| x.0 == y.0 && (x.1 - y.1).abs() < 1e-9);
        // The ends of an open line are no cuts.
        if !*closed {
            let last = segs[li].len().saturating_sub(1);
            cuts.retain(|(si, t)| !(*si == 0 && *t < 1e-9 || *si == last && *t > 1.0 - 1e-9));
        }
        if cuts.is_empty() {
            continue;
        }
        // Walk the line and start a new piece at every cut.
        let mut pieces_here: Vec<Vec<P>> = vec![Vec::new()];
        for (si, (a, b)) in segs[li].iter().enumerate() {
            if let Some(cur) = pieces_here.last_mut()
                && cur.is_empty()
            {
                cur.push(*a);
            }
            for (_, t) in cuts.iter().filter(|c| c.0 == si) {
                let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                if let Some(cur) = pieces_here.last_mut() {
                    cur.push(p);
                }
                pieces_here.push(vec![p]);
            }
            if let Some(cur) = pieces_here.last_mut() {
                cur.push(*b);
            }
        }
        // A closed outline: the piece over the start joins the last one.
        if *closed && pieces_here.len() > 1 {
            let first = pieces_here.remove(0);
            if let Some(last) = pieces_here.last_mut() {
                last.extend(first.into_iter().skip(1));
            }
        }
        for p in pieces_here {
            // Points on one another once; a piece may end where it began.
            let mut p = p;
            p.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) <= 1e-6);
            if p.len() >= 2 && p.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f64>() > 1e-4 {
                out.push((li, p));
            }
        }
    }
    out
}

/// A line beside `line` at distance `d` (left of its direction for positive `d`); a closed line
/// gives a closed one. Corners are met with mitres, very sharp ones cut off.
pub fn offset(line: &[P], closed: bool, d: f64) -> Vec<P> {
    let l = clean(line);
    let n = l.len();
    if n < 2 {
        return Vec::new();
    }
    let segs: Vec<(P, P)> = if closed { (0..n).map(|i| (l[i], l[(i + 1) % n])).collect() } else { l.windows(2).map(|w| (w[0], w[1])).collect() };
    let shifted: Vec<(P, P)> = segs
        .iter()
        .map(|(a, b)| {
            let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-12);
            let nx = -(b.1 - a.1) / len * d;
            let ny = (b.0 - a.0) / len * d;
            ((a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny))
        })
        .collect();
    let meet = |s: &(P, P), t: &(P, P)| -> Vec<P> {
        let ((a, b), (c, e)) = (*s, *t);
        let (rx, ry, sx, sy) = (b.0 - a.0, b.1 - a.1, e.0 - c.0, e.1 - c.1);
        let den = rx * sy - ry * sx;
        if den.abs() < 1e-12 {
            return vec![b];
        }
        let tt = ((c.0 - a.0) * sy - (c.1 - a.1) * sx) / den;
        let p = (a.0 + rx * tt, a.1 + ry * tt);
        // A mitre longer than four times the distance is cut off.
        if (p.0 - b.0).hypot(p.1 - b.1) > 4.0 * d.abs() { vec![b, c] } else { vec![p] }
    };
    let m = shifted.len();
    let mut out = Vec::new();
    if closed {
        for i in 0..m {
            out.extend(meet(&shifted[(i + m - 1) % m], &shifted[i]));
        }
    } else {
        out.push(shifted[0].0);
        for i in 1..m {
            out.extend(meet(&shifted[i - 1], &shifted[i]));
        }
        out.push(shifted[m - 1].1);
    }
    clean(&out)
}

// ---- Freehand ----

/// Fewer points along a drawn line (Douglas–Peucker with tolerance `tol`).
pub fn simplify(pts: &[P], tol: f64) -> Vec<P> {
    let pts = clean(pts);
    if pts.len() < 3 {
        return pts;
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((i, j)) = stack.pop() {
        if j <= i + 1 {
            continue;
        }
        let (a, b) = (pts[i], pts[j]);
        let (k, dmax) = ((i + 1)..j).map(|k| (k, crate::shapes::seg_dist(pts[k], a, b))).fold((i, 0.0), |best, x| if x.1 > best.1 { x } else { best });
        if dmax > tol {
            keep[k] = true;
            stack.push((i, k));
            stack.push((k, j));
        }
    }
    pts.into_iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| p).collect()
}

/// A smooth line through drawn points: simplified, then rounded (Chaikin, twice).
pub fn smooth(pts: &[P], tol: f64, closed: bool) -> Vec<P> {
    let mut v = simplify(pts, tol);
    for _ in 0..2 {
        let n = v.len();
        if n < 3 {
            break;
        }
        let mut w = Vec::with_capacity(2 * n);
        if !closed {
            w.push(v[0]);
        }
        let last = if closed { n } else { n - 1 };
        for i in 0..last {
            let (a, b) = (v[i], v[(i + 1) % n]);
            w.push((0.75 * a.0 + 0.25 * b.0, 0.75 * a.1 + 0.25 * b.1));
            w.push((0.25 * a.0 + 0.75 * b.0, 0.25 * a.1 + 0.75 * b.1));
        }
        if !closed {
            w.push(v[n - 1]);
        }
        v = w;
    }
    v
}

/// What a pencil stroke is: a straight line (its two ends) or an arc (start, a middle point,
/// end), by how far the drawn points stray from the straight line.
pub fn pencil(pts: &[P]) -> Vec<P> {
    let pts = clean(pts);
    let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else { return pts };
    if pts.len() < 3 {
        return vec![a, b];
    }
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let dev = pts.iter().map(|p| crate::shapes::seg_dist(*p, a, b)).fold(0.0, f64::max);
    if len < 1e-6 || dev <= (len * 0.06).max(0.8) {
        return vec![a, b];
    }
    // The drawn point furthest from the chord as the arc's middle.
    let m = pts.iter().copied().max_by(|p, q| crate::shapes::seg_dist(*p, a, b).total_cmp(&crate::shapes::seg_dist(*q, a, b))).unwrap_or(a);
    vec![a, m, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
        vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    }

    fn total(areas: &[Area]) -> f64 {
        areas.iter().map(|a| signed_area(&a.outer).abs() - a.holes.iter().map(|h| signed_area(h).abs()).sum::<f64>()).sum()
    }

    #[test]
    fn area_operations() {
        let a = vec![sq(0.0, 0.0, 10.0, 10.0)];
        let b = vec![sq(5.0, 5.0, 15.0, 15.0)];
        let both = [a.clone(), b.clone()];
        let u = boolean(Op::Union, &both);
        assert_eq!(u.len(), 1);
        assert!((total(&u) - 175.0).abs() < 1e-6, "{u:?}");
        let i = boolean(Op::Intersect, &both);
        assert!((total(&i) - 25.0).abs() < 1e-6, "{i:?}");
        let s = boolean(Op::Subtract, &both);
        assert!((total(&s) - 75.0).abs() < 1e-6, "{s:?}");
        let c = boolean(Op::Combine, &both);
        assert!((total(&c) - 150.0).abs() < 1e-6, "{c:?}");
        let f = fragment(&both);
        assert_eq!(f.len(), 3, "{f:?}");
        assert!((total(&f) - 175.0).abs() < 1e-6);
        // A box inside another: combine makes a hole, subtract too.
        let inner = vec![sq(3.0, 3.0, 7.0, 7.0)];
        let c = boolean(Op::Combine, &[a.clone(), inner.clone()]);
        assert_eq!((c.len(), c[0].holes.len()), (1, 1), "{c:?}");
        assert!((total(&c) - 84.0).abs() < 1e-6);
        let s = boolean(Op::Subtract, &[a.clone(), inner]);
        assert_eq!(s[0].holes.len(), 1);
        // Apart: union keeps two areas, intersection none.
        let far = vec![sq(20.0, 0.0, 30.0, 10.0)];
        assert_eq!(boolean(Op::Union, &[a.clone(), far.clone()]).len(), 2);
        assert!(boolean(Op::Intersect, &[a, far]).is_empty());
    }

    #[test]
    fn sharing_an_edge() {
        let u = boolean(Op::Union, &[vec![sq(0.0, 0.0, 10.0, 10.0)], vec![sq(10.0, 0.0, 20.0, 10.0)]]);
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].outer.len(), 4, "the shared edge is gone: {u:?}");
    }

    #[test]
    fn holes_become_one_outline() {
        let v = bridged(&sq(0.0, 0.0, 10.0, 10.0), &[sq(3.0, 3.0, 7.0, 7.0)]);
        assert_eq!(v.len(), 4 + 4 + 2);
        assert!((signed_area(&v) - 84.0).abs() < 1e-6, "{v:?}");
    }

    #[test]
    fn join_trim_offset() {
        let j = join(&[vec![(0.0, 0.0), (10.0, 0.0)], vec![(10.0, 0.2), (10.0, 10.0)], vec![(0.0, 10.0), (10.0, 10.0)]], 0.5);
        assert_eq!(j.len(), 1);
        assert_eq!(j[0].0.len(), 4);
        let ring = join(&[vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], vec![(10.0, 10.0), (0.0, 10.0), (0.0, 0.0)]], 0.5);
        assert!(ring[0].1, "closes: {ring:?}");
        let t = trim(&[(vec![(0.0, 5.0), (10.0, 5.0)], false), (vec![(5.0, 0.0), (5.0, 10.0)], false)]);
        assert_eq!(t.len(), 4, "{t:?}");
        let o = offset(&sq(0.0, 0.0, 10.0, 10.0), true, -1.0);
        assert!((signed_area(&o) - 144.0).abs() < 1e-6, "outwards (right of a ccw ring): {o:?}");
        let o = offset(&[(0.0, 0.0), (10.0, 0.0)], false, 2.0);
        assert_eq!(o, vec![(0.0, 2.0), (10.0, 2.0)]);
    }

    #[test]
    fn freehand() {
        let wobbly: Vec<P> = (0..50).map(|i| (f64::from(i), (f64::from(i) * 0.7).sin() * 0.05)).collect();
        assert_eq!(simplify(&wobbly, 0.5).len(), 2);
        assert_eq!(pencil(&wobbly).len(), 2, "straight");
        let bow: Vec<P> = (0..=20).map(|i| (f64::from(i), 5.0 - (f64::from(i) - 10.0).powi(2) / 20.0)).collect();
        assert_eq!(pencil(&bow).len(), 3, "an arc");
        assert!(smooth(&bow, 0.2, false).len() > 3);
    }
}
