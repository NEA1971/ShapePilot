//! Floor plans (1.22.19): walls, openings that sit in them, stairs, and objects in their real
//! size. A wall is a group whose members are its pieces between the openings sitting in it;
//! openings and stairs draw themselves from their size. [`follow`] keeps all of that together
//! after each frame. On the page everything is as large as the scale says when it is placed
//! ([`at_scale`]); a later change of the page's scale leaves what is drawn as it is.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::form::{Grip, even};
use crate::shapes::{Kind, P, Shape, norm_angle};
use crate::style::{BLACK, Rgb, Style, WHITE};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Wall,
    Window,
    Door,
    DoubleDoor,
    SlidingDoor,
    Stairs,
    /// Anything that only has its real size (furniture, sanitary objects, columns, lifts).
    Object,
}

impl What {
    /// Sits in a wall.
    pub fn opening(self) -> bool {
        matches!(self, What::Window | What::Door | What::DoubleDoor | What::SlidingDoor)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub what: What,
    /// The scale it was drawn for: 100 for 1:100.
    pub scale: f64,
    /// Hinge at the other end (stairs: up the other way).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub right: bool,
    /// Opens to the other side.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub out: bool,
    /// An opening: the wall it sits in and how far from the wall's beginning its middle is, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sits: Option<(u64, f64)>,
}

impl Plan {
    pub fn sanitize(&mut self) {
        self.scale = if self.scale.is_finite() { self.scale.clamp(1e-3, 1e6) } else { 100.0 };
        if let Some((_, d)) = &mut self.sits
            && !d.is_finite()
        {
            *d = 0.0;
        }
    }
}

/// The scale the stencil is drawn in, and what is taken on a page without a scale for buildings.
pub const SCALE: f64 = 100.0;
/// Going of a step, real mm.
const STEP: f64 = 270.0;
/// How far beside a wall an opening is still taken in, mm on paper.
const NEAR: f64 = 1.5;

/// The scale for buildings on a page with `scale` (100 for 1:100).
pub fn scale_for(scale: f64) -> f64 {
    if scale >= 10.0 && scale.is_finite() { scale } else { SCALE }
}

/// Bring a shape of the stencil to the size it has in scale 1:`scale`.
pub fn at_scale(s: &mut Shape, scale: f64) {
    let Some(p) = s.plan.as_mut() else { return };
    let new = scale_for(scale);
    let k = p.scale / new;
    p.scale = new;
    s.w *= k;
    s.h *= k;
    s.base_size = Some((s.w, s.h));
    tidy_one(s, &[], (0.0, 0.0));
}

fn look(fill: Option<Rgb>, line: Option<Rgb>, line_w: f64) -> Style {
    Style { fill, line, line_w, ..Style::default() }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64, st: &Style) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Rect, (x0, y0), (x1, y1));
    s.style = st.clone();
    s
}

fn path(pts: &[P], closed: bool, st: &Style) -> Shape {
    let pts: Vec<P> = pts.iter().map(|p| even(*p)).collect();
    let mut s = Shape::poly(0, &pts, closed);
    s.style = if closed { st.clone() } else { Style { fill: None, ..st.clone() } };
    s
}

fn line(a: P, b: P, st: &Style) -> Shape {
    let mut s = Shape::line(0, a, b);
    s.style = Style { fill: None, ..st.clone() };
    s
}

fn oval(c: P, rx: f64, ry: f64, st: &Style) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Ellipse, (c.0 - rx, c.1 - ry), (c.0 + rx, c.1 + ry));
    s.style = st.clone();
    s
}

/// A quarter circle around `c` from direction `a` to direction `b` (unit vectors), radius `r`.
fn quarter(c: P, a: P, b: P, r: f64, st: &Style) -> Shape {
    let pts: Vec<P> = (0..=16)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 * f64::from(i) / 16.0;
            (c.0 + r * (a.0 * t.cos() + b.0 * t.sin()), c.1 + r * (a.1 * t.cos() + b.1 * t.sin()))
        })
        .collect();
    path(&pts, false, st)
}

/// The members of an opening or stairs; the first one has the look of all.
fn members(p: &Plan, (w, h): P, st: &Style) -> Vec<Shape> {
    let (x, y) = (w / 2.0, h / 2.0);
    let sx = if p.right { 1.0 } else { -1.0 };
    let sy = if p.out { -1.0 } else { 1.0 };
    // Thickness of a door leaf: 40 mm, but to be seen.
    let leaf = (40.0 / p.scale).clamp(0.35, (w * 0.2).max(0.35));
    let jambs = |v: &mut Vec<Shape>| {
        for s in [-1.0, 1.0] {
            v.push(line((s * x, -y), (s * x, y), st));
        }
    };
    let mut v = Vec::new();
    match p.what {
        What::Window => {
            v.push(rect(-x, -y, x, y, st));
            v.push(line((-x, -h * 0.1), (x, -h * 0.1), st));
            v.push(line((-x, h * 0.1), (x, h * 0.1), st));
        }
        What::Door => {
            let (a, b) = (sx * x, sx * (x - leaf));
            v.push(rect(a.min(b), (sy * y).min(sy * (y + w)), a.max(b), (sy * y).max(sy * (y + w)), st));
            v.push(quarter((sx * x, sy * y), (0.0, sy), (-sx, 0.0), w, st));
            jambs(&mut v);
        }
        What::DoubleDoor => {
            for s in [-1.0, 1.0] {
                let (a, b) = (s * x, s * (x - leaf));
                v.push(rect(a.min(b), (sy * y).min(sy * (y + x)), a.max(b), (sy * y).max(sy * (y + x)), st));
            }
            for s in [-1.0, 1.0] {
                v.push(quarter((s * x, sy * y), (0.0, sy), (-s, 0.0), x, st));
            }
            jambs(&mut v);
        }
        What::SlidingDoor => {
            // The leaf in front of the wall, half open.
            let (a, b) = (sx * w, 0.0f64);
            let (c, d) = (sy * (y + leaf * 0.5), sy * (y + leaf * 1.5));
            v.push(rect(a.min(b), c.min(d), a.max(b), c.max(d), st));
            let m = sy * (y + leaf * 1.5 + 0.8);
            v.push(line((sx * w * 0.75, m), (sx * w * 0.2, m), st));
            let tip = sx * w * 0.2;
            v.push(path(&[(tip + sx * 0.7, m + 0.4), (tip, m), (tip + sx * 0.7, m - 0.4)], false, st));
            jambs(&mut v);
        }
        What::Stairs => {
            v.push(rect(-x, -y, x, y, st));
            let n = (w * p.scale / STEP).round().clamp(1.0, 200.0) as u32;
            for i in 1..n {
                let at = -x + w * f64::from(i) / f64::from(n);
                v.push(line((at, -y), (at, y), st));
            }
            // The way up.
            let (a, b) = (-sx * (x - w * 0.5 / f64::from(n)), sx * (x - w * 0.25 / f64::from(n)));
            let k = (h * 0.12).min(1.6);
            v.push(line((a, 0.0), (b, 0.0), st));
            v.push(path(&[(b - sx * k * 1.5, k), (b, 0.0), (b - sx * k * 1.5, -k)], false, st));
            v.push(oval((a, 0.0), k * 0.4, k * 0.4, st));
        }
        What::Wall | What::Object => {}
    }
    v
}

/// The pieces of a wall `w` × `h` between the gaps (from its beginning, mm), its ends longer by
/// `more` where it meets another wall.
fn pieces((w, h): P, gaps: &[P], more: P, st: &Style) -> Vec<Shape> {
    let mut gaps: Vec<P> = gaps.to_vec();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut v = Vec::new();
    let mut from = -more.0;
    let mut piece = |a: f64, b: f64| {
        if b - a > 1e-6 {
            v.push(rect(a - w / 2.0, -h / 2.0, b - w / 2.0, h / 2.0, st));
        }
    };
    for g in gaps {
        piece(from, g.0);
        from = from.max(g.1);
    }
    piece(from, w + more.1);
    if v.is_empty() {
        // Nothing but opening: a hair keeps the look of the wall.
        v.push(rect(-w / 2.0, -h / 2.0, 1e-3 - w / 2.0, h / 2.0, st));
    }
    v
}

/// Draw one shape of a plan anew where needed; whether anything changed.
fn tidy_one(s: &mut Shape, gaps: &[P], more: P) -> bool {
    let Some(p) = s.plan.clone().filter(|p| p.what != What::Object) else { return false };
    if s.kind != Kind::Group || s.w < 1e-3 || s.h < 1e-3 {
        return false;
    }
    let st = s.children.first().map_or_else(|| look(Some(WHITE), Some(BLACK), 0.18), |c| c.style.clone());
    let mut new = if p.what == What::Wall { pieces((s.w, s.h), gaps, more, &st) } else { members(&p, (s.w, s.h), &st) };
    for m in &mut new {
        m.conn = Some(Vec::new());
    }
    if s.base == (s.w, s.h) && crate::card::same(&s.children, &new) {
        return false;
    }
    for (n, o) in new.iter_mut().zip(&s.children) {
        n.id = o.id;
    }
    s.children = new;
    s.base = (s.w, s.h);
    true
}

fn made(what: What, w: f64, h: f64, st: Style) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Group, (-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0));
    s.style = look(None, None, 0.0);
    s.children = vec![rect(-1.0, -1.0, 1.0, 1.0, &st)];
    s.plan = Some(Plan { what, scale: SCALE, right: false, out: false, sits: None });
    s.behavior.group_select = crate::sheet::GroupSelect::GroupOnly;
    // Walls meet with the middles of their ends; the others keep to themselves.
    s.conn = Some(if what == What::Wall { vec![(-0.5, 0.0), (0.5, 0.0)] } else { Vec::new() });
    tidy_one(&mut s, &[], (0.0, 0.0));
    s
}

pub(crate) fn object(parts: Vec<Shape>) -> Shape {
    let mut s = Shape::group(0, parts);
    for c in &mut s.children {
        c.conn = Some(Vec::new());
    }
    s.conn = Some(vec![(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)]);
    s.plan = Some(Plan { what: What::Object, scale: SCALE, right: false, out: false, sits: None });
    s.behavior.group_select = crate::sheet::GroupSelect::GroupOnly;
    s
}

/// The stencil in scale 1:100 (1 mm is 100 mm): (id, name, shape).
pub fn stencil(english: bool) -> Vec<(&'static str, &'static str, Shape)> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let ink = look(Some(WHITE), Some(BLACK), 0.18);
    let dark = look(Some([64, 64, 64]), None, 0.18);
    let mid = look(Some([140, 140, 140]), None, 0.18);
    let grey = look(Some([232, 232, 232]), Some(BLACK), 0.18);
    let round = |mut s: Shape, r: f64| {
        s.style.radius = r;
        s
    };
    // The bowl of a urinal: straight at the wall, round in front.
    let bowl = |rx: f64, ry: f64, top: f64| {
        let mut p = vec![(rx, top), (-rx, top)];
        p.extend((0..=24).map(|i| {
            let a = (180.0 + 180.0 * f64::from(i) / 24.0).to_radians();
            (rx * a.cos(), ry * a.sin())
        }));
        path(&p, true, &ink)
    };
    vec![
        ("wall_outer", t("Wand außen", "Outer wall"), made(What::Wall, 50.0, 3.65, dark.clone())),
        ("wall_inner", t("Wand innen", "Inner wall"), made(What::Wall, 40.0, 1.15, mid)),
        ("window", t("Fenster", "Window"), made(What::Window, 12.0, 3.65, ink.clone())),
        ("door", t("Tür", "Door"), made(What::Door, 10.0, 1.15, ink.clone())),
        ("door_double", t("Doppeltür", "Double door"), made(What::DoubleDoor, 18.0, 1.15, ink.clone())),
        ("door_sliding", t("Schiebetür", "Sliding door"), made(What::SlidingDoor, 10.0, 1.15, ink.clone())),
        ("stairs", t("Treppe", "Stairs"), made(What::Stairs, 32.4, 10.0, ink.clone())),
        ("lift", t("Aufzug", "Lift"), object(vec![rect(-9.0, -10.0, 9.0, 10.0, &grey), rect(-7.5, -8.0, 7.5, 8.5, &ink), line((-7.5, -8.0), (7.5, 8.5), &ink), line((-7.5, 8.5), (7.5, -8.0), &ink), rect(-4.5, -10.0, 4.5, -9.2, &ink)])),
        ("column", t("Stütze", "Column"), object(vec![rect(-1.5, -1.5, 1.5, 1.5, &dark)])),
        ("column_round", t("Stütze rund", "Round column"), object(vec![oval((0.0, 0.0), 1.5, 1.5, &dark)])),
        ("toilet", t("Toilette", "Toilet"), object(vec![round(rect(-2.0, 1.8, 2.0, 3.5, &ink), 0.3), oval((0.0, -0.85), 1.8, 2.65, &ink), oval((0.0, -1.0), 1.25, 1.9, &ink)])),
        ("urinal", t("Urinal", "Urinal"), object(vec![bowl(1.75, 2.0, 1.5), oval((0.0, -0.3), 1.1, 1.1, &ink)])),
        ("basin", t("Waschbecken", "Washbasin"), object(vec![round(rect(-3.0, -2.25, 3.0, 2.25, &ink), 0.6), oval((0.0, -0.3), 2.3, 1.5, &ink), oval((0.0, 1.7), 0.25, 0.25, &ink)])),
        ("shower", t("Dusche", "Shower"), object(vec![rect(-4.5, -4.5, 4.5, 4.5, &ink), line((-4.5, -4.5), (4.5, 4.5), &ink), line((-4.5, 4.5), (4.5, -4.5), &ink), oval((0.0, 0.0), 0.5, 0.5, &ink)])),
        ("table", t("Tisch", "Table"), object(vec![rect(-8.0, -4.0, 8.0, 4.0, &ink)])),
        ("chair", t("Stuhl", "Chair"), object(vec![round(rect(-2.25, -2.5, 2.25, 1.9, &ink), 0.7), round(rect(-2.25, 1.9, 2.25, 2.5, &ink), 0.25)])),
    ]
}

type Key = (P, P, f64, bool);
/// Walls and openings as they were after the last frame.
pub type Seen = HashMap<u64, Key>;

fn key(s: &Shape) -> Option<Key> {
    let p = s.plan.as_ref().filter(|p| p.what == What::Wall || p.what.opening())?;
    Some((s.pin, (s.w, s.h), s.angle, p.sits.is_some()))
}

pub fn seen(shapes: &[Shape]) -> Seen {
    shapes.iter().filter_map(|s| Some((s.id, key(s)?))).collect()
}

/// Where the middle of an opening `w` wide goes along a wall `len` long, asked for at `at`.
fn along(len: f64, w: f64, at: f64) -> f64 {
    if w >= len { len / 2.0 } else { at.clamp(w / 2.0, len - w / 2.0) }
}

/// Put opening `s` into wall `c`, its middle `at` from the wall's beginning.
fn put_in(s: &mut Shape, c: &Shape, at: f64) {
    let at = along(c.w, s.w, at);
    s.pin = c.to_page((at - c.w / 2.0, 0.0));
    s.h = c.h;
    // The way round it had.
    let turned = norm_angle(s.angle - c.angle).abs() > 90.0;
    s.angle = norm_angle(c.angle + if turned { 180.0 } else { 0.0 });
    if let Some(p) = s.plan.as_mut() {
        p.sits = Some((c.id, at));
    }
}

/// The ends of a wall on the page (the middles of its short sides).
fn wall_ends(s: &Shape) -> [P; 2] {
    [s.to_page((-s.w / 2.0, 0.0)), s.to_page((s.w / 2.0, 0.0))]
}

/// After a change: openings go with their wall, moved ones into the wall they lie on or out of
/// it; walls are drawn with their gaps and closed corners. `scale` is the page's (100 for 1:100).
/// Whether anything changed.
pub fn follow(shapes: &mut [Shape], before: &mut Seen, scale: f64) -> bool {
    if !shapes.iter().any(|s| s.plan.is_some()) {
        before.clear();
        return false;
    }
    let was = seen(shapes);
    let moved: HashSet<u64> = was.iter().filter(|(id, k)| before.get(id) != Some(k)).map(|(id, _)| *id).collect();
    let walls: Vec<Shape> = shapes.iter().filter(|s| s.plan.as_ref().is_some_and(|p| p.what == What::Wall)).map(|s| Shape { children: Vec::new(), ..s.clone() }).collect();
    for s in shapes.iter_mut() {
        let Some(p) = s.plan.clone().filter(|p| p.what.opening()) else { continue };
        let home = p.sits.and_then(|(id, at)| walls.iter().find(|w| w.id == id).map(|w| (w, at)));
        match home {
            Some((w, at)) if moved.contains(&w.id) => {
                // A wall made longer or shorter leaves its openings where they are, if they still
                // lie in it; one moved or turned takes them along.
                let l = w.to_local(s.pin);
                let on = l.1.abs() < w.h && l.0.abs() <= w.w / 2.0;
                let longer = before.get(&w.id).is_some_and(|k| (k.1.0 - w.w).abs() > 1e-6);
                // Both changed (undo, mirrored together): where it lies now counts.
                let at = if on && (longer || moved.contains(&s.id)) { l.0 + w.w / 2.0 } else { at };
                put_in(s, w, at);
            }
            Some(_) if !moved.contains(&s.id) => {}
            None if p.sits.is_none() && !moved.contains(&s.id) => {}
            _ => {
                let found = walls.iter().rev().filter(|w| !w.hidden).find_map(|w| {
                    let l = w.to_local(s.pin);
                    (l.1.abs() <= w.h / 2.0 + NEAR && l.0.abs() <= w.w / 2.0).then_some((w, l.0 + w.w / 2.0))
                });
                match found {
                    Some((w, at)) => put_in(s, w, at),
                    None => {
                        if let Some(p) = s.plan.as_mut() {
                            p.sits = None;
                        }
                    }
                }
            }
        }
    }
    let mut any = false;
    let gaps: Vec<(u64, P)> = shapes.iter().filter_map(|s| s.plan.as_ref()?.sits.map(|(id, at)| (id, (at - s.w / 2.0, at + s.w / 2.0)))).collect();
    let real = scale_for(scale);
    for s in shapes.iter_mut() {
        let Some(p) = s.plan.as_mut() else { continue };
        if p.what == What::Stairs {
            p.scale = real;
        }
        if p.what != What::Wall {
            any |= tidy_one(s, &[], (0.0, 0.0));
            continue;
        }
        let mine: Vec<P> = gaps.iter().filter(|g| g.0 == s.id).map(|g| g.1).collect();
        // Where two walls meet at an angle, each reaches to the far side of the other.
        let ends = wall_ends(s);
        let reach = |e: P| {
            walls
                .iter()
                .filter(|w| w.id != s.id && (w.angle - s.angle).to_radians().sin().abs() > 0.3)
                .filter(|w| wall_ends(w).iter().any(|q| (q.0 - e.0).hypot(q.1 - e.1) < 1e-2))
                .map(|w| w.h / 2.0)
                .fold(0.0, f64::max)
        };
        any |= tidy_one(s, &mine, (reach(ends[0]), reach(ends[1])));
    }
    let now = seen(shapes);
    any |= now != was;
    *before = now;
    any
}

/// The openings sitting in the walls among `ids`.
pub fn built_in(shapes: &[Shape], ids: &[u64]) -> Vec<u64> {
    shapes.iter().filter(|s| s.plan.as_ref().and_then(|p| p.sits).is_some_and(|(w, _)| ids.contains(&w))).map(|s| s.id).collect()
}

impl Shape {
    /// A door or sliding door reaches beyond its box, which is the opening in the wall.
    pub(crate) fn reaches_out(&self) -> bool {
        self.plan.as_ref().is_some_and(|p| p.what.opening())
    }

    /// The end of a wall that stays while handle `g` drags the other one.
    pub fn wall_other_end(&self, g: Grip) -> Option<P> {
        self.plan.as_ref().filter(|p| p.what == What::Wall)?;
        match g {
            Grip::Start => Some(wall_ends(self)[1]),
            Grip::Length => Some(wall_ends(self)[0]),
            _ => None,
        }
    }

    /// All of an opening looks like its first member.
    pub(crate) fn tidy_opening(&mut self) {
        if self.reaches_out() {
            tidy_one(self, &[], (0.0, 0.0));
        }
    }

    pub(crate) fn plan_grips(&self) -> Vec<(Grip, P)> {
        let Some(p) = &self.plan else { return Vec::new() };
        let sx = if p.right { 1.0 } else { -1.0 };
        let sy = if p.out { -1.0 } else { 1.0 };
        let (x, y) = (self.w / 2.0, self.h / 2.0);
        let at = |g: Grip, l: P| vec![(g, self.to_page(l))];
        match p.what {
            What::Wall => {
                let [a, b] = wall_ends(self);
                vec![(Grip::Start, a), (Grip::Length, b)]
            }
            What::Door => at(Grip::Swing, (sx * x, sy * (y + self.w))),
            What::DoubleDoor => at(Grip::Swing, (0.0, sy * (y + x))),
            What::SlidingDoor => at(Grip::Swing, (sx * self.w, sy * (y + 0.4))),
            What::Stairs => at(Grip::Swing, (sx * self.w * 0.3, 0.0)),
            What::Window | What::Object => Vec::new(),
        }
    }

    pub(crate) fn drag_plan(&mut self, g: Grip, p: P) {
        if let Some(from) = self.wall_other_end(g) {
            let v = if g == Grip::Start { (from.0 - p.0, from.1 - p.1) } else { (p.0 - from.0, p.1 - from.1) };
            let len = v.0.hypot(v.1);
            // Not shorter than it is thick.
            if len < self.h.max(0.5) {
                return;
            }
            self.w = len;
            self.angle = norm_angle(v.1.atan2(v.0).to_degrees());
            self.pin = ((from.0 + p.0) / 2.0, (from.1 + p.1) / 2.0);
            return;
        }
        let l = self.to_local(p);
        if let Some(x) = self.plan.as_mut().filter(|_| g == Grip::Swing) {
            if x.what != What::DoubleDoor {
                x.right = l.0 > 0.0;
            }
            if x.what != What::Stairs {
                x.out = l.1 < 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn master(id: &str) -> Shape {
        stencil(false).into_iter().find(|m| m.0 == id).map(|m| m.2).unwrap_or_else(|| panic!("{id}"))
    }

    fn at(id: &str, n: u64, p: P) -> Shape {
        Shape { id: n, pin: p, ..master(id) }
    }

    fn near(a: P, b: P) -> bool {
        (a.0 - b.0).hypot(a.1 - b.1) < 1e-6
    }

    #[test]
    fn real_sizes_follow_the_scale() {
        let mut d = master("door");
        assert!((d.w - 10.0).abs() < 1e-9, "1 m at 1:100");
        at_scale(&mut d, 50.0);
        assert!((d.w - 20.0).abs() < 1e-9 && d.base == (d.w, d.h));
        at_scale(&mut d, 1.0);
        assert!((d.w - 10.0).abs() < 1e-9, "a page without a scale: 1:100");
        let mut t = master("toilet");
        assert!((t.w - 4.0).abs() < 1e-9 && (t.h - 7.0).abs() < 1e-9, "{} × {}", t.w, t.h);
        at_scale(&mut t, 200.0);
        assert!((t.h - 3.5).abs() < 1e-9);
        // Steps of 27 cm.
        let s = master("stairs");
        assert_eq!(s.children.len(), 1 + 11 + 3);
        let mut v = vec![Shape { w: 64.8, ..s }];
        follow(&mut v, &mut Seen::new(), 100.0);
        assert_eq!(v[0].children.len(), 1 + 23 + 3, "longer: more steps");
    }

    #[test]
    fn openings_sit_in_the_wall_and_go_with_it() {
        let mut v = vec![at("wall_outer", 1, (100.0, 100.0)), at("door", 2, (90.0, 101.0))];
        let mut seen = Seen::new();
        assert!(follow(&mut v, &mut seen, 100.0));
        assert!(near(v[1].pin, (90.0, 100.0)) && (v[1].h - 3.65).abs() < 1e-9, "as thick as the wall");
        assert_eq!(v[0].children.len(), 2, "a gap in the wall");
        assert!(!follow(&mut v, &mut seen, 100.0), "comes to rest");
        // Turned and moved with the wall.
        v[0].turn_about(90.0, (100.0, 100.0));
        v[0].shift((5.0, 0.0));
        follow(&mut v, &mut seen, 100.0);
        assert!(near(v[1].pin, (105.0, 90.0)) && (v[1].angle - 90.0).abs() < 1e-9, "{:?}", v[1].pin);
        // The wall made longer at its end: the door stays.
        let end = v[0].plan_grips()[1].1;
        assert!(near(end, (105.0, 125.0)));
        v[0].drag_plan(Grip::Length, (105.0, 145.0));
        follow(&mut v, &mut seen, 100.0);
        assert!(near(v[1].pin, (105.0, 90.0)));
        v[0].drag_plan(Grip::Start, (105.0, 60.0));
        follow(&mut v, &mut seen, 100.0);
        assert!(near(v[1].pin, (105.0, 90.0)) && (v[0].w - 85.0).abs() < 1e-9);
        // Pulled out: the wall is closed again.
        v[1].pin = (150.0, 90.0);
        follow(&mut v, &mut seen, 100.0);
        assert!(v[1].plan.as_ref().is_some_and(|p| p.sits.is_none()) && v[0].children.len() == 1);
        // Back in, then the wall goes.
        v[1].pin = (105.0, 90.0);
        follow(&mut v, &mut seen, 100.0);
        assert_eq!(built_in(&v, &[1]), [2]);
        v.remove(0);
        follow(&mut v, &mut seen, 100.0);
        assert!(v[0].plan.as_ref().is_some_and(|p| p.sits.is_none()));
    }

    #[test]
    fn walls_that_meet_close_the_corner() {
        let mut v = vec![at("wall_outer", 1, (100.0, 100.0)), at("wall_outer", 2, (125.0, 125.0))];
        v[1].angle = 90.0;
        follow(&mut v, &mut Seen::new(), 100.0);
        assert!((v[0].children[0].w - 50.0 - 3.65 / 2.0).abs() < 1e-6, "{}", v[0].children[0].w);
        assert!((v[1].children[0].w - 50.0 - 3.65 / 2.0).abs() < 1e-6);
        v[1].shift((20.0, 0.0));
        follow(&mut v, &mut Seen::new(), 100.0);
        assert!((v[0].children[0].w - 50.0).abs() < 1e-6);
    }

    #[test]
    fn the_handle_and_mirroring_turn_a_door_round() {
        let mut d = at("door", 1, (0.0, 0.0));
        let tip = |d: &Shape| d.plan_grips()[0].1;
        assert!(near(tip(&d), (-5.0, 0.575 + 10.0)));
        d.drag_plan(Grip::Swing, (3.0, -4.0));
        assert!(near(tip(&d), (5.0, -10.575)));
        d.flip(true, (0.0, 0.0));
        assert!(near(tip(&d), (-5.0, -10.575)), "{:?}", tip(&d));
        let members = d.children.clone();
        tidy_one(&mut d, &[], (0.0, 0.0));
        assert_eq!(members.len(), d.children.len());
        assert!(d.hit((-4.9, -8.0), 0.3) && d.bounds().1 < -10.0, "the leaf can be picked");
        d.restyle(&|s| s.line = Some([200, 0, 0]));
        assert!(d.children.iter().all(|c| c.style.line == Some([200, 0, 0])));
    }
}
