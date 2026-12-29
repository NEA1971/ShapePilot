//! Title blocks: which of their texts can be chosen in the drawing, what they show, the revision
//! rows, fitting texts into their cells, and the shipped heads for A3 and for A2 to A0.
//!
//! A text that can be chosen is marked with [`Slot::Value`], its caption with [`Slot::Label`] right
//! before it. Heads from before 1.22.11 and own ones have no marks: there every text that holds a
//! field for a property counts.

use serde::{Deserialize, Serialize};

use crate::frames::{DocProps, PROP_FIELDS, lang_formula};
use crate::rich::{Rich, TextField};
use crate::shapes::{Kind, P, Shape};

/// The part a text plays in a title block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    #[default]
    None,
    /// What it shows can be chosen.
    Value,
    /// The caption of the next value.
    Label,
}

impl Slot {
    pub fn is_none(&self) -> bool {
        *self == Slot::None
    }
}

/// What one line of a title block field shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Show {
    /// A property of the drawing, by its key.
    Prop(String),
    /// A property the user made, by its name.
    Own(String),
    /// A value of the page (pagename, pageno, pages, sheet, scale, format).
    Page(String),
    /// The name of the file.
    File,
    /// A fixed text; empty for nothing.
    Text(String),
    /// Anything else, kept as it is: the text with its fields.
    Mixed(String, Vec<(usize, usize, TextField)>),
}

/// The page values that can be chosen: key and text id.
pub const PAGE_VALUES: &[(&str, &str)] = &[
    ("pagename", "fld.pagename"),
    ("sheet", "fld.sheet"),
    ("pageno", "fld.pageno"),
    ("pages", "fld.pages"),
    ("scale", "fld.scale"),
    ("format", "fld.format"),
];

/// The argument of `NAME("argument")` when the formula is just that.
fn only_arg(formula: &str, name: &str) -> Option<String> {
    let f = formula.trim();
    let head = f.get(..name.len()).filter(|h| h.eq_ignore_ascii_case(name))?;
    let inner = f.get(head.len()..)?.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let inner = inner.strip_prefix('"')?.strip_suffix('"')?;
    // A quote inside is doubled; a single one means there is more than one text.
    let plain = inner.replace("\"\"", "\u{1}");
    (!plain.contains('"')).then(|| plain.replace('\u{1}', "\""))
}

fn quoted(t: &str) -> String {
    t.replace('"', "\"\"")
}

impl Show {
    fn of_formula(f: &str) -> Option<Show> {
        if let Some(k) = only_arg(f, "DOCPROPERTY") {
            let low = k.trim().to_lowercase();
            return Some(if low == "filename" || low == "file" {
                Show::File
            } else if PROP_FIELDS.iter().any(|p| p.0 == low) {
                Show::Prop(low)
            } else {
                Show::Own(k)
            });
        }
        let k = only_arg(f, "PAGEPROPERTY")?.trim().to_lowercase();
        PAGE_VALUES.iter().any(|p| p.0 == k).then_some(Show::Page(k))
    }

    /// The formula of the field that shows it.
    fn formula(&self) -> Option<String> {
        Some(match self {
            Show::Prop(k) => format!("DOCPROPERTY(\"{k}\")"),
            Show::Own(n) => format!("DOCPROPERTY(\"{}\")", quoted(n)),
            Show::Page(k) => format!("PAGEPROPERTY(\"{k}\")"),
            Show::File => "DOCPROPERTY(\"filename\")".into(),
            Show::Text(_) | Show::Mixed(..) => return None,
        })
    }

    /// The caption that belongs to it, as formula or as plain text.
    fn caption(&self) -> Option<Result<String, String>> {
        Some(match self {
            Show::Prop(k) => Ok(lang_formula(&format!("prop.{k}"))),
            Show::Own(n) => Err(n.clone()),
            Show::Page(k) if k == "sheet" || k == "scale" => Ok(lang_formula(&format!("tb.{k}"))),
            Show::Page(k) => Ok(lang_formula(&format!("fld.{k}"))),
            Show::File => Ok(lang_formula("fld.filename")),
            Show::Text(_) | Show::Mixed(..) => return None,
        })
    }
}

/// The lines of a text: what each shows.
pub fn lines_of(s: &Shape) -> Vec<Show> {
    let fields = s.rich.fields(s.text.chars().count());
    let mut out = Vec::new();
    let mut at = 0;
    for line in s.text.split('\n') {
        let end = at + line.chars().count();
        let here: Vec<_> = fields.iter().filter(|(a, b, _)| *a >= at && *b <= end).cloned().collect();
        out.push(match here.as_slice() {
            [] => Show::Text(line.trim().to_string()),
            [(a, b, f)] if *a == at && *b == end && f.format.is_empty() => {
                Show::of_formula(&f.formula).unwrap_or_else(|| Show::Mixed(line.to_string(), vec![(0, end - at, f.clone())]))
            }
            _ => Show::Mixed(line.to_string(), here.into_iter().map(|(a, b, f)| (a - at, b - at, f)).collect()),
        });
        at = end + 1;
    }
    out
}

/// Let text `s` show `lines`; look and size stay.
pub fn set_lines(s: &mut Shape, lines: &[Show]) {
    let look = {
        let mut f = s.rich.fmt_at(0);
        f.field = None;
        f.link = None;
        f
    };
    let para = s.rich.para(0);
    let mut text = String::new();
    let mut rich = Rich { path: s.rich.path.clone(), links: s.rich.links.clone(), ..Rich::default() };
    let mut id = 1;
    for (k, l) in lines.iter().enumerate() {
        let len = text.chars().count();
        if k > 0 {
            text.push('\n');
        }
        let at = if k > 0 { len + 1 } else { len };
        match l {
            Show::Text(t) => text.push_str(&t.replace(['\n', '\r'], " ")),
            Show::Mixed(t, fields) => {
                // The plain parts and the fields one after another.
                let c: Vec<char> = t.chars().collect();
                let part = |a: usize, b: usize| -> String { c.get(a..b).unwrap_or(&[]).iter().collect() };
                let mut done = 0;
                for (a, b, f) in fields {
                    text.push_str(&part(done, *a));
                    let p = text.chars().count();
                    rich.insert_field(&mut text, p, &part(*a, *b), TextField { id, ..f.clone() });
                    id += 1;
                    done = *b;
                }
                text.push_str(&part(done, c.len()));
            }
            other => {
                if let Some(formula) = other.formula() {
                    rich.insert_field(&mut text, at, " ", TextField { id, formula, format: String::new() });
                    id += 1;
                }
            }
        }
    }
    let len = text.chars().count();
    if !look.is_empty() {
        rich.format(len, 0, len, &s.style.text, &|c| {
            let field = c.field.take();
            *c = look.clone();
            c.field = field;
        });
    }
    if para != Default::default() {
        rich.paras = vec![para; lines.len().max(1)];
    }
    s.text = text;
    s.rich = rich;
}

/// A revision field: row (1 = top), rows of the table, which part, and the version when a
/// certain one was chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct RevField {
    pub row: usize,
    pub rows: usize,
    pub key: String,
    pub version: Option<String>,
}

/// Read `REVISION(2; "date"; 3)` or, for a certain version, `REVISION("1.0"; "date"; 3; 2)`.
pub fn revision_of(s: &Shape) -> Option<RevField> {
    let fields = s.rich.fields(s.text.chars().count());
    let [(_, _, f)] = fields.as_slice() else { return None };
    let f = f.formula.trim();
    let args = f.get(..8).filter(|h| h.eq_ignore_ascii_case("REVISION")).and_then(|_| f.get(8..))?.trim().strip_prefix('(')?.strip_suffix(')')?;
    let mut parts: Vec<String> = Vec::new();
    let (mut cur, mut inside) = (String::new(), false);
    for c in args.chars() {
        match c {
            '"' => {
                inside = !inside;
                cur.push(c);
            }
            ';' | ',' if !inside => parts.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    parts.push(cur);
    let text = |t: &str| t.trim().strip_prefix('"').and_then(|t| t.strip_suffix('"')).map(|t| t.replace("\"\"", "\""));
    let num = |k: usize| parts.get(k).and_then(|t| t.trim().parse::<usize>().ok()).filter(|n| *n >= 1);
    let key = text(parts.get(1)?)?.trim().to_lowercase();
    let rows = num(2).unwrap_or(3);
    match text(parts.first()?) {
        Some(v) => Some(RevField { row: num(3)?, rows, key, version: Some(v) }),
        None => Some(RevField { row: num(0)?, rows, key, version: None }),
    }
}

impl RevField {
    fn formula(&self) -> String {
        match &self.version {
            Some(v) => format!("REVISION(\"{}\"; \"{}\"; {}; {})", quoted(v), self.key, self.rows, self.row),
            None => format!("REVISION({}; \"{}\"; {})", self.row, self.key, self.rows),
        }
    }
}

/// Let row `row` of the revision table in `head` show `version` (its number, date, text and
/// name together), or by itself what belongs there (`None`). Whether there is such a row.
pub fn choose_revision(head: &mut Shape, row: usize, version: Option<&str>) -> bool {
    let mut hit = false;
    for c in &mut head.children {
        hit |= choose_revision(c, row, version);
        let Some(mut r) = revision_of(c).filter(|r| r.row == row) else { continue };
        r.version = version.map(str::to_string);
        let formula = r.formula();
        for run in &mut c.rich.runs {
            if let Some(f) = &mut run.f.field {
                f.formula.clone_from(&formula);
            }
        }
        hit = true;
    }
    hit
}

/// How many rows the revision tables in `s` have (the longest; 0 for none).
pub fn revision_places(s: &Shape) -> usize {
    let own = if s.rich.has_fields() { revision_of(s).map_or(0, |r| r.rows.max(r.row)) } else { 0 };
    s.children.iter().map(revision_places).fold(own, usize::max)
}

/// Whether what `s` shows can be chosen.
pub fn choosable(s: &Shape) -> bool {
    match s.slot {
        Slot::Value => true,
        Slot::Label => false,
        Slot::None => {
            s.kind != Kind::Group
                && s.rich.has_fields()
                && (revision_of(s).is_some() || lines_of(s).iter().any(|l| !matches!(l, Show::Text(_) | Show::Mixed(..))))
        }
    }
}

/// The text at `path` (places among the members, from the head down).
pub fn at<'a>(head: &'a Shape, path: &[usize]) -> Option<&'a Shape> {
    path.iter().try_fold(head, |s, i| s.children.get(*i))
}

fn at_mut<'a>(head: &'a mut Shape, path: &[usize]) -> Option<&'a mut Shape> {
    path.iter().try_fold(head, |s, i| s.children.get_mut(*i))
}

/// The texts of a head on the page that can be chosen: their paths and themselves in place.
pub fn slots(head: &Shape) -> Vec<(Vec<usize>, Shape)> {
    fn walk(s: &Shape, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, Shape)>) {
        for (i, m) in s.members().into_iter().enumerate() {
            path.push(i);
            if m.kind == Kind::Group {
                walk(&m, path, out);
            } else if choosable(&m) {
                out.push((path.clone(), m));
            }
            path.pop();
        }
    }
    let mut out = Vec::new();
    if head.dock.is_some() && head.kind == Kind::Group {
        walk(head, &mut Vec::new(), &mut out);
    }
    out
}

/// The caption of the value at `path`: marked, or right before it in a shipped head from before
/// 1.22.11 (a caption of a known property).
fn label_path(head: &Shape, path: &[usize]) -> Option<Vec<usize>> {
    let (last, up) = path.split_last()?;
    let i = last.checked_sub(1)?;
    let mut p = up.to_vec();
    p.push(i);
    let l = at(head, &p)?;
    let known = || {
        let f = l.rich.fields(l.text.chars().count());
        matches!(f.as_slice(), [(_, _, f)] if PROP_FIELDS.iter().map(|p| p.1).chain(["tb.scale", "tb.sheet"]).any(|id| lang_formula(id) == f.formula))
    };
    (l.slot == Slot::Label || (l.slot.is_none() && known())).then_some(p)
}

/// Let the text at `path` in `head` show `lines`; its caption goes along when it is one line. An
/// empty field has no caption either.
pub fn choose(head: &mut Shape, path: &[usize], lines: &[Show]) -> bool {
    let label = label_path(head, path);
    let Some(s) = at_mut(head, path) else { return false };
    if s.kind == Kind::Group {
        return false;
    }
    set_lines(s, lines);
    s.slot = Slot::Value;
    let Some(l) = label.and_then(|p| at_mut(head, &p)) else { return true };
    l.slot = Slot::Label;
    match lines {
        [Show::Text(t)] if t.is_empty() => {
            // Remembered as the look of the caption: only the text goes.
            set_lines(l, &[Show::Text(String::new())]);
        }
        [one] => {
            if let Some(c) = one.caption() {
                match c {
                    Ok(formula) => {
                        let f = TextField { id: 1, formula, format: String::new() };
                        set_lines(l, &[Show::Mixed(" ".into(), vec![(0, 1, f)])]);
                    }
                    Err(name) => set_lines(l, &[Show::Text(name)]),
                }
            }
        }
        _ => {}
    }
    true
}

/// Where a logo has a text over its lower part (an addition below the logo), it keeps to the room
/// above; without text it has the whole box.
pub fn logo_room(s: &mut Shape) {
    if !s.children.iter().any(|c| c.logo) {
        s.children.iter_mut().for_each(logo_room);
        return;
    }
    let box_of = |c: &Shape| (c.pin.0 - c.w / 2.0, c.pin.1 - c.h / 2.0, c.pin.0 + c.w / 2.0, c.pin.1 + c.h / 2.0);
    let texts: Vec<(f64, f64, f64, f64)> = s.children.iter().filter(|c| !c.logo && c.kind == Kind::Text && !c.text.trim().is_empty()).map(box_of).collect();
    for c in s.children.iter_mut().filter(|c| c.logo) {
        let (x0, y0, x1, y1) = box_of(c);
        let low = texts.iter().filter(|t| t.0 < x1 && t.2 > x0 && t.3 > y0 && t.3 < (y0 + y1) / 2.0 + 1e-6).map(|t| t.3).fold(y0, f64::max);
        if low > y0 {
            c.h = y1 - low;
            c.pin.1 = (low + y1) / 2.0;
        }
    }
}

/// The own size of a docked head and how much smaller it is on its page. Its texts keep their
/// size in the drawing and are only shown smaller ([`shrink_texts`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    pub size: P,
    pub k: f64,
}

/// Make docked head `s` as small as needed to fit into `room` (width, height), or give it back
/// its own size where there is room again. Whether anything changed.
pub fn fit_head(s: &mut Shape, room: P) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    // Somebody gave it another size meanwhile: that is its own now.
    let own = s.fit.filter(|f| near(s.w, f.size.0 * f.k) && near(s.h, f.size.1 * f.k));
    let now = own.map_or(1.0, |f| f.k);
    let b = s.bounds();
    let (w, h) = ((b.2 - b.0) / now, (b.3 - b.1) / now);
    let mut k = 1.0;
    if w > room.0 + 1e-6 && room.0 > 1.0 {
        k = room.0 / w;
    }
    if h * k > room.1 + 1e-6 && room.1 > 1.0 {
        k = room.1 / h;
    }
    if !k.is_finite() || near(k, now) && own.is_some() == s.fit.is_some() {
        return false;
    }
    let size = own.map_or((s.w, s.h), |f| f.size);
    s.fit = (k < 1.0).then_some(Fit { size, k });
    (s.w, s.h) = if k < 1.0 { (size.0 * k, size.1 * k) } else { size };
    true
}

/// All texts in `s` at `k` times their size.
pub fn shrink_texts(s: &mut Shape, k: f64) {
    s.style.text.size_pt *= k;
    s.style.text.margin *= k;
    for r in &mut s.rich.runs {
        if let Some(v) = &mut r.f.size_pt {
            *v *= k;
        }
    }
    for c in &mut s.children {
        shrink_texts(c, k);
    }
}

/// Room kept free beside a fitted text, mm on each side.
const FIT_GAP: f64 = 0.5;
/// Fitted letters are at least this high, pt.
const FIT_MIN_PT: f64 = 2.5;

/// Make the texts of a head as small as needed to fit into their boxes, as they are shown and
/// printed; `measure` gives width and height of a text as laid out (mm). Never larger than set.
pub fn fit_texts(s: &mut Shape, measure: &dyn Fn(&Shape) -> (f64, f64)) {
    for c in &mut s.children {
        fit_texts(c, measure);
    }
    if s.kind == Kind::Group || s.text.trim().is_empty() || s.rich.path.is_some() || s.style.text.wrap {
        return;
    }
    let f = s.text_frame();
    let m = s.style.text.margin.max(0.0);
    let (w, h) = measure(s);
    // Above and below the letters a line has some air: that may stand out.
    let ink = h - 0.35 * s.style.text.size_mm();
    let (rw, rh) = (f.w - 2.0 * m - 2.0 * FIT_GAP, f.h - 2.0 * m);
    if !(w > 0.0 && ink > 0.0 && rw > 0.0 && rh > 0.0) {
        return;
    }
    let k = (rw / w).min(rh / ink);
    if k >= 1.0 || !k.is_finite() {
        return;
    }
    let k = k.max(FIT_MIN_PT / s.style.text.size_pt.max(FIT_MIN_PT));
    s.style.text.size_pt *= k;
    for r in &mut s.rich.runs {
        if let Some(v) = &mut r.f.size_pt {
            *v *= k;
        }
    }
}

// ---- The shipped heads for A3 and for A2 to A0 ----

/// Width and height of the A3 head, mm.
pub const A3_SIZE: (f64, f64) = (295.0, 15.0);

fn text_shape(a: P, b: P, pt: f64, align: crate::style::HAlign, bold: bool) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Text, a, b);
    s.style.fill = None;
    s.style.line = None;
    let t = &mut s.style.text;
    t.font = "Arial".into();
    (t.size_pt, t.color, t.margin, t.wrap, t.halign, t.valign, t.bold) = (pt, [30, 30, 30], 0.0, false, align, crate::style::VAlign::Middle, bold);
    s
}

/// A cell of a shipped head: only its lines.
fn cell(m: &mut Vec<Shape>, x0: f64, y0: f64, x1: f64, y1: f64) {
    let mut r = Shape::from_drag(0, Kind::Rect, (x0, y0), (x1, y1));
    r.style.fill = None;
    r.style.line = Some([30, 30, 30]);
    r.style.line_w = 0.25;
    m.push(r);
}

/// `s` showing one field.
fn field(mut s: Shape, formula: String, slot: Slot) -> Shape {
    set_lines(&mut s, &[Show::Mixed(" ".into(), vec![(0, 1, TextField { id: 1, formula, format: String::new() })])]);
    s.slot = slot;
    s
}

/// The formula of a caption in the language of the drawing.
fn lang(de: &str, en: &str) -> String {
    format!("LANG(\"{de}\"; \"{en}\")")
}

/// `s` as a value that can be chosen.
fn shows(mut s: Shape, lines: &[Show]) -> Shape {
    set_lines(&mut s, lines);
    s.slot = Slot::Value;
    s
}

/// "Blatt 2" and "von 5": a word and a value of the page.
fn page_of(de: &str, en: &str, key: &str) -> Show {
    let word = TextField { id: 2, formula: lang(de, en), format: String::new() };
    let page = TextField { id: 1, formula: format!("PAGEPROPERTY(\"{key}\")"), format: String::new() };
    Show::Mixed("   ".into(), vec![(0, 1, word), (2, 3, page)])
}

/// The flat head for A3 landscape: revision table on the left, logo, who created, checked and
/// released with their dates, title in three lines, numbers and classification. Its bottom right
/// corner is at (0, 0).
pub fn title_block_a3() -> Shape {
    use crate::style::HAlign::{Center, Left};
    let ink = [30, 30, 30];
    let mut m: Vec<Shape> = Vec::new();
    let mut back = Shape::from_drag(0, Kind::Rect, (-A3_SIZE.0, 0.0), (0.0, A3_SIZE.1));
    back.style.fill = Some([255, 255, 255]);
    back.style.line = Some(ink);
    back.style.line_w = 0.7;
    m.push(back);
    let prop = |k: &str| Show::Prop(k.into());
    // Revision table: captions below, rows filled from the bottom.
    for (key, de, en, x0, x1) in [
        ("version", "Vers.", "Vers.", -295.0, -282.0),
        ("description", "Revision", "Revision", -282.0, -238.0),
        ("date", "Datum", "Date", -238.0, -223.0),
        ("name", "Name", "Name", -223.0, -208.0),
    ] {
        cell(&mut m, x0, 0.0, x1, 3.0);
        m.push(field(text_shape((x0, 0.0), (x1, 3.0), 8.0, Center, true), lang(de, en), Slot::None));
        for row in 1..=3u8 {
            let y = 15.0 - 4.0 * f64::from(row);
            cell(&mut m, x0, y, x1, y + 4.0);
            let r = RevField { row: usize::from(row), rows: 3, key: key.into(), version: None };
            // The text of the revision starts on the left, a little off the line.
            let (from, align) = if key == "description" { (x0 + 1.0, Left) } else { (x0, Center) };
            m.push(field(text_shape((from, y), (x1, y + 4.0), 8.0, align, false), r.formula(), Slot::Value));
        }
    }
    // The logo with the organisation below it; without one the logo has the whole field.
    cell(&mut m, -208.0, 0.0, -171.0, 15.0);
    let mut logo = Shape::from_drag(0, Kind::Rect, (-207.0, 1.0), (-172.0, 14.0));
    logo.logo = true;
    logo.style.fill = None;
    logo.style.line = None;
    m.push(logo);
    m.push(shows(text_shape((-207.0, 0.5), (-172.0, 4.5), 8.0, Center, true), &[Show::Prop("organisation".into())]));
    // Who and when.
    cell(&mut m, -171.0, 0.0, -156.0, 3.0);
    for (de, en, x0, x1) in [("Datum", "Date", -156.0, -141.0), ("Name", "Name", -141.0, -124.0)] {
        cell(&mut m, x0, 0.0, x1, 3.0);
        m.push(field(text_shape((x0, 0.0), (x1, 3.0), 8.0, Center, true), lang(de, en), Slot::None));
    }
    for (k, (key, de, en)) in [("author", "Erstellt", "Design"), ("checker", "Geprüft", "Chckd."), ("approved", "Freigabe", "Appr.")].into_iter().enumerate() {
        let y = 3.0 + 4.0 * k as f64;
        cell(&mut m, -171.0, y, -156.0, y + 4.0);
        m.push(field(text_shape((-171.0, y), (-156.0, y + 4.0), 8.0, Center, true), lang(de, en), Slot::None));
        for (x0, x1, key) in [(-156.0, -141.0, format!("{key}_date")), (-141.0, -124.0, key.to_string())] {
            cell(&mut m, x0, y, x1, y + 4.0);
            m.push(shows(text_shape((x0, y), (x1, y + 4.0), 8.0, Center, false), &[prop(&key)]));
        }
    }
    // The title in three lines.
    cell(&mut m, -124.0, 0.0, -66.0, 15.0);
    m.push(field(text_shape((-123.0, 11.8), (-113.0, 14.5), 6.0, Left, false), lang("Titel:", "Title:"), Slot::None));
    m.push(shows(text_shape((-123.0, 0.7), (-67.0, 12.0), 9.0, Left, false), &[prop("project"), prop("title"), Show::Page("pagename".into())]));
    // Numbers: the captions and the values each in one line.
    for (y, x1, de, en, what) in [
        (10.0, -13.0, "Dok.-Nr.:", "Doc-No.:", prop("number")),
        (5.0, -13.0, "Datei:", "File:", Show::File),
        (0.0, 0.0, "Klassifizierung:", "Classification:", prop("classification")),
    ] {
        cell(&mut m, -66.0, y, x1, y + 5.0);
        m.push(field(text_shape((-65.0, y), (-50.0, y + 5.0), 6.0, Left, false), lang(de, en), Slot::Label));
        m.push(shows(text_shape((-49.5, y), (x1 - 0.5, y + 5.0), 8.0, Left, false), &[what]));
    }
    // Sheet and number of sheets.
    for (y, show) in [
        (10.0, page_of("Blatt", "Page", "pageno")),
        (5.0, page_of("von", "of", "pages")),
    ] {
        cell(&mut m, -13.0, y, 0.0, y + 5.0);
        m.push(shows(text_shape((-13.0, y), (0.0, y + 5.0), 8.0, Center, false), &[show]));
    }
    let mut g = Shape::group(0, m);
    g.dock = Some(crate::frames::Dock::BottomRight);
    crate::frames::protect(&mut g);
    g
}

/// Width and height of the head for A2 to A0, mm.
pub const LARGE_SIZE: (f64, f64) = (295.0, 45.0);

/// Lines of its revision table.
const LARGE_ROWS: u8 = 8;

/// The head for A2 to A0 (1.22.15): the fields of [`title_block_a3`] with more revisions, larger
/// letters, and the logo above who created, checked and released. Its bottom right corner is at
/// (0, 0).
pub fn title_block_large() -> Shape {
    use crate::style::HAlign::{Center, Left};
    let mut m: Vec<Shape> = Vec::new();
    let mut back = Shape::from_drag(0, Kind::Rect, (-LARGE_SIZE.0, 0.0), (0.0, LARGE_SIZE.1));
    back.style.fill = Some([255, 255, 255]);
    back.style.line = Some([30, 30, 30]);
    back.style.line_w = 0.7;
    m.push(back);
    let prop = |k: &str| Show::Prop(k.into());
    // Revision table: captions below, rows filled from the bottom.
    for (key, de, en, x0, x1) in [
        ("version", "Vers.", "Vers.", -295.0, -272.0),
        ("description", "Revision", "Revision", -272.0, -210.0),
        ("date", "Datum", "Date", -210.0, -188.0),
        ("name", "Name", "Name", -188.0, -160.0),
    ] {
        cell(&mut m, x0, 0.0, x1, 5.0);
        m.push(field(text_shape((x0, 0.0), (x1, 5.0), 10.0, Center, true), lang(de, en), Slot::None));
        for row in 1..=LARGE_ROWS {
            let y = LARGE_SIZE.1 - 5.0 * f64::from(row);
            cell(&mut m, x0, y, x1, y + 5.0);
            let r = RevField { row: usize::from(row), rows: usize::from(LARGE_ROWS), key: key.into(), version: None };
            let (from, align) = if key == "description" { (x0 + 1.0, Left) } else { (x0, Center) };
            m.push(field(text_shape((from, y), (x1, y + 5.0), 10.0, align, false), r.formula(), Slot::Value));
        }
    }
    // The logo with the organisation below it; without one the logo has the whole field.
    cell(&mut m, -160.0, 20.0, -90.0, 45.0);
    let mut logo = Shape::from_drag(0, Kind::Rect, (-158.0, 21.0), (-92.0, 44.0));
    logo.logo = true;
    logo.style.fill = None;
    logo.style.line = None;
    m.push(logo);
    m.push(shows(text_shape((-158.0, 20.5), (-92.0, 26.0), 10.0, Center, true), &[prop("organisation")]));
    // Who and when.
    cell(&mut m, -160.0, 0.0, -140.0, 5.0);
    for (de, en, x0, x1) in [("Datum", "Date", -140.0, -118.0), ("Name", "Name", -118.0, -90.0)] {
        cell(&mut m, x0, 0.0, x1, 5.0);
        m.push(field(text_shape((x0, 0.0), (x1, 5.0), 10.0, Center, true), lang(de, en), Slot::None));
    }
    for (k, (key, de, en)) in [("author", "Erstellt", "Design"), ("checker", "Geprüft", "Chckd."), ("approved", "Freigabe", "Appr.")].into_iter().enumerate() {
        let y = 5.0 + 5.0 * k as f64;
        cell(&mut m, -160.0, y, -140.0, y + 5.0);
        m.push(field(text_shape((-160.0, y), (-140.0, y + 5.0), 10.0, Center, true), lang(de, en), Slot::None));
        for (x0, x1, key) in [(-140.0, -118.0, format!("{key}_date")), (-118.0, -90.0, key.to_string())] {
            cell(&mut m, x0, y, x1, y + 5.0);
            m.push(shows(text_shape((x0, y), (x1, y + 5.0), 10.0, Center, false), &[prop(&key)]));
        }
    }
    // The title in three lines.
    cell(&mut m, -90.0, 15.0, 0.0, 45.0);
    m.push(field(text_shape((-89.0, 40.5), (-70.0, 44.0), 8.0, Left, false), lang("Titel:", "Title:"), Slot::None));
    m.push(shows(text_shape((-89.0, 16.5), (-1.0, 40.0), 14.0, Left, false), &[prop("project"), prop("title"), Show::Page("pagename".into())]));
    // Numbers: the captions and the values each in one line.
    for (y, x1, de, en, what) in [
        (10.0, -20.0, "Dok.-Nr.:", "Doc-No.:", prop("number")),
        (5.0, -20.0, "Datei:", "File:", Show::File),
        (0.0, 0.0, "Klassifizierung:", "Classification:", prop("classification")),
    ] {
        cell(&mut m, -90.0, y, x1, y + 5.0);
        m.push(field(text_shape((-89.0, y), (-69.0, y + 5.0), 8.0, Left, false), lang(de, en), Slot::Label));
        m.push(shows(text_shape((-68.5, y), (x1 - 0.5, y + 5.0), 10.0, Left, false), &[what]));
    }
    for (y, show) in [(10.0, page_of("Blatt", "Page", "pageno")), (5.0, page_of("von", "of", "pages"))] {
        cell(&mut m, -20.0, y, 0.0, y + 5.0);
        m.push(shows(text_shape((-20.0, y), (0.0, y + 5.0), 10.0, Center, false), &[show]));
    }
    let mut g = Shape::group(0, m);
    g.dock = Some(crate::frames::Dock::BottomRight);
    crate::frames::protect(&mut g);
    g
}

/// The value of a field that needs only the drawing's properties and the page (for the picture of
/// the head in the manual).
struct Plain<'a>(&'a DocProps, &'a crate::frames::PageInfo);

impl crate::formula::Env for Plain<'_> {
    fn prop(&self, _: &str) -> Option<crate::formula::Value> {
        None
    }
    fn cell(&self, _: &str) -> Option<crate::formula::Value> {
        None
    }
    fn call(&self, name: &str, args: &[crate::formula::Value]) -> Option<crate::formula::Value> {
        use crate::formula::Value;
        let arg = |k: usize| args.get(k).map(|a| a.text(false)).unwrap_or_default();
        Some(Value::Str(match name {
            "LANG" => arg(usize::from(self.0.english)),
            "DOCPROPERTY" if arg(0) == "filename" => self.1.file.clone(),
            "PAGEPROPERTY" if arg(0) == "pagename" => self.1.page.clone(),
            "DOCPROPERTY" | "PAGEPROPERTY" => crate::frames::field_value(&arg(0), self.0, self.1),
            "REVISION" => {
                let r = crate::frames::revision_in_row(&self.0.revisions, arg(0).parse().unwrap_or(1), 3, self.0.oldest_top);
                r.and_then(|r| r.field(&arg(1))).unwrap_or_default().to_string()
            }
            _ => return None,
        }))
    }
    fn now(&self) -> f64 {
        0.0
    }
}

/// Fill the fields of `s` from `props` and `info` alone.
pub fn fill_plain(s: &mut Shape, props: &DocProps, info: &crate::frames::PageInfo) {
    let env = Plain(props, info);
    let mut text = std::mem::take(&mut s.text);
    s.rich.refresh_fields(&mut text, &|f| crate::formula::eval(&f.formula, &env).text(false));
    s.text = text;
    for c in &mut s.children {
        fill_plain(c, props, info);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::{Revision, TitleKind, title_block};

    fn find(head: &Shape, f: &dyn Fn(&Shape) -> bool) -> Vec<usize> {
        slots(head).into_iter().find(|(_, s)| f(s)).map(|x| x.0).unwrap_or_default()
    }

    #[test]
    fn a_field_shows_what_is_chosen() {
        let mut h = title_block_a3();
        let p = find(&h, &|s| lines_of(s) == [Show::Prop("number".into())]);
        assert!(!p.is_empty());
        // Another property: the caption goes along.
        assert!(choose(&mut h, &p, &[Show::Prop("techref".into())]));
        let l = label_path(&h, &p).unwrap();
        assert_eq!(at(&h, &l).unwrap().rich.runs[0].f.field.as_ref().unwrap().formula, lang_formula("prop.techref"));
        // An own one and a fixed text, two lines, nothing.
        assert!(choose(&mut h, &p, &[Show::Own("Los \"3\"".into())]));
        assert_eq!(at(&h, &l).unwrap().text, "Los \"3\"");
        assert_eq!(lines_of(at(&h, &p).unwrap()), [Show::Own("Los \"3\"".into())]);
        let two = [Show::Text("Entwurf".into()), Show::Page("scale".into()), Show::File];
        assert!(choose(&mut h, &p, &two));
        assert_eq!(lines_of(at(&h, &p).unwrap()), two);
        assert!(choose(&mut h, &p, &[Show::Text(String::new())]));
        assert!(at(&h, &l).unwrap().text.is_empty() && choosable(at(&h, &p).unwrap()), "still there to be chosen");
        assert!(choose(&mut h, &p, &[Show::Prop("title".into())]));
        assert!(at(&h, &l).unwrap().rich.has_fields(), "the caption comes back");
        // What it cannot name stays as it is.
        let sheet = find(&h, &|s| matches!(lines_of(s).as_slice(), [Show::Mixed(_, f)] if f.len() == 2));
        let before = lines_of(at(&h, &sheet).unwrap());
        assert!(choose(&mut h, &sheet, &before));
        assert_eq!(lines_of(at(&h, &sheet).unwrap()), before);
    }

    #[test]
    fn heads_without_marks_can_be_chosen_too() {
        let mut h = title_block(TitleKind::Iso7200, false).unwrap();
        fn clear(s: &mut Shape) {
            s.slot = Slot::None;
            s.children.iter_mut().for_each(clear);
        }
        clear(&mut h);
        assert_eq!(slots(&h).len(), 16);
        let p = find(&h, &|s| lines_of(s) == [Show::Prop("owner".into())]);
        assert!(choose(&mut h, &p, &[Show::Prop("checker".into())]));
        let l = label_path(&h, &p).unwrap();
        assert_eq!(at(&h, &l).unwrap().rich.runs[0].f.field.as_ref().unwrap().formula, lang_formula("prop.checker"));
        assert_eq!(slots(&h).len(), 16, "captions are no fields to choose");
    }

    #[test]
    fn a_revision_row_takes_a_whole_version() {
        let mut h = title_block_a3();
        assert!(choose_revision(&mut h, 2, Some("1.0")));
        let of = |h: &Shape, row: usize| slots(h).iter().filter_map(|(_, s)| revision_of(s)).filter(|r| r.row == row).collect::<Vec<_>>();
        assert!(of(&h, 2).len() == 4 && of(&h, 2).iter().all(|r| r.version.as_deref() == Some("1.0")));
        assert!(of(&h, 1).iter().all(|r| r.version.is_none()));
        assert!(choose_revision(&mut h, 2, None));
        assert_eq!(of(&h, 2), of(&title_block_a3(), 2));
        assert!(!choose_revision(&mut h, 9, None));
    }

    #[test]
    fn texts_are_made_to_fit() {
        // Half the letter height wide, 1.2 high.
        let measure = |s: &Shape| {
            let mm = s.style.text.size_mm();
            (s.text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * mm * 0.5, s.text.lines().count() as f64 * mm * 1.2)
        };
        let mut t = text_shape((0.0, 0.0), (10.0, 4.0), 8.0, crate::style::HAlign::Center, false);
        t.text = "0.1".into();
        let mut a = t.clone();
        fit_texts(&mut a, &measure);
        assert_eq!(a, t, "it fits: nothing changes");
        t.text = "0.1 draft long".into();
        fit_texts(&mut t, &measure);
        assert!((measure(&t).0 - 9.0).abs() < 1e-6, "{:?}", measure(&t));
        let mut two = text_shape((0.0, 0.0), (100.0, 4.0), 8.0, crate::style::HAlign::Center, false);
        two.text = "a\nb".into();
        fit_texts(&mut two, &measure);
        assert!(measure(&two).1 < 4.0 / (2.05 / 2.4) + 1e-6 && two.style.text.size_pt < 8.0);
    }

    #[test]
    fn the_logo_makes_room_for_a_text_below() {
        let mut h = title_block_a3();
        let size = |h: &Shape| h.children.iter().find(|c| c.logo).map(|c| (c.w, c.h)).unwrap();
        // The organisation of the drawing stands there; none, and the logo has the whole field.
        let filled = |h: &Shape, name: &str| {
            let mut h = h.clone();
            fill_plain(&mut h, &DocProps { organisation: name.into(), ..DocProps::default() }, &crate::frames::PageInfo::default());
            logo_room(&mut h);
            size(&h)
        };
        assert_eq!(filled(&h, ""), (35.0, 13.0));
        assert!((filled(&h, "Musterfirma").1 - 9.5).abs() < 1e-9);
        let p = find(&h, &|s| lines_of(s) == [Show::Prop("organisation".into())]);
        assert!(choose(&mut h, &p, &[Show::Text(String::new())]));
        assert_eq!(filled(&h, "Musterfirma"), (35.0, 13.0), "left empty on purpose");
    }

    #[test]
    fn a_head_too_wide_for_the_page_gets_smaller_and_its_own_size_back() {
        let own = title_block_a3();
        let mut h = own.clone();
        assert!(!fit_head(&mut h, (410.0, 287.0)) && h == own);
        assert!(fit_head(&mut h, (287.0, 200.0)) && !fit_head(&mut h, (287.0, 200.0)));
        assert!((h.w - 287.0).abs() < 1e-9 && (h.h - 15.0 * 287.0 / 295.0).abs() < 1e-9);
        assert!(fit_head(&mut h, (200.0, 287.0)) && (h.w - 200.0).abs() < 1e-9);
        assert_eq!(h.children, own.children, "nothing in it changes");
        assert!(fit_head(&mut h, (410.0, 287.0)));
        assert_eq!((h.w, h.h, h.fit), (own.w, own.h, None));
        // Made larger by hand while small: the new own size.
        fit_head(&mut h, (200.0, 287.0));
        (h.w, h.h) = (250.0, 12.0);
        assert!(!fit_head(&mut h, (260.0, 287.0)) || h.fit.is_none());
        fit_head(&mut h, (410.0, 287.0));
        assert_eq!((h.w, h.h, h.fit), (250.0, 12.0, None));
        let before = h.children.iter().map(|c| c.style.text.size_pt).fold(0.0, f64::max);
        shrink_texts(&mut h, 0.5);
        assert!((h.children.iter().map(|c| c.style.text.size_pt).fold(0.0, f64::max) - before / 2.0).abs() < 1e-9);
    }

    #[test]
    fn the_a3_head_is_filled() {
        let mut h = title_block_a3();
        assert!((h.w - 295.0).abs() < 1e-9 && (h.h - 15.0).abs() < 1e-9);
        let r = |v: &str| Revision { version: v.into(), name: "MM".into(), ..Revision::default() };
        let props = DocProps { number: "4711".into(), author_date: "2026-01-02".into(), revisions: vec![r("0.1"), r("1.0")], ..DocProps::default() };
        let info = crate::frames::PageInfo { page: "Seite-1".into(), pageno: "1".into(), pages: "2".into(), file: "Plan.spdx".into(), ..Default::default() };
        fill_plain(&mut h, &props, &info);
        let all: Vec<&str> = h.children.iter().map(|c| c.text.trim()).filter(|t| !t.is_empty()).collect();
        for want in ["4711", "2026-01-02", "0.1", "1.0", "Blatt 1", "von 2", "Plan.spdx", "Klassifizierung:"] {
            assert!(all.contains(&want), "{want}: {all:?}");
        }
        // The first version in the lowest row.
        let y = |v: &str| h.children.iter().find(|c| c.text == v).map(|c| c.pin.1).unwrap();
        assert!(y("0.1") < y("1.0"));
    }

    #[test]
    fn the_large_head_has_the_fields_of_the_a3_head() {
        let (a, b) = (title_block_a3(), title_block_large());
        assert_eq!((revision_places(&a), revision_places(&b)), (3, 8));
        assert!((b.w - LARGE_SIZE.0).abs() < 1e-6 && (b.h - LARGE_SIZE.1).abs() < 1e-6, "{} {}", b.w, b.h);
        let lines = |h: &Shape| -> Vec<Vec<Show>> { slots(h).into_iter().filter(|(_, s)| revision_of(s).is_none()).map(|(_, s)| lines_of(&s)).collect() };
        assert_eq!(lines(&a), lines(&b));
        // No cell stands over another.
        let cells: Vec<Shape> = b.members().into_iter().skip(1).filter(|c| c.kind == Kind::Rect && !c.logo).collect();
        let area: f64 = cells.iter().map(|c| c.w * c.h).sum();
        assert!((area - LARGE_SIZE.0 * LARGE_SIZE.1).abs() < 1e-6, "{area}");
    }
}
