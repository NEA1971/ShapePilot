//! Boxes of an organisation chart (1.22.18): a group whose members are drawn from its shape data
//! (title, name, department, colours and four tags), its size and its text format. The data is
//! the only place where these values are, so a window, the shape data and a linked table all
//! change the same thing; [`tidy`] draws the box anew when something changed.

use serde::{Deserialize, Serialize};

use crate::shapes::{DataField, Kind, P, Shape};
use crate::style::{BLACK, HAlign, Rgb, Style, VAlign, WHITE, from_hex, to_hex};

/// How the box is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Card {
    /// Title on top, tags as a strip along the bottom.
    TagsBelow,
    /// Title on top, tags as a column on the right.
    TagsBeside,
    /// Title on top, tags as small boxes hanging under the frame.
    TagsHanging,
    /// Title in a coloured field on the left, tags at the bottom right.
    TitleBeside,
}

impl Card {
    pub const ALL: [Card; 4] = [Card::TagsBelow, Card::TagsBeside, Card::TagsHanging, Card::TitleBeside];
}

/// How many tags a box has, and how long one may be.
pub const TAGS: usize = 4;
pub const TAG_CHARS: usize = 4;

/// The field names, German and English; a box understands both.
const TITLE: [&str; 2] = ["Titel", "Title"];
const NAME: [&str; 2] = ["Name", "Name"];
const UNIT: [&str; 2] = ["Abteilung", "Department"];
const FRAME: [&str; 2] = ["Rahmenfarbe", "Frame_colour"];
const HEAD: [&str; 2] = ["Titelfarbe", "Title_colour"];

fn tag_names(k: usize) -> [[String; 2]; 3] {
    let n = k + 1;
    [[format!("Tag{n}"), format!("Tag{n}")], [format!("Tag{n}_Farbe"), format!("Tag{n}_colour")], [format!("Tag{n}_An"), format!("Tag{n}_on")]]
}

/// The colours a new box has.
pub const FRAME_COLOUR: Rgb = [31, 78, 121];
const TAG_COLOURS: [Rgb; TAGS] = [[112, 173, 71], [255, 192, 0], [91, 155, 213], [237, 125, 49]];

#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub on: bool,
    pub text: String,
    pub colour: Rgb,
}

/// What a box shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub title: String,
    pub name: String,
    pub unit: String,
    pub frame: Rgb,
    pub head: Rgb,
    pub tags: [Tag; TAGS],
}

fn get<'a, S: AsRef<str>>(data: &'a [DataField], names: &[S; 2]) -> Option<&'a str> {
    names.iter().find_map(|n| data.iter().find(|d| d.name.trim().eq_ignore_ascii_case(n.as_ref()))).map(|d| d.value.trim())
}

fn put<S: AsRef<str>>(data: &mut Vec<DataField>, names: &[S; 2], value: String) {
    let at = names.iter().find_map(|n| data.iter().position(|d| d.name.trim().eq_ignore_ascii_case(n.as_ref())));
    match at.and_then(|i| data.get_mut(i)) {
        Some(d) => d.value = value,
        None => data.push(DataField { name: names[0].as_ref().into(), label: names[0].as_ref().replace('_', " "), value, ..Default::default() }),
    }
}

fn is_off(v: &str) -> bool {
    ["0", "false", "falsch", "nein", "no", "aus", "off"].contains(&v.to_lowercase().as_str())
}

impl Values {
    pub fn read(s: &Shape) -> Values {
        let d = &s.data;
        let text = |n: &[&str; 2]| get(d, n).unwrap_or_default().to_string();
        let colour = |v: Option<&str>, or: Rgb| v.and_then(from_hex).unwrap_or(or);
        Values {
            title: text(&TITLE),
            name: text(&NAME),
            unit: text(&UNIT),
            frame: colour(get(d, &FRAME), FRAME_COLOUR),
            head: colour(get(d, &HEAD), FRAME_COLOUR),
            tags: std::array::from_fn(|k| {
                let [t, c, on] = tag_names(k);
                let text: String = get(d, &t).unwrap_or_default().chars().take(TAG_CHARS).collect();
                // Without a word on it (a table that has only texts) a tag with a text is shown.
                let shown = match get(d, &on) {
                    Some(v) if !v.is_empty() => !is_off(v),
                    _ => !text.is_empty(),
                };
                Tag { on: shown, text, colour: colour(get(d, &c), TAG_COLOURS[k]) }
            }),
        }
    }

    pub fn write(&self, s: &mut Shape) {
        let d = &mut s.data;
        put(d, &TITLE, self.title.clone());
        put(d, &NAME, self.name.clone());
        put(d, &UNIT, self.unit.clone());
        put(d, &FRAME, to_hex(self.frame));
        put(d, &HEAD, to_hex(self.head));
        for (k, t) in self.tags.iter().enumerate() {
            let [text, colour, on] = tag_names(k);
            put(d, &text, t.text.chars().take(TAG_CHARS).collect());
            put(d, &colour, to_hex(t.colour));
            put(d, &on, if t.on { "1" } else { "0" }.into());
        }
    }
}

/// Black or white, whichever reads better on `c`.
pub fn ink_on(c: Rgb) -> Rgb {
    let l = 0.299 * f64::from(c[0]) + 0.587 * f64::from(c[1]) + 0.114 * f64::from(c[2]);
    if l > 150.0 { BLACK } else { WHITE }
}

/// A box of the stencil, 48 × 24 mm.
pub fn make(kind: Card, english: bool) -> Shape {
    let l = usize::from(english);
    let t = |de: &str, en: &str| if english { en } else { de }.to_string();
    let mut s = Shape::from_drag(0, Kind::Group, (-24.0, -12.0), (24.0, 12.0));
    s.style = Style { fill: None, line: None, ..Style::default() };
    s.style.text.size_pt = 9.0;
    s.base = (48.0, 24.0);
    s.card = Some(kind);
    s.conn = Some(vec![(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)]);
    s.behavior.group_select = crate::sheet::GroupSelect::GroupOnly;
    let field = |n: &str, label: String, invisible: bool, kind: i32| DataField { name: n.into(), label, invisible, kind, ..Default::default() };
    s.data = vec![
        field(TITLE[l], t("Titel", "Title"), false, 0),
        field(NAME[l], t("Name", "Name"), false, 0),
        field(UNIT[l], t("Abteilung", "Department"), false, 0),
        field(FRAME[l], t("Rahmenfarbe", "Frame colour"), true, 0),
        field(HEAD[l], t("Titelfarbe", "Title colour"), true, 0),
    ];
    for k in 0..TAGS {
        let n = tag_names(k);
        let label = format!("Tag {}", k + 1);
        s.data.push(field(&n[0][l], label.clone(), false, 0));
        s.data.push(field(&n[1][l], format!("{label} {}", t("Farbe", "colour")), true, 0));
        s.data.push(field(&n[2][l], format!("{label} {}", t("an", "on")), true, 3));
    }
    Values {
        title: if kind == Card::TitleBeside { t("Titel", "Title") } else { t("Organisationstitel", "Organisation title") },
        name: t("Name", "Name"),
        unit: t("Abteilung", "Department"),
        frame: FRAME_COLOUR,
        head: FRAME_COLOUR,
        tags: std::array::from_fn(|k| Tag { on: true, text: format!("T{}", k + 1), colour: TAG_COLOURS[k] }),
    }
    .write(&mut s);
    tidy_one(&mut s);
    s
}

type Box4 = (f64, f64, f64, f64);

/// The members of a box from its values; `body` is the look of its frame and background.
fn members(kind: Card, v: &Values, (w, h): P, body: &Style, text: &crate::style::TextStyle) -> Vec<Shape> {
    let em = text.size_mm();
    let (x0, y0, x1, y1) = (-w / 2.0, -h / 2.0, w / 2.0, h / 2.0);
    let on: Vec<&Tag> = v.tags.iter().filter(|t| t.on).collect();
    let n = on.len() as f64;
    let head_h = (em * 1.9).min(h * 0.35);
    let tag_h = if on.is_empty() { 0.0 } else { (em * 1.5).min(h * 0.25) };
    let mut out = Vec::new();
    let mut area = |b: Box4, fill: Option<Rgb>, line: Option<Rgb>, words: &str, size: f64, bold: bool, colour: Rgb, wrap: bool| {
        let mut s = Shape::from_drag(0, Kind::Rect, (b.0, b.1), (b.2, b.3));
        s.style = Style { fill, line, line_w: body.line_w, ..Style::default() };
        s.style.text = crate::style::TextStyle { size_pt: text.size_pt * size, bold: bold || text.bold, color: colour, halign: HAlign::Center, valign: VAlign::Middle, margin: 0.6, wrap, bg: None, ..text.clone() };
        s.text = words.into();
        s.conn = Some(Vec::new());
        out.push(s);
    };
    // The frame itself: without the row of tags hanging under it.
    let fy = if kind == Card::TagsHanging { y0 + tag_h } else { y0 };
    let (frame, ink) = (Some(v.frame), text.color);
    area((x0, fy, x1, y1), body.fill, frame, "", 1.0, false, ink, false);
    // Where name and department go.
    let (mut nx0, mut ny0, mut nx1, mut ny1) = (x0, fy, x1, y1);
    if kind == Card::TitleBeside {
        nx0 = x0 + w * 0.38;
        // Wrapped, but the longest word stays in one piece.
        let longest = v.title.split_whitespace().map(|x| x.chars().count()).max().unwrap_or(0).max(1);
        let fits = (w * 0.38 - 1.4) / (longest as f64 * 0.54 * em);
        area((x0, y0, nx0, y1), Some(v.head), frame, &v.title, fits.clamp(0.5, 0.95), true, ink_on(v.head), true);
    } else {
        ny1 = y1 - head_h;
        area((x0, ny1, x1, y1), Some(v.head), frame, &v.title, 1.0, true, ink_on(v.head), false);
    }
    let mut tags: Vec<Box4> = Vec::new();
    if !on.is_empty() {
        match kind {
            Card::TagsBelow => {
                ny0 = y0 + tag_h;
                tags.extend((0..on.len()).map(|k| (x0 + w * k as f64 / n, y0, x0 + w * (k as f64 + 1.0) / n, ny0)));
            }
            Card::TagsBeside => {
                nx1 = x1 - (em * 3.4).min(w * 0.3);
                let top = ny1;
                tags.extend((0..on.len()).map(|k| (nx1, top - (top - y0) * (k as f64 + 1.0) / n, x1, top - (top - y0) * k as f64 / n)));
            }
            Card::TagsHanging => {
                let tw = (em * 3.2).min(w / n);
                tags.extend((0..on.len()).map(|k| (tw * (k as f64 - n / 2.0), y0, tw * (k as f64 + 1.0 - n / 2.0), fy)));
            }
            Card::TitleBeside => {
                let tw = (em * 2.6).min((nx1 - nx0) / n);
                ny0 = y0 + tag_h;
                tags.extend((0..on.len()).map(|k| (x1 - tw * (n - k as f64), y0, x1 - tw * (n - k as f64 - 1.0), ny0)));
            }
        }
    }
    let mid = ny0 + (ny1 - ny0) * 0.46;
    area((nx0, mid, nx1, ny1), None, None, &v.name, 1.1, true, ink, false);
    area((nx0, ny0, nx1, mid), None, None, &v.unit, 0.9, false, ink, false);
    for (t, b) in on.iter().zip(tags) {
        area(b, Some(t.colour), frame, &t.text, 0.85, false, ink_on(t.colour), false);
    }
    out
}

pub(crate) fn same(a: &[Shape], b: &[Shape]) -> bool {
    let near = |a: P, b: P| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a.pin, b.pin) && near((a.w, a.h), (b.w, b.h)) && a.text == b.text && a.style == b.style && a.pts.len() == b.pts.len() && a.pts.iter().zip(&b.pts).all(|(p, q)| near(*p, *q)))
}

/// Draw one box anew if it does not show its values; whether anything changed.
pub(crate) fn tidy_one(s: &mut Shape) -> bool {
    let Some(kind) = s.card else { return false };
    if s.kind != Kind::Group || s.w < 1e-3 || s.h < 1e-3 {
        return false;
    }
    let body = s.children.first().map_or_else(|| Style { line_w: 0.35, ..Style::default() }, |c| c.style.clone());
    let mut new = members(kind, &Values::read(s), (s.w, s.h), &body, &s.style.text);
    if let Some(b) = new.first_mut() {
        // The background keeps what the format window gave it.
        b.style.transparency = body.transparency;
        b.style.gradient = body.gradient.clone();
        b.style.pattern = body.pattern.clone();
        b.style.shadow = body.shadow.clone();
        b.style.dash = body.dash;
    }
    if s.base == (s.w, s.h) && same(&s.children, &new) {
        return false;
    }
    for (n, o) in new.iter_mut().zip(&s.children) {
        n.id = o.id;
    }
    s.children = new;
    s.base = (s.w, s.h);
    true
}

/// Draw the boxes among `shapes` (also in groups) anew where needed; whether anything changed.
pub fn tidy(shapes: &mut [Shape]) -> bool {
    let mut any = false;
    for s in shapes {
        if s.card.is_some() {
            any |= tidy_one(s);
        } else if !s.children.is_empty() {
            any |= tidy(&mut s.children);
        }
    }
    any
}

impl Shape {
    /// After its format was changed as a whole: the line colour is the colour of the frame, the
    /// fill that of the background (the first member keeps it).
    pub(crate) fn card_restyled(&mut self, was: Option<Rgb>) {
        if self.card.is_none() {
            return;
        }
        if let Some(c) = self.children.first().map(|c| c.style.line).filter(|c| *c != was).flatten() {
            put(&mut self.data, &FRAME, to_hex(c));
        }
        tidy_one(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_shows_its_data_and_switched_off_tags_make_room() {
        for kind in Card::ALL {
            let mut s = make(kind, false);
            assert!(!tidy_one(&mut s), "{kind:?}: right from the start");
            assert_eq!(s.children.len(), 8, "{kind:?}");
            let inside = |s: &Shape| s.children.iter().all(|c| { let b = c.bounds(); b.0 >= -s.w / 2.0 - 1e-6 && b.2 <= s.w / 2.0 + 1e-6 && b.1 >= -s.h / 2.0 - 1e-6 && b.3 <= s.h / 2.0 + 1e-6 });
            assert!(inside(&s), "{kind:?}");
            let mut v = Values::read(&s);
            v.name = "Erika Muster".into();
            v.tags[1].on = false;
            v.tags[3].text = "ABCDEF".into();
            v.write(&mut s);
            assert!(tidy_one(&mut s));
            assert_eq!(s.children.len(), 7);
            assert!(s.children.iter().any(|c| c.text == "Erika Muster") && s.children.iter().any(|c| c.text == "ABCD"), "at most four characters");
            for t in &mut v.tags {
                t.on = false;
            }
            v.write(&mut s);
            tidy_one(&mut s);
            assert_eq!(s.children.len(), 4, "no strip without tags");
            s.w = 90.0;
            tidy_one(&mut s);
            assert!(inside(&s) && s.base == (90.0, 24.0));
            assert_eq!(Values::read(&s), Values { tags: Values::read(&s).tags, ..v });
        }
    }

    #[test]
    fn a_table_with_only_texts_fills_a_box() {
        let mut s = make(Card::TagsBelow, true);
        s.data = vec![
            DataField { name: "title".into(), value: "Operations".into(), ..Default::default() },
            DataField { name: "Tag2".into(), value: "OP".into(), ..Default::default() },
            DataField { name: "Title_colour".into(), value: "no colour".into(), ..Default::default() },
        ];
        let v = Values::read(&s);
        assert_eq!((v.title.as_str(), v.head), ("Operations", FRAME_COLOUR));
        assert_eq!(v.tags.iter().map(|t| t.on).collect::<Vec<_>>(), [false, true, false, false]);
    }

    #[test]
    fn the_format_changes_frame_and_background_only() {
        let mut s = make(Card::TagsBelow, false);
        s.restyle(&|st| st.fill = Some([240, 240, 200]));
        assert_eq!(s.children[0].style.fill, Some([240, 240, 200]));
        assert_eq!(s.children[1].style.fill, Some(FRAME_COLOUR), "the title keeps its colour");
        s.restyle(&|st| st.line = Some([200, 0, 0]));
        assert_eq!(Values::read(&s).frame, [200, 0, 0]);
        s.restyle(&|st| st.text.size_pt = 12.0);
        assert!((s.children[1].style.text.size_pt - 12.0).abs() < 1e-9);
        assert_eq!(s.children[0].style.fill, Some([240, 240, 200]));
    }
}
