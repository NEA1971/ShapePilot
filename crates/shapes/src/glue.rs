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

use crate::shapes::{P, Shape};

/// Points closer than this (mm) are the same point.
pub const EPS: f64 = 1e-4;

/// Distance of the bend in front of a point when both ends leave in the same direction (mm).
pub const STUB: f64 = 10.0;

/// How a connector runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    /// Only horizontal and vertical pieces.
    #[default]
    Ortho,
    /// Straight from end to end.
    Straight,
}

/// A connection point of a shape: its id and the index in [`Shape::conn_points`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glue {
    pub shape: u64,
    pub point: usize,
}

/// What makes a shape a connector.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub route: Route,
    pub begin: Option<Glue>,
    pub end: Option<Glue>,
}

/// Connection point `own` of this shape sits on point `point` of shape `to`; `turn` is this
/// shape's angle against the carrier's when it snapped on (kept when the carrier turns).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stick {
    pub own: usize,
    pub to: u64,
    pub point: usize,
    #[serde(default)]
    pub turn: f64,
}

fn near(a: P, b: P) -> bool {
    (a.0 - b.0).abs() <= EPS && (a.1 - b.1).abs() <= EPS
}

/// The direction a connector leaves point `p` of shape `s`: away from its centre along the
/// nearer axis; `None` at the centre.
pub fn exit_dir(s: &Shape, p: P) -> Option<P> {
    let v = (p.0 - s.pin.0, p.1 - s.pin.1);
    if v.0.abs() < 1e-9 && v.1.abs() < 1e-9 {
        return None;
    }
    Some(if v.0.abs() >= v.1.abs() { (v.0.signum(), 0.0) } else { (0.0, v.1.signum()) })
}

/// Drop repeated points and middle points on a straight run; the ends stay.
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

/// A new connector from `a` to `b`.
pub fn connector(id: u64, a: P, b: P, route: Route) -> Shape {
    let mut s = Shape::poly(id, &route_points(a, b, route, None, None), false);
    s.link = Some(Link { route, ..Link::default() });
    s
}

/// The two ends of a connector (or of any open shape) on the page.
pub fn link_ends(s: &Shape) -> Option<(P, P)> {
    let p = s.path();
    Some((*p.first()?, *p.last()?))
}

/// Run connector `s` anew from `a` to `b`; everything but its geometry stays.
pub fn reroute(s: &mut Shape, a: P, b: P, da: Option<P>, db: Option<P>) {
    let route = s.link.as_ref().map(|l| l.route).unwrap_or_default();
    let n = Shape::poly(s.id, &route_points(a, b, route, da, db), false);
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

/// The place of glue point `g` and the shape it belongs to.
pub fn glue_pos<'a>(shapes: &'a [Shape], g: &Glue) -> Option<(&'a Shape, P)> {
    let s = shapes.iter().find(|s| s.id == g.shape)?;
    let p = s.conn_points().get(g.point).copied()?;
    Some((s, p))
}

/// The connection point at `p` of the topmost shape that is no connector and not in `skip`.
pub fn glue_at(shapes: &[Shape], p: P, skip: &[u64]) -> Option<Glue> {
    shapes.iter().rev().filter(|s| s.link.is_none() && !skip.contains(&s.id)).find_map(|s| s.conn_points().iter().position(|q| near(*q, p)).map(|i| Glue { shape: s.id, point: i }))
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
            todo.extend(s.stuck.iter().map(|st| st.to));
        }
    }
    false
}

/// Where shape `s` sits with its connection points on points of other shapes (not connectors,
/// not in `skip`, not hanging on `s`).
pub fn sticks_for(s: &Shape, shapes: &[Shape], skip: &[u64]) -> Vec<Stick> {
    let mut out = Vec::new();
    for (own, p) in s.conn_points().into_iter().enumerate() {
        for c in shapes.iter().rev().filter(|c| c.id != s.id && c.link.is_none() && !skip.contains(&c.id)) {
            let Some(point) = c.conn_points().iter().position(|q| near(*q, p)) else { continue };
            if hangs_on(shapes, c.id, s.id) {
                continue;
            }
            out.push(Stick { own, to: c.id, point, turn: s.angle - c.angle });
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
        let more: Vec<u64> = shapes.iter().filter(|s| !set.contains(&s.id) && s.stuck.iter().any(|st| set.contains(&st.to))).map(|s| s.id).collect();
        if more.is_empty() {
            break;
        }
        set.extend(more);
    }
    let links: Vec<u64> = shapes
        .iter()
        .filter(|s| !set.contains(&s.id))
        .filter(|s| s.link.as_ref().is_some_and(|l| [&l.begin, &l.end].iter().any(|g| g.as_ref().is_some_and(|g| set.contains(&g.shape)))))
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
    shapes.iter().any(|s| !s.stuck.is_empty() || s.link.as_ref().is_some_and(|l| l.begin.is_some() || l.end.is_some()))
}

/// Bring glued shapes and connectors back onto their points after a change; `before` are the
/// placements before it. A follower whose carrier (or glued shape) changed moves with it; one
/// that was itself moved away while its carrier stayed comes loose. Whether anything changed.
pub fn resolve(shapes: &mut [Shape], before: &Seen) -> bool {
    let changed = |s: &Shape| before.get(&s.id).is_none_or(|v| *v != placement(s));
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
                let Some(c) = shapes.iter().find(|c| c.id == st.to) else {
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
            for k in 0..2 {
                let Some(g) = glues[k].clone() else { continue };
                match glue_pos(shapes, &g) {
                    None => glues[k] = None,
                    Some((t, tp)) => {
                        dirs[k] = exit_dir(t, tp);
                        if near(tp, ends[k]) {
                            continue;
                        }
                        if moved_itself && !changed(t) {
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
        c.link = Some(Link { route: Route::Ortho, begin: glue_at(&[a.clone()], pa, &[]), end: Some(Glue { shape: 2, point: 3 }) });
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
        assert_eq!(st, vec![Stick { own: 0, to: 1, point: 0, turn: 0.0 }]);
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
        b.stuck = vec![Stick { own: 0, to: 1, point: 0, turn: 0.0 }];
        c.stuck = vec![Stick { own: 0, to: 2, point: 1, turn: 0.0 }];
        let mut v = vec![c, b, a];
        assert_eq!(followers(&v, &[1]), vec![2, 3]);
        let before = seen(&v);
        v[2].shift((5.0, 0.0));
        resolve(&mut v, &before);
        assert_eq!(v[0].pin, (30.0, 25.0), "two steps down the chain");
    }
}
