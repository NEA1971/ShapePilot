//! Interface overviews (1.22.20): boxes of systems and the lines between them, which carry the
//! number of the interface in a small box at both ends and know the names of the systems they
//! join. A line is an ordinary connector ([`crate::glue`]) in everything else.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::glue::{self, Glue, REF_POINT};
use crate::shapes::{DataField, Kind, P, Shape};
use crate::style::{Rgb, Style, WHITE};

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
/// The field with the number.
pub const NUMBER: &str = "Interface_ID";
/// What that field was called before 1.22.22, German and English.
const NUMBER_OLD: [&str; 2] = ["Schnittstelle", "Interface"];
/// The field that says whether an interface is safety related.
pub const SAFETY: &str = "Safety_related";
/// The field of a system with who is responsible for it.
pub const OWNER: &str = "Owner";
/// The fields of a line with its owner and its contributor.
pub const ROLES: [&str; 2] = ["IFO", "IFC"];
const STATUS: &str = "Identified;Defined;Resolved;Implemented;Closed";
/// The other fields: name, caption (as the columns of an interface register), kind and choices.
const MORE: [(&str, &str, i32, &str); 10] = [
    ("Interface_Name", "Interface Name", 0, ""),
    ("Interface_Category", "Interface Category", 4, "Functional/Logical;Physical;Organizational"),
    ("Interface_Type", "Interface Type", 4, "0;1;2"),
    ("Status", "Status", 4, STATUS),
    (ROLES[0], "IFO", 4, ""),
    (ROLES[1], "IFC", 4, ""),
    (SAFETY, "Safety related", 1, "yes;no"),
    ("EMC_related", "EMC related", 1, "yes;no"),
    ("Document_Code_Number", "Document Code Number", 0, ""),
    ("Version", "Version", 0, ""),
];
/// The colour offered for safety related interfaces.
pub const SAFETY_COLOUR: Rgb = [0xE6, 0x7E, 0x00];

/// The colour a safety related line has been given, and the one it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub was: Option<Rgb>,
    pub is: Rgb,
}

/// Which system's owner is IFO and IFC of a line, so that both follow it (1.22.23).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Owners {
    /// The owners at beginning and end when the line was last looked at.
    pub seen: [String; 2],
    /// For IFO and IFC: the end whose owner it is; none for nobody yet or a name typed in.
    pub end: [Option<bool>; 2],
}

fn field(name: &str, label: &str, value: &str) -> DataField {
    DataField { name: name.into(), label: label.into(), value: value.into(), ..Default::default() }
}

/// The box of a system, 50 × 50 mm.
pub fn system() -> Shape {
    let mut s = Shape::from_drag(0, Kind::Rect, (-25.0, -25.0), (25.0, 25.0));
    s.style.text.size_pt = 14.0;
    s.text = SYSTEM.into();
    s.data = vec![field(SYSTEM, SYSTEM, SYSTEM), field(OWNER, OWNER, "")];
    s.text_field = Some(SYSTEM.into());
    s.iface = Some(Iface::System);
    s.conn = Some(points(s.w, s.h));
    s
}

/// Make connector `s` an interface without a number.
pub fn make_line(s: &mut Shape) {
    s.iface = Some(Iface::Line);
    s.text.clear();
    s.style.text.size_pt = 7.0;
    s.style.text.margin = 0.0;
    s.text_field = Some(NUMBER.into());
    s.data = vec![field(NUMBER, "Interface ID", ""), field(ENDS[0], "System A", ""), field(ENDS[1], "System B", "")];
    s.data.extend(more());
}

fn more() -> impl Iterator<Item = DataField> {
    MORE.iter().map(|(n, l, kind, format)| DataField { kind: *kind, format: (*format).into(), ..field(n, l, "") })
}

/// A line from before 1.22.22 gets the names and fields of now, once. Whether it did.
fn renew(s: &mut Shape) -> bool {
    let Some(old) = s.text_field.clone().filter(|f| NUMBER_OLD.contains(&f.as_str())) else { return false };
    if s.data.iter().any(|d| d.name == NUMBER) {
        return false;
    }
    for d in s.data.iter_mut().filter(|d| d.name == old) {
        d.name = NUMBER.into();
        d.label = "Interface ID".into();
    }
    s.text_field = Some(NUMBER.into());
    for d in more() {
        if !s.data.iter().any(|x| x.name.eq_ignore_ascii_case(&d.name)) {
            s.data.push(d);
        }
    }
    true
}

/// IFO and IFC of line `s` with the owners `now` at its ends: both to choose from; who chooses one
/// gets the other for the other field; names of nobody here stay. Whether anything changed.
fn owners(s: &mut Shape, now: [String; 2]) -> bool {
    let mut any = false;
    // What can be chosen, and the choices of 1.22.22 brought up to date.
    let mut list: Vec<&str> = now.iter().map(String::as_str).filter(|o| !o.is_empty()).collect();
    list.dedup();
    let list = list.join(";");
    for d in &mut s.data {
        if ROLES.contains(&d.name.as_str()) && (d.kind == 4 && d.format != list || d.kind == 0 && d.format.is_empty()) {
            (d.kind, d.format) = (4, list.clone());
            any = true;
        } else if d.name == "Status" && d.kind == 4 && d.format == "Identified" {
            d.format = STATUS.into();
            any = true;
        }
    }
    let was = s.owners.clone().unwrap_or_default();
    let mut end = was.end;
    let at = |o: &[String; 2], e: bool| o[usize::from(e)].clone();
    let have = ROLES.map(|r| value(s, r).trim().to_string());
    let edited: Vec<usize> = (0..2)
        .filter(|i| match end[*i] {
            Some(e) => have[*i] != at(&was.seen, e),
            None => !have[*i].is_empty() && now.contains(&have[*i]),
        })
        .collect();
    // Beginning and end changed places.
    if was.seen[0] != was.seen[1] && now[0] == was.seen[1] && now[1] == was.seen[0] {
        end = end.map(|e| e.map(|e| !e));
    }
    for &i in &edited {
        let other = 1 - i;
        let fits: Vec<bool> = [false, true].into_iter().filter(|e| !have[i].is_empty() && at(&now, *e) == have[i]).collect();
        // The same owner at both ends: not the end the other field has.
        end[i] = fits.iter().copied().find(|e| fits.len() == 1 || end[other].map_or(*e == (i == 1), |o| o != *e));
        if let Some(e) = end[i] && !edited.contains(&other) && (end[other] == Some(e) || end[other].is_none() && have[other].is_empty()) {
            end[other] = Some(!e);
        }
    }
    for (i, r) in ROLES.iter().enumerate() {
        let Some(e) = end[i] else { continue };
        let v = at(&now, e);
        for d in s.data.iter_mut().filter(|d| d.name == *r && d.value != v) {
            d.value = v.clone();
            any = true;
        }
    }
    let new = end.iter().any(Option::is_some).then_some(Owners { seen: now, end });
    if s.owners != new {
        s.owners = new;
        any = true;
    }
    any
}

/// Whether line `s` is safety related.
pub fn is_safety(s: &Shape) -> bool {
    s.iface == Some(Iface::Line) && matches!(value(s, SAFETY).to_lowercase().as_str(), "yes" | "ja" | "true" | "wahr" | "1" | "x")
}

/// Safety related lines in `colour`, or all in their own again. The colour is a real one of the
/// line, so print and other programs have it; what the user gives such a line by hand stays.
/// Whether anything changed.
pub fn colour_safety(shapes: &mut [Shape], colour: Option<Rgb>) -> bool {
    let mut any = false;
    for s in shapes.iter_mut().filter(|s| s.iface == Some(Iface::Line)) {
        let want = colour.filter(|_| is_safety(s));
        match (want, s.marked) {
            (Some(c), None) => {
                s.marked = Some(Mark { was: s.style.line, is: c });
                s.style.line = Some(c);
            }
            (Some(c), Some(m)) if m.is != c => {
                if s.style.line == Some(m.is) {
                    s.style.line = Some(c);
                }
                s.marked = Some(Mark { is: c, ..m });
            }
            (None, Some(m)) => {
                if s.style.line == Some(m.is) {
                    s.style.line = m.was;
                }
                s.marked = None;
            }
            _ => continue,
        }
        any = true;
    }
    any
}

/// The line of the stencil, 40 mm.
pub fn line() -> Shape {
    let mut s = glue::connector(0, (-20.0, 0.0), (20.0, 0.0), glue::Route::Ortho);
    make_line(&mut s);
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
    for s in shapes.iter_mut().filter(|s| s.iface == Some(Iface::Line)) {
        any |= renew(s);
    }
    for s in shapes.iter_mut().filter(|s| s.iface == Some(Iface::System) && !s.data.iter().any(|d| d.name.eq_ignore_ascii_case(OWNER))) {
        let k = s.data.iter().position(|d| d.name == SYSTEM).map_or(s.data.len(), |k| k + 1);
        s.data.insert(k, field(OWNER, OWNER, ""));
        any = true;
    }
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
    let people: BTreeMap<u64, String> = shapes.iter().filter(|s| s.link.is_none()).map(|s| (s.id, value(s, OWNER).trim().to_string())).filter(|n| !n.1.is_empty()).collect();
    for s in shapes.iter_mut().filter(|s| s.iface == Some(Iface::Line)) {
        let Some(l) = &s.link else { continue };
        let of = |m: &BTreeMap<u64, String>, g: &Option<Glue>| g.as_ref().filter(|g| g.line.is_none()).and_then(|g| m.get(&g.shape)).cloned().unwrap_or_default();
        let name = |g: &Option<Glue>| of(&names, g);
        let now = [of(&people, &l.begin), of(&people, &l.end)];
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
        any |= owners(s, now);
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

/// How long two level or upright pieces run on top of (or less than 2 mm beside) each other.
fn together(a: (P, P), b: (P, P)) -> f64 {
    let level = |s: &(P, P)| (s.0.1 - s.1.1).abs() < 1e-6;
    let flat = level(&a);
    if flat != level(&b) {
        return 0.0;
    }
    let turn = |s: (P, P)| if flat { (s.0.1, s.0.0, s.1.0) } else { (s.0.0, s.0.1, s.1.1) };
    let (a, b) = (turn(a), turn(b));
    if (a.0 - b.0).abs() >= 2.0 {
        return 0.0;
    }
    (a.1.max(a.2).min(b.1.max(b.2)) - a.1.min(a.2).max(b.1.min(b.2))).max(0.0)
}

/// Interfaces among `pick` whose middle pieces lie on other interfaces move aside in steps of
/// 5 mm, past the boxes `obs`. A line whose way was set by hand stays. Whether anything changed.
pub fn spread(shapes: &mut [Shape], pick: &dyn Fn(&Shape) -> bool, obs: &[(u64, crate::route::R)]) -> bool {
    let mut any = false;
    let pieces = |p: &[P]| -> Vec<(P, P)> { p.windows(2).map(|w| (w[0], w[1])).collect() };
    let lines: Vec<usize> = (0..shapes.len()).filter(|i| shapes[*i].iface == Some(Iface::Line) && shapes[*i].link.as_ref().is_some_and(|l| l.route == glue::Route::Ortho && l.hop.is_none())).collect();
    // Those that stay are there first.
    let auto = |s: &Shape| pick(s) && s.link.as_ref().is_some_and(|l| l.mid.is_none() && l.points.is_empty());
    let (move_on, stay): (Vec<usize>, Vec<usize>) = lines.into_iter().partition(|i| auto(&shapes[*i]));
    let mut there: Vec<(P, P)> = stay.iter().flat_map(|i| pieces(&shapes[*i].path())).collect();
    for i in move_on {
        let mut path = shapes[i].path();
        let clash = |p: &[P]| -> f64 { pieces(p).iter().map(|a| there.iter().map(|b| together(*a, *b)).sum::<f64>()).sum() };
        let cross = |p: &[P]| pieces(p).iter().map(|a| there.iter().filter(|b| crate::route::crossing(a.0, a.1, b.0, b.1).is_some()).count()).sum::<usize>();
        let mut moved = false;
        for k in 1..path.len().saturating_sub(2) {
            let now = clash(&path);
            if now < 0.1 {
                break;
            }
            let (a, b) = (path[k], path[k + 1]);
            let flat = (a.1 - b.1).abs() < 1e-6;
            let mut best: Option<((bool, usize, i32), Vec<P>)> = None;
            for n in 1..=12 {
                for step in [n, -n] {
                    let d = f64::from(step) * PITCH;
                    let mut p = path.clone();
                    for q in &mut p[k..=k + 1] {
                        if flat { q.1 += d } else { q.0 += d }
                    }
                    // The neighbours keep their direction and leave room for the number.
                    let kept = [(k - 1, k), (k + 1, k + 2)].iter().all(|(u, v)| {
                        let len = |p: &[P]| (p[*v].0 - p[*u].0) + (p[*v].1 - p[*u].1);
                        let least = if *u == 0 || *v + 1 == p.len() { PITCH + 1.0 } else { 0.5 };
                        len(&p) * len(&path) > 0.0 && len(&p).abs() >= least
                    });
                    if !kept || pieces(&p).iter().any(|(u, v)| obs.iter().any(|o| crate::route::cuts(&o.1, *u, *v))) {
                        continue;
                    }
                    let c = clash(&p);
                    if c >= now - 0.1 {
                        continue;
                    }
                    let rank = (c > 0.1, cross(&p), n);
                    if best.as_ref().is_none_or(|b| rank < b.0) {
                        best = Some((rank, p));
                    }
                }
            }
            if let Some((_, p)) = best {
                path = p;
                moved = true;
            }
        }
        if moved {
            glue::set_path(&mut shapes[i], &path);
            any = true;
        }
        there.extend(pieces(&path));
    }
    any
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
    // Not in line with the end of another interface: the two would run on top of each other.
    let there: Vec<(P, P)> = shapes.iter().filter(|s| s.id != me && s.iface == Some(Iface::Line)).flat_map(|s| s.path().windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()).collect();
    let (ra, rb) = (a.bounds(), b.bounds());
    let upright = |r: &crate::route::R, p: P| (p.1 - r.1).abs() < 0.01 || (p.1 - r.3).abs() < 0.01;
    // Nor over a corner another shape stands in: the line would squeeze past it.
    let boxes = crate::route::obstacles(shapes);
    let blocked = |p: P, q: P| {
        let u = upright(&ra, p);
        let corner = if u { (p.0, q.1) } else { (q.0, p.1) };
        u != upright(&rb, q) && boxes.iter().any(|(_, r)| crate::route::cuts(r, p, corner) || crate::route::cuts(r, corner, q))
    };
    let covered = |r: &crate::route::R, p: P, q: P| {
        let end = if upright(r, p) { (p.0, q.1) } else { (q.0, p.1) };
        there.iter().any(|t| together((p, end), *t) > 0.1)
    };
    let mut best: Option<(f64, [(usize, P); 2])> = None;
    for p in free(shapes, a, me) {
        for q in &ends {
            let bend = (p.1.0 - q.1.0).abs().min((p.1.1 - q.1.1).abs());
            let cost = dist(p.1, q.1) + 2.0 * (away(a, p.1, q.1) + away(b, q.1, p.1)) + 2.0 * bend + 0.1 * (dist(p.1, a.pin) + dist(q.1, b.pin)) + if covered(&ra, p.1, q.1) || covered(&rb, q.1, p.1) || blocked(p.1, q.1) { 60.0 } else { 0.0 };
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
        make_line(&mut l);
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

    fn put(v: &mut [Shape], i: usize, name: &str, t: &str) {
        v[i].data.iter_mut().filter(|d| d.name == name).for_each(|d| d.value = t.into());
        follow(v);
        assert!(!follow(v), "comes to rest");
    }
    fn roles(v: &[Shape]) -> (&str, &str) {
        (value(&v[2], "IFO"), value(&v[2], "IFC"))
    }

    #[test]
    fn owner_and_contributor_are_chosen_from_the_two_systems() {
        let mut v = pair();
        put(&mut v, 0, OWNER, "Ada");
        put(&mut v, 1, OWNER, "Bo");
        assert_eq!(roles(&v), ("", ""), "nobody is chosen by itself");
        assert!(v[2].data.iter().filter(|d| ROLES.contains(&d.name.as_str())).all(|d| d.kind == 4 && d.format == "Ada;Bo"));
        put(&mut v, 2, "IFO", "Bo");
        assert_eq!(roles(&v), ("Bo", "Ada"));
        put(&mut v, 2, "IFC", "Bo");
        assert_eq!(roles(&v), ("Ada", "Bo"));
        // Another owner of the system, or none for a while.
        put(&mut v, 0, OWNER, "Cy");
        assert_eq!(roles(&v), ("Cy", "Bo"));
        put(&mut v, 0, OWNER, "");
        assert_eq!(roles(&v), ("", "Bo"));
        put(&mut v, 0, OWNER, "Ada");
        assert_eq!(roles(&v), ("Ada", "Bo"));
        // Somebody else stays, whatever the systems do.
        put(&mut v, 2, "IFC", "Dee");
        put(&mut v, 1, OWNER, "Eve");
        assert_eq!(roles(&v), ("Ada", "Dee"));
        put(&mut v, 2, "IFO", "Eve");
        assert_eq!(roles(&v), ("Eve", "Dee"));
        // Emptied stays empty.
        put(&mut v, 2, "IFC", "");
        assert_eq!(roles(&v), ("Eve", ""));
    }

    #[test]
    fn owner_and_contributor_with_changed_ends_and_one_owner_for_both() {
        let mut v = pair();
        put(&mut v, 0, OWNER, "Ada");
        put(&mut v, 1, OWNER, "Bo");
        put(&mut v, 2, "IFO", "Ada");
        if let Some(l) = v[2].link.as_mut() {
            std::mem::swap(&mut l.begin, &mut l.end);
        }
        follow(&mut v);
        assert_eq!((roles(&v), value(&v[2], ENDS[0])), (("Ada", "Bo"), "PIDS"));
        put(&mut v, 0, OWNER, "Cy");
        assert_eq!(roles(&v), ("Cy", "Bo"));
        // One for both, then two again.
        put(&mut v, 0, OWNER, "Bo");
        assert_eq!(roles(&v), ("Bo", "Bo"));
        put(&mut v, 1, OWNER, "Ada");
        assert_eq!(roles(&v), ("Bo", "Ada"));
        // Both at once, as from a table.
        v[2].data.iter_mut().filter(|d| d.name == "IFO").for_each(|d| d.value = "Ada".into());
        put(&mut v, 2, "IFC", "Dee");
        assert_eq!(roles(&v), ("Ada", "Dee"));
    }

    #[test]
    fn lines_and_boxes_of_1_22_22_get_owner_and_the_states() {
        let mut v = pair();
        v[0].data.truncate(1);
        for d in &mut v[2].data {
            match d.name.as_str() {
                "IFO" => (d.kind, d.value) = (0, "Xi".into()),
                "IFC" => d.kind = 0,
                "Status" => (d.format, d.value) = ("Identified".into(), "Identified".into()),
                _ => {}
            }
        }
        assert!(follow(&mut v) && !follow(&mut v));
        assert_eq!(v[0].data[1].name, OWNER);
        assert_eq!((roles(&v), value(&v[2], "Status")), (("Xi", ""), "Identified"));
        assert!(v[2].data.iter().any(|d| d.name == "Status" && d.format == STATUS));
        assert!(v[2].data.iter().any(|d| d.name == "IFO" && d.kind == 4));
    }

    #[test]
    fn safety_related_lines_take_the_colour_and_give_it_back() {
        let mut v = pair();
        follow(&mut v);
        let own = v[2].style.line;
        let set = |v: &mut Vec<Shape>, t: &str| v[2].data.iter_mut().filter(|d| d.name == SAFETY).for_each(|d| d.value = t.into());
        assert!(!colour_safety(&mut v, Some([1, 2, 3])));
        set(&mut v, "yes");
        assert!(colour_safety(&mut v, Some([1, 2, 3])) && !colour_safety(&mut v, Some([1, 2, 3])));
        assert!(v[2].style.line == Some([1, 2, 3]) && tags(&v[2])[0].style.line == Some([1, 2, 3]));
        assert!(colour_safety(&mut v, Some([4, 5, 6])) && v[2].style.line == Some([4, 5, 6]));
        set(&mut v, "no");
        assert!(colour_safety(&mut v, Some([4, 5, 6])) && v[2].style.line == own && v[2].marked.is_none());
        // Coloured by hand meanwhile: that stays.
        set(&mut v, "Yes");
        colour_safety(&mut v, Some([4, 5, 6]));
        v[2].style.line = Some([9, 9, 9]);
        assert!(!colour_safety(&mut v, Some([4, 5, 6])));
        assert!(colour_safety(&mut v, None) && v[2].style.line == Some([9, 9, 9]));
    }

    #[test]
    fn an_older_line_gets_the_fields_of_now_and_keeps_its_number() {
        let mut v = pair();
        v[2].text = "801".into();
        v[2].text_field = Some("Schnittstelle".into());
        v[2].data = vec![field("Schnittstelle", "Schnittstelle", "801"), field("System_A", "System A", ""), field("Status", "Status", "mine")];
        assert!(follow(&mut v) && !follow(&mut v));
        assert_eq!((value(&v[2], NUMBER), value(&v[2], "Status"), value(&v[2], "System_B"), v[2].data.len()), ("801", "mine", "PIDS", 13));
        // A field taken away later stays away.
        v[2].data.retain(|d| d.name != "IFO");
        assert!(!follow(&mut v) && v[2].data.len() == 12);
    }

    #[test]
    fn middle_pieces_on_top_of_each_other_move_aside() {
        let line = |id: u64, p: &[P]| {
            let mut l = glue::connector(id, p[0], p[p.len() - 1], glue::Route::Ortho);
            make_line(&mut l);
            glue::set_path(&mut l, p);
            l
        };
        // As between four systems, two pairs across.
        let mut v = vec![line(1, &[(70.0, 135.0), (70.0, 110.0), (160.0, 110.0), (160.0, 85.0)]), line(2, &[(65.0, 85.0), (65.0, 110.0), (165.0, 110.0), (165.0, 135.0)]), line(3, &[(60.0, 85.0), (60.0, 110.0), (170.0, 110.0), (170.0, 135.0)])];
        assert!(spread(&mut v, &|_| true, &[]));
        let all: Vec<Vec<P>> = v.iter().map(Shape::path).collect();
        for i in 0..3 {
            assert_eq!(all[i].len(), 4);
            for j in 0..i {
                let c: f64 = all[i].windows(2).map(|a| all[j].windows(2).map(|b| together((a[0], a[1]), (b[0], b[1]))).sum::<f64>()).sum();
                assert!(c < 0.1, "{:?} {:?}", all[i], all[j]);
            }
        }
        assert_eq!(all[0][0], (70.0, 135.0), "the ends stay");
        assert!(!spread(&mut v, &|_| true, &[]), "comes to rest");
        // Set by hand: stays.
        let mut w = vec![line(1, &all[0]), line(2, &all[0])];
        for l in w.iter_mut().filter_map(|s| s.link.as_mut()) {
            l.mid = Some(110.0);
        }
        assert!(!spread(&mut w, &|_| true, &[]));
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
