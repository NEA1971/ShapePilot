//! Shape data (1.8): the fields of shapes and data sets (Daten › Felder definieren), the values
//! in the sidebar (Shape-Daten), text fields (Einfügen › Feld…) and how their values are kept up
//! to date.

use egui::{RichText, Ui};

use crate::formula::{self, Env, Value};
use crate::frames::{DocProps, PageInfo};
use crate::rich::TextField;
use crate::shapes::{DataField, DataSet, Shape, data_name};
use crate::{Lang, ShapeApp, tr};

/// The kinds of shape data in Visio's order, with their text ids.
const KINDS: [&str; 8] = [
    "data.kind_text",
    "data.kind_list",
    "data.kind_number",
    "data.kind_bool",
    "data.kind_varlist",
    "data.kind_date",
    "data.kind_duration",
    "data.kind_currency",
];

/// Pictures offered for dates.
const DATE_PICS: [&str; 5] = ["dd.MM.yyyy", "dd.MM.yyyy HH:mm", "yyyy-MM-dd", "HH:mm", "MM/yyyy"];

/// State of the windows of this module.
#[derive(Default)]
pub(crate) struct DataUi {
    define: Option<DefineDlg>,
    field: Option<FieldDlg>,
    /// A value being typed in the sidebar: field name, text, the shapes it is for.
    edit: Option<(String, String, Vec<u64>)>,
}

/// One field in the window "Felder definieren".
#[derive(Clone)]
struct Row {
    f: DataField,
    /// Its name before (None: new).
    orig: Option<String>,
    /// The value was set in the window (else each shape keeps its own).
    value_set: bool,
}

impl Row {
    fn fresh(f: DataField) -> Row {
        Row { orig: Some(f.name.clone()), f, value_set: false }
    }
}

#[derive(Clone)]
struct DefineDlg {
    tab: u8,
    /// The shapes (top level, this page).
    ids: Vec<u64>,
    rows: Vec<Row>,
    /// Names the shapes had when the window opened.
    before: Vec<String>,
    at: usize,
    /// The master all of them come from, and whether it gets the fields too.
    master: Option<(String, String)>,
    to_master: bool,
    /// The data sets: number, name, fields.
    sets: Vec<(u32, String, Vec<Row>)>,
    set_at: usize,
    set_row: usize,
    new_set: String,
}

#[derive(Clone)]
struct FieldDlg {
    /// The shape the field is for.
    id: u64,
    cat: usize,
    item: Option<usize>,
    formula: String,
    format: String,
}

/// What formulas of one shape see.
struct ShapeEnv<'a> {
    s: &'a Shape,
    name: String,
    master: String,
    layers: String,
    /// The name of its kind.
    kind: String,
    page: &'a PageInfo,
    props: &'a DocProps,
    now: f64,
    census: &'a Census,
    page_no: usize,
}

/// What working out text fields needs besides the shape.
struct Cx<'a> {
    page: &'a PageInfo,
    layers: &'a crate::sheet::Layers,
    now: f64,
    census: &'a Census,
    page_no: usize,
}

/// One shape of the drawing for counting and reports (members of groups too).
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub page: usize,
    pub page_name: String,
    pub id: u64,
    pub name: String,
    /// The master's name and id.
    pub master: String,
    pub master_id: String,
    pub layers: Vec<String>,
    pub data: Vec<DataField>,
    /// Its kind as the key of its name (rect, ellipse, line, text, connector, polygon, polyline,
    /// arc, group).
    pub kind: &'static str,
    /// Size and turn, for SHAPE("width"; "name") and the like.
    pub w: f64,
    pub h: f64,
    pub angle: f64,
    pub special: crate::sheet::Special,
}

/// The key of the kind of `s` (as in `kind.*` of the texts).
pub(crate) fn kind_key(s: &Shape) -> &'static str {
    use crate::shapes::Kind;
    match s.kind {
        Kind::Rect => "rect",
        Kind::Ellipse => "ellipse",
        Kind::Line => "line",
        Kind::Text => "text",
        Kind::Poly if s.link.is_some() => "connector",
        Kind::Poly if s.closed => "polygon",
        Kind::Poly => "polyline",
        Kind::Arc => "arc",
        Kind::Group => "group",
    }
}

/// The kind key that `name` means: the key itself or the kind's name in German or English.
fn kind_of(name: &str) -> Option<&'static str> {
    let n = name.trim();
    ["rect", "ellipse", "line", "text", "connector", "polygon", "polyline", "arc", "group"].into_iter().find(|k| {
        let key = format!("kind.{k}");
        n.eq_ignore_ascii_case(k) || [Lang::De, Lang::En].iter().any(|l| tr(*l, &key).eq_ignore_ascii_case(n))
    })
}

/// All shapes of the drawing.
#[derive(Clone, Debug, Default)]
pub(crate) struct Census {
    pub items: Vec<Item>,
}

/// The field `name` (or with this label) of an item.
pub(crate) fn item_field<'a>(it: &'a Item, name: &str) -> Option<&'a DataField> {
    let n = name.trim();
    it.data.iter().find(|d| d.name.eq_ignore_ascii_case(n)).or_else(|| it.data.iter().find(|d| d.label.trim().eq_ignore_ascii_case(n)))
}

/// Data 1–3 for formulas: the shape data field `Data1` …, else what an older version kept.
fn free_field(data: &[DataField], old: &crate::sheet::Special, name: &str) -> Value {
    data.iter().find(|d| d.name.eq_ignore_ascii_case(name)).map_or_else(
        || {
            Value::Str(match name.chars().last() {
                Some('1') => old.data1.clone(),
                Some('2') => old.data2.clone(),
                _ => old.data3.clone(),
            })
        },
        data_value,
    )
}

/// Whether a field value equals `want` (numbers as numbers, yes/no as truth, texts without case).
fn same_value(d: &DataField, want: &Value) -> bool {
    if let (Some(a), Some(b)) = (d.value.trim().replace(',', ".").parse::<f64>().ok(), want.num()) {
        return (a - b).abs() < 1e-9;
    }
    if d.kind == 3 {
        return data_value(d).truth() == want.truth();
    }
    d.value.trim().to_lowercase() == want.text(false).trim().to_lowercase()
}

impl Census {
    /// The items in scope `scope` ("Seite"/"Page": page `page`, else the whole drawing).
    fn scoped<'a>(&'a self, scope: Option<&Value>, page: usize) -> impl Iterator<Item = &'a Item> {
        let only_page = scope.is_some_and(|v| matches!(v.text(false).trim().to_lowercase().as_str(), "seite" | "page" | "blatt" | "sheet"));
        self.items.iter().filter(move |i| !only_page || i.page == page)
    }

    fn sum(&self, field: &str, scope: Option<&Value>, page: usize, cond: Option<(&str, &Value)>) -> f64 {
        self.scoped(scope, page)
            .filter(|i| cond.is_none_or(|(f, v)| item_field(i, f).is_some_and(|d| same_value(d, v))))
            .filter_map(|i| item_field(i, field).and_then(|d| data_value(d).num()))
            .sum()
    }
}

/// The typed value of a shape data field.
pub(crate) fn data_value(d: &DataField) -> Value {
    let v = d.value.trim();
    match d.kind {
        2 | 6 | 7 => v.replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| Value::Str(d.value.clone()), Value::Num),
        3 => Value::Bool(Value::Str(v.to_string()).truth()),
        5 => formula::parse_date(v).map_or_else(|| Value::Str(d.value.clone()), Value::Date),
        _ => Value::Str(d.value.clone()),
    }
}

impl Env for ShapeEnv<'_> {
    fn prop(&self, name: &str) -> Option<Value> {
        self.s.data.iter().find(|d| d.name.eq_ignore_ascii_case(name)).map(data_value)
    }

    fn cell(&self, name: &str) -> Option<Value> {
        let s = self.s;
        Some(match name {
            "WIDTH" => Value::Num(s.w),
            "HEIGHT" => Value::Num(s.h),
            "TXTWIDTH" => Value::Num(s.text_frame().w),
            "TXTHEIGHT" => Value::Num(s.text_frame().h),
            "ANGLE" => Value::Num(s.angle),
            "PINX" => Value::Num(s.pin.0),
            "PINY" => Value::Num(s.pin.1),
            // Data 1–3 are shape data since 1.22.10 (in stored versions still fields of their own).
            "DATA1" | "DATA2" | "DATA3" => free_field(&self.s.data, &self.s.special, name),
            _ => return None,
        })
    }

    fn call(&self, name: &str, args: &[Value]) -> Option<Value> {
        let num = |t: &str| t.parse::<f64>().map_or_else(|_| Value::Str(t.to_string()), Value::Num);
        Some(match name {
            "NAME" => Value::Str(self.name.clone()),
            "ID" => Value::Num(self.s.id as f64),
            "MASTERNAME" => Value::Str(self.master.clone()),
            "LAYERS" => Value::Str(self.layers.clone()),
            "PAGENAME" => Value::Str(self.page.page.clone()),
            "PAGENUMBER" => num(&self.page.pageno),
            "PAGECOUNT" => num(&self.page.pages),
            "TITLE" => Value::Str(self.props.title.clone()),
            "CREATOR" => Value::Str(self.props.author.clone()),
            "SUBJECT" => Value::Str(self.props.subtitle.clone()),
            "FILENAME" => Value::Str(self.page.file.clone()),
            "FIELD" => Value::Str(crate::frames::field_value(&args.first().map(|a| a.text(false)).unwrap_or_default(), self.props, self.page)),
            // ShapePilot's own names: one function per kind of property, the property by name.
            "DOCPROPERTY" => {
                let k = args.first().map(|a| a.text(false)).unwrap_or_default().trim().to_ascii_lowercase();
                Value::Str(match k.as_str() {
                    "filename" | "file" => self.page.file.clone(),
                    _ => crate::frames::field_value(&k, self.props, self.page),
                })
            }
            "PAGEPROPERTY" => {
                let k = args.first().map(|a| a.text(false)).unwrap_or_default().trim().to_ascii_lowercase();
                match k.as_str() {
                    "pagename" | "name" => Value::Str(self.page.page.clone()),
                    "pageno" | "number" => num(&self.page.pageno),
                    "pages" | "count" => num(&self.page.pages),
                    "sheet" => Value::Str(format!("{}/{}", self.page.pageno, self.page.pages)),
                    _ => Value::Str(crate::frames::field_value(&k, self.props, self.page)),
                }
            }
            "DATETIME" => Value::Date(self.now),
            // A control handle of this shape: HANDLE("name"; "x" or "y"), mm from its bottom left.
            "HANDLE" => {
                let n = args.first().map(|a| a.text(false)).unwrap_or_default();
                let c = self.s.controls.iter().find(|c| c.name.trim().eq_ignore_ascii_case(n.trim()))?;
                let k = args.get(1).map(|a| a.text(false)).unwrap_or_else(|| "x".into());
                Value::Num(if k.trim().eq_ignore_ascii_case("y") { c.y } else { c.x })
            }
            // A text in German or English, by the language of the drawing.
            "LANG" => {
                let i = usize::from(self.props.english);
                args.get(i).or(args.first()).cloned().unwrap_or(Value::Str(String::new()))
            }
            // A field of the revision list: row (1 = top), field, rows of the table (default 3).
            "REVISION" => {
                let key = args.get(1).map(|a| a.text(false)).unwrap_or_default().trim().to_ascii_lowercase();
                let list = &self.props.revisions;
                let num = |k: usize| args.get(k).map(|a| a.text(false)).and_then(|t| t.trim().parse::<f64>().ok()).filter(|x| x.is_finite() && *x >= 1.0).map(|x| x.min(500.0) as usize);
                // A certain version by its number, given as text (1.22.11), else the row.
                let named = match args.first() {
                    Some(Value::Str(v)) => Some(list.iter().rev().find(|r| r.version.trim().eq_ignore_ascii_case(v.trim()))),
                    _ => None,
                };
                let r = match named {
                    Some(Some(r)) => Some(r),
                    Some(None) if args.len() > 3 => None,
                    _ => crate::frames::revision_in_row(list, num(0)?, num(2).unwrap_or(3), self.props.oldest_top),
                };
                Value::Str(r.and_then(|r| r.field(&key)).unwrap_or_default().to_string())
            }
            "SHAPE" => {
                let k = args.first().map(|a| a.text(false)).unwrap_or_default().trim().to_ascii_lowercase();
                // Of another shape, by its name given second.
                if let Some(other) = args.get(1).map(|a| a.text(false)) {
                    let it = self.census.items.iter().find(|i| i.name.trim().eq_ignore_ascii_case(other.trim()))?;
                    return Some(match k.as_str() {
                        "name" => Value::Str(it.name.clone()),
                        "id" => Value::Num(it.id as f64),
                        "master" => Value::Str(it.master.clone()),
                        "layers" => Value::Str(it.layers.join(", ")),
                        "width" => Value::Num(it.w),
                        "height" => Value::Num(it.h),
                        "angle" => Value::Num(it.angle),
                        k @ ("data1" | "data2" | "data3") => free_field(&it.data, &it.special, k),
                        _ => return None,
                    });
                }
                match k.as_str() {
                    "name" => Value::Str(self.name.clone()),
                    "id" => Value::Num(self.s.id as f64),
                    "master" => Value::Str(self.master.clone()),
                    "layers" => Value::Str(self.layers.clone()),
                    "width" => Value::Num(self.s.w),
                    "height" => Value::Num(self.s.h),
                    "angle" => Value::Num(self.s.angle),
                    "kind" => Value::Str(self.kind.clone()),
                    k @ ("data1" | "data2" | "data3") => free_field(&self.s.data, &self.s.special, k),
                    _ => return None,
                }
            }
            // A shape data field of this shape, or of the shape with the name given second.
            "PROP" => {
                let f = args.first().map(|a| a.text(false)).unwrap_or_default();
                match args.get(1).map(|a| a.text(false)) {
                    None => self.prop(f.trim())?,
                    Some(other) => {
                        let it = self.census.items.iter().find(|i| i.name.trim().eq_ignore_ascii_case(other.trim()))?;
                        item_field(it, &f).map(data_value)?
                    }
                }
            }
            "COUNTKIND" => {
                let k = args.first().map(|a| a.text(false)).and_then(|a| kind_of(&a));
                Value::Num(self.census.scoped(args.get(1), self.page_no).filter(|i| k == Some(i.kind)).count() as f64)
            }
            "COUNT" => {
                let m = args.first().map(|a| a.text(false)).unwrap_or_default();
                let m = m.trim();
                Value::Num(
                    self.census
                        .scoped(args.get(1), self.page_no)
                        .filter(|i| !m.is_empty() && (i.master.eq_ignore_ascii_case(m) || i.master_id == m))
                        .count() as f64,
                )
            }
            "COUNTIF" => {
                let f = args.first().map(|a| a.text(false)).unwrap_or_default();
                let want = args.get(1).cloned().unwrap_or(Value::Str(String::new()));
                Value::Num(
                    self.census.scoped(args.get(2), self.page_no).filter(|i| item_field(i, &f).is_some_and(|d| same_value(d, &want))).count() as f64
                )
            }
            "SUMPROP" => {
                let f = args.first().map(|a| a.text(false)).unwrap_or_default();
                Value::Num(self.census.sum(&f, args.get(1), self.page_no, None))
            }
            "SUMIF" => {
                let f = args.first().map(|a| a.text(false)).unwrap_or_default();
                let c = args.get(1).map(|a| a.text(false)).unwrap_or_default();
                let want = args.get(2).cloned().unwrap_or(Value::Str(String::new()));
                Value::Num(self.census.sum(&f, args.get(3), self.page_no, Some((&c, &want))))
            }
            _ => return None,
        })
    }

    fn now(&self) -> f64 {
        self.now
    }
}

fn now_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64().floor())
}

/// Copy text and formats of `from` (and its members) onto `to`.
fn copy_text(from: &Shape, to: &mut Shape) {
    to.text = from.text.clone();
    to.rich = from.rich.clone();
    for (a, b) in from.children.iter().zip(to.children.iter_mut()) {
        copy_text(a, b);
    }
}

/// Whether `s` or one of its members has a text field.
/// Put value `v` of formula row `key` into `s`; the text id of what is wrong otherwise.
fn apply_value(s: &mut Shape, key: &str, v: &Value, comma: bool, skip_text: Option<u64>, hidden: &mut bool) -> Result<(), &'static str> {
    let num = || v.num().filter(|x| x.is_finite()).ok_or("fx.not_number");
    match key {
        "width" | "height" => {
            let x = num()?.clamp(0.01, 100_000.0);
            let cur = if key == "width" { &mut s.w } else { &mut s.h };
            if (*cur - x).abs() > 1e-9 {
                *cur = x;
            }
        }
        "angle" => {
            let x = num()?.rem_euclid(360.0);
            if (s.angle - x).abs() > 1e-9 {
                s.angle = x;
            }
        }
        "line_w" => {
            let x = num()?.clamp(0.0, 100.0);
            if (s.style.line_w - x).abs() > 1e-9 {
                s.style.line_w = x;
            }
        }
        "fill" | "line" => {
            let c = parse_color(v).ok_or("fx.not_color")?;
            let cur = if key == "fill" { &mut s.style.fill } else { &mut s.style.line };
            if *cur != c {
                *cur = c;
            }
        }
        "text" => {
            let t = v.text(comma);
            if Some(s.id) != skip_text && (s.text != t || !s.rich.runs.is_empty()) {
                s.text = t;
                s.rich = Default::default();
            }
        }
        "visible" => *hidden = !v.truth(),
        // The text block's centre, mm from the shape's bottom left corner.
        "text_x" | "text_y" => {
            let x = num()?;
            let (w, h) = (s.w, s.h);
            let mut tb = s.tb.clone().unwrap_or_default();
            let part = if key == "text_x" { if w > 1e-9 { (x - w / 2.0) / w } else { 0.0 } } else if h > 1e-9 { (x - h / 2.0) / h } else { 0.0 };
            let cur = if key == "text_x" { &mut tb.pin.0 } else { &mut tb.pin.1 };
            if (*cur - part).abs() > 1e-9 {
                *cur = part;
                s.tb = Some(tb);
            }
        }
        // The text block's size in mm.
        "text_w" | "text_h" => {
            let x = num()?.max(0.0);
            let of = if key == "text_w" { s.w } else { s.h };
            let part = if of > 1e-9 { x / of } else { 1.0 };
            let mut tb = s.tb.clone().unwrap_or_default();
            let cur = if key == "text_w" { &mut tb.w } else { &mut tb.h };
            if (*cur - part).abs() > 1e-9 {
                *cur = part;
                s.tb = Some(tb);
            }
        }
        _ => {
            let field = key.strip_prefix("data:").ok_or("fx.unknown")?;
            let d = s.data.iter_mut().find(|d| d.name.eq_ignore_ascii_case(field)).ok_or("fx.no_field")?;
            let t = v.text(comma);
            if d.value != t {
                d.value = t;
            }
        }
    }
    Ok(())
}

/// A colour from a formula: #rrggbb or #rgb; "none" (or an empty text) for no colour.
fn parse_color(v: &Value) -> Option<Option<[u8; 3]>> {
    let t = v.text(false);
    let t = t.trim();
    if t.is_empty() || ["none", "keine", "kein", "no"].iter().any(|n| t.eq_ignore_ascii_case(n)) {
        return Some(None);
    }
    let hex = t.strip_prefix('#')?;
    let byte = |s: &str| u8::from_str_radix(s, 16).ok();
    match hex.len() {
        6 => Some(Some([byte(&hex[0..2])?, byte(&hex[2..4])?, byte(&hex[4..6])?])),
        3 => {
            let d = |i: usize| byte(&hex[i..=i]).map(|x| x * 17);
            Some(Some([d(0)?, d(1)?, d(2)?]))
        }
        _ => None,
    }
}

/// Whether formula `src` of row `key` asks for the very value it sets.
fn self_reference(key: &str, src: &str) -> bool {
    let up = src.to_ascii_uppercase();
    let word = |w: &str| {
        up.match_indices(w).any(|(i, _)| {
            let before = up[..i].chars().next_back();
            let after = up[i + w.len()..].chars().next();
            let ident = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
            !ident(before) && !ident(after) && after != Some('(')
        })
    };
    let own = |prop: &str| {
        // SHAPE("width") without a second argument.
        let pat = format!("SHAPE(\"{prop}\")");
        up.replace(' ', "").contains(&pat.to_ascii_uppercase())
    };
    match key {
        "width" => word("WIDTH") || own("width"),
        "height" => word("HEIGHT") || own("height"),
        "text_w" => word("TXTWIDTH"),
        "text_h" => word("TXTHEIGHT"),
        "angle" => word("ANGLE") || own("angle"),
        _ => key.strip_prefix("data:").is_some_and(|f| {
            let compact = up.replace(' ', "");
            compact.contains(&format!("PROP(\"{}\")", f.to_ascii_uppercase()))
        }),
    }
}

/// The names of other shapes formula `src` refers to: SHAPE("…"; "name"), PROP("…"; "name").
fn formula_refs(src: &str) -> Vec<String> {
    let up = src.to_ascii_uppercase();
    let mut out = Vec::new();
    for f in ["SHAPE(", "PROP("] {
        for (i, _) in up.match_indices(f) {
            if up[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let args = string_args(&src[i + f.len()..]);
            if let Some(name) = args.get(1) {
                out.push(name.clone());
            }
        }
    }
    out
}

/// The leading text arguments of a call ("a"; "b") up to its closing parenthesis.
fn string_args(rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = rest.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        if chars.peek() != Some(&'"') {
            break;
        }
        chars.next();
        let mut s = String::new();
        while let Some(c) = chars.next() {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    s.push('"');
                    continue;
                }
                break;
            }
            s.push(c);
        }
        out.push(s);
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        match chars.next() {
            Some(';' | ',') => continue,
            _ => break,
        }
    }
    out
}

/// Names of the shapes whose formulas refer to each other in a loop.
fn loop_names(census: &Census, formulas_of: &dyn Fn(u64) -> Option<std::collections::BTreeMap<String, String>>) -> Vec<String> {
    use std::collections::HashMap;
    let mut edges: HashMap<String, Vec<String>> = HashMap::new();
    for it in &census.items {
        let Some(f) = formulas_of(it.id) else { continue };
        let refs: Vec<String> = f.values().flat_map(|v| formula_refs(v)).map(|n| n.trim().to_lowercase()).collect();
        if !refs.is_empty() {
            edges.entry(it.name.trim().to_lowercase()).or_default().extend(refs);
        }
    }
    let mut looped = Vec::new();
    for start in edges.keys() {
        // Can `start` reach itself?
        let mut seen: Vec<&String> = Vec::new();
        let mut todo: Vec<&String> = edges.get(start).map(|v| v.iter().collect()).unwrap_or_default();
        while let Some(n) = todo.pop() {
            if n == start {
                looped.push(start.clone());
                break;
            }
            if seen.contains(&n) {
                continue;
            }
            seen.push(n);
            if let Some(next) = edges.get(n) {
                todo.extend(next.iter());
            }
        }
    }
    looped
}

fn has_fields(s: &Shape) -> bool {
    s.rich.has_fields() || s.children.iter().any(has_fields)
}

/// The fields `rows` on a shape that had `data`: renamed ones keep their values unless the window
/// set one, `removed` go, fields the window did not know stay.
fn apply_rows(data: &[DataField], rows: &[Row], removed: &[String]) -> Vec<DataField> {
    let mut out: Vec<DataField> = Vec::new();
    for r in rows {
        let mut f = r.f.clone();
        let old = r.orig.as_ref().and_then(|o| data.iter().find(|d| d.name == *o)).or_else(|| data.iter().find(|d| d.name == f.name));
        if let Some(o) = old
            && !r.value_set
        {
            f.value = o.value.clone();
        }
        out.push(f);
    }
    for d in data {
        let known = rows.iter().any(|r| r.orig.as_deref() == Some(d.name.as_str()) || r.f.name == d.name);
        if !known && !removed.contains(&d.name) {
            out.push(d.clone());
        }
    }
    out
}

/// Whether `s` or a member has fields linked to a data set.
fn linked(s: &Shape) -> bool {
    s.data.iter().any(|f| f.set.is_some()) || s.children.iter().any(linked)
}

/// Bring the fields of `s` (and its members) linked to the sets in `changed` up to their new
/// definitions (values stay; new fields come with the set's value, removed ones go); fields of
/// `gone` sets are unlinked.
fn sync_sets(s: &mut Shape, changed: &[(u32, Vec<Row>)], gone: &[u32]) {
    for f in &mut s.data {
        if f.set.is_some_and(|i| gone.contains(&i)) {
            f.set = None;
        }
    }
    for (sid, rows) in changed {
        if !s.data.iter().any(|f| f.set == Some(*sid)) {
            continue;
        }
        let mut out: Vec<DataField> = Vec::new();
        for f in &s.data {
            if f.set != Some(*sid) {
                out.push(f.clone());
                continue;
            }
            // Found again by its name before the change.
            if let Some(r) = rows.iter().find(|r| r.orig.as_deref() == Some(f.name.as_str())) {
                let mut n = r.f.clone();
                n.value = f.value.clone();
                n.set = Some(*sid);
                out.push(n);
            }
        }
        for r in rows {
            if !out.iter().any(|f| f.set == Some(*sid) && f.name == r.f.name) && !out.iter().any(|f| f.name.eq_ignore_ascii_case(&r.f.name)) {
                let mut n = r.f.clone();
                n.set = Some(*sid);
                out.push(n);
            }
        }
        s.data = out;
    }
    for c in &mut s.children {
        sync_sets(c, changed, gone);
    }
}

/// A field name not yet in `rows`.
fn unique_name(rows: &[Row], want: &str, skip: usize) -> String {
    let base = data_name(want);
    let taken = |n: &str| rows.iter().enumerate().any(|(i, r)| i != skip && r.f.name.eq_ignore_ascii_case(n));
    if !taken(&base) {
        return base;
    }
    (2..1000).map(|k| format!("{base}_{k}")).find(|n| !taken(n)).unwrap_or(base)
}

fn census_add(
    out: &mut Vec<Item>,
    s: &Shape,
    page: usize,
    page_name: &str,
    layers: &crate::sheet::Layers,
    masters: &[crate::stencil::Master],
    name: &dyn Fn(&Shape) -> String,
) {
    let master_id = s.master.clone().unwrap_or_default();
    let master = masters.iter().find(|m| m.id == master_id).map(|m| m.name.clone()).unwrap_or_default();
    out.push(Item {
        page,
        page_name: page_name.to_string(),
        id: s.id,
        name: name(s),
        master,
        master_id,
        layers: s.layers.iter().filter_map(|i| layers.get(*i).map(|l| l.name.clone())).collect(),
        data: s.data.clone(),
        kind: kind_key(s),
        w: s.w,
        h: s.h,
        angle: s.angle,
        special: s.special.clone(),
    });
    for c in &s.children {
        census_add(out, c, page, page_name, layers, masters, name);
    }
}

impl ShapeApp {
    /// Every shape of the drawing (members of groups too), page by page.
    pub(crate) fn census(&self) -> Census {
        let mut items = Vec::new();
        let name = |s: &Shape| self.shape_name(s);
        for (i, p) in self.pages.iter().enumerate() {
            let (shapes, layers) = if i == self.current { (&self.shapes, &self.page.layers) } else { (&p.shapes, &p.settings.layers) };
            for s in shapes {
                census_add(&mut items, s, i, &p.name, layers, &self.doc_masters, &name);
            }
        }
        Census { items }
    }

    /// The value of text field `f` in shape `s` on page `page`.
    /// The value of `formula` for shape `s`.
    fn formula_value(&self, s: &Shape, formula: &str, cx: &Cx) -> Value {
        let env = ShapeEnv {
            s,
            name: self.shape_name(s),
            master: self.master_name(s).unwrap_or_default(),
            layers: s.layers.iter().filter_map(|i| cx.layers.get(*i).map(|l| l.name.clone())).collect::<Vec<_>>().join(", "),
            kind: self.t(&format!("kind.{}", kind_key(s))),
            page: cx.page,
            props: &self.doc,
            now: cx.now,
            census: cx.census,
            page_no: cx.page_no,
        };
        formula::eval(formula, &env)
    }

    /// Work out the formulas of `s` (and its members) and put the results into its properties.
    /// `errs` gets each row's shown value or error (active page only); `looped`: names of shapes
    /// in a loop of references.
    fn apply_formulas(&self, s: &mut Shape, cx: &Cx, errs: &mut Option<&mut std::collections::HashMap<(u64, String), Result<String, String>>>, looped: &[String], skip_text: Option<u64>) {
        for c in &mut s.children {
            self.apply_formulas(c, cx, errs, looped, skip_text);
        }
        if s.formulas.is_empty() {
            s.hidden = false;
            return;
        }
        let comma = !self.doc.english;
        let name = self.shape_name(s);
        let in_loop = looped.iter().any(|n| n.eq_ignore_ascii_case(&name));
        let rows: Vec<(String, String)> = s.formulas.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut hidden = false;
        for (key, src) in rows {
            if src.trim().is_empty() {
                continue;
            }
            let result: Result<String, String> = if self_reference(&key, &src) {
                Err(self.t("fx.self"))
            } else if in_loop && !formula_refs(&src).is_empty() {
                Err(self.t("fx.loop"))
            } else {
                let me = s.clone();
                match self.formula_value(&me, &src, cx) {
                    Value::Err(e) => Err(e),
                    v => apply_value(s, &key, &v, comma, skip_text, &mut hidden).map(|()| v.text(comma)).map_err(|k| self.t(k)),
                }
            };
            if let Some(map) = errs.as_deref_mut() {
                map.insert((s.id, key), result);
            }
        }
        s.hidden = hidden;
    }

    /// Bring the formulas of all shapes up to date (each frame, like the text fields).
    pub(crate) fn refresh_formulas(&mut self) {
        fn any(s: &[Shape]) -> bool {
            s.iter().any(|x| !x.formulas.is_empty() || x.hidden || any(&x.children))
        }
        if !any(&self.shapes) && !self.pages.iter().enumerate().any(|(i, p)| i != self.current && any(&p.shapes)) {
            if !self.formula_results.is_empty() {
                self.formula_results.clear();
            }
            return;
        }
        let now = now_secs();
        let census = self.census();
        let looped = loop_names(&census, &|id| self.find_shape_anywhere(id));
        let skip = self.text_edit.as_ref().map(|t| t.0);
        let info = self.page_info();
        let layers = self.page.layers.clone();
        let cx = Cx { page: &info, layers: &layers, now, census: &census, page_no: self.current };
        let mut results = std::collections::HashMap::new();
        let mut shapes = std::mem::take(&mut self.shapes);
        for s in shapes.iter_mut() {
            self.apply_formulas(s, &cx, &mut Some(&mut results), &looped, skip);
        }
        self.shapes = shapes;
        self.formula_results = results;
        for i in 0..self.pages.len() {
            if i == self.current || !self.pages.get(i).is_some_and(|p| any(&p.shapes)) {
                continue;
            }
            let Some(p) = self.pages.get_mut(i) else { continue };
            let mut shapes = std::mem::take(&mut p.shapes);
            let settings = p.settings.clone();
            let info = self.page_info_for(i, &settings);
            let cx = Cx { page: &info, layers: &settings.layers, now, census: &census, page_no: i };
            for s in shapes.iter_mut() {
                self.apply_formulas(s, &cx, &mut None, &looped, None);
            }
            if let Some(p) = self.pages.get_mut(i) {
                p.shapes = shapes;
            }
        }
    }

    /// The formulas of shape `id` (on any page, members of groups too), by id.
    fn find_shape_anywhere(&self, id: u64) -> Option<std::collections::BTreeMap<String, String>> {
        fn find(s: &[Shape], id: u64) -> Option<&Shape> {
            s.iter().find_map(|x| if x.id == id { Some(x) } else { find(&x.children, id) })
        }
        find(&self.shapes, id).or_else(|| self.pages.iter().find_map(|p| find(&p.shapes, id))).map(|s| s.formulas.clone())
    }

    fn field_text(&self, s: &Shape, f: &TextField, cx: &Cx) -> String {
        let env = ShapeEnv {
            s,
            name: self.shape_name(s),
            master: self.master_name(s).unwrap_or_default(),
            layers: s.layers.iter().filter_map(|i| cx.layers.get(*i).map(|l| l.name.clone())).collect::<Vec<_>>().join(", "),
            kind: self.t(&format!("kind.{}", kind_key(s))),
            page: cx.page,
            props: &self.doc,
            now: cx.now,
            census: cx.census,
            page_no: cx.page_no,
        };
        formula::format_value(&formula::eval(&f.formula, &env), &f.format, !self.doc.english)
    }

    fn refresh_shape(&self, s: &mut Shape, cx: &Cx, skip: Option<u64>) -> bool {
        let mut changed = false;
        if s.rich.has_fields() && Some(s.id) != skip {
            let me = s.clone();
            let mut text = s.text.clone();
            let mut rich = s.rich.clone();
            if rich.refresh_fields(&mut text, &|f| self.field_text(&me, f, cx)) {
                s.text = text;
                s.rich = rich;
                changed = true;
            }
        }
        for c in &mut s.children {
            changed |= self.refresh_shape(c, cx, skip);
        }
        changed
    }

    /// Bring the values of all text fields up to date (each frame, before protection is held).
    pub(crate) fn refresh_fields(&mut self) {
        if !self.shapes.iter().any(has_fields) && !self.pages.iter().enumerate().any(|(i, p)| i != self.current && p.shapes.iter().any(has_fields)) {
            return;
        }
        let now = now_secs();
        let skip = self.text_edit.as_ref().map(|t| t.0);
        let info = self.page_info();
        let layers = self.page.layers.clone();
        let census = self.census();
        let cx = Cx { page: &info, layers: &layers, now, census: &census, page_no: self.current };
        let mut shapes = std::mem::take(&mut self.shapes);
        let mut changed: Vec<u64> = Vec::new();
        for s in shapes.iter_mut().filter(|s| has_fields(s)) {
            if self.refresh_shape(s, &cx, skip) {
                changed.push(s.id);
            }
        }
        self.shapes = shapes;
        // A field is not a change protection holds back.
        for id in changed {
            if let (Some(now_s), Some(w)) = (self.shapes.iter().find(|s| s.id == id).cloned(), self.tsheet.snap.iter_mut().find(|s| s.id == id)) {
                copy_text(&now_s, w);
            }
        }
        for i in 0..self.pages.len() {
            if i == self.current || !self.pages.get(i).is_some_and(|p| p.shapes.iter().any(has_fields)) {
                continue;
            }
            let Some(p) = self.pages.get_mut(i) else { continue };
            let mut shapes = std::mem::take(&mut p.shapes);
            let settings = p.settings.clone();
            let info = self.page_info_for(i, &settings);
            let cx = Cx { page: &info, layers: &settings.layers, now, census: &census, page_no: i };
            for s in shapes.iter_mut().filter(|s| has_fields(s)) {
                self.refresh_shape(s, &cx, None);
            }
            if let Some(p) = self.pages.get_mut(i) {
                p.shapes = shapes;
            }
        }
    }

    /// Run a command of this module; false if it is not one.
    pub(crate) fn run_data(&mut self, id: &str) -> bool {
        match id {
            "data.define" => self.open_define(),
            "data.window" => self.bars.reveal(crate::sidebar::Content::ShapeData),
            "insert.field" => {
                let target = self.text_edit.as_ref().map(|t| t.0).or_else(|| (self.sel.len() == 1).then(|| self.sel.first().copied()).flatten());
                match target {
                    Some(id) => self.tdata.field = Some(FieldDlg { id, cat: 0, item: None, formula: String::new(), format: String::new() }),
                    None => self.set_status(self.t("data.need_one")),
                }
            }
            _ => return false,
        }
        true
    }

    fn open_define(&mut self) {
        let sel = self.selected_shapes();
        let mut rows: Vec<Row> = Vec::new();
        for s in &sel {
            for d in &s.data {
                if !rows.iter().any(|r| r.f.name == d.name) {
                    rows.push(Row::fresh(d.clone()));
                }
            }
        }
        let before = rows.iter().map(|r| r.f.name.clone()).collect();
        let master = match sel.first().and_then(|s| s.master.clone()) {
            Some(m) if sel.iter().all(|s| s.master.as_deref() == Some(m.as_str())) => {
                self.doc_masters.iter().find(|x| x.id == m).map(|x| (x.id.clone(), x.name.clone()))
            }
            _ => None,
        };
        let sets = self.data_sets.iter().map(|d| (d.id, d.name.clone(), d.fields.iter().cloned().map(Row::fresh).collect())).collect();
        let tab = u8::from(sel.is_empty());
        self.tdata.define = Some(DefineDlg {
            tab,
            ids: sel.iter().map(|s| s.id).collect(),
            rows,
            before,
            at: 0,
            master,
            to_master: false,
            sets,
            set_at: 0,
            set_row: 0,
            new_set: String::new(),
        });
    }

    /// The windows of this module.
    pub(crate) fn data_windows(&mut self, ctx: &egui::Context) {
        self.data_define_window(ctx);
        self.field_window(ctx);
    }

    /// The fields of a list (left) and the chosen one (right); whether something changed.
    fn rows_editor(ui: &mut Ui, lang: crate::Lang, salt: &str, rows: &mut Vec<Row>, at: &mut usize, sets: &[(u32, String)]) {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(170.0);
                egui::ScrollArea::vertical().auto_shrink([false, true]).id_salt((salt, "list")).max_height(260.0).show(ui, |ui| {
                    if rows.is_empty() {
                        ui.label(RichText::new(tr(lang, "data.no_fields")).small().weak());
                    }
                    for (i, r) in rows.iter().enumerate() {
                        let shown = if r.f.label.trim().is_empty() { r.f.name.clone() } else { r.f.label.clone() };
                        if ui.selectable_label(*at == i, shown).clicked() {
                            *at = i;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.small_button(tr(lang, "data.new_field")).clicked() {
                        let label = tr(lang, "data.new_label").to_string();
                        let name = unique_name(rows, &label, usize::MAX);
                        rows.push(Row { f: DataField { name, label, ..Default::default() }, orig: None, value_set: true });
                        *at = rows.len() - 1;
                    }
                    if ui.add_enabled(*at < rows.len(), egui::Button::new(tr(lang, "data.remove")).small()).clicked() {
                        rows.remove(*at);
                        *at = (*at).min(rows.len().saturating_sub(1));
                    }
                    let up = *at > 0 && *at < rows.len();
                    if crate::widgets::icon_button(ui, "chevron-up", up).on_hover_text(tr(lang, "data.up")).clicked() && up {
                        rows.swap(*at, *at - 1);
                        *at -= 1;
                    }
                    let down = *at + 1 < rows.len();
                    if crate::widgets::icon_button(ui, "chevron-down", down).on_hover_text(tr(lang, "data.down")).clicked() && down {
                        rows.swap(*at, *at + 1);
                        *at += 1;
                    }
                });
            });
            ui.add_space(12.0);
            let names: Vec<String> = rows.iter().map(|r| r.f.name.clone()).collect();
            let Some(r) = rows.get_mut(*at) else { return };
            ui.vertical(|ui| {
                egui::Grid::new((salt, "grid")).num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label(tr(lang, "data.label"));
                    let old_label = r.f.label.clone();
                    if ui.add(egui::TextEdit::singleline(&mut r.f.label).desired_width(220.0)).changed()
                        && (r.f.name == data_name(&old_label) || r.f.name.is_empty())
                    {
                        // The name follows the label until it is changed by hand.
                        let want = data_name(&r.f.label);
                        let taken = names.iter().enumerate().any(|(i, n)| i != *at && n.eq_ignore_ascii_case(&want));
                        if !taken {
                            r.f.name = want;
                        }
                    }
                    ui.end_row();
                    ui.label(tr(lang, "data.name"));
                    let mut n = r.f.name.clone();
                    if ui.add(egui::TextEdit::singleline(&mut n).desired_width(220.0)).on_hover_text(tr(lang, "data.name_tip")).changed() {
                        let n = data_name(&n);
                        if !names.iter().enumerate().any(|(i, x)| i != *at && x.eq_ignore_ascii_case(&n)) {
                            r.f.name = n;
                        }
                    }
                    ui.end_row();
                    ui.label(tr(lang, "data.kind"));
                    let kind = usize::try_from(r.f.kind).unwrap_or(0).min(7);
                    egui::ComboBox::from_id_salt((salt, "kind")).width(220.0).selected_text(tr(lang, KINDS[kind])).show_ui(ui, |ui| {
                        for (k, t) in KINDS.iter().enumerate() {
                            if ui.selectable_label(kind == k, tr(lang, t)).clicked() && kind != k {
                                r.f.kind = k as i32;
                                r.f.format = match k {
                                    5 => DATE_PICS[0].into(),
                                    7 => formula::number_picture(2, "€"),
                                    6 => formula::number_picture(0, "h"),
                                    _ => String::new(),
                                };
                                r.f.unit.clear();
                            }
                        }
                    });
                    ui.end_row();
                    match r.f.kind {
                        1 | 4 => {
                            ui.label(tr(lang, "data.list"));
                            ui.add(egui::TextEdit::singleline(&mut r.f.format).desired_width(220.0)).on_hover_text(tr(lang, "data.list_tip"));
                            ui.end_row();
                        }
                        2 | 6 | 7 => match formula::picture_parts(&r.f.format) {
                            Some((mut places, mut unit)) => {
                                ui.label(tr(lang, "data.places"));
                                let a = ui.add(egui::DragValue::new(&mut places).range(0..=10)).changed();
                                ui.end_row();
                                ui.label(tr(lang, "data.unit"));
                                let b = ui.add(egui::TextEdit::singleline(&mut unit).desired_width(80.0)).changed();
                                ui.end_row();
                                if a || b {
                                    r.f.format = formula::number_picture(places, &unit);
                                }
                            }
                            None => {
                                ui.label(tr(lang, "data.format"));
                                ui.add(egui::TextEdit::singleline(&mut r.f.format).desired_width(220.0));
                                ui.end_row();
                            }
                        },
                        5 => {
                            ui.label(tr(lang, "data.format"));
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut r.f.format).desired_width(150.0));
                                let b = crate::widgets::icon_button(ui, "chevron-down", true).on_hover_text(tr(lang, "data.choose"));
                                egui::Popup::menu(&b).show(|ui| {
                                    for p in DATE_PICS {
                                        if ui.selectable_label(r.f.format == p, p).clicked() {
                                            r.f.format = p.into();
                                            ui.close();
                                        }
                                    }
                                });
                            });
                            ui.end_row();
                        }
                        3 => {}
                        _ => {
                            ui.label(tr(lang, "data.format"));
                            ui.add(egui::TextEdit::singleline(&mut r.f.format).desired_width(220.0)).on_hover_text(tr(lang, "data.format_tip"));
                            ui.end_row();
                        }
                    }
                    ui.label(tr(lang, "data.value"));
                    if r.f.kind == 3 {
                        let mut v = data_value(&r.f).truth();
                        if ui.checkbox(&mut v, "").changed() {
                            r.f.value = (if v { "TRUE" } else { "FALSE" }).into();
                            r.value_set = true;
                        }
                    } else if ui
                        .add(egui::TextEdit::singleline(&mut r.f.value).desired_width(220.0))
                        .on_hover_text(tr(lang, "data.value_tip"))
                        .changed()
                    {
                        r.value_set = true;
                    }
                    ui.end_row();
                    ui.label(tr(lang, "data.prompt"));
                    ui.add(egui::TextEdit::singleline(&mut r.f.prompt).desired_width(220.0)).on_hover_text(tr(lang, "data.prompt_tip"));
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut r.f.invisible, tr(lang, "data.invisible"));
                    ui.end_row();
                    // Where it comes from, while it stays linked.
                    if let Some(sid) = r.f.set {
                        let name = sets.iter().find(|(i, _)| *i == sid).map(|(_, n)| n.clone()).unwrap_or_default();
                        ui.label(tr(lang, "data.from_set"));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(name).strong());
                            if ui.small_button(tr(lang, "data.unlink")).on_hover_text(tr(lang, "data.unlink_tip")).clicked() {
                                r.f.set = None;
                            }
                        });
                        ui.end_row();
                    }
                });
            });
        });
    }

    fn data_define_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tdata.define.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        egui::Window::new(tr(lang, "data.define_title"))
            .id(egui::Id::new("sp_data_define"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!d.ids.is_empty(), |ui| {
                        ui.selectable_value(&mut d.tab, 0, tr(lang, "data.tab_shapes"));
                    });
                    ui.selectable_value(&mut d.tab, 1, tr(lang, "data.tab_sets"));
                });
                ui.separator();
                if d.tab == 0 {
                    let n = d.ids.len();
                    ui.label(RichText::new(tr(lang, "data.for_n").replace("{}", &n.to_string())).small().weak());
                    let names: Vec<(u32, String)> = d.sets.iter().map(|(i, n, _)| (*i, n.clone())).collect();
                    Self::rows_editor(ui, lang, "sp_def_shape", &mut d.rows, &mut d.at, &names);
                    ui.separator();
                    ui.horizontal(|ui| {
                        // A data set adds its fields (those already there stay).
                        let mut add: Option<usize> = None;
                        egui::ComboBox::from_id_salt("sp_def_addset").width(180.0).selected_text(tr(lang, "data.add_set")).show_ui(ui, |ui| {
                            if d.sets.is_empty() {
                                ui.label(RichText::new(tr(lang, "data.no_sets")).weak());
                            }
                            for (i, (_, name, _)) in d.sets.iter().enumerate() {
                                if ui.selectable_label(false, name).clicked() {
                                    add = Some(i);
                                }
                            }
                        });
                        // The fields stay linked to the set.
                        if let Some((sid, _, rows)) = add.and_then(|i| d.sets.get(i)).cloned() {
                            for r in rows {
                                match d.rows.iter_mut().find(|x| x.f.name.eq_ignore_ascii_case(&r.f.name)) {
                                    Some(x) => x.f.set = Some(sid),
                                    None => {
                                        let mut f = r.f.clone();
                                        f.set = Some(sid);
                                        d.rows.push(Row { f, orig: None, value_set: true });
                                    }
                                }
                            }
                        }
                        ui.add(egui::TextEdit::singleline(&mut d.new_set).desired_width(120.0).hint_text(tr(lang, "data.set_name")));
                        if ui.add_enabled(!d.new_set.trim().is_empty() && !d.rows.is_empty(), egui::Button::new(tr(lang, "data.save_set"))).clicked()
                        {
                            let name = d.new_set.trim().chars().take(100).collect::<String>();
                            let rows: Vec<Row> = d.rows.iter().map(|r| Row::fresh(DataField { set: None, ..r.f.clone() })).collect();
                            let sid = match d.sets.iter_mut().find(|(_, n, _)| *n == name) {
                                Some(s) => {
                                    s.2 = rows;
                                    s.0
                                }
                                None => {
                                    let sid = d.sets.iter().map(|x| x.0).max().unwrap_or(0) + 1;
                                    d.sets.push((sid, name, rows));
                                    sid
                                }
                            };
                            // The shapes are linked to the new set.
                            for r in &mut d.rows {
                                r.f.set = Some(sid);
                            }
                            d.new_set.clear();
                        }
                    });
                    if let Some((_, name)) = &d.master {
                        ui.checkbox(&mut d.to_master, tr(lang, "data.to_master").replace("{}", name));
                    }
                } else {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            for (i, (_, name, _)) in d.sets.iter().enumerate() {
                                if ui.selectable_label(d.set_at == i, name).clicked() {
                                    d.set_at = i;
                                    d.set_row = 0;
                                }
                            }
                            if d.sets.is_empty() {
                                ui.label(RichText::new(tr(lang, "data.no_sets")).small().weak());
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button(tr(lang, "data.new_set")).clicked() {
                                    let base = tr(lang, "data.set_prefix").to_string();
                                    let name =
                                        (1..1000).map(|k| format!("{base} {k}")).find(|n| !d.sets.iter().any(|(_, x, _)| x == n)).unwrap_or(base);
                                    let sid = d.sets.iter().map(|x| x.0).max().unwrap_or(0) + 1;
                                    d.sets.push((sid, name, Vec::new()));
                                    d.set_at = d.sets.len() - 1;
                                    d.set_row = 0;
                                }
                                if ui.add_enabled(d.set_at < d.sets.len(), egui::Button::new(tr(lang, "data.remove")).small()).clicked() {
                                    d.sets.remove(d.set_at);
                                    d.set_at = d.set_at.min(d.sets.len().saturating_sub(1));
                                }
                            });
                        });
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            let (set_at, mut set_row) = (d.set_at, d.set_row);
                            if let Some((_, name, rows)) = d.sets.get_mut(set_at) {
                                ui.horizontal(|ui| {
                                    ui.label(tr(lang, "data.set_name"));
                                    ui.add(egui::TextEdit::singleline(name).desired_width(200.0));
                                });
                                Self::rows_editor(ui, lang, "sp_def_set", rows, &mut set_row, &[]);
                            }
                            d.set_row = set_row;
                        });
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.button(tr(lang, "dlg.ok")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
        if ok {
            self.define_done(&d);
        }
        self.tdata.define = if ok || cancel || !open { None } else { Some(d) };
    }

    fn define_done(&mut self, d: &DefineDlg) {
        self.remember();
        let removed: Vec<String> = d.before.iter().filter(|n| !d.rows.iter().any(|r| r.orig.as_deref() == Some(n.as_str()))).cloned().collect();
        let sources = self.sources.clone();
        for s in self.shapes.iter_mut().filter(|s| d.ids.contains(&s.id)) {
            let old = std::mem::take(&mut s.data);
            s.data = apply_rows(&old, &d.rows, &removed);
            // Fields of a linked table stay, with the table's values.
            for f in old.iter().filter(|f| crate::link::from_table(s, &sources, &f.name)).cloned().collect::<Vec<_>>() {
                let locked = crate::link::locked(s, &sources, &f.name);
                match s.data.iter_mut().find(|x| x.name == f.name) {
                    Some(x) if locked => x.value = f.value,
                    Some(_) => {}
                    None => s.data.push(f),
                }
            }
        }
        // The master gets the definitions (with the values given here), its copies the new
        // fields; values already there stay.
        if d.to_master
            && let Some((mid, _)) = &d.master
        {
            if let Some(m) = self.doc_masters.iter_mut().find(|m| m.id == *mid) {
                let keep: Vec<Row> = d.rows.iter().map(|r| Row { value_set: true, ..r.clone() }).collect();
                m.shape.data = apply_rows(&m.shape.data, &keep, &removed);
            }
            let kept: Vec<Row> = d.rows.iter().map(|r| Row { value_set: false, ..r.clone() }).collect();
            let fix = |s: &mut Shape| {
                if s.master.as_deref() == Some(mid.as_str()) && !d.ids.contains(&s.id) {
                    let mut v = apply_rows(&s.data, &kept, &removed);
                    // New fields take the master's value.
                    for f in &mut v {
                        if !s.data.iter().any(|x| x.name == f.name)
                            && let Some(r) = d.rows.iter().find(|r| r.f.name == f.name)
                        {
                            f.value = r.f.value.clone();
                        }
                    }
                    s.data = v;
                }
            };
            self.shapes.iter_mut().for_each(&fix);
            for p in &mut self.pages {
                p.shapes.iter_mut().for_each(&fix);
            }
        }
        // Changed data sets reach the shapes linked to them; fields of deleted sets stay, unlinked.
        let gone: Vec<u32> = self.data_sets.iter().map(|x| x.id).filter(|i| !d.sets.iter().any(|(k, _, _)| k == i)).collect();
        let changed: Vec<(u32, Vec<Row>)> = d
            .sets
            .iter()
            .filter(|(i, _, rows)| {
                self.data_sets.iter().find(|x| x.id == *i).is_none_or(|x| x.fields != rows.iter().map(|r| r.f.clone()).collect::<Vec<_>>())
            })
            .map(|(i, _, rows)| (*i, rows.clone()))
            .collect();
        if !gone.is_empty() || !changed.is_empty() {
            let sync = |s: &mut Shape| sync_sets(s, &changed, &gone);
            self.shapes.iter_mut().for_each(&sync);
            let cur = self.current;
            for (i, p) in self.pages.iter_mut().enumerate() {
                if i != cur && p.shapes.iter().any(|s| linked(s)) {
                    p.history.push(p.shapes.clone());
                    p.shapes.iter_mut().for_each(&sync);
                }
            }
        }
        self.data_sets = d
            .sets
            .iter()
            .map(|(id, name, rows)| DataSet { id: *id, name: name.clone(), fields: rows.iter().map(|r| r.f.clone()).collect() })
            .collect();
    }

    /// The Shape-Daten content of the sidebar: the values of the selected shapes.
    pub(crate) fn data_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let sel = self.selected_shapes();
        if sel.is_empty() {
            ui.label(RichText::new(tr(lang, "fmt.nosel")).small().weak());
            return;
        }
        let ids: Vec<u64> = sel.iter().map(|s| s.id).collect();
        // The fields all selected shapes have.
        let fields: Vec<DataField> = sel
            .first()
            .map(|f| f.data.iter().filter(|d| !d.invisible && sel.iter().all(|s| s.data.iter().any(|x| x.name == d.name))).cloned().collect())
            .unwrap_or_default();
        if fields.is_empty() {
            ui.label(RichText::new(tr(lang, "data.none_here")).small().weak());
        }
        let comma = !self.doc.english;
        let mut set: Option<(String, String, Vec<u64>)> = None;
        egui::Grid::new("sp_data_values").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            for d in &fields {
                let label = if d.label.trim().is_empty() { d.name.clone() } else { d.label.clone() };
                // Changed here and not written back into its table yet.
                let own = sel.iter().find_map(|s| self.own_change(s, &d.name));
                let mut r = match own {
                    Some(_) => ui.colored_label(crate::dbwrite::VIOLET, &label),
                    None => ui.label(&label),
                };
                if let Some(v) = own {
                    r = r.on_hover_text(tr(lang, "db.own_tip").replace("{}", if v.is_empty() { tr(lang, "db.place_empty") } else { &v }));
                }
                if !d.prompt.trim().is_empty() {
                    r.on_hover_text(&d.prompt);
                }
                // A field a linked table fills in is changed there.
                let kept = sel.iter().any(|s| self.field_locked(s, &d.name));
                let mixed = sel.iter().any(|s| s.data.iter().find(|x| x.name == d.name).is_some_and(|x| x.value != d.value));
                let options: Vec<String> = d.format.split(';').map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
                if kept {
                    let shown = if mixed {
                        tr(lang, "data.mixed").to_string()
                    } else {
                        match data_value(d) {
                            Value::Bool(b) => tr(lang, if b { "db.yes" } else { "db.no" }).to_string(),
                            Value::Num(x) => formula::format_value(&Value::Num(x), &formula::picture_parts(&d.format).map(|(p, _)| formula::number_picture(p, "")).unwrap_or_default(), comma),
                            Value::Date(t) => formula::format_value(&Value::Date(t), if d.format.trim().is_empty() { DATE_PICS[0] } else { &d.format }, comma),
                            _ => d.value.clone(),
                        }
                    };
                    ui.horizontal(|ui| {
                        crate::widgets::icon_button(ui, "link-2", true).on_hover_text(tr(lang, "db.field_kept"));
                        ui.add(egui::Label::new(shown).wrap());
                    });
                    ui.end_row();
                    continue;
                }
                match d.kind {
                    3 => {
                        let mut v = data_value(d).truth();
                        if ui.add(egui::Checkbox::new(&mut v, "").indeterminate(mixed)).changed() {
                            set = Some((d.name.clone(), (if v { "TRUE" } else { "FALSE" }).into(), ids.clone()));
                        }
                    }
                    1 => {
                        let shown = if mixed { "…".to_string() } else { d.value.clone() };
                        egui::ComboBox::from_id_salt(("sp_data_list", &d.name)).width(150.0).selected_text(shown).show_ui(ui, |ui| {
                            for o in &options {
                                if ui.selectable_label(!mixed && d.value == *o, o).clicked() {
                                    set = Some((d.name.clone(), o.clone(), ids.clone()));
                                }
                            }
                        });
                    }
                    _ => {
                        // What the field shows; typed text is taken when the field is left.
                        let shown = if mixed {
                            String::new()
                        } else {
                            match d.kind {
                                2 | 6 | 7 => data_value(d).num().map_or_else(
                                    || d.value.clone(),
                                    |x| {
                                        formula::format_value(
                                            &Value::Num(x),
                                            &formula::picture_parts(&d.format).map(|(p, _)| formula::number_picture(p, "")).unwrap_or_default(),
                                            comma,
                                        )
                                    },
                                ),
                                5 => match data_value(d) {
                                    Value::Date(t) => formula::format_value(
                                        &Value::Date(t),
                                        if d.format.trim().is_empty() { DATE_PICS[0] } else { &d.format },
                                        comma,
                                    ),
                                    _ => d.value.clone(),
                                },
                                _ => d.value.clone(),
                            }
                        };
                        let mut buf = match &self.tdata.edit {
                            Some((k, b, _)) if *k == d.name => b.clone(),
                            _ => shown.clone(),
                        };
                        ui.horizontal(|ui| {
                            let w = if d.kind == 4 { 124.0 } else { 150.0 };
                            let r = if buf.trim_start().starts_with('=') {
                                let out = crate::fxhelp::formula_edit(ui, lang, &mut buf, egui::Id::new(("sp_tdata_val", d.name.as_str())), w - 22.0, true);
                                if out.inserted {
                                    self.tdata.edit = Some((d.name.clone(), buf.clone(), ids.clone()));
                                }
                                out.resp
                            } else {
                                ui.add(egui::TextEdit::singleline(&mut buf).id(egui::Id::new(("sp_tdata_val", d.name.as_str()))).desired_width(w).hint_text(if mixed {
                                    tr(lang, "data.mixed")
                                } else {
                                    ""
                                }))
                            };
                            if r.has_focus() {
                                self.tdata.edit = Some((d.name.clone(), buf.clone(), ids.clone()));
                            }
                            if r.lost_focus()
                                && let Some((_, _, for_ids)) = self.tdata.edit.take()
                                && (buf != shown || mixed && !buf.is_empty())
                            {
                                set = Some((d.name.clone(), buf.clone(), for_ids));
                            }
                            if d.kind == 4 {
                                let b = crate::widgets::icon_button(ui, "chevron-down", true).on_hover_text(tr(lang, "data.choose"));
                                egui::Popup::menu(&b).show(|ui| {
                                    for o in &options {
                                        if ui.selectable_label(d.value == *o, o).clicked() {
                                            set = Some((d.name.clone(), o.clone(), ids.clone()));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if matches!(d.kind, 2 | 6 | 7)
                                && let Some((_, unit)) = formula::picture_parts(&d.format)
                                && !unit.is_empty()
                            {
                                ui.label(unit);
                            }
                        });
                    }
                }
                ui.end_row();
            }
        });
        if ui.small_button(tr(lang, "data.define")).clicked() {
            self.run("data.define");
        }
        if let Some((name, value, for_ids)) = set {
            self.set_data_value(&name, &value, &for_ids);
        }
        self.safety_ui(ui);
    }

    /// Give field `name` of shapes `ids` the value typed as `typed` (numbers and dates as Visio
    /// keeps them).
    pub(crate) fn set_data_value(&mut self, name: &str, typed: &str, ids: &[u64]) {
        self.remember();
        let sources = self.sources.clone();
        for s in self.shapes.iter_mut().filter(|s| ids.contains(&s.id)) {
            if crate::link::locked(s, &sources, name) {
                continue;
            }
            if let Some(f) = s.data.iter_mut().find(|x| x.name == name) {
                f.value = match f.kind {
                    2 | 6 | 7 => typed
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                        .map_or_else(|| typed.to_string(), |x| format!("{x}")),
                    5 => formula::parse_date(typed).map_or_else(
                        || typed.to_string(),
                        |t| {
                            let day = (t / 86_400.0).floor() as i64;
                            let (y, m, dd) = crate::frames::civil_from_days(day);
                            let rest = t as i64 - day * 86_400;
                            if rest == 0 {
                                format!("{y:04}-{m:02}-{dd:02}")
                            } else {
                                format!("{y:04}-{m:02}-{dd:02}T{:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
                            }
                        },
                    ),
                    _ => typed.to_string(),
                };
            }
        }
    }

    /// The entries of category `cat` of the field window (text, formula, picture), sorted by name
    /// (in the shape category the data fields first).
    fn field_items(&self, cat: usize, s: &Shape) -> Vec<(String, String, String)> {
        let lang = self.lang;
        let t = |k: &str| tr(lang, k).to_string();
        let f = |a: &str, b: &str, c: &str| (t(a), b.to_string(), c.to_string());
        let q = |x: &str| x.replace('"', "\"\"");
        let by_name = |mut v: Vec<(String, String, String)>| {
            v.sort_by_key(|x| x.0.to_lowercase());
            v
        };
        match cat {
            0 => {
                let mut v = by_name(
                    s.data
                        .iter()
                        .map(|d| (if d.label.trim().is_empty() { d.name.clone() } else { d.label.clone() }, format!("PROP(\"{}\")", q(&d.name)), d.format.clone()))
                        .collect(),
                );
                v.extend(by_name(vec![
                    f("fld.name", "SHAPE(\"name\")", ""),
                    f("fld.id", "SHAPE(\"id\")", ""),
                    f("fld.master", "SHAPE(\"master\")", ""),
                    f("fld.kind", "SHAPE(\"kind\")", ""),
                    f("fld.width", "SHAPE(\"width\")", "0.0\" mm\""),
                    f("fld.height", "SHAPE(\"height\")", "0.0\" mm\""),
                    f("fld.angle", "SHAPE(\"angle\")", "0\"°\""),
                    f("fld.layers", "SHAPE(\"layers\")", ""),
                ]));
                v
            }
            1 => by_name(vec![
                f("fld.pagename", "PAGEPROPERTY(\"pagename\")", ""),
                f("fld.pageno", "PAGEPROPERTY(\"pageno\")", ""),
                f("fld.pages", "PAGEPROPERTY(\"pages\")", ""),
                f("fld.sheet", "PAGEPROPERTY(\"sheet\")", ""),
                f("fld.scale", "PAGEPROPERTY(\"scale\")", ""),
                f("fld.format", "PAGEPROPERTY(\"format\")", ""),
            ]),
            2 => by_name(
                crate::frames::PROP_FIELDS
                .iter()
                .map(|p| p.0)
                .map(|k| (t(&format!("prop.{k}")), format!("DOCPROPERTY(\"{k}\")"), String::new()))
                .chain(self.doc.own.iter().map(|p| (p.name.clone(), format!("DOCPROPERTY(\"{}\")", q(&p.name)), String::new())))
                .chain(std::iter::once(f("fld.filename", "DOCPROPERTY(\"filename\")", "")))
                .chain(["version", "description", "date", "name"].iter().map(|k| (t("fld.revision").replace("{}", &t(&format!("rev.{k}"))), format!("REVISION(1; \"{k}\"; 3)"), String::new())))
                .chain(std::iter::once(f("fld.lang", "LANG(\"Deutsch\"; \"English\")", "")))
                .collect(),
            ),
            3 => vec![f("fld.datetime", "DATETIME(\"now\")", "dd.MM.yyyy HH:mm")],
            4 => {
                // Examples (with the master of this shape, if it has one) and the sums of the
                // number fields of the drawing.
                let m = self.master_name(s).unwrap_or_else(|| t("fld.example_master"));
                let census = self.census();
                let mut sums: Vec<(String, String, String)> = Vec::new();
                let mut seen: Vec<String> = Vec::new();
                for it in &census.items {
                    for d in it.data.iter().filter(|d| matches!(d.kind, 2 | 6 | 7)) {
                        if !seen.contains(&d.name) {
                            seen.push(d.name.clone());
                            let label = if d.label.trim().is_empty() { d.name.clone() } else { d.label.clone() };
                            sums.push((t("fld.sum_field").replace("{}", &label), format!("SUMPROP(\"{}\")", q(&d.name)), d.format.clone()));
                        }
                    }
                }
                let mut v = vec![
                    (t("fld.count_all"), format!("COUNT(\"{}\")", q(&m)), String::new()),
                    (t("fld.count_page"), format!("COUNT(\"{}\"; \"{}\")", q(&m), t("fld.scope_page")), String::new()),
                    (t("fld.count_kind"), format!("COUNTKIND(\"{}\")", t("kind.connector")), String::new()),
                    (t("fld.countif"), t("fld.countif_f"), String::new()),
                    (t("fld.sumif"), t("fld.sumif_f"), String::new()),
                ];
                v.extend(sums);
                by_name(v)
            }
            5 => by_name(vec![
                (t("fld.ex_if"), t("fld.ex_if_f"), String::new()),
                (t("fld.ex_join"), t("fld.ex_join_f"), String::new()),
                (t("fld.ex_calc"), t("fld.ex_calc_f"), String::new()),
                (t("fld.ex_other"), t("fld.ex_other_f"), String::new()),
            ]),
            _ => Vec::new(),
        }
    }

    /// What a counting formula counts in: the whole drawing or only this page; `None` for others.
    fn field_scope(&self, formula: &str) -> Option<String> {
        let up = formula.to_uppercase();
        if !["COUNT", "SUMPROP", "SUMIF"].iter().any(|k| up.contains(k)) {
            return None;
        }
        let page = ["\"SEITE\"", "\"PAGE\"", "\"BLATT\"", "\"SHEET\""].iter().any(|k| up.contains(k));
        Some(self.t(if page { "fld.in_page" } else { "fld.in_drawing" }))
    }

    fn field_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tdata.field.clone() else { return };
        let Some(s) = self.shapes.iter().find(|s| s.id == d.id).cloned() else {
            self.tdata.field = None;
            return;
        };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let cats = ["fld.cat_shape", "fld.cat_page", "fld.cat_doc", "fld.cat_system", "fld.cat_count", "fld.cat_custom"];
        let items = self.field_items(d.cat, &s);
        let info = self.page_info();
        let census = self.census();
        let cx = Cx { page: &info, layers: &self.page.layers, now: now_secs(), census: &census, page_no: self.current };
        let preview = self.field_text(&s, &TextField { id: 0, formula: d.formula.clone(), format: d.format.clone() }, &cx);
        let check = formula::check(&d.formula);
        let scope = self.field_scope(&d.formula);
        egui::Window::new(tr(lang, "insert.field")).id(egui::Id::new("sp_insert_field")).collapsible(false).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        ui.label(RichText::new(tr(lang, "fld.category")).strong());
                        for (i, c) in cats.iter().enumerate() {
                            if ui.selectable_label(d.cat == i, tr(lang, c)).clicked() && d.cat != i {
                                d.cat = i;
                                d.item = None;
                            }
                        }
                    });
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.set_width(230.0);
                        ui.label(RichText::new(tr(lang, "fld.field")).strong());
                        egui::ScrollArea::vertical().auto_shrink([false, true]).id_salt("sp_fld_items").max_height(220.0).show(ui, |ui| {
                            if d.cat == 0 && s.data.is_empty() {
                                ui.label(RichText::new(tr(lang, "data.none_here")).small().weak());
                            }
                            if d.cat == 5 {
                                ui.label(RichText::new(tr(lang, "fld.custom_hint")).small().weak());
                            }
                            for (i, (text, formula, pic)) in items.iter().enumerate() {
                                if ui.selectable_label(d.item == Some(i), text).clicked() {
                                    d.item = Some(i);
                                    d.formula = formula.clone();
                                    d.format = pic.clone();
                                }
                            }
                        });
                    });
                });
                ui.separator();
                egui::Grid::new("sp_fld_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label(tr(lang, "fld.formula"));
                    crate::fxhelp::formula_edit(ui, lang, &mut d.formula, egui::Id::new("sp_fld_formula"), 280.0, false).resp.on_hover_text(tr(lang, "fld.formula_tip"));
                    ui.end_row();
                    ui.label(tr(lang, "data.format"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut d.format).desired_width(200.0)).on_hover_text(tr(lang, "data.format_tip"));
                        let b = crate::widgets::icon_button(ui, "chevron-down", true).on_hover_text(tr(lang, "data.choose"));
                        egui::Popup::menu(&b).show(|ui| {
                            for p in ["", "0", "0.0", "0.00", "0.00\" mm\""].iter().chain(DATE_PICS.iter()) {
                                let shown = if p.is_empty() { tr(lang, "fld.as_is").to_string() } else { (*p).to_string() };
                                if ui.selectable_label(d.format == *p, shown).clicked() {
                                    d.format = (*p).to_string();
                                    ui.close();
                                }
                            }
                        });
                    });
                    ui.end_row();
                    ui.label(tr(lang, "fld.preview"));
                    match &check {
                        Ok(()) => ui.horizontal(|ui| {
                            ui.label(RichText::new(&preview).strong());
                            if let Some(sc) = &scope {
                                ui.label(RichText::new(sc).weak());
                            }
                        })
                        .response,
                        Err(e) => ui.label(RichText::new(format!("{}: {e}", tr(lang, "fld.bad"))).color(egui::Color32::from_rgb(190, 40, 40))),
                    };
                    ui.end_row();
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.add_enabled(check.is_ok() && !d.formula.trim().is_empty(), egui::Button::new(tr(lang, "dlg.ok"))).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            },
        );
        if ok {
            self.put_field(&d, &preview);
        }
        self.tdata.field = if ok || cancel || !open { None } else { Some(d) };
    }

    /// Put the field of window `d` into the edited text at the caret, or at the end of the shape's
    /// text.
    fn put_field(&mut self, d: &FieldDlg, value: &str) {
        if self.revision_cell(d.id) {
            self.set_status(self.t("head.from_versions"));
            return;
        }
        let field =
            |r: &crate::rich::Rich| TextField { id: r.next_field_id(), formula: d.formula.trim().to_string(), format: d.format.trim().to_string() };
        if let Some((id, text, first)) = self.text_edit.clone()
            && id == d.id
        {
            let mut text = text;
            let f = field(&self.tui.rich);
            let at = self.tui.sel.1;
            let end = self.tui.rich.insert_field(&mut text, at, value, f);
            self.text_edit = Some((id, text, first));
            self.tui.sel = (end, end);
            self.tui.caret = Some((end, end));
            self.tui.refocus = true;
            return;
        }
        self.remember();
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == d.id) {
            let f = field(&s.rich);
            let mut text = s.text.clone();
            let at = text.chars().count();
            s.rich.insert_field(&mut text, at, value, f);
            s.text = text;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_drive_shapes() {
        use crate::shapes::Kind;
        let mut a = ShapeApp::new("x", Lang::De);
        let mut p = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        p.name = Some("Pumpe1".into());
        p.data = vec![
            DataField { name: "Status".into(), value: "Störung".into(), ..DataField::default() },
            DataField { name: "U".into(), value: "230".into(), kind: 2, ..DataField::default() },
            DataField { name: "I".into(), value: "2".into(), kind: 2, ..DataField::default() },
            DataField { name: "P".into(), ..DataField::default() },
        ];
        p.formulas.insert("fill".into(), "IF(PROP(\"Status\")=\"Störung\"; RGB(255;0;0); RGB(0;160;0))".into());
        p.formulas.insert("data:P".into(), "PROP(\"U\")*PROP(\"I\")".into());
        p.formulas.insert("visible".into(), "PROP(\"Status\")<>\"aus\"".into());
        p.formulas.insert("width".into(), "WIDTH*2".into());
        a.add_shape(p, false);
        let mut q = Shape::from_drag(0, Kind::Rect, (40.0, 0.0), (50.0, 10.0));
        q.formulas.insert("height".into(), "SHAPE(\"width\"; \"Pumpe1\")".into());
        a.add_shape(q, false);
        a.refresh_formulas();
        a.refresh_formulas();
        let p = &a.shapes[0];
        assert_eq!(p.style.fill, Some([255, 0, 0]));
        assert_eq!(p.data[3].value, "460");
        assert!(!p.hidden);
        assert!((p.w - 20.0).abs() < 1e-9, "a formula on its own width is refused");
        assert!(matches!(a.formula_results.get(&(p.id, "width".into())), Some(Err(_))));
        assert!((a.shapes[1].h - 20.0).abs() < 1e-9, "the width of another shape");
        a.shapes[0].data[0].value = "aus".into();
        a.refresh_formulas();
        assert!(a.shapes[0].hidden);
        assert_eq!(a.shapes[0].style.fill, Some([0, 160, 0]));
        // A loop between two shapes is shown, not worked out.
        let (ia, ib) = (a.shapes[0].id, a.shapes[1].id);
        a.shapes[1].name = Some("B".into());
        a.shapes[0].formulas.insert("height".into(), "SHAPE(\"height\"; \"B\")".into());
        a.shapes[1].formulas.insert("height".into(), "SHAPE(\"height\"; \"Pumpe1\")".into());
        a.refresh_formulas();
        assert!(matches!(a.formula_results.get(&(ia, "height".into())), Some(Err(_))));
        assert!(matches!(a.formula_results.get(&(ib, "height".into())), Some(Err(_))));
    }

    #[test]
    fn control_handles_drive_formulas() {
        use crate::shapes::{ControlHandle, Kind, Motion};
        let mut a = ShapeApp::new("x", Lang::De);
        let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 10.0));
        s.controls = vec![ControlHandle { name: "Wert".into(), x: 20.0, y: 5.0, motion: Motion::Horizontal, min_x: Some(0.0), max_x: Some(40.0), ..Default::default() }];
        s.formulas.insert("text".into(), "ROUND(HANDLE(\"Wert\"; \"x\")/40*100; 0)&\" %\"".into());
        s.formulas.insert("text_x".into(), "HANDLE(\"Wert\"; \"x\")".into());
        a.add_shape(s, false);
        a.refresh_formulas();
        assert_eq!(a.shapes[0].text, "50 %");
        // Only across, within its limits.
        a.shapes[0].drag_control(0, (100.0, 30.0));
        assert_eq!((a.shapes[0].controls[0].x, a.shapes[0].controls[0].y), (40.0, 5.0));
        a.refresh_formulas();
        assert_eq!(a.shapes[0].text, "100 %");
        let tb = a.shapes[0].tb.clone().unwrap_or_default();
        assert!((tb.pin.0 - 0.5).abs() < 1e-9, "the text block sits at the handle");
        assert!(a.shapes[0].control_page(0).is_some_and(|p| (p.0 - 40.0).abs() < 1e-9 && (p.1 - 5.0).abs() < 1e-9));
    }

    #[test]
    fn defining_keeps_values_and_renames() {
        let data = vec![
            DataField { name: "Host".into(), label: "Host".into(), value: "srv01".into(), ..Default::default() },
            DataField { name: "Alt".into(), value: "x".into(), ..Default::default() },
        ];
        let mut renamed = Row::fresh(data[0].clone());
        renamed.f.name = "Hostname".into();
        let new = Row { f: DataField { name: "IP".into(), value: "10.0.0.1".into(), ..Default::default() }, orig: None, value_set: true };
        let out = apply_rows(&data, &[renamed, new], &["Alt".into()]);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].name.as_str(), out[0].value.as_str()), ("Hostname", "srv01"));
        assert_eq!(out[1].value, "10.0.0.1");
        // A field the window did not know stays.
        let out = apply_rows(&data, &[Row::fresh(data[0].clone())], &[]);
        assert_eq!(out.len(), 2);
        assert_eq!(data_name("Leistung (kW)"), "Leistung_kW");
        assert_eq!(data_name("1. Wert"), "F1_Wert");
    }

    #[test]
    fn values_of_data_fields() {
        let f = |kind: i32, v: &str| data_value(&DataField { kind, value: v.into(), ..Default::default() });
        assert_eq!(f(2, "12,5"), Value::Num(12.5));
        assert_eq!(f(3, "TRUE"), Value::Bool(true));
        assert!(matches!(f(5, "2026-12-09"), Value::Date(_)));
        assert_eq!(f(0, "abc"), Value::Str("abc".into()));
    }
}
