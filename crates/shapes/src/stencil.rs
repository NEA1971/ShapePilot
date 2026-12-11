//! Masters and stencils.
//!
//! A master is a named shape (often a group) kept in a stencil; dropping it on a page makes a copy
//! that remembers which master it came from ([`Shape::master`]), and the master itself goes into
//! the drawing's document stencil. A stencil file (.spss) is a ZIP with indented JSON:
//! `stencil.json` (format, name, master files in order) and `masters/master-N.json`.
//!
//! The built-in stencils (basic shapes, flowchart; network, SCADA, communication, architecture
//! from [`crate::pictos`]) are drawn here, so they carry no licence.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};

use crate::shapes::{Kind, P, Shape};

/// Stencil file extension.
pub const EXT: &str = "spss";
/// Version of the stencil file layout.
pub const FORMAT: u32 = 1;
const MAX_PART: u64 = 64 << 20;

/// A master shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Master {
    /// Stable id (built-in ones start with `sp.`).
    pub id: String,
    pub name: String,
    /// Its shape, pin at (0, 0).
    pub shape: Shape,
}

impl Master {
    /// A copy for the page with its pin at `at`.
    pub fn instance(&self, at: P) -> Shape {
        let mut s = self.shape.clone();
        s.pin = at;
        s.master = Some(self.id.clone());
        s
    }
}

/// A stencil: masters under a name.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stencil {
    pub name: String,
    pub masters: Vec<Master>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Head {
    format: u32,
    name: String,
    masters: Vec<String>,
}

/// The file contents of a stencil.
pub fn write(s: &Stencil) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let names: Vec<String> = (0..s.masters.len()).map(|i| format!("masters/master-{}.json", i + 1)).collect();
    let head = Head { format: FORMAT, name: s.name.clone(), masters: names.clone() };
    let mut part = |name: &str, text: String| -> Result<(), String> {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    part("stencil.json", serde_json::to_string_pretty(&head).map_err(|e| e.to_string())?)?;
    for (n, m) in names.iter().zip(&s.masters) {
        part(n, serde_json::to_string_pretty(m).map_err(|e| e.to_string())?)?;
    }
    crate::media::write_zip(&mut z, &crate::media::used(s.masters.iter().map(|m| &m.shape)))?;
    z.finish().map(Cursor::into_inner).map_err(|e| e.to_string())
}

/// Read a stencil file.
pub fn read(bytes: &[u8]) -> Result<Stencil, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("keine ShapePilot-Schablone ({e})"))?;
    let mut text = |name: &str| -> Option<String> {
        let f = z.by_name(name).ok()?;
        let mut s = String::new();
        f.take(MAX_PART).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let head: Head = serde_json::from_str(&text("stencil.json").ok_or("stencil.json fehlt")?).map_err(|e| format!("stencil.json: {e}"))?;
    let mut masters = Vec::new();
    for n in head.masters.iter().take(10_000) {
        if let Some(t) = text(n)
            && let Ok(mut m) = serde_json::from_str::<Master>(&t)
        {
            m.shape.sanitize();
            m.name.truncate(200);
            masters.push(m);
        }
    }
    crate::media::read_zip(&mut z);
    Ok(Stencil { name: head.name.chars().take(200).collect(), masters })
}

fn poly(points: &[P]) -> Shape {
    Shape::poly(0, points, true)
}

/// A regular polygon with `n` corners, radius `r`, one corner on top.
fn regular(n: usize, r: f64) -> Vec<P> {
    (0..n)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n as f64;
            (r * t.cos(), r * t.sin())
        })
        .collect()
}

fn star(n: usize, r: f64, inner: f64) -> Vec<P> {
    (0..2 * n)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / n as f64;
            let rr = if i % 2 == 0 { r } else { inner };
            (rr * t.cos(), rr * t.sin())
        })
        .collect()
}

fn rect(w: f64, h: f64) -> Shape {
    Shape::from_drag(0, Kind::Rect, (-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0))
}

/// Points along the half ellipse of width `w`, height `h` around `c`, from angle `a0` by `sweep`.
fn ellipse_arc(c: P, w: f64, h: f64, a0: f64, sweep: f64, n: usize) -> Vec<P> {
    (0..=n)
        .map(|i| {
            let t = (a0 + sweep * i as f64 / n as f64).to_radians();
            (c.0 + w / 2.0 * t.cos(), c.1 + h / 2.0 * t.sin())
        })
        .collect()
}

/// A master with its pin at (0, 0).
fn master(id: &str, name: &str, mut shape: Shape) -> Master {
    let pin = shape.pin;
    shape.shift((-pin.0, -pin.1));
    shape.id = 0;
    Master { id: id.into(), name: name.into(), shape }
}

/// The built-in stencils: basic shapes and flowchart, named in German or English.
pub fn builtin(english: bool) -> Vec<Stencil> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let basic = Stencil {
        name: t("Standardformen", "Basic Shapes").into(),
        masters: vec![
            master("sp.basic.rect", t("Rechteck", "Rectangle"), rect(30.0, 20.0)),
            master("sp.basic.square", t("Quadrat", "Square"), rect(20.0, 20.0)),
            master("sp.basic.rounded", t("Abgerundetes Rechteck", "Rounded rectangle"), {
                let mut s = rect(30.0, 20.0);
                s.style.radius = 3.0;
                s
            }),
            master("sp.basic.circle", t("Kreis", "Circle"), Shape::from_drag(0, Kind::Ellipse, (-10.0, -10.0), (10.0, 10.0))),
            master("sp.basic.ellipse", t("Ellipse", "Ellipse"), Shape::from_drag(0, Kind::Ellipse, (-15.0, -10.0), (15.0, 10.0))),
            master("sp.basic.triangle", t("Dreieck", "Triangle"), poly(&[(-12.0, -10.0), (12.0, -10.0), (0.0, 10.0)])),
            master("sp.basic.diamond", t("Raute", "Diamond"), poly(&[(0.0, -12.0), (15.0, 0.0), (0.0, 12.0), (-15.0, 0.0)])),
            master("sp.basic.pentagon", t("Fünfeck", "Pentagon"), poly(&regular(5, 12.0))),
            master("sp.basic.hexagon", t("Sechseck", "Hexagon"), poly(&regular(6, 12.0))),
            master("sp.basic.star", t("Stern", "Star"), poly(&star(5, 12.0, 5.0))),
            master("sp.basic.arrow_right", t("Pfeil nach rechts", "Right arrow"), poly(&[(-15.0, -4.0), (5.0, -4.0), (5.0, -9.0), (15.0, 0.0), (5.0, 9.0), (5.0, 4.0), (-15.0, 4.0)])),
            master(
                "sp.basic.arrow_double",
                t("Doppelpfeil", "Double arrow"),
                poly(&[(-15.0, 0.0), (-6.0, -8.0), (-6.0, -4.0), (6.0, -4.0), (6.0, -8.0), (15.0, 0.0), (6.0, 8.0), (6.0, 4.0), (-6.0, 4.0), (-6.0, 8.0)]),
            ),
            master("sp.basic.arrow_up", t("Pfeil nach oben", "Up arrow"), poly(&[(-4.0, -15.0), (4.0, -15.0), (4.0, 5.0), (9.0, 5.0), (0.0, 15.0), (-9.0, 5.0), (-4.0, 5.0)])),
        ],
    };
    let doc = {
        // Wavy bottom edge.
        let mut pts = vec![(-15.0, 10.0), (15.0, 10.0)];
        pts.extend((0..=16).map(|i| {
            let x = 15.0 - 30.0 * f64::from(i) / 16.0;
            let y = -8.0 + 2.5 * (std::f64::consts::TAU * f64::from(i) / 16.0).sin();
            (x, y)
        }));
        poly(&pts)
    };
    let sub = {
        let r = rect(30.0, 15.0);
        let a = Shape::line(0, (-12.0, -7.5), (-12.0, 7.5));
        let b = Shape::line(0, (12.0, -7.5), (12.0, 7.5));
        Shape::group(0, vec![r, a, b])
    };
    let db = {
        // Body: sides and bottom half ellipse; top ellipse.
        let mut body = vec![(-12.0, 10.0)];
        body.extend(ellipse_arc((0.0, -10.0), 24.0, 6.0, 180.0, 180.0, 18));
        body.push((12.0, 10.0));
        body.extend(ellipse_arc((0.0, 10.0), 24.0, 6.0, 0.0, -180.0, 18));
        let top = Shape::from_drag(0, Kind::Ellipse, (-12.0, 7.0), (12.0, 13.0));
        Shape::group(0, vec![poly(&body), top])
    };
    let flow = Stencil {
        name: t("Flussdiagramm", "Flowchart").into(),
        masters: vec![
            master("sp.flow.process", t("Prozess", "Process"), rect(30.0, 15.0)),
            master("sp.flow.decision", t("Entscheidung", "Decision"), poly(&[(0.0, -10.0), (15.0, 0.0), (0.0, 10.0), (-15.0, 0.0)])),
            master("sp.flow.terminator", t("Start/Ende", "Start/End"), {
                let mut s = rect(30.0, 12.0);
                s.style.radius = 6.0;
                s
            }),
            master("sp.flow.data", t("Daten", "Data"), poly(&[(-15.0, -7.5), (10.0, -7.5), (15.0, 7.5), (-10.0, 7.5)])),
            master("sp.flow.document", t("Dokument", "Document"), doc),
            master("sp.flow.subprocess", t("Unterprozess", "Subprocess"), sub),
            master("sp.flow.database", t("Datenbank", "Database"), db),
        ],
    };
    let tiles = |prefix: &str, list: &[crate::pictos::Picto]| -> Vec<Master> {
        list.iter().map(|(id, de, en, d)| master(&format!("sp.{prefix}.{id}"), t(de, en), crate::pictos::tile(d, t(de, en)))).collect()
    };
    let net = Stencil { name: t("Netzwerk", "Network").into(), masters: tiles("net", crate::pictos::NETWORK) };
    let scada = Stencil { name: t("SCADA und Leittechnik", "SCADA and control").into(), masters: tiles("scada", crate::pictos::SCADA) };
    let mut comm_masters = tiles("comm", crate::pictos::COMMUNICATION);
    comm_masters.extend(crate::pictos::VEHICLES.iter().map(|(id, de, en, d)| master(&format!("sp.comm.vehicle_{id}"), t(de, en), crate::pictos::vehicle(d))));
    let comm = Stencil { name: t("Kommunikation und Sicherheit", "Communication and security").into(), masters: comm_masters };
    let arch = Stencil {
        name: t("Architektur und Blöcke", "Architecture and blocks").into(),
        masters: crate::pictos::architecture(english).into_iter().map(|(id, name, s)| master(&format!("sp.arch.{id}"), name, s)).collect(),
    };
    vec![basic, flow, net, scada, comm, arch]
}

// ---- Updating copies after a master changed ----

/// All ids in a shape's JSON set to 0, so copies compare by content.
fn zero_ids(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            if m.contains_key("id") {
                m.insert("id".into(), serde_json::Value::from(0));
            }
            for (_, x) in m.iter_mut() {
                zero_ids(x);
            }
        }
        serde_json::Value::Array(a) => {
            for x in a {
                zero_ids(x);
            }
        }
        _ => {}
    }
}

fn plain(s: &Shape) -> serde_json::Value {
    let mut v = serde_json::to_value(s).unwrap_or(serde_json::Value::Null);
    zero_ids(&mut v);
    v
}

/// The value a copy gets: unchanged against the old master → the new master's; objects key by
/// key; group members one by one when their number stayed; otherwise the copy's own.
fn merge(own: &serde_json::Value, old: &serde_json::Value, new: &serde_json::Value, key: &str) -> serde_json::Value {
    use serde_json::Value;
    if own == old {
        return new.clone();
    }
    match (own, old, new) {
        (Value::Object(o), Value::Object(a), Value::Object(b)) => {
            let keys: std::collections::BTreeSet<&String> = o.keys().chain(a.keys()).chain(b.keys()).collect();
            let mut out = serde_json::Map::new();
            for k in keys {
                let v = match (o.get(k), a.get(k)) {
                    // Both at the default (left out): the new value.
                    (None, None) => b.get(k).cloned(),
                    (Some(x), Some(y)) => match b.get(k) {
                        Some(z) => Some(merge(x, y, z, k)),
                        None if x == y => None,
                        None => Some(x.clone()),
                    },
                    (x, _) => x.cloned(),
                };
                if let Some(v) = v {
                    out.insert(k.clone(), v);
                }
            }
            Value::Object(out)
        }
        (Value::Array(o), Value::Array(a), Value::Array(b)) if key == "children" && o.len() == a.len() && a.len() == b.len() => {
            Value::Array(o.iter().zip(a).zip(b).map(|((x, y), z)| merge(x, y, z, "")).collect())
        }
        _ => own.clone(),
    }
}

/// Size and form go as a whole: a copy keeps its own size or form when it was changed.
fn units(out: &mut Shape, own: &Shape, old: &Shape, new: &Shape) {
    let size = |s: &Shape| (s.w, s.h);
    let (w, h) = if size(own) == size(old) { size(new) } else { size(own) };
    out.w = w;
    out.h = h;
    let geo = |s: &Shape| (s.kind, s.pts.clone(), s.closed, s.base);
    let same_geo = geo(own) == geo(old);
    let paired = [own, old, new].iter().all(|s| s.kind == Kind::Group) && own.children.len() == old.children.len() && old.children.len() == new.children.len();
    let same_members = || own.children.len() == old.children.len() && own.children.iter().zip(&old.children).all(|(x, y)| plain(x) == plain(y));
    if paired {
        if own.base == old.base {
            out.base = new.base;
            for (i, o) in out.children.iter_mut().enumerate() {
                if let (Some(x), Some(y), Some(z)) = (own.children.get(i), old.children.get(i), new.children.get(i)) {
                    units(o, x, y, z);
                }
            }
        } else {
            out.base = own.base;
            out.children = own.children.clone();
        }
        return;
    }
    let take = if same_geo && same_members() { new } else { own };
    out.kind = take.kind;
    out.pts = take.pts.clone();
    out.closed = take.closed;
    out.base = take.base;
    out.children = take.children.clone();
}

/// The copy's ids on the updated shape; members that are new get ids from `next`.
fn copy_ids(out: &mut [Shape], own: &[Shape], next: &mut u64) {
    if out.len() == own.len() {
        for (o, w) in out.iter_mut().zip(own) {
            o.id = w.id;
            copy_ids(&mut o.children, &w.children, next);
        }
    } else {
        for o in out {
            o.renumber(next);
        }
    }
}

/// Copy `own` of a master after the master changed from `old` to `new`: what the copy changed
/// itself (colours, text, position, size, turn, name, form …) stays, the rest follows the master.
pub fn update_instance(own: &Shape, old: &Shape, new: &Shape, next: &mut u64) -> Shape {
    let v = merge(&plain(own), &plain(old), &plain(new), "");
    let Ok(mut out) = serde_json::from_value::<Shape>(v) else { return own.clone() };
    units(&mut out, own, old, new);
    out.id = own.id;
    out.pin = own.pin;
    out.master = own.master.clone();
    copy_ids(&mut out.children, &own.children, next);
    out
}

/// Copies of master `id` among `shapes` (also inside groups).
pub fn count_instances(shapes: &[Shape], id: &str) -> usize {
    shapes.iter().map(|s| if s.master.as_deref() == Some(id) { 1 } else { count_instances(&s.children, id) }).sum()
}

/// Update all copies of master `id` among `shapes` (also inside groups); how many there were.
pub fn update_instances(shapes: &mut [Shape], id: &str, old: &Shape, new: &Shape, next: &mut u64) -> usize {
    let mut n = 0;
    for s in shapes {
        if s.master.as_deref() == Some(id) {
            *s = update_instance(s, old, new, next);
            n += 1;
        } else if !s.children.is_empty() {
            n += update_instances(&mut s.children, id, old, new, next);
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The masters that go into the private railway stencil instead of "Kommunikation und
    /// Sicherheit".
    fn railway(id: &str) -> bool {
        matches!(id, "sp.comm.pids" | "sp.comm.train") || id.starts_with("sp.comm.vehicle_")
    }

    /// Writes the stencil files that come with ShapePilot (de/, en/) and the railway stencil
    /// (private/de, private/en) into the folder named by SP_STENCIL_OUT. Run by hand:
    /// `SP_STENCIL_OUT=dir cargo test -p cadcraft-shapes --lib write_shipped_stencils -- --ignored`.
    #[test]
    #[ignore]
    fn write_shipped_stencils() {
        let Some(out) = std::env::var_os("SP_STENCIL_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        for (english, sub) in [(false, "de"), (true, "en")] {
            let dir = out.join(sub);
            let private = out.join("private").join(sub);
            assert!(std::fs::create_dir_all(&dir).is_ok() && std::fs::create_dir_all(&private).is_ok());
            let mut rail = Stencil { name: if english { "Railway".into() } else { "Bahn".into() }, masters: Vec::new() };
            for mut st in builtin(english) {
                rail.masters.extend(st.masters.iter().filter(|m| railway(&m.id)).cloned());
                st.masters.retain(|m| !railway(&m.id));
                let bytes = write(&st).unwrap_or_default();
                assert!(!bytes.is_empty() && std::fs::write(dir.join(format!("{}.{EXT}", st.name)), bytes).is_ok());
            }
            assert_eq!(rail.masters.len(), 6, "PIDS, Zug and four vehicles");
            let bytes = write(&rail).unwrap_or_default();
            assert!(std::fs::write(private.join(format!("{}.{EXT}", rail.name)), bytes).is_ok());
        }
    }

    #[test]
    fn builtin_stencils_are_sound() {
        for english in [false, true] {
            let b = builtin(english);
            assert_eq!(b.len(), 6);
            let mut ids = Vec::new();
            for st in &b {
                for m in &st.masters {
                    assert!(m.shape.pin.0.abs() < 1e-9 && m.shape.pin.1.abs() < 1e-9, "{}", m.id);
                    assert!(m.shape.w > 0.0 && m.shape.h > 0.0, "{}", m.id);
                    ids.push(m.id.clone());
                }
            }
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "ids are unique");
        }
        assert_eq!(builtin(true)[0].masters[0].name, "Rectangle");
    }

    #[test]
    fn instances_remember_their_master() {
        let m = &builtin(false)[1].masters[5];
        let s = m.instance((100.0, 50.0));
        assert_eq!(s.pin, (100.0, 50.0));
        assert_eq!(s.master.as_deref(), Some("sp.flow.subprocess"));
        assert_eq!(s.kind, Kind::Group);
    }

    #[test]
    fn stencil_file_round_trip() {
        let st = builtin(false).remove(0);
        let bytes = write(&st).unwrap_or_default();
        let back = read(&bytes).unwrap_or_default();
        assert_eq!(back, st);
        assert!(read(b"nope").is_err());
    }

    #[test]
    fn copies_follow_the_master_but_keep_their_own_changes() {
        let old = builtin(false)[0].masters[0].shape.clone();
        assert_eq!(old.kind, Kind::Rect);
        let mut new = old.clone();
        new.style.fill = Some([200, 0, 0]);
        new.style.line = Some([0, 0, 200]);
        new.w = old.w * 2.0;
        new.text = "Neu".into();
        let m = Master { id: "m".into(), name: "M".into(), shape: old.clone() };
        let plain = m.instance((10.0, 20.0));
        let mut own = m.instance((50.0, 20.0));
        own.id = 7;
        own.style.fill = Some([0, 200, 0]);
        own.w = 99.0;
        own.angle = 30.0;
        let mut formed = m.instance((80.0, 20.0));
        formed.set_edit_points(&[(0.0, 0.0), (10.0, 0.0), (5.0, 8.0)]);
        let mut next = 100;
        let a = update_instance(&plain, &old, &new, &mut next);
        assert_eq!((a.style.fill, a.style.line, a.w, a.text.as_str(), a.pin), (new.style.fill, new.style.line, new.w, "Neu", (10.0, 20.0)));
        let b = update_instance(&own, &old, &new, &mut next);
        assert_eq!(b.style.fill, Some([0, 200, 0]), "own colour stays");
        assert_eq!(b.style.line, new.style.line, "the line follows");
        assert_eq!((b.w, b.angle, b.id, b.text.as_str()), (99.0, 30.0, 7, "Neu"), "own size and turn stay");
        assert_eq!(b.master.as_deref(), Some("m"));
        let c = update_instance(&formed, &old, &new, &mut next);
        assert_eq!((c.kind, c.pts.clone()), (formed.kind, formed.pts.clone()), "own form stays");
        assert_eq!(c.style.line, new.style.line);
        let mut page = vec![plain.clone(), Shape::group(1, vec![own.clone(), Shape::default()])];
        assert_eq!(count_instances(&page, "m"), 2);
        assert_eq!(update_instances(&mut page, "m", &old, &new, &mut next), 2);
        assert_eq!(page[0].text, "Neu");
        assert_eq!(page[1].children[0].style.line, new.style.line);
    }

    #[test]
    fn group_copies_are_updated_member_by_member() {
        let old = builtin(false)[1].masters[5].shape.clone();
        assert_eq!(old.kind, Kind::Group);
        let mut new = old.clone();
        if let Some(c) = new.children.get_mut(0) {
            c.style.line = Some([1, 2, 3]);
        }
        let m = Master { id: "g".into(), name: "G".into(), shape: old.clone() };
        let mut next = 1;
        let mut own = m.instance((5.0, 5.0));
        own.renumber(&mut next);
        let ids: Vec<u64> = own.children.iter().map(|c| c.id).collect();
        let out = update_instance(&own, &old, &new, &mut next);
        assert_eq!(out.children[0].style.line, Some([1, 2, 3]));
        assert_eq!(out.children.iter().map(|c| c.id).collect::<Vec<_>>(), ids, "member ids stay");
    }
}
