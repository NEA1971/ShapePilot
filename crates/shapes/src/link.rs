//! Shapes linked to rows of a table outside the drawing (1.21): what the drawing knows about the
//! table ([`Source`]) and which row a shape shows ([`DataLink`]). Where the table lies (server,
//! file, password) is not in the drawing, only the name of the connection.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::shapes::{DataField, MAX_DEPTH, Shape, data_name};

/// The key column of lists ShapePilot makes; it holds an identifier of its own for each shape.
pub const OWN_KEY: &str = "Kennung";

/// A table the drawing's shapes are linked to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    /// An identifier nobody else has: shapes copied to another drawing do not end up at its tables.
    pub id: String,
    pub name: String,
    /// The connection's name; each computer knows its address itself.
    pub conn: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub schema: String,
    pub table: String,
    /// A query instead of a table.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sql: String,
    /// The column that tells the rows apart.
    pub key: String,
    pub fields: Vec<Map>,
    /// Ask about refreshing when the drawing is opened.
    pub on_open: bool,
    /// How new shapes are made from its rows, as last set (1.21.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// How many rows it had at the last refresh: tells new ones.
    pub rows: usize,
    /// Its fields can be changed in the drawing and written back (1.21.2).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub write: bool,
}

/// A cell of the table as the drawing knows it: tells what was changed in the drawing since.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cell {
    /// What stood there last; `None` is NULL.
    #[serde(rename = "t", skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// What the drawing wrote there, when the database keeps it in another form (rounded).
    #[serde(rename = "s", skip_serializing_if = "Option::is_none")]
    pub sent: Option<String>,
}

/// The cells of a table with [`Source::write`], by the key of the row and the field. They are
/// kept beside the shapes: undo changes a shape, not what the table holds.
pub type Seen = BTreeMap<String, BTreeMap<String, Cell>>;

/// A value written into a table: who, when, what (1.21.2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogLine {
    pub at: String,
    pub who: String,
    /// The name of the source, the row, the shape and the column.
    pub table: String,
    pub key: String,
    pub shape: String,
    pub column: String,
    pub old: String,
    pub new: String,
}

/// In [`Place::map`]: rows with this value get no shape.
pub const SKIP: &str = "-";

/// How new shapes are made from rows. Columns by name, empty for none; masters by id, empty for a
/// plain rectangle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// The master for all rows, when no column tells.
    pub master: String,
    pub by_column: String,
    /// The master for a value of `by_column`; others go by the master's name.
    pub map: Vec<(String, String)>,
    /// The label, a field that follows the table.
    pub label: String,
    /// The middle of the shape in mm from the lower left corner of the page, from two columns.
    pub use_xy: bool,
    pub x: String,
    pub y: String,
    /// The grid: columns, and the space between in mm.
    pub cols: u32,
    pub gap: u32,
    /// A block with a heading for each value.
    pub group: String,
    /// The name of the page.
    pub page: String,
}

impl Default for Place {
    fn default() -> Self {
        let s = String::new;
        Place { master: s(), by_column: s(), map: Vec::new(), label: s(), use_xy: false, x: s(), y: s(), cols: 4, gap: 10, group: s(), page: s() }
    }
}

/// A column and the shape data field it fills.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Map {
    pub column: String,
    /// The field's name, as in `Prop.Name`.
    pub field: String,
    pub label: String,
}

impl Map {
    /// The field for a column.
    pub fn of(column: &str) -> Map {
        Map { column: column.into(), field: data_name(column), label: column.trim().into() }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum State {
    #[default]
    Linked,
    /// The row was not there at the last refresh.
    Lost,
    /// The user cut the link; the shape still shows that there was one.
    Off,
}

/// The row a shape shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataLink {
    pub source: String,
    pub key: String,
    pub state: State,
}

/// Visit every shape and its members.
pub fn each_mut(shapes: &mut [Shape], f: &mut dyn FnMut(&mut Shape)) {
    fn walk(shapes: &mut [Shape], depth: usize, f: &mut dyn FnMut(&mut Shape)) {
        for s in shapes {
            f(s);
            if depth < MAX_DEPTH {
                walk(&mut s.children, depth + 1, f);
            }
        }
    }
    walk(shapes, 0, f);
}

/// Visit every shape and its members.
pub fn each<'a>(shapes: &'a [Shape], f: &mut dyn FnMut(&'a Shape)) {
    fn walk<'a>(shapes: &'a [Shape], depth: usize, f: &mut dyn FnMut(&'a Shape)) {
        for s in shapes {
            f(s);
            if depth < MAX_DEPTH {
                walk(&s.children, depth + 1, f);
            }
        }
    }
    walk(shapes, 0, f);
}

/// Of shapes with the same row, only the first made (the lowest id) keeps it: copies start
/// without a link. Links to tables the drawing does not have go too. Whether anything changed.
pub fn tidy(pages: &mut [&mut Vec<Shape>], sources: &[Source]) -> bool {
    type Key = (String, String, bool);
    let key = |l: &DataLink| -> Key { (l.source.clone(), l.key.clone(), l.state == State::Off) };
    let known: HashSet<&str> = sources.iter().map(|s| s.id.as_str()).collect();
    let mut first: HashMap<Key, u64> = HashMap::new();
    let mut n = 0;
    for p in pages.iter() {
        each(p, &mut |s| {
            if let Some(l) = &s.row {
                n += 1;
                first.entry(key(l)).and_modify(|id| *id = (*id).min(s.id)).or_insert(s.id);
            }
        });
    }
    if n == first.len() && first.keys().all(|(s, _, _)| known.contains(s.as_str())) {
        return false;
    }
    for p in pages.iter_mut() {
        each_mut(p, &mut |s| {
            if s.row.as_ref().is_some_and(|l| !known.contains(l.source.as_str()) || first.get(&key(l)) != Some(&s.id)) {
                s.row = None;
            }
        });
    }
    true
}

/// The table a shape is linked to and follows (also while its row is missing).
pub fn followed<'a>(s: &Shape, sources: &'a [Source]) -> Option<&'a Source> {
    let l = s.row.as_ref().filter(|l| l.state != State::Off)?;
    sources.iter().find(|x| x.id == l.source)
}

/// Whether field `name` of `s` comes from a table.
pub fn from_table(s: &Shape, sources: &[Source], name: &str) -> bool {
    followed(s, sources).is_some_and(|x| x.fields.iter().any(|m| m.field == name))
}

/// Whether field `name` of `s` comes from a table and is not to be changed in the drawing: the
/// key never, the others when the table is not written back to.
pub fn locked(s: &Shape, sources: &[Source], name: &str) -> bool {
    followed(s, sources).is_some_and(|x| x.fields.iter().any(|m| m.field == name && (!x.write || m.column == x.key)))
}

/// Whether the shape holds another value for `m` than the table did last. `clean` as in [`put`].
pub fn changed(s: &Shape, src: &Source, seen: &Seen, m: &Map, clean: &dyn Fn(i32, &str) -> String) -> bool {
    if !src.write || m.column == src.key {
        return false;
    }
    let Some(l) = s.row.as_ref().filter(|l| l.source == src.id && l.state != State::Off) else { return false };
    let Some(c) = seen.get(&l.key).and_then(|r| r.get(&m.field)) else { return false };
    let Some(d) = s.data.iter().find(|d| d.name == m.field) else { return false };
    c.sent.as_ref() != Some(&d.value) && clean(d.kind, &d.value) != clean(d.kind, c.table.as_deref().unwrap_or(""))
}

/// Give `s` the values of a row: for each field its value and, for a new field, its type (as in
/// [`DataField::kind`]). `clean` brings a value into the form the field keeps. Calculated fields
/// stay as calculated. How many values changed.
pub fn put(s: &mut Shape, values: &[(&Map, String, i32)], clean: &dyn Fn(i32, &str) -> String) -> usize {
    let mut n = 0;
    for (m, v, kind) in values {
        if s.formulas.contains_key(&format!("data:{}", m.field)) {
            continue;
        }
        match s.data.iter_mut().find(|d| d.name == m.field) {
            Some(d) => {
                let v = clean(d.kind, v);
                if d.value != v {
                    d.value = v;
                    n += 1;
                }
            }
            None => {
                s.data.push(DataField { name: m.field.clone(), label: m.label.clone(), value: clean(*kind, v), kind: *kind, ..Default::default() });
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Kind;

    fn shape(id: u64, key: &str) -> Shape {
        let mut s = Shape::from_drag(id, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        s.row = Some(DataLink { source: "q".into(), key: key.into(), state: State::Linked });
        s
    }

    #[test]
    fn a_row_belongs_to_one_shape() {
        let src = vec![Source { id: "q".into(), ..Default::default() }];
        let mut a = vec![shape(1, "x"), shape(2, "y")];
        let mut g = Shape::from_drag(9, Kind::Group, (0.0, 0.0), (10.0, 10.0));
        g.children = vec![shape(10, "x"), shape(11, "z")];
        let mut b = vec![g];
        assert!(tidy(&mut [&mut a, &mut b], &src));
        assert!(a[0].row.is_some() && a[1].row.is_some());
        assert!(b[0].children[0].row.is_none(), "the copy");
        assert!(b[0].children[1].row.is_some(), "moved, not copied");
        assert!(!tidy(&mut [&mut a, &mut b], &src));
        // Cut loose, the row can go to another shape; the first still shows that it had one.
        if let Some(l) = &mut a[0].row {
            l.state = State::Off;
        }
        b[0].children[0] = shape(10, "x");
        assert!(!tidy(&mut [&mut a, &mut b], &src));
        assert!(tidy(&mut [&mut a, &mut b], &[]), "without the table no links");
        assert!(a[0].row.is_none() && b[0].children[1].row.is_none());
    }

    #[test]
    fn rows_fill_fields() {
        let src = vec![Source { id: "q".into(), fields: vec![Map::of("IP Adresse"), Map::of("Leistung")], ..Default::default() }];
        let mut s = shape(1, "x");
        let v: Vec<(&Map, String, i32)> = vec![(&src[0].fields[0], "=A1+E01".into(), 0), (&src[0].fields[1], "7,5".into(), 2)];
        let clean = |k: i32, v: &str| if k == 2 { v.replace(',', ".") } else { v.to_string() };
        assert_eq!(put(&mut s, &v, &clean), 2);
        assert_eq!(put(&mut s, &v, &clean), 0);
        assert_eq!((s.data[0].name.as_str(), s.data[0].label.as_str(), s.data[0].value.as_str()), ("IP_Adresse", "IP Adresse", "=A1+E01"));
        assert_eq!(s.data[1].value, "7.5");
        assert!(from_table(&s, &src, "Leistung") && !from_table(&s, &src, "Ort"));
        if let Some(l) = &mut s.row {
            l.state = State::Off;
        }
        assert!(!from_table(&s, &src, "Leistung"));
    }
}
