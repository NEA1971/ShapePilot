//! Formatted text: formats for parts of a shape's text (Visio: Character rows), paragraph
//! formats (Visio: Paragraph rows), hyperlinks and text along the shape's outline.
//!
//! A shape keeps its text as a plain string ([`crate::shapes::Shape::text`]) and its base format
//! in [`crate::style::TextStyle`]; [`Rich`] holds what differs from that base. Positions count
//! characters (not bytes) of the text.

use serde::{Deserialize, Serialize};

use crate::shapes::P;
use crate::style::{HAlign, Rgb, TextStyle};

/// Raised or lowered characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Script {
    #[default]
    Normal,
    Super,
    Sub,
}

/// A hyperlink: what it shows, where it goes (a web address or a file) and a page of the drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hyperlink {
    /// The text shown instead of the address (Visio: Description).
    pub text: String,
    /// A web address or a file (Visio: Address).
    pub address: String,
    /// A page of this drawing (Visio: SubAddress, the page name).
    pub page: String,
}

impl Hyperlink {
    /// What to show for the link: its text, else the address or page.
    pub fn label(&self) -> String {
        let t = self.text.trim();
        if !t.is_empty() {
            return t.to_string();
        }
        if !self.address.trim().is_empty() {
            return self.address.trim().to_string();
        }
        self.page.trim().to_string()
    }

    /// Whether the link goes nowhere.
    pub fn is_empty(&self) -> bool {
        self.address.trim().is_empty() && self.page.trim().is_empty()
    }
}

/// Character format that differs from the shape's text format; `None` keeps the shape's value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharFmt {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strike: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<Script>,
    /// Extra space between the characters, % of the text size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// These characters are a link (shown blue and underlined).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Hyperlink>,
    /// These characters are the value of a text field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<TextField>,
}

/// A text field: its characters show the value of a formula (Insert › Field).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextField {
    /// Tells neighbouring fields with the same formula apart.
    pub id: u32,
    /// Formula as [`crate::formula`] reads it, e.g. `Prop.Hostname` or `PAGENAME()`.
    pub formula: String,
    /// Picture of the value (Visio's Format), e.g. `0.00" kW"` or `dd.MM.yyyy`; empty as it comes.
    pub format: String,
}

impl CharFmt {
    pub fn is_empty(&self) -> bool {
        *self == CharFmt::default()
    }

    /// The shape's format with this one on top.
    pub fn apply(&self, base: &TextStyle) -> TextStyle {
        let mut t = base.clone();
        if let Some(f) = &self.font {
            t.font = f.clone();
        }
        if let Some(v) = self.size_pt {
            t.size_pt = v;
        }
        if let Some(v) = self.color {
            t.color = v;
        }
        if let Some(v) = self.bold {
            t.bold = v;
        }
        if let Some(v) = self.italic {
            t.italic = v;
        }
        if let Some(v) = self.underline {
            t.underline = v;
        }
        if let Some(v) = self.strike {
            t.strike = v;
        }
        if let Some(v) = self.spacing {
            t.spacing = v;
        }
        t
    }

    pub fn script(&self) -> Script {
        self.script.unwrap_or_default()
    }

    /// Drop the values that equal the shape's own.
    fn tidy(&mut self, base: &TextStyle) {
        if self.font.as_deref() == Some(base.font.as_str()) {
            self.font = None;
        }
        if self.size_pt.is_some_and(|v| (v - base.size_pt).abs() < 1e-9) {
            self.size_pt = None;
        }
        if self.color == Some(base.color) {
            self.color = None;
        }
        for (v, b) in [(&mut self.bold, base.bold), (&mut self.italic, base.italic), (&mut self.underline, base.underline), (&mut self.strike, base.strike)] {
            if *v == Some(b) {
                *v = None;
            }
        }
        if self.spacing.is_some_and(|v| (v - base.spacing).abs() < 1e-9) {
            self.spacing = None;
        }
        if self.script == Some(Script::Normal) {
            self.script = None;
        }
        if self.link.as_ref().is_some_and(Hyperlink::is_empty) {
            self.link = None;
        }
    }
}

/// A part of the text `[a, b)` (characters) with its own format.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub a: usize,
    pub b: usize,
    pub f: CharFmt,
}

/// The format of one paragraph (a line of the text ended by a line break).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParaFmt {
    /// Its own alignment; `None` is the shape's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub halign: Option<HAlign>,
    /// A bullet in front, the lines indented.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bullet: bool,
}

impl ParaFmt {
    pub fn is_empty(&self) -> bool {
        *self == ParaFmt::default()
    }
}

/// Which side of the outline text along it sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathSide {
    /// Above a line (seen in its direction), outside a closed outline.
    #[default]
    Above,
    /// Below a line, inside a closed outline.
    Below,
}

/// Where text along an outline sits on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathAlign {
    Start,
    #[default]
    Center,
    End,
    /// Over the whole outline: the space between the characters grows or shrinks.
    Full,
}

/// Text along the shape's outline instead of in its text block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PathText {
    pub side: PathSide,
    pub align: PathAlign,
    /// Distance between the outline and the text, mm.
    pub offset: f64,
}

/// What a shape's text has beyond its plain string and base format.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rich {
    /// Parts with their own character format, sorted and not overlapping.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<Span>,
    /// Paragraph formats by paragraph number; missing ones are plain.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paras: Vec<ParaFmt>,
    /// Hyperlinks of the whole shape; the first is the one Ctrl+click follows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Hyperlink>,
    /// The text runs along the outline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathText>,
}

impl Rich {
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty() && self.paras.iter().all(ParaFmt::is_empty) && self.links.is_empty() && self.path.is_none()
    }

    /// The character format at character `i` (what typing there continues with: the one before).
    pub fn fmt_at(&self, i: usize) -> CharFmt {
        self.runs.iter().find(|s| s.a <= i && i < s.b).map(|s| s.f.clone()).unwrap_or_default()
    }

    /// The format a character typed at `i` gets: that of the character before it.
    pub fn typing_fmt(&self, i: usize) -> CharFmt {
        let mut f = if i > 0 { self.fmt_at(i - 1) } else { self.fmt_at(0) };
        // A link does not grow when typing at its end; a field never.
        if i > 0 && self.fmt_at(i).link != f.link {
            f.link = None;
        }
        f.field = None;
        f
    }

    /// The fields of a text `len` characters long: from, to (characters) and the field.
    pub fn fields(&self, len: usize) -> Vec<(usize, usize, TextField)> {
        let mut v: Vec<(usize, usize, TextField)> = Vec::new();
        for sp in &self.runs {
            let (a, b) = (sp.a.min(len), sp.b.min(len));
            let Some(f) = &sp.f.field else { continue };
            if a >= b {
                continue;
            }
            match v.last_mut() {
                Some(last) if last.1 == a && last.2.id == f.id => last.1 = b,
                _ => v.push((a, b, f.clone())),
            }
        }
        v
    }

    /// Whether the text has fields.
    pub fn has_fields(&self) -> bool {
        self.runs.iter().any(|s| s.f.field.is_some())
    }

    /// A number for a new field of this text.
    pub fn next_field_id(&self) -> u32 {
        self.runs.iter().filter_map(|s| s.f.field.as_ref().map(|f| f.id)).max().map_or(1, |m| m.saturating_add(1))
    }

    /// Put field `field` showing `value` into `text` at character `at` (format of the place).
    pub fn insert_field(&mut self, text: &mut String, at: usize, value: &str, field: TextField) -> usize {
        let old = text.clone();
        let at = at.min(old.chars().count());
        let mut f = self.typing_fmt(at);
        f.field = Some(field);
        let value = if value.is_empty() { " " } else { value };
        let mut s: String = old.chars().take(at).collect();
        s.push_str(value);
        s.extend(old.chars().skip(at));
        self.edited(&old, &s, Some(&f));
        *text = s;
        at + value.chars().count()
    }

    /// Show the current values of the fields (`value` gives them); whether the text changed.
    pub fn refresh_fields(&mut self, text: &mut String, value: &dyn Fn(&TextField) -> String) -> bool {
        let len = text.chars().count();
        let mut changed = false;
        // From the end, so the places before stay.
        for (a, b, f) in self.fields(len).into_iter().rev() {
            let v = value(&f);
            let v = if v.is_empty() { " ".to_string() } else { v };
            if crate::rich::chars(text, a, b) != v {
                self.replace(text, a, b, &v);
                changed = true;
            }
        }
        changed
    }
}

/// An edit of a text with fields (from `old` to `new`, formats `rich` of `old`) that does not
/// leave half a field: deleting part of a field deletes all of it, typing inside one puts the new
/// text behind it. The text it should be and where the caret goes, or `None` when it is fine.
pub fn fix_field_edit(old: &str, new: &str, rich: &Rich) -> Option<(String, usize)> {
    if old == new {
        return None;
    }
    let o: Vec<char> = old.chars().collect();
    let n: Vec<char> = new.chars().collect();
    let fields = rich.fields(o.len());
    if fields.is_empty() {
        return None;
    }
    let mut p = 0;
    while p < o.len() && p < n.len() && o.get(p) == n.get(p) {
        p += 1;
    }
    let mut s = 0;
    while s < o.len() - p && s < n.len() - p && o.get(o.len() - 1 - s) == n.get(n.len() - 1 - s) {
        s += 1;
    }
    let removed_end = o.len() - s;
    let ins: String = n.get(p..n.len() - s).unwrap_or(&[]).iter().collect();
    let k = ins.chars().count();
    let collect = |a: usize, b: usize| -> String { o.get(a..b).unwrap_or(&[]).iter().collect() };
    if removed_end == p {
        // Only typed: inside a field the text goes behind it.
        let inside = fields.iter().find(|(a, b, _)| p > *a && p < *b)?;
        let b = inside.1;
        let out = format!("{}{ins}{}", collect(0, b), collect(b, o.len()));
        return Some((out, b + k));
    }
    // Deleted (and maybe typed over): fields cut into go as a whole.
    let (mut lo, mut hi) = (p, removed_end);
    let mut cut = false;
    for (a, b, _) in &fields {
        let overlaps = p < *b && removed_end > *a;
        let whole = p <= *a && removed_end >= *b;
        if overlaps && !whole {
            lo = lo.min(*a);
            hi = hi.max(*b);
            cut = true;
        }
    }
    if !cut {
        return None;
    }
    let out = format!("{}{ins}{}", collect(0, lo), collect(hi, o.len()));
    Some((out, lo + k))
}

impl Rich {

    /// The format of paragraph `k`.
    pub fn para(&self, k: usize) -> ParaFmt {
        self.paras.get(k).cloned().unwrap_or_default()
    }

    /// One format per character of a text `len` characters long.
    fn per_char(&self, len: usize) -> Vec<CharFmt> {
        let mut v = vec![CharFmt::default(); len];
        for s in &self.runs {
            for c in v.iter_mut().take(s.b.min(len)).skip(s.a) {
                *c = s.f.clone();
            }
        }
        v
    }

    /// Runs again from one format per character.
    fn set_per_char(&mut self, v: &[CharFmt]) {
        self.runs.clear();
        let mut i = 0;
        while i < v.len() {
            let mut j = i + 1;
            while j < v.len() && v.get(j) == v.get(i) {
                j += 1;
            }
            if let Some(f) = v.get(i).filter(|f| !f.is_empty()) {
                self.runs.push(Span { a: i, b: j, f: f.clone() });
            }
            i = j;
        }
    }

    /// Change the format of characters `a..b` of a text `len` characters long.
    pub fn format(&mut self, len: usize, a: usize, b: usize, base: &TextStyle, f: &dyn Fn(&mut CharFmt)) {
        let mut v = self.per_char(len);
        for c in v.iter_mut().take(b.min(len)).skip(a) {
            f(c);
            c.tidy(base);
        }
        self.set_per_char(&v);
    }

    /// Whole-text change of the base format from `before` to `after`: the parts that had their own
    /// value for a changed property take the new one.
    pub fn base_changed(&mut self, before: &TextStyle, after: &TextStyle) {
        for s in &mut self.runs {
            if before.font != after.font {
                s.f.font = None;
            }
            if (before.size_pt - after.size_pt).abs() > 1e-9 {
                s.f.size_pt = None;
            }
            if before.color != after.color {
                s.f.color = None;
            }
            if before.bold != after.bold {
                s.f.bold = None;
            }
            if before.italic != after.italic {
                s.f.italic = None;
            }
            if before.underline != after.underline {
                s.f.underline = None;
            }
            if before.strike != after.strike {
                s.f.strike = None;
            }
            if (before.spacing - after.spacing).abs() > 1e-9 {
                s.f.spacing = None;
            }
            s.f.tidy(after);
        }
        self.runs.retain(|s| !s.f.is_empty() && s.a < s.b);
        if before.halign != after.halign {
            for p in &mut self.paras {
                p.halign = None;
            }
        }
        self.tidy_paras();
    }

    /// Characters `a..b` take the change from `before` to `after` (their format as shown) as
    /// their own; `base` is the shape's format.
    pub fn format_like(&mut self, len: usize, a: usize, b: usize, base: &TextStyle, before: &TextStyle, after: &TextStyle) {
        let (b0, a0) = (before.clone(), after.clone());
        self.format(len, a, b, base, &|c: &mut CharFmt| take_change(c, &b0, &a0));
    }

    /// Change the paragraphs that characters `a..b` of `text` touch.
    pub fn format_paras(&mut self, text: &str, a: usize, b: usize, f: &dyn Fn(&mut ParaFmt)) {
        let ranges = para_ranges(text);
        for (k, (pa, pb)) in ranges.iter().enumerate() {
            let touched = (*pa <= a && a <= *pb) || (*pa <= b && b <= *pb) || (a <= *pa && *pb <= b);
            if touched {
                while self.paras.len() <= k {
                    self.paras.push(ParaFmt::default());
                }
                if let Some(p) = self.paras.get_mut(k) {
                    f(p);
                }
            }
        }
        self.tidy_paras();
    }

    fn tidy_paras(&mut self) {
        while self.paras.last().is_some_and(ParaFmt::is_empty) {
            self.paras.pop();
        }
    }

    /// Follow a change of the text from `old` to `new` (one edit, as typing or pasting makes):
    /// formats move with their characters; new characters take `typing` or, without it, the format
    /// of the character before them.
    pub fn edited(&mut self, old: &str, new: &str, typing: Option<&CharFmt>) {
        if old == new {
            return;
        }
        let o: Vec<char> = old.chars().collect();
        let n: Vec<char> = new.chars().collect();
        let mut p = 0;
        while p < o.len() && p < n.len() && o.get(p) == n.get(p) {
            p += 1;
        }
        let mut s = 0;
        while s < o.len() - p && s < n.len() - p && o.get(o.len() - 1 - s) == n.get(n.len() - 1 - s) {
            s += 1;
        }
        let removed_end = o.len() - s;
        let inserted = n.len() - s - p;
        let fmt_new = typing.cloned().unwrap_or_else(|| self.typing_fmt(p));
        let v = self.per_char(o.len());
        let mut out: Vec<CharFmt> = Vec::with_capacity(n.len());
        out.extend(v.iter().take(p).cloned());
        out.extend(std::iter::repeat_n(fmt_new, inserted));
        out.extend(v.iter().skip(removed_end).cloned());
        self.set_per_char(&out);
        // Paragraphs: those before the edit stay, new line breaks copy the paragraph they are in,
        // paragraphs joined by deleting a line break keep the first one's format.
        let nl = |c: &[char]| c.iter().filter(|c| **c == '\n').count();
        let k0 = nl(o.get(..p).unwrap_or(&[]));
        let ke = nl(o.get(..removed_end).unwrap_or(&[]));
        let m = nl(n.get(p..p + inserted).unwrap_or(&[]));
        let total_old = nl(&o) + 1;
        let mut paras: Vec<ParaFmt> = (0..=k0).map(|k| self.para(k)).collect();
        let here = self.para(k0);
        paras.extend(std::iter::repeat_n(here, m));
        paras.extend((ke + 1..total_old).map(|k| self.para(k)));
        self.paras = paras;
        self.tidy_paras();
    }

    /// Formulas typed in braces become fields: `{PAGEPROPERTY("pageno")}` turns into a field
    /// when `ok` accepts the formula; `{{` and `}}` become plain braces. Text inside fields stays.
    /// Whether anything changed.
    pub fn braces_to_fields(&mut self, text: &mut String, ok: &dyn Fn(&str) -> bool) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let in_field = {
            let fields = self.fields(chars.len());
            move |i: usize| fields.iter().any(|(a, b, _)| i >= *a && i < *b)
        };
        // (from, to, what): plain text or a formula.
        let mut edits: Vec<(usize, usize, Option<String>, String)> = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            if in_field(i) {
                i += 1;
                continue;
            }
            let two = |c: char| chars.get(i) == Some(&c) && chars.get(i + 1) == Some(&c) && !in_field(i + 1);
            if two('{') {
                edits.push((i, i + 2, None, "{".into()));
                i += 2;
                continue;
            }
            if two('}') {
                edits.push((i, i + 2, None, "}".into()));
                i += 2;
                continue;
            }
            if chars[i] == '{'
                && let Some(len) = chars[i + 1..].iter().position(|c| *c == '}' || *c == '{')
                && chars[i + 1 + len] == '}'
                && !(i..=i + 1 + len).any(&in_field)
            {
                let inner: String = chars[i + 1..i + 1 + len].iter().collect();
                if !inner.trim().is_empty() && ok(inner.trim()) {
                    edits.push((i, i + 2 + len, Some(inner.trim().to_string()), String::new()));
                    i += 2 + len;
                    continue;
                }
            }
            i += 1;
        }
        if edits.is_empty() {
            return false;
        }
        for (a, b, formula, plain) in edits.into_iter().rev() {
            match formula {
                Some(f) => {
                    self.replace(text, a, b, "");
                    let id = self.next_field_id();
                    // A placeholder that cannot blend with the text around (the value comes next).
                    self.insert_field(text, a, "\u{2026}", TextField { id, formula: f, format: String::new() });
                }
                None => self.replace(text, a, b, &plain),
            }
        }
        true
    }

    /// Replace characters `a..b` of `text` with `with` (its characters take the format of the first
    /// replaced one).
    pub fn replace(&mut self, text: &mut String, a: usize, b: usize, with: &str) {
        let old = text.clone();
        let f = self.fmt_at(a);
        let mut s: String = old.chars().take(a).collect();
        s.push_str(with);
        s.extend(old.chars().skip(b));
        self.edited(&old, &s, Some(&f));
        *text = s;
    }

    /// The parts of a text `len` characters long, each with its format, covering it all.
    pub fn sections(&self, len: usize) -> Vec<(usize, usize, CharFmt)> {
        let mut v = Vec::new();
        let mut at = 0;
        for s in &self.runs {
            let (a, b) = (s.a.min(len), s.b.min(len));
            if a > at {
                v.push((at, a, CharFmt::default()));
            }
            if b > a {
                v.push((a, b, s.f.clone()));
                at = b;
            }
        }
        if at < len || v.is_empty() {
            v.push((at, len, CharFmt::default()));
        }
        v
    }

    /// All hyperlinks: the shape's, then those on parts of the text (each once).
    pub fn all_links(&self) -> Vec<Hyperlink> {
        let mut v = self.links.clone();
        for s in &self.runs {
            if let Some(l) = &s.f.link
                && !v.contains(l)
            {
                v.push(l.clone());
            }
        }
        v
    }

    /// Keep the runs inside a text `len` characters long.
    pub fn clamp(&mut self, len: usize) {
        for s in &mut self.runs {
            s.b = s.b.min(len);
            s.a = s.a.min(s.b);
        }
        self.runs.retain(|s| s.a < s.b && !s.f.is_empty());
    }
}

/// Put the change of a text format from `before` to `after` into `c`.
pub fn take_change(c: &mut CharFmt, before: &TextStyle, after: &TextStyle) {
    if before.font != after.font {
        c.font = Some(after.font.clone());
    }
    if (before.size_pt - after.size_pt).abs() > 1e-9 {
        c.size_pt = Some(after.size_pt);
    }
    if before.color != after.color {
        c.color = Some(after.color);
    }
    if before.bold != after.bold {
        c.bold = Some(after.bold);
    }
    if before.italic != after.italic {
        c.italic = Some(after.italic);
    }
    if before.underline != after.underline {
        c.underline = Some(after.underline);
    }
    if before.strike != after.strike {
        c.strike = Some(after.strike);
    }
    if (before.spacing - after.spacing).abs() > 1e-9 {
        c.spacing = Some(after.spacing);
    }
}

/// Whether a change of a text format touches the character properties.
pub fn chars_changed(before: &TextStyle, after: &TextStyle) -> bool {
    before.font != after.font || (before.size_pt - after.size_pt).abs() > 1e-9 || before.color != after.color || before.bold != after.bold || before.italic != after.italic || before.underline != after.underline || before.strike != after.strike || (before.spacing - after.spacing).abs() > 1e-9
}

/// The paragraphs of `text` as character ranges (without their line breaks).
pub fn para_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut a = 0;
    let mut i = 0;
    for c in text.chars() {
        if c == '\n' {
            v.push((a, i));
            a = i + 1;
        }
        i += 1;
    }
    v.push((a, i));
    v
}

/// Characters `a..b` of `text` as a string.
pub fn chars(text: &str, a: usize, b: usize) -> String {
    text.chars().skip(a).take(b.saturating_sub(a)).collect()
}

/// Where each character of text along an outline sits: the middle of its baseline and its turn
/// (degrees, counter-clockwise, page coordinates with y up). `widths` are the characters'
/// advances in mm, `ascent` the height of the text above its baseline. Characters that do not
/// fit on an open line are left out.
pub fn along(outline: &[P], closed: bool, widths: &[f64], ascent: f64, pt: &PathText) -> Vec<Option<(P, f64)>> {
    let mut path: Vec<P> = outline.to_vec();
    if path.len() < 2 || widths.is_empty() {
        return vec![None; widths.len()];
    }
    if closed {
        // Clockwise from the top, so the text reads left to right over the top and "above" is outside.
        if crate::ops::signed_area(&path) > 0.0 {
            path.reverse();
        }
        let top = path.iter().enumerate().fold((0, f64::NEG_INFINITY), |b, (i, p)| if p.1 > b.1 { (i, p.1) } else { b }).0;
        path.rotate_left(top);
        if let Some(f) = path.first().copied() {
            path.push(f);
        }
    } else if path.first().zip(path.last()).is_some_and(|(a, b)| b.0 < a.0 - 1e-9) {
        // A line drawn from right to left: the text still reads left to right.
        path.reverse();
    }
    let mut cum = vec![0.0];
    for w in path.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        cum.push(cum.last().copied().unwrap_or(0.0) + l);
    }
    let total = cum.last().copied().unwrap_or(0.0);
    if total <= 1e-9 {
        return vec![None; widths.len()];
    }
    let text_len: f64 = widths.iter().sum();
    let n = widths.len();
    let (mut start, gap) = match pt.align {
        PathAlign::Start => (0.0, 0.0),
        PathAlign::Center => ((total - text_len) / 2.0, 0.0),
        PathAlign::End => (total - text_len, 0.0),
        PathAlign::Full if closed => (0.0, (total - text_len) / n as f64),
        PathAlign::Full if n > 1 => (0.0, (total - text_len) / (n - 1) as f64),
        PathAlign::Full => ((total - text_len) / 2.0, 0.0),
    };
    if closed && pt.align == PathAlign::Center {
        // Centred over the top.
        start = -text_len / 2.0;
    } else if closed && pt.align == PathAlign::End {
        start = -text_len;
    }
    let at = |d: f64| -> (P, P) {
        let d = if closed { d.rem_euclid(total) } else { d };
        let k = cum.iter().rposition(|c| *c <= d).unwrap_or(0).min(path.len().saturating_sub(2));
        let (a, b) = (path.get(k).copied().unwrap_or((0.0, 0.0)), path.get(k + 1).copied().unwrap_or((0.0, 0.0)));
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-12);
        let t = (d - cum.get(k).copied().unwrap_or(0.0)) / l;
        ((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), ((b.0 - a.0) / l, (b.1 - a.1) / l))
    };
    // The baseline sits `offset` off the outline (above), or the text's top does (below).
    let off = match pt.side {
        PathSide::Above => pt.offset,
        PathSide::Below => -(pt.offset + ascent),
    };
    let mut v = Vec::with_capacity(n);
    let mut d = start;
    for w in widths {
        let mid = d + w / 2.0;
        if !closed && (mid < -1e-6 || mid > total + 1e-6) {
            v.push(None);
        } else {
            let (p, dir) = at(mid);
            // Left of the direction is "above" for a line and outside for a clockwise ring.
            let nrm = (-dir.1, dir.0);
            v.push(Some(((p.0 + nrm.0 * off, p.1 + nrm.1 * off), dir.1.atan2(dir.0).to_degrees())));
        }
        d += w + gap;
    }
    v
}

/// A shape with text along its outline as a group: the shape without its text and one turned
/// text shape per character (for programs that cannot put text on an outline, as Visio).
/// `widths` are the characters' advances in mm, `ascent` the text's height above its baseline.
pub fn path_group(s: &crate::shapes::Shape, widths: &[f64], ascent: f64) -> Option<crate::shapes::Shape> {
    use crate::shapes::{Kind, Shape};
    let pt = s.rich.path?;
    let mut plain = s.clone();
    plain.text.clear();
    plain.rich = Rich::default();
    let chars: Vec<char> = s.text.chars().collect();
    let at = along(&s.outline(), !s.is_open(), widths, ascent, &pt);
    let mut members = vec![plain];
    for (i, (c, place)) in chars.iter().zip(at).enumerate() {
        let Some((p, ang)) = place else { continue };
        if c.is_whitespace() {
            continue;
        }
        let f = s.rich.fmt_at(i);
        let mut t = f.apply(&s.style.text);
        t.wrap = false;
        t.margin = 0.0;
        t.bg = None;
        t.halign = HAlign::Center;
        t.valign = crate::style::VAlign::Middle;
        let w = widths.get(i).copied().unwrap_or(1.0).max(0.1);
        let h = t.size_mm() * 1.2;
        let up = ang.to_radians();
        let nrm = (-up.sin(), up.cos());
        let c0 = (p.0 + nrm.0 * ascent * 0.45, p.1 + nrm.1 * ascent * 0.45);
        let mut l = Shape::from_drag(0, Kind::Text, (c0.0 - w / 2.0, c0.1 - h / 2.0), (c0.0 + w / 2.0, c0.1 + h / 2.0));
        l.angle = crate::shapes::norm_angle(ang);
        l.text = c.to_string();
        l.style.fill = None;
        l.style.line = None;
        l.style.text = t;
        members.push(l);
    }
    let mut g = Shape::group(s.id, members);
    g.name = s.name.clone();
    g.rich.links = s.rich.all_links();
    Some(g)
}

#[cfg(test)]
mod tests {
    #[test]
    fn fields_go_as_a_whole() {
        let mut r = Rich::default();
        let mut text = "IP  ok".to_string();
        let f = TextField { id: 1, formula: "Prop.IP".into(), format: String::new() };
        let end = r.insert_field(&mut text, 3, "10.0.0.1", f);
        assert_eq!(text, "IP 10.0.0.1 ok");
        assert_eq!(end, 11);
        assert_eq!(r.fields(14).first().map(|x| (x.0, x.1)), Some((3, 11)));
        // Backspace at the end of the field takes all of it.
        let (fixed, at) = fix_field_edit(&text, "IP 10.0.0. ok", &r).unwrap_or_default();
        assert_eq!((fixed.as_str(), at), ("IP  ok", 3));
        // Typing inside goes behind it.
        let (fixed, at) = fix_field_edit(&text, "IP 10.X0.0.1 ok", &r).unwrap_or_default();
        assert_eq!((fixed.as_str(), at), ("IP 10.0.0.1X ok", 12));
        // Outside the field all is fine.
        assert_eq!(fix_field_edit(&text, "IP 10.0.0.1 okay", &r), None);
        // Typing at its end does not make the field longer.
        let mut r2 = r.clone();
        r2.edited(&text, "IP 10.0.0.1! ok", None);
        assert_eq!(r2.fields(15).first().map(|x| (x.0, x.1)), Some((3, 11)));
        // A new value replaces the old one and keeps the field.
        let mut t = text.clone();
        assert!(r.refresh_fields(&mut t, &|_| "192.168.1.1".into()));
        assert_eq!(t, "IP 192.168.1.1 ok");
        assert_eq!(r.fields(17).first().map(|x| (x.0, x.1)), Some((3, 14)));
        assert!(!r.refresh_fields(&mut t, &|_| "192.168.1.1".into()));
    }

    use super::*;

    #[test]
    fn formulas_in_braces_become_fields() {
        let mut r = Rich::default();
        let mut t = String::from("Seite {PAGEPROPERTY(\"pageno\")} von {x} {{y}}");
        assert!(r.braces_to_fields(&mut t, &|f| f.contains('(')));
        assert_eq!(t, "Seite \u{2026} von {x} {y}");
        let f = r.fields(t.chars().count());
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, 6);
        assert_eq!(f[0].2.formula, "PAGEPROPERTY(\"pageno\")");
        assert!(!r.braces_to_fields(&mut String::from("nichts"), &|_| true));
    }

    fn bold() -> impl Fn(&mut CharFmt) {
        |c: &mut CharFmt| c.bold = Some(true)
    }

    #[test]
    fn formats_follow_the_text() {
        let base = TextStyle::default();
        let mut r = Rich::default();
        r.format(11, 6, 11, &base, &bold());
        assert_eq!(r.runs, vec![Span { a: 6, b: 11, f: CharFmt { bold: Some(true), ..Default::default() } }]);
        // Typing in front moves the bold part.
        r.edited("Hallo Welt!", "Ja, Hallo Welt!", None);
        assert_eq!((r.runs[0].a, r.runs[0].b), (10, 15));
        // Typing inside the bold part makes it longer.
        r.edited("Ja, Hallo Welt!", "Ja, Hallo Weltall!", None);
        assert_eq!((r.runs[0].a, r.runs[0].b), (10, 18));
        // Deleting over the edge.
        r.edited("Ja, Hallo Weltall!", "Ja, Hallotall!", None);
        assert_eq!((r.runs[0].a, r.runs[0].b), (9, 14));
        // The same format again on the base: no own value left.
        r.format(14, 0, 14, &TextStyle { bold: true, ..base.clone() }, &bold());
        assert!(r.runs.is_empty());
    }

    #[test]
    fn paragraphs_follow_line_breaks() {
        let mut r = Rich::default();
        let text = "eins\nzwei\ndrei";
        r.format_paras(text, 5, 6, &|p| p.bullet = true);
        assert!(r.para(1).bullet);
        assert!(!r.para(0).bullet && !r.para(2).bullet);
        // A new line inside "zwei": both halves keep the bullet.
        r.edited(text, "eins\nzw\nei\ndrei", None);
        assert!(r.para(1).bullet && r.para(2).bullet && !r.para(3).bullet);
        // Joining "eins" and "zw": the first keeps its format.
        r.edited("eins\nzw\nei\ndrei", "einszw\nei\ndrei", None);
        assert!(!r.para(0).bullet && r.para(1).bullet);
    }

    #[test]
    fn whole_text_change_wins() {
        let base = TextStyle::default();
        let mut r = Rich::default();
        r.format(5, 0, 2, &base, &|c| c.color = Some([255, 0, 0]));
        r.format(5, 3, 5, &base, &bold());
        let after = TextStyle { color: [0, 0, 255], ..base.clone() };
        r.base_changed(&base, &after);
        assert_eq!(r.runs.len(), 1, "only the bold part is left");
        let mut t = String::from("abcde");
        r.replace(&mut t, 3, 5, "XYZ");
        assert_eq!(t, "abcXYZ");
        assert_eq!((r.runs[0].a, r.runs[0].b), (3, 6));
    }

    #[test]
    fn text_along_a_line_and_a_circle() {
        let line = [(0.0, 0.0), (100.0, 0.0)];
        let w = [10.0; 4];
        let at = along(&line, false, &w, 3.0, &PathText { align: PathAlign::Center, ..Default::default() });
        let xs: Vec<f64> = at.iter().flatten().map(|(p, _)| p.0.round()).collect();
        assert_eq!(xs, vec![35.0, 45.0, 55.0, 65.0]);
        let full = along(&line, false, &w, 3.0, &PathText { align: PathAlign::Full, ..Default::default() });
        let xs: Vec<f64> = full.iter().flatten().map(|(p, _)| p.0.round()).collect();
        assert_eq!(xs, vec![5.0, 35.0, 65.0, 95.0]);
        // A circle: centred over the top, outside it, turning clockwise.
        let ring: Vec<P> = (0..72).map(|i| ((i as f64 * 5.0).to_radians().cos() * 50.0, (i as f64 * 5.0).to_radians().sin() * 50.0)).collect();
        let at = along(&ring, true, &[4.0, 4.0], 3.0, &PathText { offset: 2.0, ..Default::default() });
        let (p0, a0) = at[0].unwrap_or(((0.0, 0.0), 0.0));
        let (p1, _) = at[1].unwrap_or(((0.0, 0.0), 0.0));
        assert!(p0.0 < 0.0 && p1.0 > 0.0 && p0.1 > 50.0, "{p0:?} {p1:?}");
        assert!(a0.abs() < 10.0, "level at the top: {a0}");
    }
}
