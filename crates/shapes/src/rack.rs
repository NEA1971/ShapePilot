//! 19-inch cabinets and what is built into them (1.22.18), drawn 1:10. A device over a cabinet
//! goes to the nearest free height units, moves with the cabinet and is free again when pulled
//! out ([`follow`], after each frame). Its height and place are also in its shape data.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::form::Form;
use crate::shapes::{DataField, Kind, P, Shape, TextFrame};
use crate::style::{HAlign, Rgb, Style, WHITE};

/// One height unit and the width of a front panel, mm on paper (44.45 and 482.6 mm, 1:10).
pub const HE: f64 = 4.445;
pub const FRONT: f64 = 48.26;
/// A cabinet: its width, and the room above and below the height units.
const WIDTH: f64 = 60.0;
const TOP: f64 = 8.0;
const FOOT: f64 = 5.31;
const MOST: u32 = 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    /// A cabinet, else a device.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cabinet: bool,
    /// Height units it has or takes.
    pub he: u32,
    /// A device: the cabinet it sits in and its lowest height unit there (1 is at the bottom).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sits: Option<(u64, u32)>,
}

impl Unit {
    pub fn sanitize(&mut self) {
        self.he = self.he.clamp(1, MOST);
    }
}

const HEIGHT_FIELD: [&str; 2] = ["Hoehe_HE", "Height_U"];
const PLACE_FIELD: [&str; 2] = ["Position", "Position"];

fn full(he: u32) -> f64 {
    f64::from(he) * HE + TOP + FOOT
}

fn plain(fill: Option<Rgb>, line: Option<Rgb>, line_w: f64) -> Style {
    Style { fill, line, line_w, ..Style::default() }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64, st: &Style) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Rect, (x0, y0), (x1, y1));
    s.style = st.clone();
    s
}

fn data(name: &str, label: &str, value: &str, kind: i32) -> DataField {
    DataField { name: name.into(), label: label.into(), value: value.into(), kind, ..Default::default() }
}

/// A group `w` × `h` around (0, 0) of `members`, whose text is its field "Bezeichnung".
fn built(members: Vec<Shape>, unit: Unit, fields: Vec<DataField>) -> Shape {
    let mut g = Shape::group(0, members);
    for c in &mut g.children {
        c.conn = Some(Vec::new());
    }
    g.unit = Some(unit);
    g.text_field = fields.first().map(|f| f.name.clone());
    g.text = fields.first().map(|f| f.value.clone()).unwrap_or_default();
    g.data = fields;
    g.form = Some(Form::Label);
    g.behavior.group_select = crate::sheet::GroupSelect::GroupOnly;
    g.style.text.wrap = false;
    g.style.text.margin = 0.0;
    g
}

fn cabinet_members(he: u32) -> Vec<Shape> {
    let h = full(he);
    let (x, y) = (WIDTH / 2.0, h / 2.0);
    let grey = [90, 96, 104];
    let mut v = vec![rect(-x, -y, x, y, &plain(Some([225, 228, 232]), Some(grey), 0.35)), rect(-FRONT / 2.0, -y + FOOT, FRONT / 2.0, y - TOP, &plain(Some([250, 250, 251]), Some(grey), 0.18))];
    for k in 1..=he {
        let y0 = -y + FOOT + f64::from(k - 1) * HE;
        if k > 1 {
            let mut l = Shape::line(0, (-FRONT / 2.0, y0), (FRONT / 2.0, y0));
            l.style = plain(None, Some([205, 209, 214]), 0.1);
            v.push(l);
        }
        let mut t = Shape::from_drag(0, Kind::Text, (-x, y0), (-FRONT / 2.0, y0 + HE));
        t.style = plain(None, None, 0.0);
        t.style.text.size_pt = 5.0;
        t.style.text.color = grey;
        t.style.text.margin = 0.0;
        t.style.text.wrap = false;
        t.text = k.to_string();
        v.push(t);
    }
    v
}

/// A cabinet with `he` height units.
pub fn cabinet(he: u32, english: bool) -> Shape {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let l = usize::from(english);
    let fields = vec![
        data(t("Bezeichnung", "Designation"), t("Bezeichnung", "Designation"), t("Schrank", "Cabinet"), 0),
        data(t("Hersteller", "Manufacturer"), t("Hersteller", "Manufacturer"), "", 0),
        data(t("Typ", "Type"), t("Typ", "Type"), "", 0),
        data(t("Seriennummer", "Serial_number"), t("Seriennummer", "Serial number"), "", 0),
        data(HEIGHT_FIELD[l], t("Höhe in HE", "Height in U"), &he.to_string(), 2),
        data(t("Standort", "Location"), t("Standort", "Location"), "", 0),
        data(t("Bemerkung", "Remark"), t("Bemerkung", "Remark"), "", 0),
    ];
    let mut g = built(cabinet_members(he), Unit { cabinet: true, he, sits: None }, fields);
    g.style.text.size_pt = 10.0;
    g.style.text.bold = true;
    g.set_text_frame(&TextFrame { c: (0.0, full(he) / 2.0 - TOP / 2.0), w: FRONT, h: 6.0, angle: 0.0 });
    g.conn = Some(vec![(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)]);
    g
}

/// What the front of a device shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    Switch(u32),
    Copper,
    Fibre,
    Server,
    Blank,
    Console,
}

fn front(kind: Front, he: u32) -> Vec<Shape> {
    let h = f64::from(he) * HE;
    let (x, y) = (FRONT / 2.0, h / 2.0);
    let light = matches!(kind, Front::Copper | Front::Fibre | Front::Blank);
    let body = if light { [214, 218, 223] } else { [62, 68, 76] };
    let edge = [35, 39, 45];
    let mut v = vec![rect(-x, -y, x, y, &plain(Some(body), Some(edge), 0.13))];
    // The holes of the front panel.
    let hole = plain(Some(if light { [120, 126, 134] } else { [150, 156, 164] }), None, 0.0);
    for sx in [-1.0, 1.0] {
        for sy in if he > 1 { vec![-1.0, 1.0] } else { vec![0.0] } {
            let c = (sx * (x - 0.8), sy * (y - HE / 2.0));
            let mut o = Shape::from_drag(0, Kind::Ellipse, (c.0 - 0.35, c.1 - 0.35), (c.0 + 0.35, c.1 + 0.35));
            o.style = hole.clone();
            v.push(o);
        }
    }
    // The left of the front is for the designation; the rest is drawn from x = −11.
    let port = plain(Some([20, 22, 26]), Some([165, 171, 179]), 0.08);
    let mut row = |x0: f64, y0: f64, n: u32, step: f64, w: f64, hh: f64, st: &Style| {
        for k in 0..n {
            // A gap after every sixth port.
            let px = x0 + f64::from(k) * step + f64::from(k / 6) * 0.35;
            v.push(rect(px, y0 - hh / 2.0, px + w, y0 + hh / 2.0, st));
        }
    };
    let glass = plain(Some([0, 150, 170]), Some([20, 80, 90]), 0.08);
    match kind {
        Front::Switch(n) if n > 24 => {
            row(-11.0, 0.9, n / 2, 1.2, 1.0, 1.3, &port);
            row(-11.0, -0.9, n / 2, 1.2, 1.0, 1.3, &port);
            row(20.2, 0.9, 2, 1.25, 1.05, 1.1, &glass);
            row(20.2, -0.9, 2, 1.25, 1.05, 1.1, &glass);
        }
        Front::Switch(n) if n > 8 => {
            row(-11.0, 0.9, n / 2, 1.7, 1.35, 1.35, &port);
            row(-11.0, -0.9, n / 2, 1.7, 1.35, 1.35, &port);
            row(16.0, 0.0, 4, 1.5, 1.25, 1.2, &glass);
        }
        Front::Switch(n) => {
            row(-11.0, 0.0, n, 2.0, 1.6, 1.6, &port);
            row(18.0, 0.0, 2, 1.6, 1.3, 1.2, &glass);
        }
        Front::Copper => row(-11.0, 0.0, 24, 1.32, 1.05, 1.5, &port),
        Front::Fibre => row(-11.0, 0.0, 24, 1.32, 1.05, 1.9, &glass),
        Front::Server => {
            let bay = plain(Some([92, 99, 108]), Some(edge), 0.1);
            if he < 2 {
                row(-11.0, 0.0, 8, 3.3, 3.0, 2.8, &bay);
            } else {
                row(-11.0, HE * 0.5, 6, 4.7, 4.3, 3.6, &bay);
                row(-11.0, -HE * 0.5, 6, 4.7, 4.3, 3.6, &bay);
            }
            row(20.4, 0.0, 1, 1.0, 0.9, 0.9, &plain(Some([90, 200, 110]), None, 0.0));
        }
        Front::Blank => {}
        Front::Console => {
            row(-8.0, 0.0, 1, 1.0, 26.0, 1.9, &plain(Some([92, 99, 108]), Some(edge), 0.1));
            row(0.5, -0.1, 1, 1.0, 9.0, 0.6, &plain(Some([190, 196, 203]), None, 0.0));
        }
    }
    v
}

/// A device of `he` height units with the designation `name`.
pub fn device(kind: Front, he: u32, name: &str, english: bool) -> Shape {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let l = usize::from(english);
    let mut fields = vec![
        data(t("Bezeichnung", "Designation"), t("Bezeichnung", "Designation"), name, 0),
        data(t("Hersteller", "Manufacturer"), t("Hersteller", "Manufacturer"), "", 0),
        data(t("Typ", "Type"), t("Typ", "Type"), "", 0),
        data(t("Seriennummer", "Serial_number"), t("Seriennummer", "Serial number"), "", 0),
    ];
    if matches!(kind, Front::Switch(_) | Front::Server) {
        fields.push(data(t("IP_Adresse", "IP_address"), t("IP-Adresse", "IP address"), "", 0));
        fields.push(data(t("Leistung_W", "Power_W"), t("Leistung in W", "Power in W"), "", 2));
    }
    let ports = match kind {
        Front::Switch(n) => Some(n),
        Front::Copper | Front::Fibre => Some(24),
        _ => None,
    };
    if let Some(n) = ports {
        fields.push(data(t("Portanzahl", "Ports"), t("Portanzahl", "Ports"), &n.to_string(), 2));
    }
    fields.push(data(HEIGHT_FIELD[l], t("Höhe in HE", "Height in U"), &he.to_string(), 2));
    fields.push(data(PLACE_FIELD[l], t("Position im Schrank", "Position in the cabinet"), "", 0));
    fields.push(data(t("Bemerkung", "Remark"), t("Bemerkung", "Remark"), "", 0));
    let mut g = built(front(kind, he), Unit { cabinet: false, he, sits: None }, fields);
    g.style.text.size_pt = 6.0;
    g.style.text.halign = HAlign::Left;
    g.style.text.color = if matches!(kind, Front::Copper | Front::Fibre | Front::Blank) { [25, 28, 32] } else { WHITE };
    // A blank panel has all its front for it.
    let w = if kind == Front::Blank { 42.0 } else { 10.6 };
    g.set_text_frame(&TextFrame { c: (-22.2 + w / 2.0, 0.0), w, h: 3.4, angle: 0.0 });
    g.conn = Some(vec![(0.5, 0.0), (-0.5, 0.0)]);
    g
}

/// The stencil: (id, name, shape).
pub fn stencil(english: bool) -> Vec<(&'static str, &'static str, Shape)> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let d = |k: Front, he: u32, n: &str| device(k, he, n, english);
    vec![
        ("cabinet21", t("Schrank 21 HE", "Cabinet 21 U"), cabinet(21, english)),
        ("cabinet42", t("Schrank 42 HE", "Cabinet 42 U"), cabinet(42, english)),
        ("switch48", t("Switch 48 Port", "Switch 48 ports"), d(Front::Switch(48), 1, "Switch")),
        ("switch24", t("Switch 24 Port", "Switch 24 ports"), d(Front::Switch(24), 1, "Switch")),
        ("switch8", t("Switch 8 Port", "Switch 8 ports"), d(Front::Switch(8), 1, "Switch")),
        ("patch_rj45", t("Patchpanel RJ45 24 Port", "Patch panel RJ45 24 ports"), d(Front::Copper, 1, "Patch RJ45")),
        ("patch_fo", t("Patchpanel FO 24 Port", "Patch panel FO 24 ports"), d(Front::Fibre, 1, "Patch FO")),
        ("server1", t("Server 1 HE", "Server 1 U"), d(Front::Server, 1, "Server")),
        ("server2", t("Server 2 HE", "Server 2 U"), d(Front::Server, 2, "Server")),
        ("blank", t("Blind-Panel", "Blank panel"), d(Front::Blank, 1, "")),
        ("kvm", t("KVM-Konsole", "KVM console"), d(Front::Console, 1, t("KVM-Konsole", "KVM console"))),
    ]
}

/// What tells whether a cabinet or device was moved or changed.
type Key = (P, P, f64, u32);
/// The cabinets and devices of the page as they were after the last frame.
pub type Seen = HashMap<u64, Key>;

fn field<'a>(s: &'a mut Shape, names: [&str; 2]) -> Option<&'a mut DataField> {
    s.data.iter_mut().find(|d| names.contains(&d.name.trim()))
}

fn wanted(s: &Shape) -> Option<u32> {
    let v = &s.data.iter().find(|d| HEIGHT_FIELD.contains(&d.name.trim()))?.value;
    v.trim().parse::<u32>().ok().filter(|n| (1..=MOST).contains(n))
}

fn key(s: &Shape) -> Option<Key> {
    let u = s.unit.as_ref()?;
    Some((s.pin, (s.w, s.h), s.angle, u.he))
}

/// How things are now, to compare with after the next change.
pub fn seen(shapes: &[Shape]) -> Seen {
    shapes.iter().filter_map(|s| Some((s.id, key(s)?))).collect()
}

/// The height units device `he` high at `p` lies over in cabinet `c`; `None` beside it.
fn over(c: &Shape, p: P, he: u32) -> Option<u32> {
    let u = c.unit.as_ref().filter(|u| u.cabinet && he <= u.he)?;
    if c.w < 1e-6 || c.h < 1e-6 {
        return None;
    }
    let l = c.to_local(p);
    if l.0.abs() > c.w / 2.0 || l.1.abs() > c.h / 2.0 {
        return None;
    }
    let y = (l.1 / c.h + 0.5) * full(u.he) - FOOT;
    let at = (y / HE - f64::from(he) / 2.0).round() + 1.0;
    Some(at.clamp(1.0, f64::from(u.he - he + 1)) as u32)
}

/// Put device `d` onto height unit `at` of cabinet `c`.
fn put_in(d: &mut Shape, c: &Shape, at: u32) {
    let (Some(cu), Some(he)) = (c.unit.as_ref(), d.unit.as_ref().map(|u| u.he)) else { return };
    let k = c.h / full(cu.he);
    let y = (FOOT + (f64::from(at - 1) + f64::from(he) / 2.0) * HE) * k - c.h / 2.0;
    d.pin = c.to_page((0.0, y));
    d.w = FRONT * c.w / WIDTH;
    d.h = f64::from(he) * HE * k;
    d.angle = c.angle;
    if let Some(u) = d.unit.as_mut() {
        u.sits = Some((c.id, at));
    }
}

/// After a change: devices whose cabinet moved go with it, devices that were moved, added or
/// changed go to the nearest free height units of the cabinet they lie over, or are free. Whether
/// anything changed.
pub fn follow(shapes: &mut Vec<Shape>, before: &mut Seen) -> bool {
    if !shapes.iter().any(|s| s.unit.is_some()) {
        before.clear();
        return false;
    }
    let mut any = false;
    // The field "Höhe in HE" changes the height.
    for s in shapes.iter_mut() {
        let (Some(new), Some(u)) = (wanted(s), s.unit.clone()) else { continue };
        if new == u.he {
            continue;
        }
        let bottom = s.to_page((0.0, -s.h / 2.0));
        if u.cabinet {
            s.h *= full(new) / full(u.he);
            // The place of the name stays the same distance below the top.
            let k = full(u.he) / full(new);
            if let Some(t) = &mut s.tb {
                t.pin.1 = 0.5 - (0.5 - t.pin.1) * k;
                t.h *= k;
            }
            let look = s.children.first().map(|c| c.style.clone());
            s.children = cabinet_members(new);
            for c in &mut s.children {
                c.conn = Some(Vec::new());
            }
            if let (Some(c), Some(l)) = (s.children.first_mut(), look) {
                c.style = l;
            }
            s.base = (WIDTH, full(new));
        } else {
            s.h *= f64::from(new) / f64::from(u.he);
        }
        let now = s.to_page((0.0, -s.h / 2.0));
        s.shift((bottom.0 - now.0, bottom.1 - now.1));
        if let Some(x) = s.unit.as_mut() {
            x.he = new;
        }
        any = true;
    }
    let moved: HashSet<u64> = shapes.iter().filter(|s| key(s).is_some_and(|k| before.get(&s.id) != Some(&k))).map(|s| s.id).collect();
    let cabinets: HashMap<u64, Shape> = shapes.iter().filter(|s| s.unit.as_ref().is_some_and(|u| u.cabinet)).map(|s| (s.id, Shape { children: Vec::new(), ..s.clone() })).collect();
    let order: Vec<u64> = shapes.iter().rev().filter(|s| cabinets.contains_key(&s.id) && !s.hidden).map(|s| s.id).collect();
    // What is taken: (cabinet, lowest, height). Devices still to be placed do not count.
    let mut taken: Vec<(u64, u32, u32)> = Vec::new();
    let mut todo = Vec::new();
    for (i, s) in shapes.iter_mut().enumerate() {
        let Some(u) = s.unit.clone().filter(|u| !u.cabinet) else { continue };
        let home = u.sits.and_then(|(c, at)| cabinets.get(&c).map(|c| (c, at)));
        match home {
            Some((c, at)) if (moved.contains(&c.id) || !moved.contains(&s.id)) && at + u.he <= c.unit.as_ref().map_or(0, |x| x.he) + 1 => {
                if moved.contains(&c.id) {
                    put_in(s, c, at);
                }
                taken.push((c.id, at, u.he));
            }
            None if u.sits.is_none() && !moved.contains(&s.id) => {}
            _ => todo.push(i),
        }
    }
    for i in todo {
        let Some(s) = shapes.get_mut(i) else { continue };
        let Some(he) = s.unit.as_ref().map(|u| u.he) else { continue };
        let found = order.iter().find_map(|id| cabinets.get(id).and_then(|c| over(c, s.pin, he).map(|at| (c, at))));
        let place = found.and_then(|(c, at)| {
            let most = c.unit.as_ref().map_or(0, |u| u.he) + 1 - he;
            let free = |a: u32| taken.iter().all(|t| t.0 != c.id || a + he <= t.1 || t.1 + t.2 <= a);
            (1..=most).filter(|a| free(*a)).min_by_key(|a| a.abs_diff(at)).map(|a| (c, a))
        });
        match place {
            Some((c, at)) => {
                put_in(s, c, at);
                taken.push((c.id, at, he));
            }
            None => {
                if let Some(u) = s.unit.as_mut() {
                    u.sits = None;
                }
            }
        }
    }
    // The place as text, and no device behind its cabinet.
    for s in shapes.iter_mut() {
        let Some(u) = s.unit.clone().filter(|u| !u.cabinet) else { continue };
        let text = match u.sits {
            Some((_, at)) if u.he > 1 => format!("{at}–{}", at + u.he - 1),
            Some((_, at)) => at.to_string(),
            None => String::new(),
        };
        if let Some(f) = field(s, PLACE_FIELD).filter(|f| f.value != text) {
            f.value = text;
            any = true;
        }
    }
    while let Some((i, j)) = shapes.iter().enumerate().find_map(|(i, s)| {
        let (c, _) = s.unit.as_ref()?.sits?;
        let j = shapes.iter().position(|x| x.id == c)?;
        (i < j).then_some((i, j))
    }) {
        let s = shapes.remove(i);
        shapes.insert(j, s);
        any = true;
    }
    let now = seen(shapes);
    any |= now != *before;
    *before = now;
    any
}

/// The devices sitting in the cabinets among `ids`.
pub fn built_in(shapes: &[Shape], ids: &[u64]) -> Vec<u64> {
    shapes.iter().filter(|s| s.unit.as_ref().and_then(|u| u.sits).is_some_and(|(c, _)| ids.contains(&c))).map(|s| s.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(mut s: Shape, id: u64, p: P) -> Shape {
        s.id = id;
        s.pin = p;
        s
    }

    fn sits(v: &[Shape], id: u64) -> Option<u32> {
        v.iter().find(|s| s.id == id).and_then(|s| s.unit.as_ref()).and_then(|u| u.sits).map(|x| x.1)
    }

    fn place(v: &[Shape], id: u64) -> String {
        v.iter().find(|s| s.id == id).and_then(|s| s.data.iter().find(|d| d.name == "Position")).map(|d| d.value.clone()).unwrap_or_default()
    }

    #[test]
    fn sizes_are_one_to_ten() {
        let c = cabinet(42, false);
        assert!((c.w - 60.0).abs() < 1e-9 && (c.h - 200.0).abs() < 1e-9, "{} × {}", c.w, c.h);
        for (id, _, s) in stencil(false).iter().skip(2) {
            let he = s.unit.as_ref().map_or(0, |u| u.he);
            assert!((s.w - FRONT).abs() < 1e-9 && (s.h - f64::from(he) * HE).abs() < 1e-9, "{id}: {} × {}", s.w, s.h);
        }
    }

    #[test]
    fn devices_snap_in_move_along_and_come_free() {
        let base = (100.0, 150.0);
        let mut v = vec![at(device(Front::Server, 2, "S", false), 2, (300.0, 0.0)), at(cabinet(42, false), 1, base), at(device(Front::Copper, 1, "P", false), 3, (300.0, 50.0))];
        let mut seen = seen(&v);
        assert!(!follow(&mut v, &mut seen));
        // Dropped a little beside the units 5 and 6.
        let y = |u: f64| 150.0 - 100.0 + FOOT + (u - 1.0) * HE;
        let dev = |v: &mut Vec<Shape>, id: u64, p: P| if let Some(s) = v.iter_mut().find(|s| s.id == id) { s.pin = p };
        dev(&mut v, 2, (110.0, y(6.0) + 1.0));
        assert!(follow(&mut v, &mut seen));
        assert_eq!((sits(&v, 2), place(&v, 2).as_str()), (Some(5), "5–6"));
        let s = v.iter().find(|s| s.id == 2).cloned().unwrap_or_else(|| cabinet(1, false));
        assert!((s.pin.0 - 100.0).abs() < 1e-9 && (s.pin.1 - y(6.0)).abs() < 1e-9);
        assert!(v.iter().position(|s| s.id == 2) > v.iter().position(|s| s.id == 1), "in front of the cabinet");
        // Onto a taken place: the nearest free one.
        dev(&mut v, 3, (100.0, y(6.2)));
        follow(&mut v, &mut seen);
        assert_eq!(sits(&v, 3), Some(7));
        assert!(!follow(&mut v, &mut seen), "comes to rest");
        // The cabinet moves and turns.
        if let Some(c) = v.iter_mut().find(|s| s.id == 1) {
            c.pin.0 += 40.0;
        }
        follow(&mut v, &mut seen);
        assert!((v.iter().find(|s| s.id == 3).map_or(0.0, |s| s.pin.0) - 140.0).abs() < 1e-9);
        assert_eq!(sits(&v, 3), Some(7));
        // Pulled out: free, and stays there when the cabinet moves.
        dev(&mut v, 3, (300.0, 50.0));
        follow(&mut v, &mut seen);
        assert_eq!((sits(&v, 3), place(&v, 3).as_str()), (None, ""));
        // The cabinet is deleted.
        v.retain(|s| s.id != 1);
        follow(&mut v, &mut seen);
        assert_eq!(sits(&v, 2), None);
    }

    #[test]
    fn copies_sit_in_the_copied_cabinet() {
        let mut v = vec![at(cabinet(21, false), 1, (100.0, 100.0)), at(device(Front::Blank, 1, "", false), 2, (100.0, 100.0))];
        let mut seen = Seen::new();
        follow(&mut v, &mut seen);
        let unit = sits(&v, 2);
        let copies: Vec<Shape> = v.iter().map(|s| Shape { id: s.id + 10, pin: (s.pin.0 + 5.0, s.pin.1 - 5.0), ..s.clone() }).collect();
        v.extend(copies);
        follow(&mut v, &mut seen);
        assert_eq!(v.iter().find(|s| s.id == 12).and_then(|s| s.unit.as_ref()).and_then(|u| u.sits), unit.map(|u| (11, u)));
        assert_eq!(sits(&v, 2), unit);
    }

    #[test]
    fn the_field_changes_the_height() {
        let mut v = vec![at(cabinet(21, false), 1, (100.0, 100.0)), at(device(Front::Server, 1, "S", false), 2, (100.0, 100.0))];
        let mut seen = Seen::new();
        follow(&mut v, &mut seen);
        for s in &mut v {
            let n = if s.id == 1 { "12" } else { "4" };
            if let Some(f) = field(s, HEIGHT_FIELD) {
                f.value = n.into();
            }
        }
        let foot = v[0].pin.1 - v[0].h / 2.0;
        follow(&mut v, &mut seen);
        assert!((v[0].h - full(12)).abs() < 1e-6 && (v[0].pin.1 - v[0].h / 2.0 - foot).abs() < 1e-6);
        assert!((v[1].h - 4.0 * HE).abs() < 1e-6 && sits(&v, 2).is_some_and(|a| a <= 9));
        assert!(!follow(&mut v, &mut seen));
    }
}
