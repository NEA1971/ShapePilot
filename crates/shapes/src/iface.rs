//! Interface overviews (1.22.20): boxes of systems and the lines between them, which carry the
//! number of the interface in a small box at both ends and know the names of the systems they
//! join. A line is an ordinary connector ([`crate::glue`]) in everything else.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::glue::{self, Glue, REF_POINT};
use crate::shapes::{DataField, Kind, P, Shape};
use crate::style::{Style, WHITE};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Iface {
    /// A box standing for a system; connection points all round it.
    System,
    /// A connector standing for an interface.
    Line,
}

/// Distance of the connection points and height of a number's box, mm.
pub const PITCH: f64 = 5.0;
/// The field with the name of a system.
pub const SYSTEM: &str = "System";
/// The fields of a line with the systems at its beginning and end.
pub const ENDS: [&str; 2] = ["System_A", "System_B"];
const NUMBER: [&str; 2] = ["Schnittstelle", "Interface"];

fn field(name: &str, label: &str, value: &str) -> DataField {
    DataField { name: name.into(), label: label.into(), value: value.into(), ..Default::default() }
}

/// The box of a system, 50 × 50 mm.
pub fn system() -> Shape {
    let mut s = Shape::from_drag(0, Kind::Rect, (-25.0, -25.0), (25.0, 25.0));
    s.style.text.size_pt = 14.0;
    s.text = SYSTEM.into();
    s.data = vec![field(SYSTEM, SYSTEM, SYSTEM)];
    s.text_field = Some(SYSTEM.into());
    s.iface = Some(Iface::System);
    s.conn = Some(points(s.w, s.h));
    s
}

/// Make connector `s` an interface without a number.
pub fn make_line(s: &mut Shape, english: bool) {
    let name = NUMBER[usize::from(english)];
    s.iface = Some(Iface::Line);
    s.text.clear();
    s.style.text.size_pt = 7.0;
    s.style.text.margin = 0.0;
    s.text_field = Some(name.into());
    s.data = vec![field(name, name, ""), field(ENDS[0], "System A", ""), field(ENDS[1], "System B", "")];
}

/// The line of the stencil, 40 mm.
pub fn line(english: bool) -> Shape {
    let mut s = glue::connector(0, (-20.0, 0.0), (20.0, 0.0), glue::Route::Ortho);
    make_line(&mut s, english);
    s
}

/// Points every 5 mm round a box, counted from the middle of each side, half a step off the
/// corners; as parts of the box.
fn points(w: f64, h: f64) -> Vec<P> {
    let side = |len: f64| -> Vec<f64> {
        let n = ((len / 2.0 - PITCH / 2.0 + 1e-6) / PITCH).floor().clamp(0.0, 500.0) as i32;
        (-n..=n).map(|k| f64::from(k) * PITCH / len.max(1e-9)).collect()
    };
    let (across, up) = (side(w), side(h));
    let mut v: Vec<P> = across.iter().map(|x| (*x, 0.5)).collect();
    v.extend(up.iter().rev().map(|y| (0.5, *y)));
    v.extend(across.iter().rev().map(|x| (*x, -0.5)));
    v.extend(up.iter().map(|y| (-0.5, *y)));
    v
}

/// The boxes with the number at the ends of line `s`; none for anything else.
pub fn tags(s: &Shape) -> Vec<Shape> {
    if s.iface != Some(Iface::Line) || s.link.is_none() {
        return Vec::new();
    }
    let path = s.path();
    let size = s.style.text.size_mm();
    let text = s.text.lines().next().unwrap_or_default().trim();
    let w = PITCH.max(text.chars().count() as f64 * size * 0.58 + 1.4);
    let h = PITCH.max(size * 1.4);
    let one = |from: P, mut way: Box<dyn Iterator<Item = P> + '_>| -> Option<Shape> {
        let to = way.find(|q| (q.0 - from.0).hypot(q.1 - from.1) > 1e-6)?;
        let l = (to.0 - from.0).hypot(to.1 - from.1);
        let d = ((to.0 - from.0) / l, (to.1 - from.1) / l);
        // Outside the system, touching it.
        let out = d.0.abs() * w / 2.0 + d.1.abs() * h / 2.0;
        let c = (from.0 + d.0 * out, from.1 + d.1 * out);
        let mut b = Shape::from_drag(0, Kind::Rect, (c.0 - w / 2.0, c.1 - h / 2.0), (c.0 + w / 2.0, c.1 + h / 2.0));
        b.style = Style { fill: Some(s.style.fill.unwrap_or(WHITE)), line: s.style.line, line_w: s.style.line_w, text: s.style.text.clone(), ..Style::default() };
        b.style.text.margin = 0.0;
        b.style.text.wrap = false;
        b.text = text.into();
        b.conn = Some(Vec::new());
        b.layers = s.layers.clone();
        Some(b)
    };
    let (Some(a), Some(b)) = (path.first(), path.last()) else { return Vec::new() };
    [one(*a, Box::new(path.iter().copied())), one(*b, Box::new(path.iter().rev().copied()))].into_iter().flatten().collect()
}

/// Line `s` without the number in its middle, as it is drawn under its boxes.
pub fn bare(s: &Shape) -> Shape {
    let mut c = s.clone();
    c.iface = None;
    c.text.clear();
    c.text_field = None;
    c.rich = Default::default();
    c
}

/// For other programs: each line as a connector and two boxes.
pub fn flat(shapes: Vec<Shape>) -> Vec<Shape> {
    if !shapes.iter().any(|s| s.iface == Some(Iface::Line)) {
        return shapes;
    }
    let mut next = shapes.iter().map(Shape::max_id).max().unwrap_or(0) + 1;
    let mut out = Vec::with_capacity(shapes.len());
    for s in shapes {
        let boxes = tags(&s);
        out.push(if boxes.is_empty() { s } else { bare(&s) });
        for mut b in boxes {
            b.id = next;
            next += 1;
            out.push(b);
        }
    }
    out
}

fn value<'a>(s: &'a Shape, name: &str) -> &'a str {
    s.data.iter().find(|d| d.name.trim().eq_ignore_ascii_case(name)).map_or("", |d| d.value.trim())
}

/// After each frame: the connection points of the systems fit their size (what is glued stays at
/// the nearest one), and the lines know the systems at their ends. Whether anything changed.
pub fn follow(shapes: &mut [Shape]) -> bool {
    if !shapes.iter().any(|s| s.iface.is_some()) {
        return false;
    }
    let mut any = false;
    let near = |a: &[P], b: &[P]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    let changed: Vec<(usize, Vec<P>)> = shapes
        .iter()
        .enumerate()
        .filter(|(_, s)| s.iface == Some(Iface::System) && s.kind != Kind::Group)
        .map(|(i, s)| (i, points(s.w, s.h)))
        .filter(|(i, p)| !shapes[*i].conn.as_ref().is_some_and(|c| near(c, p)))
        .collect();
    for (i, new) in changed {
        let Some(s) = shapes.get_mut(i) else { continue };
        let old = s.conn_local();
        let (id, w, h) = (s.id, s.w, s.h);
        s.conn = Some(new.clone());
        let to = |k: usize| -> Option<usize> {
            let o = old.get(k)?;
            let d = |p: &P| ((p.0 - o.0) * w).hypot((p.1 - o.1) * h);
            (0..new.len()).min_by(|a, b| d(&new[*a]).total_cmp(&d(&new[*b])))
        };
        for l in shapes.iter_mut().filter_map(|s| s.link.as_mut()) {
            for g in [&mut l.begin, &mut l.end].into_iter().flatten() {
                if g.shape == id && g.line.is_none() && g.on.is_none() && g.at.is_none() && g.point != REF_POINT && let Some(n) = to(g.point) {
                    g.point = n;
                }
            }
        }
        any = true;
    }
    let names: BTreeMap<u64, String> = shapes.iter().filter(|s| s.link.is_none()).map(|s| (s.id, value(s, SYSTEM).to_string())).filter(|n| !n.1.is_empty()).collect();
    for s in shapes.iter_mut().filter(|s| s.iface == Some(Iface::Line)) {
        let Some(l) = &s.link else { continue };
        let name = |g: &Option<Glue>| g.as_ref().filter(|g| g.line.is_none()).and_then(|g| names.get(&g.shape)).cloned().unwrap_or_default();
        for (f, v) in ENDS.iter().zip([name(&l.begin), name(&l.end)]) {
            match s.data.iter_mut().find(|d| d.name == *f) {
                Some(d) if d.value == v => {}
                Some(d) => {
                    d.value = v;
                    any = true;
                }
                None => {
                    s.data.push(field(f, &f.replace('_', " "), &v));
                    any = true;
                }
            }
        }
    }
    any
}

/// Numbers used for more than one pair of systems, with the pairs. A line with a loose end or
/// without a number does not count.
pub fn doubles<'a>(shapes: impl Iterator<Item = &'a Shape>) -> BTreeMap<String, BTreeSet<(String, String)>> {
    let mut m: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    for s in shapes.filter(|s| s.iface == Some(Iface::Line)) {
        let (n, a, b) = (s.text.trim(), value(s, ENDS[0]), value(s, ENDS[1]));
        if !n.is_empty() && !a.is_empty() && !b.is_empty() {
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            m.entry(n.into()).or_default().insert((a.into(), b.into()));
        }
    }
    m.retain(|_, p| p.len() > 1);
    m
}

/// The connection points of system `s` that no other line than `me` uses.
fn free(shapes: &[Shape], s: &Shape, me: u64) -> Vec<(usize, P)> {
    let used: BTreeSet<usize> = shapes
        .iter()
        .filter(|x| x.id != me)
        .filter_map(|x| x.link.as_ref())
        .flat_map(|l| [&l.begin, &l.end])
        .flatten()
        .filter(|g| g.shape == s.id && g.line.is_none() && g.on.is_none() && g.at.is_none())
        .map(|g| g.point)
        .collect();
    s.conn_points().into_iter().enumerate().filter(|(i, _)| !used.contains(i)).collect()
}

/// How badly a line leaves `s` at `p` for `to`: 0 when that side faces there.
fn away(s: &Shape, p: P, to: P) -> f64 {
    glue::exit_dir(s, p).map_or(0.0, |e| (e.0 * (to.0 - p.0) + e.1 * (to.1 - p.1)).min(0.0).abs())
}

/// The free connection point of system `s` nearest `toward`.
pub fn free_point(shapes: &[Shape], s: &Shape, toward: P, me: u64) -> Option<(usize, P)> {
    let d = |p: P| (toward.0 - p.0).hypot(toward.1 - p.1) + 2.0 * away(s, p, toward);
    free(shapes, s, me).into_iter().min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
}

/// Free connection points of two systems for a line that is short, straight if it can be, and
/// near the middles.
pub fn free_pair(shapes: &[Shape], a: &Shape, b: &Shape, me: u64) -> Option<[(usize, P); 2]> {
    let dist = |p: P, q: P| (p.0 - q.0).hypot(p.1 - q.1);
    let ends = free(shapes, b, me);
    let mut best: Option<(f64, [(usize, P); 2])> = None;
    for p in free(shapes, a, me) {
        for q in &ends {
            let bend = (p.1.0 - q.1.0).abs().min((p.1.1 - q.1.1).abs());
            let cost = dist(p.1, q.1) + 2.0 * (away(a, p.1, q.1) + away(b, q.1, p.1)) + 2.0 * bend + 0.1 * (dist(p.1, a.pin) + dist(q.1, b.pin));
            if best.as_ref().is_none_or(|x| cost < x.0 - 1e-9) {
                best = Some((cost, [p, *q]));
            }
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> Vec<Shape> {
        let mut a = system();
        (a.id, a.text) = (1, "SCADA".into());
        a.data[0].value = "SCADA".into();
        let mut b = system();
        (b.id, b.text) = (2, "PIDS".into());
        b.data[0].value = "PIDS".into();
        b.shift((150.0, 0.0));
        let right = a.conn_points().iter().position(|p| (p.0 - 25.0).abs() < 1e-9 && p.1.abs() < 1e-9).unwrap_or(0);
        let left = b.conn_points().iter().position(|p| (p.0 - 125.0).abs() < 1e-9 && p.1.abs() < 1e-9).unwrap_or(0);
        let mut l = glue::connector(3, (25.0, 0.0), (125.0, 0.0), glue::Route::Ortho);
        make_line(&mut l, false);
        if let Some(k) = l.link.as_mut() {
            k.begin = Some(Glue::point(1, right));
            k.end = Some(Glue::point(2, left));
        }
        vec![a, b, l]
    }

    #[test]
    fn a_line_shows_its_number_at_both_ends_and_knows_its_systems() {
        let mut v = pair();
        assert!(follow(&mut v));
        assert_eq!((value(&v[2], "System_A"), value(&v[2], "System_B")), ("SCADA", "PIDS"));
        assert!(!follow(&mut v));
        v[2].text = "801".into();
        let t = tags(&v[2]);
        assert_eq!(t.len(), 2);
        assert!((t[0].pin.0 - 25.0 - t[0].w / 2.0).abs() < 1e-9 && (t[1].pin.0 - 125.0 + t[1].w / 2.0).abs() < 1e-9 && t.iter().all(|b| b.text == "801" && (b.h - 5.0).abs() < 1e-9));
        v[2].text = "IF-0801-A".into();
        assert!(tags(&v[2])[0].w > 10.0, "wider for a long number");
        assert!(v[2].hit(tags(&v[2])[0].pin, 0.1) && (v[2].bounds().3 - 2.5).abs() < 1e-6);
        // Renamed; then let go at one end.
        v[1].data[0].value = "PABX".into();
        follow(&mut v);
        assert_eq!(value(&v[2], "System_B"), "PABX");
        if let Some(l) = v[2].link.as_mut() {
            l.end = None;
        }
        follow(&mut v);
        assert_eq!(value(&v[2], "System_B"), "");
        let f = flat(v);
        assert_eq!(f.len(), 5);
        assert!(f[2].text.is_empty() && f[3].id != f[4].id && f[3].id > 3);
    }

    #[test]
    fn points_are_every_five_millimetres_and_glue_stays_when_the_box_grows() {
        let mut v = pair();
        assert_eq!(v[0].conn_points().len(), 4 * 9);
        let before = glue::seen(&v);
        v[0].w = 80.0;
        v[0].h = 90.0;
        follow(&mut v);
        glue::resolve(&mut v, &before);
        assert_eq!(v[0].conn_points().len(), 2 * 15 + 2 * 17);
        let a = glue::link_ends(&v[2]).unwrap_or_default().0;
        assert!((a.0 - 40.0).abs() < 1e-6 && a.1.abs() < 1e-6, "still in the middle of the side: {a:?}");
        let s = v[0].clone();
        let (k, p) = free_point(&v, &s, (125.0, 0.0), 99).unwrap_or_default();
        assert!((p.0 - 40.0).abs() < 1e-9 && (p.1.abs() - 5.0).abs() < 1e-9, "the next free one: {k} {p:?}");
    }

    #[test]
    fn a_number_belongs_to_one_pair_of_systems() {
        let mut v = pair();
        follow(&mut v);
        v[2].text = "801".into();
        let mut same = v[2].clone();
        same.data[1].value = "PIDS".into();
        same.data[2].value = "SCADA".into();
        let mut other = v[2].clone();
        other.data[2].value = "CBTC".into();
        let mut loose = v[2].clone();
        loose.data[2].value.clear();
        assert!(doubles([&v[2], &same, &loose].into_iter()).is_empty(), "the same pair, a loose end");
        let d = doubles([&v[2], &same, &other].into_iter());
        assert_eq!(d.get("801").map(BTreeSet::len), Some(2));
    }
}
