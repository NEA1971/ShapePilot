//! Styles (named formats for line, fill and text, built on one another), layers of a page,
//! protection, behaviour and the special fields of a shape (Visio: Format › Special).

use serde::{Deserialize, Serialize};

use crate::shapes::Shape;
use crate::style::{Rgb, Style};

/// The three parts of a format a style can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Line,
    Fill,
    Text,
}

pub const PARTS: [Part; 3] = [Part::Line, Part::Fill, Part::Text];

/// A named style (Visio: StyleSheet).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleDef {
    pub id: u32,
    pub name: String,
    /// The style it builds on: parts it does not set come from there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub based_on: Option<u32>,
    pub line: bool,
    pub fill: bool,
    pub text: bool,
    /// The values; only the parts switched on count.
    pub style: Style,
}

impl Default for StyleDef {
    fn default() -> Self {
        StyleDef { id: 0, name: String::new(), based_on: None, line: true, fill: true, text: true, style: Style::default() }
    }
}

impl StyleDef {
    pub fn sets(&self, p: Part) -> bool {
        match p {
            Part::Line => self.line,
            Part::Fill => self.fill,
            Part::Text => self.text,
        }
    }
}

/// The styles a shape uses for its line, fill and text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleRefs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<u32>,
}

impl StyleRefs {
    pub fn is_empty(&self) -> bool {
        *self == StyleRefs::default()
    }

    pub fn get(&self, p: Part) -> Option<u32> {
        match p {
            Part::Line => self.line,
            Part::Fill => self.fill,
            Part::Text => self.text,
        }
    }

    pub fn set(&mut self, p: Part, v: Option<u32>) {
        match p {
            Part::Line => self.line = v,
            Part::Fill => self.fill = v,
            Part::Text => self.text = v,
        }
    }
}

/// Copy part `p` of format `from` into `to`.
pub fn copy_part(p: Part, from: &Style, to: &mut Style) {
    match p {
        Part::Line => {
            to.line = from.line;
            to.line_w = from.line_w;
            to.dash = from.dash.clone();
            to.dash_scale = from.dash_scale;
            to.cap = from.cap.clone();
            to.begin = from.begin.clone();
            to.end = from.end.clone();
            to.radius = from.radius;
            to.bevel = from.bevel;
        }
        Part::Fill => {
            to.fill = from.fill;
            to.transparency = from.transparency;
            to.gradient = from.gradient.clone();
            to.pattern = from.pattern.clone();
            to.shadow = from.shadow.clone();
        }
        Part::Text => to.text = from.text.clone(),
    }
}

/// The values of part `p` of a format as JSON fields (to compare them one by one).
fn part_fields(p: Part, s: &Style) -> Vec<(String, serde_json::Value)> {
    let Ok(serde_json::Value::Object(map)) = serde_json::to_value(s) else { return Vec::new() };
    let keys: &[&str] = match p {
        Part::Line => &["line", "line_w", "dash", "dash_scale", "cap", "begin", "end", "radius", "bevel"],
        Part::Fill => &["fill", "transparency", "gradient", "pattern", "shadow"],
        Part::Text => &[],
    };
    if p == Part::Text {
        let Some(serde_json::Value::Object(t)) = map.get("text") else { return Vec::new() };
        return t.iter().map(|(k, v)| (format!("text.{k}"), v.clone())).collect();
    }
    keys.iter().map(|k| ((*k).to_string(), map.get(*k).cloned().unwrap_or(serde_json::Value::Null))).collect()
}

/// Set one field (as [`part_fields`] names it) of a format.
fn set_field(s: &mut Style, key: &str, v: &serde_json::Value) {
    let Ok(serde_json::Value::Object(mut map)) = serde_json::to_value(&*s) else { return };
    match key.strip_prefix("text.") {
        Some(k) => {
            if let Some(serde_json::Value::Object(t)) = map.get_mut("text") {
                t.insert(k.to_string(), v.clone());
            }
        }
        None => {
            map.insert(key.to_string(), v.clone());
        }
    }
    if let Ok(n) = serde_json::from_value::<Style>(serde_json::Value::Object(map)) {
        *s = n;
    }
}

/// The styles of a drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Styles<'a>(pub &'a [StyleDef]);

impl Styles<'_> {
    pub fn get(&self, id: u32) -> Option<&StyleDef> {
        self.0.iter().find(|s| s.id == id)
    }

    /// The style that gives part `p` for style `id`: itself, or the one it builds on (up to 20
    /// steps, so a loop cannot hang).
    pub fn source(&self, id: u32, p: Part) -> Option<&StyleDef> {
        let mut at = self.get(id);
        for _ in 0..20 {
            let s = at?;
            if s.sets(p) {
                return Some(s);
            }
            at = s.based_on.and_then(|b| self.get(b));
        }
        None
    }

    /// The format of part `p` of style `id` written into `to`; false if the style gives none.
    pub fn apply(&self, id: u32, p: Part, to: &mut Style) -> bool {
        match self.source(id, p) {
            Some(s) => {
                copy_part(p, &s.style, to);
                true
            }
            None => false,
        }
    }

    /// Whether `id` builds on `on` (or is it).
    pub fn builds_on(&self, id: u32, on: u32) -> bool {
        let mut at = Some(id);
        for _ in 0..20 {
            match at {
                Some(x) if x == on => return true,
                Some(x) => at = self.get(x).and_then(|s| s.based_on),
                None => return false,
            }
        }
        false
    }
}

/// Give shape `s` style `id` for part `p`. With `keep` the values the shape had of its own
/// (those that differ from its old style) stay; without, the style's values replace them all.
pub fn assign(styles: &[StyleDef], s: &mut Shape, p: Part, id: Option<u32>, keep: bool) {
    let st = Styles(styles);
    let mut old = s.style.clone();
    let had_old = s.styles.get(p).is_some_and(|o| st.apply(o, p, &mut old));
    s.styles.set(p, id);
    let Some(id) = id else { return };
    let mut new = s.style.clone();
    if !st.apply(id, p, &mut new) {
        return;
    }
    if keep && had_old {
        let olds = part_fields(p, &old);
        let mine = part_fields(p, &s.style);
        for (k, v) in part_fields(p, &new) {
            let o = olds.iter().find(|(x, _)| *x == k).map(|x| &x.1);
            let m = mine.iter().find(|(x, _)| *x == k).map(|x| &x.1);
            if o == m {
                set_field(&mut s.style, &k, &v);
            }
        }
    } else {
        copy_part(p, &new, &mut s.style);
    }
    s.style.sanitize();
}

/// After style `changed` went from `before` to the styles in `after`: every shape using it (also
/// through styles built on it) takes the new values, except those it had of its own.
pub fn restyle_users(before: &[StyleDef], after: &[StyleDef], changed: u32, shapes: &mut [Shape]) {
    let (b, a) = (Styles(before), Styles(after));
    for s in shapes.iter_mut() {
        for p in PARTS {
            let Some(id) = s.styles.get(p) else { continue };
            if !a.builds_on(id, changed) && !b.builds_on(id, changed) {
                continue;
            }
            let mut old = s.style.clone();
            let mut new = s.style.clone();
            if !b.apply(id, p, &mut old) || !a.apply(id, p, &mut new) {
                continue;
            }
            let olds = part_fields(p, &old);
            let mine = part_fields(p, &s.style);
            for (k, v) in part_fields(p, &new) {
                let o = olds.iter().find(|(x, _)| *x == k).map(|x| &x.1);
                let m = mine.iter().find(|(x, _)| *x == k).map(|x| &x.1);
                if o == m {
                    set_field(&mut s.style, &k, &v);
                }
            }
        }
        restyle_users(before, after, changed, &mut s.children);
    }
}

/// The styles a new drawing starts with (fixed ids below 100).
pub fn default_styles(english: bool) -> Vec<StyleDef> {
    let n = |de: &str, en: &str| if english { en.to_string() } else { de.to_string() };
    let normal = Style::default();
    let none = Style { line: None, fill: None, ..Style::default() };
    let text_only = Style::default().for_text();
    let conn = Style { fill: None, ..Style::default() };
    vec![
        StyleDef { id: 1, name: n("Keine", "None"), style: none, ..Default::default() },
        StyleDef { id: 2, name: n("Normal", "Normal"), style: normal, ..Default::default() },
        StyleDef { id: 3, name: n("Text ohne Rahmen", "Text Only"), based_on: Some(2), style: text_only, ..Default::default() },
        StyleDef { id: 4, name: n("Verbinder", "Connector"), based_on: Some(2), fill: false, text: false, style: conn, ..Default::default() },
    ]
}

/// A layer of a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub print: bool,
    /// Its shapes cannot be selected or changed.
    pub locked: bool,
    /// Other shapes snap to its shapes.
    pub snap: bool,
    /// Connectors glue to its shapes.
    pub glue: bool,
    /// Its shapes shown in this colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// Transparency of the layer colour, 0–100 %.
    pub transparency: u8,
}

impl Default for Layer {
    fn default() -> Self {
        Layer { id: 0, name: String::new(), visible: true, print: true, locked: false, snap: true, glue: true, color: None, transparency: 0 }
    }
}

/// The layers of a page and which takes new shapes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub list: Vec<Layer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<u32>,
}

impl Layers {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&Layer> {
        self.list.iter().find(|l| l.id == id)
    }

    /// A new layer's id.
    pub fn next_id(&self) -> u32 {
        self.list.iter().map(|l| l.id + 1).max().unwrap_or(0)
    }

    /// Whether a shape on `ids` is shown (on no layer, or on at least one visible one).
    pub fn visible(&self, ids: &[u32]) -> bool {
        self.all_or_any(ids, |l| l.visible)
    }

    pub fn printed(&self, ids: &[u32]) -> bool {
        self.all_or_any(ids, |l| l.print && l.visible)
    }

    /// Locked: all its layers are locked (Visio: one unlocked layer frees it).
    pub fn locked(&self, ids: &[u32]) -> bool {
        let ls: Vec<&Layer> = ids.iter().filter_map(|i| self.get(*i)).collect();
        !ls.is_empty() && ls.iter().all(|l| l.locked)
    }

    pub fn snaps(&self, ids: &[u32]) -> bool {
        self.all_or_any(ids, |l| l.snap)
    }

    pub fn glues(&self, ids: &[u32]) -> bool {
        self.all_or_any(ids, |l| l.glue)
    }

    /// The colour a shape on `ids` takes: that of its first coloured layer.
    pub fn color(&self, ids: &[u32]) -> Option<(Rgb, u8)> {
        ids.iter().filter_map(|i| self.get(*i)).find_map(|l| l.color.map(|c| (c, l.transparency)))
    }

    fn all_or_any(&self, ids: &[u32], f: impl Fn(&Layer) -> bool) -> bool {
        let ls: Vec<&Layer> = ids.iter().filter_map(|i| self.get(*i)).collect();
        ls.is_empty() || ls.iter().any(|l| f(l))
    }

    pub fn sanitize(&mut self) {
        self.list.truncate(1000);
        for l in &mut self.list {
            l.transparency = l.transparency.min(100);
            l.name.truncate(200);
        }
        if self.active.is_some_and(|a| self.get(a).is_none()) {
            self.active = None;
        }
    }
}

/// What of a shape is protected (Visio: Protection).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lock {
    pub width: bool,
    pub height: bool,
    pub aspect: bool,
    pub x: bool,
    pub y: bool,
    pub rotate: bool,
    pub begin: bool,
    pub end: bool,
    pub text: bool,
    pub format: bool,
    pub delete: bool,
    pub select: bool,
}

impl Lock {
    pub fn any(&self) -> bool {
        *self != Lock::default()
    }

    /// Each protection with its text id, to show and switch them in order.
    pub fn fields(&mut self) -> [(&'static str, &mut bool); 12] {
        [
            ("lock.width", &mut self.width),
            ("lock.height", &mut self.height),
            ("lock.aspect", &mut self.aspect),
            ("lock.x", &mut self.x),
            ("lock.y", &mut self.y),
            ("lock.rotate", &mut self.rotate),
            ("lock.begin", &mut self.begin),
            ("lock.end", &mut self.end),
            ("lock.text", &mut self.text),
            ("lock.format", &mut self.format),
            ("lock.delete", &mut self.delete),
            ("lock.select", &mut self.select),
        ]
    }
}

/// Put back what `now` changed of `was` against its protection; true if something was put back.
/// Ends of a line glued to shapes may move (they follow the shapes).
pub fn hold(was: &Shape, now: &mut Shape) -> bool {
    let l = now.lock;
    if !l.any() {
        return false;
    }
    let before = now.clone();
    if l.x {
        now.pin.0 = was.pin.0;
    }
    if l.y {
        now.pin.1 = was.pin.1;
    }
    let glued = now.link.is_some();
    if !glued {
        if l.width {
            now.w = was.w;
        }
        if l.height {
            now.h = was.h;
        }
        if l.aspect && !l.width && !l.height && was.w > 1e-9 && was.h > 1e-9 && ((now.w / now.h) - (was.w / was.h)).abs() > 1e-6 {
            now.h = now.w * was.h / was.w;
        }
        if l.rotate {
            now.angle = was.angle;
        }
        if (l.begin || l.end) && now.is_open() && now.pts.len() == was.pts.len() && !(l.x || l.y || l.width || l.height) {
            let n = now.pts.len();
            if l.begin && n > 0 {
                now.pts[0] = was.pts[0];
            }
            if l.end && n > 1 {
                now.pts[n - 1] = was.pts[n - 1];
            }
        }
    }
    if l.text {
        now.text = was.text.clone();
        now.rich.runs = was.rich.runs.clone();
        now.rich.paras = was.rich.paras.clone();
    }
    if l.format {
        now.style = was.style.clone();
        now.styles = was.styles;
    }
    *now != before
}

/// How a shape behaves (Visio: Format › Behaviour).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Behavior {
    /// Handles as a line (two ends) or as a box (eight); `None` as its kind says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_line: Option<bool>,
    /// What a click on a member of this group selects.
    pub group_select: GroupSelect,
    /// The group's own text can be edited. (Stored under a new name: 1.7 to 1.9.2 wrote it off by
    /// mistake for every shape; those values are not read.)
    #[serde(rename = "edit_group_text", skip_serializing_if = "is_true")]
    pub group_text: bool,
    /// Show the selection handles. (New name for the same reason.)
    #[serde(rename = "show_handles", skip_serializing_if = "is_true")]
    pub handles: bool,
    /// What a double click does.
    pub double_click: DoubleClick,
}

fn is_true(v: &bool) -> bool {
    *v
}

impl Default for Behavior {
    fn default() -> Self {
        Behavior { as_line: None, group_select: GroupSelect::default(), group_text: true, handles: true, double_click: DoubleClick::default() }
    }
}

impl Behavior {
    pub fn is_default(&self) -> bool {
        *self == Behavior::default()
    }
}

/// Selecting in a group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupSelect {
    /// First the group, a second click a member (Visio: group first).
    #[default]
    GroupFirst,
    MembersFirst,
    GroupOnly,
}

/// What a double click on a shape does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoubleClick {
    Nothing,
    #[default]
    EditText,
    OpenGroup,
    FollowLink,
    Format,
    /// Go to the page of this name.
    Page(String),
}

/// The free fields of a shape (Visio: Format › Special).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Special {
    pub data1: String,
    pub data2: String,
    pub data3: String,
    /// Shown as tooltip.
    pub help: String,
}

impl Special {
    pub fn is_empty(&self) -> bool {
        *self == Special::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Kind;

    fn red() -> Vec<StyleDef> {
        let mut base = default_styles(false);
        base.push(StyleDef { id: 100, name: "Rot".into(), based_on: Some(2), line: false, text: false, style: Style { fill: Some([255, 0, 0]), ..Style::default() }, ..Default::default() });
        base
    }

    #[test]
    fn styles_build_on_each_other_and_keep_own_values() {
        let st = red();
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        s.style.line_w = 0.75;
        // Fill from "Rot", line from "Normal" (Rot builds on it).
        assign(&st, &mut s, Part::Fill, Some(100), true);
        assign(&st, &mut s, Part::Line, Some(100), false);
        assert_eq!(s.style.fill, Some([255, 0, 0]));
        assert!((s.style.line_w - Style::default().line_w).abs() < 1e-9);
        // An own line colour.
        s.style.line = Some([0, 0, 255]);
        // "Normal" gets wider lines: the shape takes the width, keeps its own colour.
        let mut after = st.clone();
        if let Some(n) = after.iter_mut().find(|d| d.id == 2) {
            n.style.line_w = 1.0;
            n.style.line = Some([0, 0, 0]);
        }
        let mut shapes = vec![s];
        restyle_users(&st, &after, 2, &mut shapes);
        assert!((shapes[0].style.line_w - 1.0).abs() < 1e-9);
        assert_eq!(shapes[0].style.line, Some([0, 0, 255]));
        // Reassigned without keeping: the own colour goes.
        assign(&after, &mut shapes[0], Part::Line, Some(2), false);
        assert_eq!(shapes[0].style.line, Some([0, 0, 0]));
    }

    #[test]
    fn layers_and_locks() {
        let ls = Layers { list: vec![Layer { id: 0, name: "A".into(), visible: false, ..Default::default() }, Layer { id: 1, name: "B".into(), locked: true, ..Default::default() }], active: Some(1) };
        assert!(!ls.visible(&[0]) && ls.visible(&[0, 1]) && ls.visible(&[]));
        assert!(ls.locked(&[1]) && !ls.locked(&[0, 1]));
        let was = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        let mut now = was.clone();
        now.lock = Lock { x: true, width: true, text: true, ..Default::default() };
        now.pin.0 += 5.0;
        now.pin.1 += 5.0;
        now.w = 30.0;
        now.text = "neu".into();
        assert!(hold(&was, &mut now));
        assert_eq!((now.pin.0, now.w, now.text.as_str()), (was.pin.0, was.w, ""));
        assert!((now.pin.1 - was.pin.1 - 5.0).abs() < 1e-9, "y is free");
    }
}
