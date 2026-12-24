//! Snapping along the edges of shapes, to the boxes around them and to shape extensions: the
//! helper lines that go out from shapes while something is drawn or dragged (1.22.6).

use crate::ShapeApp;
use crate::objects::ObjDrag;
use crate::shapes::{Handle, Kind, P, PointKind, Shape};

/// How far around the pointer (screen points) shapes send out helper lines, and from how many.
const NEAR_PX: f64 = 150.0;
const NEAR_MAX: usize = 8;
/// At most this many free angles.
pub(crate) const ISO_MAX: usize = 10;

/// A place found, and the helper lines that lead there (from, to).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hit {
    pub at: P,
    pub kind: Option<PointKind>,
    pub rays: Vec<(P, P)>,
}

/// Something with a length to snap to, near the pointer.
struct Along {
    /// The nearest place on it.
    foot: P,
    /// A point on it and its direction; `None` on a curve.
    line: Option<(P, P)>,
    /// Its ends, if it has any.
    ends: Option<(P, P)>,
    /// `None`: a construction line or guide, only for crossings.
    kind: Option<PointKind>,
    /// Where a helper line comes from.
    from: Option<P>,
}

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn len(a: P) -> f64 {
    a.0.hypot(a.1)
}

fn dist(a: P, b: P) -> f64 {
    len(sub(a, b))
}

fn unit(v: P) -> Option<P> {
    let l = len(v);
    (l > 1e-9).then(|| (v.0 / l, v.1 / l))
}

impl Along {
    /// An endless line through `q` along `d`.
    fn endless(q: P, d: P, from: Option<P>, kind: Option<PointKind>, raw: P) -> Option<Along> {
        let u = unit(d)?;
        let t = (raw.0 - q.0) * u.0 + (raw.1 - q.1) * u.1;
        Some(Along { foot: (q.0 + u.0 * t, q.1 + u.1 * t), line: Some((q, u)), ends: None, kind, from })
    }

    /// Whether `p` on its line lies between its ends.
    fn holds(&self, p: P) -> bool {
        let (Some((a, b)), Some((_, u))) = (self.ends, self.line) else { return true };
        let t = (p.0 - a.0) * u.0 + (p.1 - a.1) * u.1;
        let l = (b.0 - a.0) * u.0 + (b.1 - a.1) * u.1;
        t >= l.min(0.0) - 1e-6 && t <= l.max(0.0) + 1e-6
    }

    /// Where it crosses `o`.
    fn cross(&self, o: &Along) -> Option<P> {
        let ((p, u), (q, v)) = (self.line?, o.line?);
        let det = u.0 * v.1 - u.1 * v.0;
        if det.abs() < 1e-6 {
            return None;
        }
        let d = sub(q, p);
        let t = (d.0 * v.1 - d.1 * v.0) / det;
        let x = (p.0 + u.0 * t, p.1 + u.1 * t);
        (self.holds(x) && o.holds(x)).then_some(x)
    }

    /// Its place with this value across (`axis` 0) or up (1).
    fn at_axis(&self, axis: usize, v: f64) -> Option<P> {
        let (p, u) = self.line?;
        let (p0, d) = if axis == 0 { (p.0, u.0) } else { (p.1, u.1) };
        if d.abs() < 1e-6 {
            return None;
        }
        let t = (v - p0) / d;
        let x = (p.0 + u.0 * t, p.1 + u.1 * t);
        self.holds(x).then_some(x)
    }
}

/// The shape itself or, of a group, its members (all levels).
fn parts(s: &Shape) -> Vec<Shape> {
    if s.kind == Kind::Group { s.leaves() } else { vec![s.clone()] }
}

/// How far `p` is from the box around `s`.
fn box_gap(s: &Shape, p: P) -> f64 {
    let (x0, y0, x1, y1) = s.bounds();
    len(((x0 - p.0).max(p.0 - x1).max(0.0), (y0 - p.1).max(p.1 - y1).max(0.0)))
}

/// Where lines from `p` touch the ellipse or arc `s`.
fn touching(s: &Shape, p: P) -> Vec<P> {
    match s.kind {
        Kind::Ellipse if s.w > 1e-6 && s.h > 1e-6 => {
            // Seen as a unit circle.
            let l = s.to_local(p);
            let (a, b) = (s.w / 2.0, s.h / 2.0);
            let q = (l.0 / a, l.1 / b);
            let d = len(q);
            if d <= 1.0 + 1e-6 {
                return Vec::new();
            }
            let (t, w) = (q.1.atan2(q.0), (1.0 / d).acos());
            [t - w, t + w].iter().map(|t| s.to_page((a * t.cos(), b * t.sin()))).collect()
        }
        Kind::Arc => {
            let Some((c, r)) = s.circle() else { return Vec::new() };
            let v = sub(p, c);
            let d = len(v);
            if d <= r * (1.0 + 1e-6) {
                return Vec::new();
            }
            let (t, w) = (v.1.atan2(v.0), (r / d).acos());
            [t - w, t + w].iter().map(|t| (c.0 + r * t.cos(), c.1 + r * t.sin())).filter(|q| s.edge_foot(*q).is_some_and(|f| dist(f.at, *q) <= r * 0.01)).collect()
        }
        _ => Vec::new(),
    }
}

impl ShapeApp {
    /// Shapes one can snap to now: not moving along, on a visible layer that snaps.
    fn snappable<'a>(&'a self, exclude: &'a [u64]) -> impl Iterator<Item = &'a Shape> {
        self.shapes.iter().filter(move |s| s.dim.is_none() && !exclude.contains(&s.id) && self.page.layers.snaps(&s.layers) && self.page.layers.visible(&s.layers))
    }

    /// Whether helper lines show now: switched on, and something is drawn or dragged.
    fn extensions_on(&self) -> bool {
        self.toggles.contains("snap.to_extensions")
            && match &self.obj_drag {
                Some(ObjDrag::Rubber { .. }) => false,
                Some(_) => true,
                None => !self.checked("tool.pointer") || self.cmd_busy(),
            }
    }

    /// Where the line being drawn or changed begins.
    fn line_start(&self) -> Option<P> {
        match &self.obj_drag {
            Some(ObjDrag::Draw { kind: Kind::Line, a, .. }) => Some(*a),
            Some(ObjDrag::Handle { id, handle: Handle::LineEnd(e), orig, .. }) => {
                let s = orig.iter().find(|s| s.id == *id && s.link.is_none())?;
                let (a, b) = s.ends();
                Some(if *e == 0 { b } else { a })
            }
            Some(_) => None,
            None => self.click_pts.last().copied().or_else(|| self.cmd_last_point()),
        }
    }

    /// The nearest shapes that send out helper lines, and how far away they are.
    fn sources<'a>(&'a self, raw: P, exclude: &'a [u64]) -> Vec<&'a Shape> {
        let near = NEAR_PX / f64::from(self.canvas.view.zoom.max(crate::page::ZOOM_MIN));
        let mut v: Vec<(&Shape, f64)> = self.snappable(exclude).filter(|s| s.frame.is_none()).map(|s| (s, box_gap(s, raw))).filter(|x| x.1 <= near).collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v.truncate(NEAR_MAX);
        v.into_iter().map(|x| x.0).collect()
    }

    /// Points the switches for boxes, handles and extensions offer near `raw`.
    pub(crate) fn offer_more_points(&self, raw: P, reach: f64, exclude: &[u64], offer: &mut dyn FnMut(P, PointKind)) {
        let on = |t: &str| self.toggles.contains(t);
        let (frame, grips) = (on("snap.to_alignment_box"), on("snap.to_handles"));
        if frame || grips {
            for s in self.snappable(exclude).filter(|s| s.frame.is_none() && s.link.is_none() && box_gap(s, raw) <= reach) {
                if frame && s.w > 1e-6 && s.h > 1e-6 {
                    s.corners().iter().for_each(|p| offer(*p, PointKind::BoxCorner));
                }
                if grips {
                    s.box_handles().iter().for_each(|p| offer(*p, PointKind::Handle));
                }
            }
        }
        if !self.extensions_on() {
            return;
        }
        let (ends, mids, centers) = (on("ext.endpoint"), on("ext.midpoint"), on("ext.ellipse_center"));
        let start = if on("ext.tangent") { self.line_start() } else { None };
        if !(ends || mids || centers || start.is_some()) {
            return;
        }
        for s in self.sources(raw, exclude) {
            if ends || mids {
                for (p, k) in s.snap_points() {
                    if (ends && k == PointKind::End) || (mids && k == PointKind::Mid) {
                        offer(p, k);
                    }
                }
            }
            if centers || start.is_some() {
                for l in parts(s) {
                    if centers {
                        match l.kind {
                            Kind::Ellipse => offer(l.pin, PointKind::Center),
                            Kind::Arc => l.circle().into_iter().for_each(|c| offer(c.0, PointKind::Center)),
                            _ => {}
                        }
                    }
                    if let Some(p) = start {
                        touching(&l, p).into_iter().for_each(|q| offer(q, PointKind::Tangent));
                    }
                }
            }
        }
    }

    /// The helper lines near `raw`.
    fn extensions(&self, raw: P, exclude: &[u64], out: &mut Vec<Along>) {
        if !self.extensions_on() {
            return;
        }
        let on = |t: &str| self.toggles.contains(t);
        let mut ray = |q: P, d: P| out.extend(Along::endless(q, d, Some(q), Some(PointKind::Extension), raw));
        let start = self.line_start();
        if let Some(p) = start
            && on("ext.isometric")
        {
            for a in &self.iso_angles {
                let (s, c) = f64::from(*a).to_radians().sin_cos();
                ray(p, (c, s));
            }
        }
        let (linear, tangent, frame, axes, across, up) = (on("ext.linear"), on("ext.tangent"), on("ext.alignment_box"), on("ext.center_axes"), on("ext.horz_endpoint"), on("ext.vert_endpoint"));
        if !(linear || tangent || frame || axes || across || up) {
            return;
        }
        for s in self.sources(raw, exclude) {
            let flat = s.w < 1e-6 || s.h < 1e-6 || s.link.is_some();
            let o = s.to_page((0.0, 0.0));
            let (ux, uy) = (sub(s.to_page((1.0, 0.0)), o), sub(s.to_page((0.0, 1.0)), o));
            if axes && !flat {
                ray(o, ux);
                ray(o, uy);
            }
            if frame && !flat {
                let c = s.corners();
                for i in 0..4 {
                    // From the corner nearer to the pointer.
                    let (a, b) = (c[i], c[(i + 1) % 4]);
                    ray(if dist(a, raw) <= dist(b, raw) { a } else { b }, sub(b, a));
                }
            }
            if across || up {
                for (p, _) in s.snap_points().into_iter().filter(|x| x.1 == PointKind::End).take(400) {
                    if across {
                        ray(p, (1.0, 0.0));
                    }
                    if up {
                        ray(p, (0.0, 1.0));
                    }
                }
            }
            if !(linear || tangent) {
                continue;
            }
            for l in parts(s) {
                match l.kind {
                    Kind::Ellipse | Kind::Arc if tangent => {
                        if let Some(p) = start {
                            touching(&l, p).into_iter().for_each(|q| ray(q, sub(q, p)));
                        }
                        // An arc goes on straight at its ends.
                        if let Some((c, _)) = l.circle() {
                            for (p, _) in l.snap_points().into_iter().filter(|x| x.1 == PointKind::End) {
                                ray(p, (c.1 - p.1, p.0 - c.0));
                            }
                        }
                    }
                    Kind::Ellipse | Kind::Arc => {}
                    _ if linear => {
                        for (a, b) in l.segments().into_iter().take(400) {
                            // Only beyond the ends: between them it is the edge itself.
                            let v = sub(b, a);
                            let t = ((raw.0 - a.0) * v.0 + (raw.1 - a.1) * v.1) / (v.0 * v.0 + v.1 * v.1).max(1e-18);
                            if !(0.0..=1.0).contains(&t) {
                                ray(if t < 0.0 { a } else { b }, v);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Snap `raw` (page mm) to lines with a length within `reach`: where two of them cross, or
    /// (second value) the nearest one: there where the grid or a guide crosses it, `axis` gives
    /// their values near `raw`; else the nearest place on it.
    pub(crate) fn snap_along(&self, raw: P, reach: f64, exclude: &[u64], axis: [Option<f64>; 2]) -> (Option<Hit>, Option<Hit>) {
        let mut list: Vec<Along> = Vec::new();
        self.extensions(raw, exclude, &mut list);
        let on = |t: &str| self.toggles.contains(t);
        let (edges, sides) = (on("snap.to_geometry"), on("snap.to_alignment_box"));
        if edges || sides {
            for s in self.snappable(exclude).filter(|s| box_gap(s, raw) <= reach) {
                if edges && let Some(f) = s.edge_foot(raw) {
                    let line = f.edge.and_then(|(a, b)| Some((a, unit(sub(b, a))?)));
                    list.push(Along { foot: f.at, line, ends: f.edge, kind: Some(PointKind::Edge), from: None });
                }
                if sides && s.frame.is_none() && s.link.is_none() && s.w > 1e-6 && s.h > 1e-6 {
                    let c = s.corners();
                    for i in 0..4 {
                        let (a, b) = (c[i], c[(i + 1) % 4]);
                        if let Some(mut x) = Along::endless(a, sub(b, a), None, Some(PointKind::BoxSide), raw)
                            && x.holds(x.foot)
                        {
                            x.ends = Some((a, b));
                            list.push(x);
                        }
                    }
                }
            }
        }
        list.retain(|a| dist(a.foot, raw) <= reach);
        if list.is_empty() {
            return (None, None);
        }
        list.sort_by(|a, b| dist(a.foot, raw).total_cmp(&dist(b.foot, raw)));
        list.truncate(40);
        let rays = |of: &[&Along], at: P| of.iter().filter_map(|a| a.from.map(|f| (f, at))).collect::<Vec<_>>();
        let nearest = list.first().map(|a| {
            // An edge goes before a helper line (or the box) lying on it.
            let d = dist(a.foot, raw);
            let a = list.iter().find(|x| x.kind == Some(PointKind::Edge) && dist(x.foot, raw) <= d + reach * 0.05).unwrap_or(a);
            let on_grid = (0..2).filter_map(|i| axis[i].and_then(|v| a.at_axis(i, v))).filter(|p| dist(*p, raw) <= reach).min_by(|p, q| dist(*p, raw).total_cmp(&dist(*q, raw)));
            let at = on_grid.unwrap_or(a.foot);
            Hit { at, kind: a.kind, rays: rays(&[a], at) }
        });
        // Crossings: of a helper line with anything; of edges only as "Schnittpunkte" says.
        for l in self.snap_lines() {
            let (s, c) = f64::from(l.angle).to_radians().sin_cos();
            let p = (f64::from(l.point.0), f64::from(l.point.1));
            list.extend(Along::endless(p, (c, s), None, None, raw).filter(|a| dist(a.foot, raw) <= reach));
        }
        let crossings = on("snap.to_intersections");
        let mut best: Option<(P, usize, usize)> = None;
        for (i, a) in list.iter().enumerate() {
            for (k, b) in list.iter().enumerate().skip(i + 1) {
                if a.kind.is_none() && b.kind.is_none() || !crossings && a.from.is_none() && b.from.is_none() {
                    continue;
                }
                if let Some(x) = a.cross(b)
                    && dist(x, raw) <= reach
                    && best.is_none_or(|o| dist(x, raw) < dist(o.0, raw))
                {
                    best = Some((x, i, k));
                }
            }
        }
        (best.map(|(at, i, k)| Hit { at, kind: Some(PointKind::Intersection), rays: rays(&[&list[i], &list[k]], at) }), nearest)
    }
}

/// The angles stored as text, tidied: 0 to 180 degrees, none twice, at most [`ISO_MAX`].
pub(crate) fn iso_from_code(text: &str) -> Vec<f32> {
    tidy_angles(text.split(',').filter_map(|v| v.trim().parse::<f32>().ok()).collect())
}

pub(crate) fn tidy_angles(v: Vec<f32>) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    for a in v.into_iter().filter(|a| a.is_finite()) {
        let a = a.rem_euclid(180.0);
        if !out.iter().any(|b| (a - b).abs() < 0.01) && out.len() < ISO_MAX {
            out.push(a);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;
    use crate::page::View;

    /// A page with only these switches on for snapping.
    fn app(on: &[&str]) -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.canvas.view = View { center: (100.0, 100.0), zoom: 4.0, turn: 0 };
        a.snap_px = 8.0;
        a.toggles.retain(|t| !t.starts_with("snap.to_") && !t.starts_with("ext.") && !t.starts_with("glue.to_"));
        a.toggles.extend(on.iter().map(|t| (*t).to_string()));
        a
    }

    fn near(a: (f32, f32), b: (f64, f64)) -> bool {
        (f64::from(a.0) - b.0).abs() < 1e-3 && (f64::from(a.1) - b.1).abs() < 1e-3
    }

    fn snap(a: &ShapeApp, p: (f32, f32)) -> ((f32, f32), Option<PointKind>, usize) {
        let (q, _, k, rays) = a.snap_all(p, &[]);
        (q, k, rays.len())
    }

    #[test]
    fn edges_boxes_and_handles() {
        let mut a = app(&["snap.to_geometry"]);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (60.0, 50.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (100.0, 20.0), (140.0, 60.0)), false);
        // Along an edge, on a circle exactly.
        let (p, k, _) = snap(&a, (31.3, 21.0));
        assert!(near(p, (31.3, 20.0)) && k == Some(PointKind::Edge), "{p:?} {k:?}");
        let c = std::f32::consts::FRAC_1_SQRT_2;
        let (p, k, _) = snap(&a, (120.0 + 21.0 * c, 40.0 + 21.0 * c));
        assert!(near(p, (120.0 + 20.0 * f64::from(c), 40.0 + 20.0 * f64::from(c))) && k == Some(PointKind::Edge), "{p:?}");
        // A middle goes before the edge it lies on.
        assert_eq!(snap(&a, (40.8, 20.6)).1, Some(PointKind::Mid));
        // The grid still counts along the edge.
        a.toggles.insert("snap.to_grid".into());
        (a.page.grid.snap_fixed, a.page.grid.snap_mm) = (true, 5.0);
        let (p, k, _) = snap(&a, (30.4, 20.6));
        assert!(near(p, (30.0, 20.0)) && k == Some(PointKind::Edge), "{p:?} {k:?}");
        // The box around the circle, only with its switch.
        let mut b = app(&[]);
        b.shapes = a.shapes.clone();
        assert_eq!(snap(&b, (139.6, 59.5)).1, None);
        b.toggles.insert("snap.to_alignment_box".into());
        assert!(near(snap(&b, (139.6, 59.5)).0, (140.0, 60.0)));
        let (p, k, _) = snap(&b, (139.5, 50.0));
        assert!(near(p, (140.0, 50.0)) && k == Some(PointKind::BoxSide));
        b.toggles.remove("snap.to_alignment_box");
        b.toggles.insert("snap.to_handles".into());
        let (p, k, _) = snap(&b, (139.6, 40.5));
        assert!(near(p, (140.0, 40.0)) && k == Some(PointKind::Handle));
        assert_eq!(snap(&b, (139.5, 50.0)).1, None);
    }

    #[test]
    fn helper_lines_while_drawing() {
        let mut a = app(&["snap.to_extensions", "ext.linear", "ext.center_axes"]);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (60.0, 50.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (70.0, 60.0), (90.0, 80.0)), false);
        // Nothing without a tool.
        assert_eq!(snap(&a, (65.0, 35.4)).1, None);
        a.set_draw_tool(Some(Kind::Line));
        let (p, k, n) = snap(&a, (65.0, 35.4));
        assert!(near(p, (65.0, 35.0)) && k == Some(PointKind::Extension) && n == 1, "the middle axis: {p:?} {k:?}");
        let (p, _, n) = snap(&a, (66.0, 50.4));
        assert!(near(p, (66.0, 50.0)) && n == 1, "the upper edge goes on: {p:?}");
        // Two of them cross: the axis of the one and of the other.
        let (p, k, n) = snap(&a, (80.4, 34.7));
        assert!(near(p, (80.0, 35.0)) && k == Some(PointKind::Intersection) && n == 2, "{p:?} {k:?} {n}");
        // Far away nothing is offered.
        assert_eq!(snap(&a, (190.0, 35.2)).1, None);
        // The switch in the status bar turns all of it off.
        a.toggles.remove("snap.to_extensions");
        assert_eq!(snap(&a, (65.0, 35.4)).1, None);
    }

    #[test]
    fn every_kind_of_helper_line() {
        let with = |ext: &str, s: Shape, p: (f32, f32)| {
            let mut a = app(&["snap.to_extensions", ext]);
            a.add_shape(s, false);
            a.obj_drag = Some(ObjDrag::Draw { kind: Kind::Line, a: (10.0, 10.0), b: (10.0, 10.0) });
            let on = snap(&a, p);
            a.toggles.remove(ext);
            assert_eq!(snap(&a, p).1, None, "{ext} off");
            on
        };
        let rect = || Shape::from_drag(0, Kind::Rect, (40.0, 40.0), (80.0, 60.0));
        let circle = || Shape::from_drag(0, Kind::Ellipse, (40.0, 0.0), (60.0, 20.0));
        assert!(near(with("ext.endpoint", rect(), (80.5, 60.5)).0, (80.0, 60.0)));
        assert!(near(with("ext.midpoint", rect(), (60.5, 60.5)).0, (60.0, 60.0)));
        assert!(near(with("ext.ellipse_center", circle(), (50.5, 10.5)).0, (50.0, 10.0)));
        assert!(near(with("ext.alignment_box", circle(), (70.0, 20.4)).0, (70.0, 20.0)));
        assert!(near(with("ext.horz_endpoint", rect(), (90.0, 60.4)).0, (90.0, 60.0)));
        assert!(near(with("ext.vert_endpoint", rect(), (80.4, 70.0)).0, (80.0, 70.0)));
        // 30° from where the line begins.
        let (p, k, n) = with("ext.isometric", rect(), (30.0, 21.7));
        assert!((f64::from(p.1 - 10.0) / f64::from(p.0 - 10.0) - 30f64.to_radians().tan()).abs() < 1e-3 && k == Some(PointKind::Extension) && n == 1, "{p:?}");
        // From (10, 10) the line touches the circle of radius 10 around (50, 10) at 90° to the radius.
        let t = with("ext.tangent", circle(), (47.4, 19.5));
        let q = (f64::from(t.0.0), f64::from(t.0.1));
        let (r, v) = ((q.0 - 50.0, q.1 - 10.0), (q.0 - 10.0, q.1 - 10.0));
        assert!((len(r) - 10.0).abs() < 1e-3 && (r.0 * v.0 + r.1 * v.1).abs() < 0.05 && t.1 == Some(PointKind::Tangent), "{t:?}");
    }

    #[test]
    fn angles_from_text() {
        assert_eq!(iso_from_code("30,90,150,210,x,30"), vec![30.0, 90.0, 150.0]);
        assert_eq!(iso_from_code("1,2,3,4,5,6,7,8,9,10,11,12").len(), ISO_MAX);
    }

    /// A circle, a turned box and a triangle with the glue switches `on`.
    fn glue_app(on: &[&str]) -> ShapeApp {
        let mut a = app(on);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (20.0, 20.0), (60.0, 60.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (100.0, 20.0), (140.0, 40.0)), false);
        a.shapes[1].angle = 30.0;
        a.add_shape(Shape::poly(0, &[(100.0, 80.0), (140.0, 80.0), (110.0, 110.0)], true), false);
        a
    }

    fn ends(a: &ShapeApp) -> (P, P) {
        crate::glue::link_ends(&a.shapes[3]).unwrap()
    }

    fn glued(a: &ShapeApp) -> [crate::glue::Glue; 2] {
        let l = a.shapes[3].link.clone().unwrap();
        [l.begin.unwrap(), l.end.unwrap()]
    }

    /// What the program does after each frame.
    fn follow(a: &mut ShapeApp, change: impl Fn(&mut ShapeApp)) {
        let before = crate::glue::seen(&a.shapes);
        change(a);
        crate::glue::resolve(&mut a.shapes, &before);
    }

    #[test]
    fn connector_ends_glue_to_edges_corners_and_handles() {
        let c = std::f64::consts::FRAC_1_SQRT_2;
        let q = (40.0 + 20.0 * c, 40.0 + 20.0 * c);
        // Without the switches: to the shape as a whole, as before.
        let mut a = glue_app(&["glue.to_connection_points"]);
        a.add_connector((q.0 - 0.5, q.1 - 0.5), (110.0, 109.5));
        assert!(glued(&a).iter().all(|g| g.dynamic && g.at.is_none()));
        let mut a = glue_app(&["glue.to_connection_points", "glue.to_geometry", "glue.to_vertices"]);
        a.add_connector((q.0 - 0.5, q.1 - 0.5), (110.4, 109.5));
        let [b, e] = glued(&a);
        assert!(b.at.is_some() && b.edge && e.at.is_some(), "{b:?} {e:?}");
        let near = |p: P, q: P| dist(p, q) < 1e-6;
        assert!(near(ends(&a).0, q) && near(ends(&a).1, (110.0, 110.0)), "{:?}", ends(&a));
        // Moving, turning and sizing take the end along.
        follow(&mut a, |a| a.shapes[0].shift((5.0, -3.0)));
        assert!(near(ends(&a).0, (q.0 + 5.0, q.1 - 3.0)));
        follow(&mut a, |a| a.shapes[0].angle = 45.0);
        assert!(near(ends(&a).0, (45.0, 57.0)), "{:?}", ends(&a));
        follow(&mut a, |a| (a.shapes[0].w, a.shapes[0].h) = (80.0, 80.0));
        assert!(near(ends(&a).0, (45.0, 77.0)), "{:?}", ends(&a));
        // In the middle of the area: still the whole shape; near a connection point: that one.
        let mut a = glue_app(&["glue.to_connection_points", "glue.to_geometry", "glue.to_handles"]);
        a.add_connector((45.0, 45.0), (40.8, 59.5));
        let [b, e] = glued(&a);
        assert!(b.dynamic && !e.dynamic && e.at.is_none(), "{b:?} {e:?}");
        // The corner of the box around the circle: a handle, off the outline.
        let mut a = glue_app(&["glue.to_handles"]);
        a.add_connector((59.5, 59.5), (110.0, 85.0));
        assert!(near(ends(&a).0, (60.0, 60.0)) && !glued(&a)[0].edge);
        // A mirrored shape takes its place along.
        let mut a = glue_app(&["glue.to_geometry"]);
        a.add_connector((108.0, 80.3), (30.0, 40.0));
        a.sel = vec![a.shapes[2].id];
        let before = crate::glue::seen(&a.shapes);
        a.flip_selection(true);
        crate::glue::resolve(&mut a.shapes, &before);
        assert!(near(ends(&a).0, (132.0, 80.0)), "{:?}", ends(&a));
    }

    #[test]
    fn glued_places_go_to_visio_drawio_and_groups() {
        let mut a = glue_app(&["glue.to_connection_points", "glue.to_geometry", "glue.to_vertices"]);
        // On the side of the turned box, and on the slanted side of the triangle.
        let t = a.shapes[1].to_page((8.0, 10.0));
        a.add_connector(t, (125.0, 95.0));
        let was = ends(&a);
        assert!(glued(&a).iter().all(|g| g.at.is_some()));
        for ext in ["vsdx", "drawio"] {
            let p = std::env::temp_dir().join(format!("sp_places_{}.{ext}", std::process::id()));
            let to = p.clone();
            a.file_dialog = Some(Box::new(move |_| Some(to.clone())));
            a.run(if ext == "vsdx" { "file.export_visio" } else { "file.export_drawio" });
            let mut b = ShapeApp::new("x", Lang::De);
            b.open_file(&p);
            let _ = std::fs::remove_file(&p);
            let i = b.shapes.iter().position(|s| s.link.is_some()).unwrap();
            let l = b.shapes[i].link.clone().unwrap();
            assert!(l.begin.is_some() && l.end.is_some(), "{ext}: glued at both ends");
            let now = crate::glue::link_ends(&b.shapes[i]).unwrap();
            assert!(dist(now.0, was.0) < 0.1 && dist(now.1, was.1) < 0.1, "{ext}: {now:?} {was:?}");
            // And it hangs on the box.
            let id = l.begin.unwrap().shape;
            follow(&mut b, |b| b.shapes.iter_mut().filter(|s| s.id == id).for_each(|s| s.shift((0.0, -9.0))));
            let now = crate::glue::link_ends(&b.shapes[i]).unwrap();
            assert!(dist(now.0, (was.0.0, was.0.1 - 9.0)) < 0.1, "{ext}: {now:?}");
        }
        assert!(glued(&a).iter().all(|g| g.at.is_some()), "the drawing itself stays as it is");
        // Saved and opened.
        let j = serde_json::to_string(&a.shapes[3]).unwrap();
        assert_eq!(serde_json::from_str::<Shape>(&j).unwrap(), a.shapes[3]);
        // A group: opened and closed again the end stays where it is.
        let mut g = app(&["glue.to_geometry"]);
        let m = |id: u64, x: f64| Shape { id, ..Shape::from_drag(0, Kind::Rect, (x, 20.0), (x + 20.0, 40.0)) };
        g.add_shape(Shape::group(0, vec![m(901, 20.0), m(902, 50.0)]), false);
        g.add_shape(m(0, 100.0), false);
        g.add_connector((70.3, 33.0), (100.2, 26.0));
        let was = crate::glue::link_ends(&g.shapes[2]).unwrap();
        let id = g.shapes[0].id;
        assert!(g.open_group(id, true));
        let on = |g: &ShapeApp| g.shapes.iter().find_map(|s| s.link.clone()).and_then(|l| l.begin).unwrap();
        assert!(on(&g).shape != id && on(&g).at.is_some());
        assert!(dist(crate::glue::glue_pos(&g.shapes, &on(&g)).unwrap().1, was.0) < 1e-6);
        g.close_group();
        assert!(on(&g).shape == id && dist(crate::glue::glue_pos(&g.shapes, &on(&g)).unwrap().1, was.0) < 1e-6);
    }

    #[test]
    fn ortho_goes_before_edges_and_helper_lines() {
        let mut a = app(&["snap.to_geometry", "draw.ortho"]);
        a.canvas.snap_kind = Some(PointKind::Edge);
        assert_eq!(a.keep_direction((0.0, 0.0), (50.0, 3.0)), (50.0, 0.0));
        a.canvas.snap_kind = Some(PointKind::End);
        assert_eq!(a.keep_direction((0.0, 0.0), (50.0, 3.0)), (50.0, 3.0));
    }

    #[test]
    fn free_angles_are_kept_in_the_settings() {
        let mut a = app(&[]);
        a.iso_angles = vec![20.0, 72.5];
        let mut b = app(&[]);
        b.apply_settings(&a.settings());
        assert_eq!(b.iso_angles, vec![20.0, 72.5]);
    }
}
