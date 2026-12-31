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
        // The master's size is what its copies scale to.
        s.base_size = Some((s.w, s.h));
        // A row belongs to one shape, never to what is made from a master.
        crate::link::each_mut(std::slice::from_mut(&mut s), &mut |x| x.row = None);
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
            m.shape.free_fields_to_data();
            m.name.truncate(200);
            masters.push(m);
        }
    }
    crate::media::read_zip(&mut z);
    Ok(Stencil { name: head.name.chars().take(200).collect(), masters })
}

#[cfg(any(test, feature = "builtin-stencils"))]
pub use crate::builtin::builtin;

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
    let geo = |s: &Shape| (s.kind, s.pts.clone(), s.closed, s.base, s.corners.clone());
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
    out.corners = take.corners.clone();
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
    // The base size follows the master's when it was the master's.
    if own.base_size == Some((old.w, old.h)) {
        out.base_size = Some((new.w, new.h));
    }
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

    /// Writes the stencil files that come with ShapePilot (de/, en/) into the folder named by
    /// SP_STENCIL_OUT. Run by hand:
    /// `SP_STENCIL_OUT=dir cargo test -p cadcraft-shapes --lib write_shipped_stencils -- --ignored`.
    #[test]
    #[ignore]
    fn write_shipped_stencils() {
        let Some(out) = std::env::var_os("SP_STENCIL_OUT") else { return };
        let out = std::path::PathBuf::from(out);
        for (english, sub) in [(false, "de"), (true, "en")] {
            let dir = out.join(sub);
            assert!(std::fs::create_dir_all(&dir).is_ok());
            for st in builtin(english) {
                let bytes = write(&st).unwrap_or_default();
                assert!(!bytes.is_empty() && std::fs::write(dir.join(format!("{}.{EXT}", st.name)), bytes).is_ok());
            }
        }
    }

    /// The files that are shipped hold what the code makes: after a change here, write them again
    /// (`write_shipped_stencils`).
    #[test]
    fn the_shipped_files_are_up_to_date() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/stencils");
        for (english, sub) in [(false, "de"), (true, "en")] {
            for mut st in builtin(english) {
                let Ok(b) = std::fs::read(dir.join(sub).join(format!("{}.{EXT}", st.name))) else { panic!("{} is missing", st.name) };
                st.masters.iter_mut().for_each(|m| m.shape.sanitize());
                assert!(read(&b).is_ok_and(|x| x.masters == st.masters), "{} is out of date", st.name);
            }
        }
    }

    #[test]
    fn builtin_stencils_are_sound() {
        for english in [false, true] {
            let b = builtin(english);
            assert_eq!(b.len(), 17);
            let mut ids = Vec::new();
            for st in &b {
                for m in &st.masters {
                    assert!(m.shape.pin.0.abs() < 1e-9 && m.shape.pin.1.abs() < 1e-9, "{}", m.id);
                    assert!(m.shape.w > 0.0 && (m.shape.h > 0.0 || m.shape.link.is_some()), "{}", m.id);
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
