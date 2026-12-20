//! Größe & Position: the window adapts to what is selected (boxes, lines with two ends,
//! polylines, mixed), works on several shapes at once, takes sums with units ("25 mm + 1 in",
//! "+10", "*1,1") and formulas ("=WIDTH*0.8"), keeps proportions on request, scales to a base
//! size and places the text block.

use std::cell::RefCell;

use egui::{Color32, CursorIcon, Pos2, Stroke, Ui, vec2};

use crate::shapes::{self, Kind, P, Shape};
use crate::widgets::accent;
use crate::{ShapeApp, tr};

/// What a field was given.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entry {
    /// A value in the field's unit.
    Value(f64),
    /// "+10", "*1.1", "/2": worked with each shape's own value.
    Relative(char, f64),
    /// "=…": a formula for the property.
    Formula(String),
}

/// The kind of field (for units).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FieldKind {
    /// A length; mm per unit of the field.
    Len(f64),
    Angle,
    Percent,
}

/// mm per length unit, `None` for anything that is not one.
fn len_unit(u: &str) -> Option<f64> {
    Some(match u {
        "mm" => 1.0,
        "cm" => 10.0,
        "dm" => 100.0,
        "m" => 1000.0,
        "in" | "\"" | "zoll" | "″" => 25.4,
        "ft" | "'" => 304.8,
        "pt" => 25.4 / 72.0,
        _ => return None,
    })
}

struct Calc<'a> {
    t: &'a [char],
    i: usize,
    kind: FieldKind,
}

impl Calc<'_> {
    fn ws(&mut self) {
        while self.t.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.ws();
        self.t.get(self.i).copied()
    }

    fn expr(&mut self, depth: usize) -> Option<f64> {
        let mut v = self.term(depth)?;
        while let Some(c @ ('+' | '-')) = self.peek() {
            self.i += 1;
            let r = self.term(depth)?;
            v = if c == '+' { v + r } else { v - r };
        }
        Some(v)
    }

    fn term(&mut self, depth: usize) -> Option<f64> {
        let mut v = self.factor(depth)?;
        while let Some(c @ ('*' | '/' | '×' | ':')) = self.peek() {
            self.i += 1;
            let r = self.factor(depth)?;
            v = if c == '*' || c == '×' {
                v * r
            } else if r.abs() > 1e-300 {
                v / r
            } else {
                return None;
            };
        }
        Some(v)
    }

    fn factor(&mut self, depth: usize) -> Option<f64> {
        if depth > 32 {
            return None;
        }
        match self.peek()? {
            '-' => {
                self.i += 1;
                Some(-self.factor(depth + 1)?)
            }
            '+' => {
                self.i += 1;
                self.factor(depth + 1)
            }
            '(' => {
                self.i += 1;
                let v = self.expr(depth + 1)?;
                (self.peek()? == ')').then_some(())?;
                self.i += 1;
                Some(v)
            }
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Option<f64> {
        self.ws();
        let start = self.i;
        while self.t.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.' || *c == ',') {
            self.i += 1;
        }
        let num: String = self.t[start..self.i].iter().map(|c| if *c == ',' { '.' } else { *c }).collect();
        let v = num.parse::<f64>().ok()?;
        // A unit right after (letters, " ″ ' ° %).
        self.ws();
        let us = self.i;
        while self.t.get(self.i).is_some_and(|c| c.is_alphabetic() || matches!(c, '"' | '″' | '\'' | '°' | '%')) {
            self.i += 1;
        }
        let unit: String = self.t[us..self.i].iter().collect::<String>().to_lowercase();
        if unit.is_empty() {
            return Some(v);
        }
        match self.kind {
            FieldKind::Len(field) => len_unit(&unit).map(|mm| v * mm / field),
            FieldKind::Angle => match unit.as_str() {
                "°" | "deg" | "grad" => Some(v),
                "rad" => Some(v.to_degrees()),
                _ => None,
            },
            FieldKind::Percent => (unit == "%").then_some(v),
        }
    }
}

/// What text `t` typed into a field of `kind` means; `None` when it cannot be read.
pub(crate) fn parse_entry(t: &str, kind: FieldKind) -> Option<Entry> {
    let t = t.trim();
    if let Some(f) = t.strip_prefix('=') {
        let f = f.trim();
        return (!f.is_empty()).then(|| Entry::Formula(f.to_string()));
    }
    let calc = |s: &str| {
        let chars: Vec<char> = s.chars().collect();
        let mut c = Calc { t: &chars, i: 0, kind };
        let v = c.expr(0)?;
        (c.peek().is_none() && v.is_finite()).then_some(v)
    };
    match t.chars().next()? {
        op @ ('+' | '*' | '/' | '×') => {
            let v = calc(&t[op.len_utf8()..])?;
            Some(Entry::Relative(if op == '×' { '*' } else { op }, v))
        }
        _ => calc(t).map(Entry::Value),
    }
}

/// `cur` changed by `e` (a formula leaves it).
fn worked(cur: f64, e: &Entry) -> f64 {
    match e {
        Entry::Value(v) => *v,
        Entry::Relative('+', v) => cur + v,
        Entry::Relative('*', v) => cur * v,
        Entry::Relative('/', v) if v.abs() > 1e-300 => cur / v,
        _ => cur,
    }
}

/// How a shape is shown in Größe & Position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Class {
    /// A box (also polygons, groups, pictures): width and height.
    Box,
    /// A line with two ends (line, connector, arc, polyline of two points): length and angle.
    Line,
    /// An open polyline with more points: its box.
    Poly,
}

pub(crate) fn class_of(s: &Shape) -> Class {
    if s.link.is_some() || matches!(s.kind, Kind::Line | Kind::Arc) || (s.kind == Kind::Poly && !s.closed && s.pts.len() == 2) {
        Class::Line
    } else if s.kind == Kind::Poly && !s.closed {
        Class::Poly
    } else {
        Class::Box
    }
}

/// The two ends of a line-like shape.
pub(crate) fn ends_of(s: &Shape) -> (P, P) {
    if s.link.is_some()
        && let Some(e) = crate::glue::link_ends(s)
    {
        return e;
    }
    if s.kind == Kind::Line {
        return s.ends();
    }
    let p = s.path();
    match (p.first(), p.last()) {
        (Some(a), Some(b)) => (*a, *b),
        _ => s.ends(),
    }
}

/// Put the ends of a line-like shape at `a` and `b`: a connector lets go of an end that moved,
/// any other shape is turned, scaled and moved as a whole.
pub(crate) fn set_ends(s: &mut Shape, a: P, b: P) {
    let (a0, b0) = ends_of(s);
    let moved = |p: P, q: P| (p.0 - q.0).hypot(p.1 - q.1) > 1e-9;
    if s.link.is_some() {
        if let Some(l) = s.link.as_mut() {
            if moved(a, a0) {
                l.begin = None;
            }
            if moved(b, b0) {
                l.end = None;
            }
        }
        crate::glue::reroute(s, a, b, None, None);
        return;
    }
    let d0 = (b0.0 - a0.0, b0.1 - a0.1);
    let d1 = (b.0 - a.0, b.1 - a.1);
    let l0 = d0.0.hypot(d0.1);
    let l1 = d1.0.hypot(d1.1);
    if l0 < 1e-9 || l1 < 1e-9 {
        return;
    }
    let k = l1 / l0;
    let turn = d1.1.atan2(d1.0).to_degrees() - d0.1.atan2(d0.0).to_degrees();
    // Scale about the first end, turn about it, move it onto the new place.
    s.w *= k;
    s.h *= k;
    s.pin = (a0.0 + (s.pin.0 - a0.0) * k, a0.1 + (s.pin.1 - a0.1) * k);
    s.turn_about(turn, a0);
    s.shift((a.0 - a0.0, a.1 - a0.1));
}

/// Where along a line its reference point lies (0 start, 0.5 middle, 1 end).
fn along(s: &Shape) -> f64 {
    (f64::from(s.refp.0.clamp(-1, 1)) + 1.0) / 2.0
}

/// The reference point of a shape as Größe & Position shows it.
pub(crate) fn ref_of(s: &Shape) -> P {
    if class_of(s) == Class::Line {
        let (a, b) = ends_of(s);
        let t = along(s);
        return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    }
    s.reference(s.refp)
}

/// Move a shape so that its reference point is at `p`.
fn set_ref(s: &mut Shape, p: P) {
    let now = ref_of(s);
    let d = (p.0 - now.0, p.1 - now.1);
    if class_of(s) == Class::Line && s.link.is_some() {
        let (a, b) = ends_of(s);
        set_ends(s, (a.0 + d.0, a.1 + d.1), (b.0 + d.0, b.1 + d.1));
    } else {
        s.shift(d);
    }
}

/// Length and angle (to the X axis) of a line-like shape.
pub(crate) fn len_angle(s: &Shape) -> (f64, f64) {
    let (a, b) = ends_of(s);
    let d = (b.0 - a.0, b.1 - a.1);
    (d.0.hypot(d.1), shapes::norm_angle(d.1.atan2(d.0).to_degrees()))
}

/// Give a line-like shape length `len` and angle `ang`; its reference point stays.
pub(crate) fn set_len_angle(s: &mut Shape, len: f64, ang: f64) {
    let r = ref_of(s);
    let t = along(s);
    let (sn, cs) = ang.to_radians().sin_cos();
    let u = (cs * len, sn * len);
    let a = (r.0 - u.0 * t, r.1 - u.1 * t);
    set_ends(s, a, (a.0 + u.0, a.1 + u.1));
}

/// The angle shown for a shape.
fn angle_of(s: &Shape) -> f64 {
    if class_of(s) == Class::Line { len_angle(s).1 } else { s.angle }
}

fn set_angle(s: &mut Shape, a: f64) {
    if class_of(s) == Class::Line {
        let (l, _) = len_angle(s);
        set_len_angle(s, l, a);
    } else {
        let r = s.reference(s.refp);
        s.angle = shapes::norm_angle(a);
        s.set_reference(s.refp, r);
    }
}

/// Scale a shape by `f` around its reference point (line widths and text stay).
fn scale_by(s: &mut Shape, f: f64) {
    if !(f.is_finite() && f > 0.0) {
        return;
    }
    if class_of(s) == Class::Line {
        let (l, a) = len_angle(s);
        set_len_angle(s, l * f, a);
    } else {
        let r = s.reference(s.refp);
        s.w *= f;
        s.h *= f;
        s.set_reference(s.refp, r);
    }
}

/// The base size of a shape (its size when made, or as set).
pub(crate) fn base_of(s: &Shape) -> P {
    s.base_size.unwrap_or((s.w, s.h))
}

/// Scale of a shape to its base size, across and up (percent; `None` where the base is 0).
fn scale_to_base(s: &Shape) -> (Option<f64>, Option<f64>) {
    let (bw, bh) = base_of(s);
    let f = |now: f64, base: f64| (base > 1e-9).then(|| now / base * 100.0);
    (f(s.w, bw), f(s.h, bh))
}

/// The text block of a shape in mm from its bottom left corner: centre x, y, width, height.
fn text_block_mm(s: &Shape) -> (f64, f64, f64, f64) {
    let b = s.text_block();
    ((b.pin.0 + 0.5) * s.w, (b.pin.1 + 0.5) * s.h, b.w * s.w, b.h * s.h)
}

fn set_text_block_mm(s: &mut Shape, which: usize, v: f64) {
    let mut b = s.text_block();
    let part = |x: f64, of: f64| if of > 1e-9 { x / of } else { 0.0 };
    match which {
        0 => b.pin.0 = part(v, s.w) - 0.5,
        1 => b.pin.1 = part(v, s.h) - 0.5,
        2 => b.w = part(v, s.w).max(0.0),
        _ => b.h = part(v, s.h).max(0.0),
    }
    s.tb = Some(b);
}

/// One row of the window.
struct Row<'a> {
    label: String,
    kind: FieldKind,
    /// The value shown for a shape, in the field's unit.
    get: Box<dyn Fn(&Shape) -> f64 + 'a>,
    /// Give a shape a value (field unit).
    set: Box<dyn Fn(&mut Shape, f64) + 'a>,
    /// The formula row it belongs to.
    formula: Option<&'static str>,
    suffix: String,
}

/// egui memory: the open formula editor (row key, label, text) and its result (row key, formula).
const FX_EDIT: &str = "sp_spfx";
const FX_DONE: &str = "sp_spfx_done";

/// What a field gave back.
#[derive(Default)]
struct Got {
    entry: Option<Entry>,
}

/// A number field: dragging or typing; several values show as "–".
fn field(ui: &mut Ui, value: f64, mixed: bool, kind: FieldKind, suffix: &str) -> Got {
    let typed: RefCell<Option<String>> = RefCell::new(None);
    let mut v = value;
    let speed = match kind {
        FieldKind::Percent => 1.0,
        FieldKind::Angle => 0.5,
        FieldKind::Len(_) => 0.1,
    };
    let mut dv = egui::DragValue::new(&mut v).speed(speed).max_decimals(4).suffix(suffix.to_string()).update_while_editing(false).custom_parser(|t| {
        *typed.borrow_mut() = Some(t.to_string());
        Some(value)
    });
    if mixed {
        dv = dv.custom_formatter(|_, _| "–".to_string());
    }
    let resp = ui.add_sized([96.0, 18.0], dv);
    let mut got = Got::default();
    if let Some(t) = typed.borrow_mut().take() {
        let t = t.trim().trim_end_matches(suffix.trim()).trim().to_string();
        let shown = t.trim_start_matches('–').trim();
        if !shown.is_empty() {
            match parse_entry(&t, kind) {
                // Leaving a field without a change changes nothing.
                Some(Entry::Value(x)) if !mixed && (x - value).abs() < 1e-9 => {}
                e => got.entry = e,
            }
        }
    } else if resp.changed() && v.is_finite() {
        got.entry = Some(Entry::Value(v));
    }
    got
}

impl ShapeApp {
    pub(crate) fn size_position_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let sel = self.selected_shapes();
        let Some(first) = sel.first().cloned() else {
            ui.label(egui::RichText::new(tr(lang, "sp.none")).small().weak());
            return;
        };
        let page = self.page.clone();
        let unit = page.unit;
        let unit_mm = f64::from(unit.mm());
        let suffix = format!(" {}", unit.symbol());
        let len_kind = FieldKind::Len(unit_mm);
        let pg = &page;
        let to_len = |v: f64| f64::from(pg.to_drawing(v as f32) / pg.unit.mm());
        let from_len = |v: f64| f64::from(pg.to_page((v * f64::from(pg.unit.mm())) as f32));
        let show_x = |v: f64| f64::from(pg.show_coord(v as f32, false));
        let show_y = |v: f64| f64::from(pg.show_coord(v as f32, true));
        let from_x = |v: f64| f64::from(pg.from_shown(v as f32, false));
        let from_y = |v: f64| f64::from(pg.from_shown(v as f32, true));

        let classes: Vec<Class> = sel.iter().map(class_of).collect();
        let class = if classes.iter().all(|c| *c == classes[0]) { Some(classes[0]) } else { None };
        if sel.len() > 1 {
            ui.label(egui::RichText::new(format!("{} {}", sel.len(), tr(lang, "sp.selected"))).small().weak());
        }

        // The rows for what is selected.
        let mut rows: Vec<Row> = Vec::new();
        let ends = class == Some(Class::Line) && self.sp_ends;
        if ends {
            for (i, key) in ["sp.x1", "sp.y1", "sp.x2", "sp.y2"].iter().enumerate() {
                let (sx, sy, fx, fy) = (show_x, show_y, from_x, from_y);
                rows.push(Row {
                    label: tr(lang, key).to_string(),
                    kind: len_kind,
                    get: Box::new(move |s| {
                        let (a, b) = ends_of(s);
                        let p = if i < 2 { a } else { b };
                        if i % 2 == 0 { sx(p.0) } else { sy(p.1) }
                    }),
                    set: Box::new(move |s, v| {
                        let (mut a, mut b) = ends_of(s);
                        let p = if i < 2 { &mut a } else { &mut b };
                        if i % 2 == 0 {
                            p.0 = fx(v);
                        } else {
                            p.1 = fy(v);
                        }
                        set_ends(s, a, b);
                    }),
                    formula: None,
                    suffix: suffix.clone(),
                });
            }
        } else {
            let (sx, fx) = (show_x, from_x);
            rows.push(Row {
                label: "X".into(),
                kind: len_kind,
                get: Box::new(move |s| sx(ref_of(s).0)),
                set: Box::new(move |s, v| {
                    let r = ref_of(s);
                    set_ref(s, (fx(v), r.1));
                }),
                formula: None,
                suffix: suffix.clone(),
            });
            let (sy, fy) = (show_y, from_y);
            rows.push(Row {
                label: "Y".into(),
                kind: len_kind,
                get: Box::new(move |s| sy(ref_of(s).1)),
                set: Box::new(move |s, v| {
                    let r = ref_of(s);
                    set_ref(s, (r.0, fy(v)));
                }),
                formula: None,
                suffix: suffix.clone(),
            });
        }
        let keep = self.sp_keep_ratio;
        match class {
            Some(Class::Box | Class::Poly) => {
                let (tl, fl) = (to_len, from_len);
                rows.push(Row {
                    label: tr(lang, "sp.width").to_string(),
                    kind: len_kind,
                    get: Box::new(move |s| tl(s.w)),
                    set: Box::new(move |s, v| {
                        let r = s.reference(s.refp);
                        let w = fl(v).clamp(0.0, 1e9);
                        if keep && s.w > 1e-9 {
                            s.h *= w / s.w;
                        }
                        s.w = w;
                        s.set_reference(s.refp, r);
                    }),
                    formula: Some("width"),
                    suffix: suffix.clone(),
                });
                rows.push(Row {
                    label: tr(lang, "sp.height").to_string(),
                    kind: len_kind,
                    get: Box::new(move |s| tl(s.h)),
                    set: Box::new(move |s, v| {
                        let r = s.reference(s.refp);
                        let h = fl(v).clamp(0.0, 1e9);
                        if keep && s.h > 1e-9 {
                            s.w *= h / s.h;
                        }
                        s.h = h;
                        s.set_reference(s.refp, r);
                    }),
                    formula: Some("height"),
                    suffix: suffix.clone(),
                });
            }
            Some(Class::Line) if !ends => {
                let (tl, fl) = (to_len, from_len);
                let all_lines = sel.iter().all(|s| s.kind == Kind::Line);
                rows.push(Row {
                    label: tr(lang, "sp.length").to_string(),
                    kind: len_kind,
                    get: Box::new(move |s| tl(len_angle(s).0)),
                    set: Box::new(move |s, v| {
                        let (_, a) = len_angle(s);
                        set_len_angle(s, fl(v).max(0.0), a);
                    }),
                    // The length of a plain line is its width.
                    formula: all_lines.then_some("width"),
                    suffix: suffix.clone(),
                });
            }
            _ => {}
        }
        if !ends {
            let lines = class == Some(Class::Line);
            rows.push(Row {
                label: tr(lang, if lines { "sp.angle_x" } else { "sp.angle" }).to_string(),
                kind: FieldKind::Angle,
                get: Box::new(angle_of),
                set: Box::new(set_angle),
                formula: (!lines || sel.iter().all(|s| s.kind == Kind::Line)).then_some("angle"),
                suffix: " °".into(),
            });
        }
        let ratio_row = matches!(class, Some(Class::Box | Class::Poly));
        let tb_rows = class == Some(Class::Box);

        self.sizepos_formula_window(ui.ctx());
        let mut fx_done = ui.ctx().data_mut(|d| d.remove_temp::<(String, String)>(egui::Id::new(FX_DONE)));
        let mut changes: Vec<Shape> = Vec::new();
        let mut formula_err: Option<String> = None;
        let mut ratio_click = false;
        let mut run = |row: &Row, ui: &mut Ui, changes: &mut Vec<Shape>| {
            ui.label(row.label.as_str());
            ui.horizontal(|ui| {
                let vals: Vec<f64> = sel.iter().map(|s| (row.get)(s)).collect();
                let mixed = vals.iter().any(|v| (v - vals[0]).abs() > 1e-6);
                let mut got = field(ui, vals[0], mixed, row.kind, &row.suffix);
                // fx: accent when a formula drives this value (the formula as tip); a click opens
                // the formula editor.
                if let Some(key) = row.formula {
                    let f = sel.iter().find_map(|s| s.formulas.get(key)).cloned();
                    let txt = egui::RichText::new("fx").small().italics();
                    let b = ui
                        .add(egui::Button::new(if f.is_some() { txt.color(accent()) } else { txt.weak() }).small().frame(false))
                        .on_hover_text(f.as_ref().map_or_else(|| tr(lang, "sp.fx_tip").to_string(), |f| format!("={f}")));
                    if b.clicked() {
                        let ed = egui::Id::new(FX_EDIT);
                        ui.ctx().data_mut(|d| d.insert_temp(ed, (key.to_string(), row.label.clone(), format!("={}", f.unwrap_or_default()))));
                        ui.ctx().memory_mut(|m| m.request_focus(ed.with("te")));
                    }
                    if fx_done.as_ref().is_some_and(|(k, _)| k == key)
                        && let Some((_, f)) = fx_done.take()
                    {
                        if f.is_empty() {
                            for s in &sel {
                                let mut n = changes.iter().find(|c| c.id == s.id).cloned().unwrap_or_else(|| s.clone());
                                n.formulas.remove(key);
                                changes.retain(|c| c.id != n.id);
                                changes.push(n);
                            }
                        } else {
                            got.entry = Some(Entry::Formula(f));
                        }
                    }
                }
                let Some(e) = got.entry else { return };
                for s in &sel {
                    let mut n = changes.iter().find(|c| c.id == s.id).cloned().unwrap_or_else(|| s.clone());
                    match (&e, row.formula) {
                        (Entry::Formula(f), Some(key)) => match crate::formula::check(f) {
                            Ok(()) => {
                                n.formulas.insert(key.to_string(), f.clone());
                            }
                            Err(err) => formula_err = Some(err),
                        },
                        (Entry::Formula(_), None) => formula_err = Some(tr(lang, "sp.no_formula").to_string()),
                        _ => {
                            let cur = (row.get)(&n);
                            let v = worked(cur, &e);
                            if !v.is_finite() {
                                continue;
                            }
                            // A typed value replaces the formula of the property.
                            if let Some(key) = row.formula {
                                n.formulas.remove(key);
                            }
                            (row.set)(&mut n, v);
                        }
                    }
                    changes.retain(|c| c.id != n.id);
                    changes.push(n);
                }
            });
            ui.end_row();
        };
        egui::Grid::new("sp_sizepos").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            for row in &rows {
                run(row, ui, &mut changes);
            }
            if ratio_row {
                ui.label("");
                let t = tr(lang, "sp.keep_ratio");
                if ui.selectable_label(keep, format!("🔒 {t}")).on_hover_text(tr(lang, "sp.keep_ratio_tip")).clicked() {
                    ratio_click = true;
                }
                ui.end_row();
            }
        });
        if ratio_click {
            self.sp_keep_ratio = !self.sp_keep_ratio;
        }

        // Scale.
        ui.add_space(4.0);
        egui::Grid::new("sp_scale").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(tr(lang, "sp.scale"));
            ui.horizontal(|ui| {
                if self.sp_to_base {
                    let ratios: Vec<(Option<f64>, Option<f64>)> = sel.iter().map(scale_to_base).collect();
                    let (x0, y0) = ratios[0];
                    let x0v = x0.or(y0).unwrap_or(100.0);
                    let uniform = |r: &(Option<f64>, Option<f64>)| match r {
                        (Some(a), Some(b)) => (a - b).abs() < 0.01,
                        _ => true,
                    };
                    let mixed = ratios.iter().any(|r| !uniform(r) || (r.0.or(r.1).unwrap_or(100.0) - x0v).abs() > 0.01);
                    let got = field(ui, x0v, mixed, FieldKind::Percent, " %");
                    if sel.len() == 1
                        && let (Some(a), Some(b)) = (x0, y0)
                        && (a - b).abs() >= 0.01
                    {
                        ui.label(egui::RichText::new(format!("{} % × {} %", fmt_pct(a), fmt_pct(b))).small().weak());
                    }
                    if let Some(e) = got.entry {
                        for s in &sel {
                            let mut n = changes.iter().find(|c| c.id == s.id).cloned().unwrap_or_else(|| s.clone());
                            let (sx, sy) = scale_to_base(&n);
                            let cur = sx.or(sy).unwrap_or(100.0);
                            let target = worked(cur, &e);
                            if !(target.is_finite() && target > 0.0) {
                                continue;
                            }
                            if n.base_size.is_none() {
                                n.base_size = Some((n.w, n.h));
                            }
                            let (bw, bh) = base_of(&n);
                            if class_of(&n) == Class::Line {
                                let f = if n.w > 1e-9 && bw > 1e-9 { bw * target / 100.0 / n.w } else { target / cur };
                                scale_by(&mut n, f);
                            } else {
                                let r = n.reference(n.refp);
                                n.w = bw * target / 100.0;
                                n.h = bh * target / 100.0;
                                n.set_reference(n.refp, r);
                            }
                            n.formulas.remove("width");
                            n.formulas.remove("height");
                            changes.retain(|c| c.id != n.id);
                            changes.push(n);
                        }
                    }
                } else {
                    let resp = ui.add(egui::DragValue::new(&mut self.sp_scale).range(1.0..=10000.0).speed(1.0).suffix(" %").max_decimals(2));
                    let go = ui.small_button(tr(lang, "sp.scale_go")).on_hover_text(tr(lang, "sp.scale_tip")).clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if go && self.sp_scale.is_finite() && (self.sp_scale - 100.0).abs() > 1e-9 {
                        let f = self.sp_scale / 100.0;
                        for s in &sel {
                            let mut n = changes.iter().find(|c| c.id == s.id).cloned().unwrap_or_else(|| s.clone());
                            scale_by(&mut n, f);
                            changes.retain(|c| c.id != n.id);
                            changes.push(n);
                        }
                        self.sp_scale = 100.0;
                    }
                }
            });
            ui.end_row();
            if self.sp_to_base {
                ui.label("");
                if ui.small_button(tr(lang, "sp.take_base")).on_hover_text(tr(lang, "sp.take_base_tip")).clicked() {
                    for s in &sel {
                        let mut n = changes.iter().find(|c| c.id == s.id).cloned().unwrap_or_else(|| s.clone());
                        n.base_size = Some((n.w, n.h));
                        changes.retain(|c| c.id != n.id);
                        changes.push(n);
                    }
                }
                ui.end_row();
            }
        });

        // The text block.
        if tb_rows {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr(lang, "sp.text_block")).small().strong());
            let (tl, fl) = (to_len, from_len);
            let mut tb: Vec<Row> = Vec::new();
            for (i, (key, formula)) in [("sp.tb_x", "text_x"), ("sp.tb_y", "text_y"), ("sp.tb_w", "text_w"), ("sp.tb_h", "text_h")].into_iter().enumerate() {
                tb.push(Row {
                    label: tr(lang, key).to_string(),
                    kind: len_kind,
                    get: Box::new(move |s| {
                        let (x, y, w, h) = text_block_mm(s);
                        tl([x, y, w, h][i])
                    }),
                    set: Box::new(move |s, v| set_text_block_mm(s, i, fl(v))),
                    formula: Some(formula),
                    suffix: suffix.clone(),
                });
            }
            egui::Grid::new("sp_textblock").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                for row in &tb {
                    run(row, ui, &mut changes);
                }
            });
        }

        // Reference point.
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr(lang, "sp.ref")).small());
        if let Some(nr) = self.ref_picture(ui, &first, class == Some(Class::Line)) {
            self.remember();
            for x in self.shapes.iter_mut().filter(|x| sel.iter().any(|s| s.id == x.id)) {
                x.refp = nr;
            }
            return;
        }
        if let Some(e) = formula_err {
            self.set_status(format!("{}: {e}", tr(lang, "sp.formula_error")));
        }
        if !changes.is_empty() {
            // Typing goes into one undo step per second of editing.
            let now = ui.input(|i| i.time);
            if now - self.sp_last_change > 1.0 {
                self.remember();
            }
            self.sp_last_change = now;
            for mut n in changes {
                n.sanitize();
                if let Some(x) = self.shapes.iter_mut().find(|x| x.id == n.id) {
                    *x = n;
                }
            }
        }
    }

    /// The formula editor of Größe & Position (opened with fx beside a field).
    fn sizepos_formula_window(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let ed = egui::Id::new(FX_EDIT);
        let Some((key, label, mut text)) = ctx.data(|d| d.get_temp::<(String, String, String)>(ed)) else { return };
        let (mut open, mut apply, mut cancel) = (true, false, false);
        egui::Window::new(format!("{} – {}", tr(lang, "fxref.editor"), label.trim_end_matches(':'))).id(ed.with("w")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            let out = crate::fxhelp::formula_edit(ui, lang, &mut text, ed.with("te"), 320.0, false);
            if out.resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                apply = true;
            }
            ui.label(egui::RichText::new(tr(lang, "fxref.editor_hint")).small().weak());
            ui.horizontal(|ui| {
                apply |= ui.button(tr(lang, "fxref.ok")).clicked();
                cancel = ui.button(tr(lang, "fxref.cancel")).clicked();
            });
        });
        if apply {
            let f = text.trim().trim_start_matches('=').trim().to_string();
            ctx.data_mut(|d| {
                d.remove_temp::<(String, String, String)>(ed);
                d.insert_temp(egui::Id::new(FX_DONE), (key, f));
            });
        } else if cancel || !open {
            ctx.data_mut(|d| d.remove_temp::<(String, String, String)>(ed));
        } else {
            ctx.data_mut(|d| d.insert_temp(ed, (key, label, text)));
        }
    }

    /// The picture to choose the reference point: a box turned like the shape with nine points;
    /// for a line nine points, the line shown across, up or slanting as it lies, its start,
    /// middle and end to choose.
    fn ref_picture(&self, ui: &mut Ui, s: &Shape, line: bool) -> Option<(i8, i8)> {
        let (rect, resp) = ui.allocate_exact_size(vec2(84.0, 84.0), egui::Sense::click());
        let painter = ui.painter_at(rect);
        let c = rect.center();
        let grey = Color32::from_gray(150);
        let faint = Color32::from_gray(205);
        let k = 24.0;
        let mut points: Vec<((i8, i8), Pos2)> = Vec::new();
        if line {
            // Unturned grid; the line in the nearest of eight directions.
            let at = |x: f32, y: f32| c + vec2(x * k, -y * k);
            painter.add(egui::Shape::closed_line(vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], Stroke::new(1.0, faint)));
            let (_, ang) = len_angle(s);
            let q = ((ang / 45.0).round() as i64).rem_euclid(8) as usize;
            let dirs: [(f32, f32); 8] = [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0), (0.0, -1.0), (1.0, -1.0)];
            let d = dirs[q];
            let on_line = |x: f32, y: f32| (x == 0.0 && y == 0.0) || (x == d.0 && y == d.1) || (x == -d.0 && y == -d.1);
            for y in [-1.0f32, 0.0, 1.0] {
                for x in [-1.0f32, 0.0, 1.0] {
                    if !on_line(x, y) {
                        painter.circle(at(x, y), 3.0, Color32::from_gray(235), Stroke::new(1.0, faint));
                    }
                }
            }
            painter.line_segment([at(-d.0 * 1.3, -d.1 * 1.3), at(d.0 * 1.3, d.1 * 1.3)], Stroke::new(2.0, Color32::from_gray(60)));
            points.push(((-1, 0), at(-d.0, -d.1)));
            points.push(((0, 0), at(0.0, 0.0)));
            points.push(((1, 0), at(d.0, d.1)));
        } else {
            let ang = s.angle.to_radians() as f32;
            let (sn, cs) = ang.sin_cos();
            // Page directions turned like the shape, y up on the page is y down on screen.
            let at = |x: f32, y: f32| c + vec2(x * cs - y * sn, -(x * sn + y * cs));
            painter.add(egui::Shape::closed_line(vec![at(-k, -k), at(k, -k), at(k, k), at(-k, k)], Stroke::new(1.0, grey)));
            for y in [-1i8, 0, 1] {
                for x in [-1i8, 0, 1] {
                    points.push(((x, y), at(f32::from(x) * k, f32::from(y) * k)));
                }
            }
        }
        let r = if line { (s.refp.0.clamp(-1, 1), 0) } else { s.refp };
        for (p, q) in &points {
            let on = *p == r;
            painter.circle(*q, if on { 5.5 } else { 4.0 }, if on { accent() } else { Color32::WHITE }, Stroke::new(1.2, if on { accent() } else { grey }));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            let pick = points.iter().map(|(p, q)| (*p, q.distance(m))).filter(|(_, d)| *d <= 10.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(p, _)| p);
            return pick.filter(|p| *p != s.refp);
        }
        None
    }
}

fn fmt_pct(v: f64) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_with_units() {
        let len = FieldKind::Len(1.0);
        assert_eq!(parse_entry("12,5", len), Some(Entry::Value(12.5)));
        assert_eq!(parse_entry("25 mm + 1 in", len), Some(Entry::Value(50.4)));
        assert_eq!(parse_entry("2 cm * 3", len), Some(Entry::Value(60.0)));
        assert_eq!(parse_entry("(10 + 20) / 2", len), Some(Entry::Value(15.0)));
        assert_eq!(parse_entry("-5", len), Some(Entry::Value(-5.0)));
        assert_eq!(parse_entry("+10", len), Some(Entry::Relative('+', 10.0)));
        assert_eq!(parse_entry("*1,1", len), Some(Entry::Relative('*', 1.1)));
        assert_eq!(parse_entry("= WIDTH*0.8", len), Some(Entry::Formula("WIDTH*0.8".into())));
        assert_eq!(parse_entry("1 in", FieldKind::Len(10.0)), Some(Entry::Value(2.54)), "in a field in cm");
        assert_eq!(parse_entry("90°", FieldKind::Angle), Some(Entry::Value(90.0)));
        assert_eq!(parse_entry("12 kg", len), None);
        assert_eq!(parse_entry("1/0", len), None);
        assert_eq!(worked(10.0, &Entry::Relative('+', 5.0)), 15.0);
    }

    #[test]
    fn lines_by_length_and_angle() {
        let mut l = Shape::line(1, (0.0, 0.0), (10.0, 0.0));
        l.refp = (-1, 0);
        set_len_angle(&mut l, 20.0, 90.0);
        let (a, b) = ends_of(&l);
        assert!((a.0).abs() < 1e-9 && a.1.abs() < 1e-9, "the start stays: {a:?}");
        assert!((b.0).abs() < 1e-6 && (b.1 - 20.0).abs() < 1e-6, "{b:?}");
        // An arc keeps its bow and turns as a whole.
        let mut arc = Shape::arc(2, (0.0, 0.0), (5.0, 5.0), (10.0, 0.0));
        arc.refp = (0, 0);
        let (l0, a0) = len_angle(&arc);
        assert!((l0 - 10.0).abs() < 1e-6 && a0.abs() < 1e-6);
        set_angle(&mut arc, 90.0);
        let (l1, a1) = len_angle(&arc);
        assert!((l1 - 10.0).abs() < 1e-6 && (a1 - 90.0).abs() < 1e-6);
        let r = ref_of(&arc);
        assert!((r.0 - 5.0).abs() < 1e-6 && r.1.abs() < 1e-6, "turned around its middle: {r:?}");
    }

    #[test]
    fn classes() {
        assert_eq!(class_of(&Shape::line(1, (0.0, 0.0), (1.0, 0.0))), Class::Line);
        assert_eq!(class_of(&Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (1.0, 1.0))), Class::Box);
        assert_eq!(class_of(&Shape::poly(1, &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)], false)), Class::Poly);
        assert_eq!(class_of(&Shape::poly(1, &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)], true)), Class::Box);
    }

    #[test]
    fn scale_to_the_base_size() {
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.base_size = Some((20.0, 10.0));
        s.w = 22.0;
        assert_eq!(scale_to_base(&s).0.map(|v| (v * 100.0).round() / 100.0), Some(110.0));
        assert_eq!(scale_to_base(&s).1.map(|v| v.round()), Some(100.0));
    }

    #[test]
    fn text_block_in_mm() {
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        set_text_block_mm(&mut s, 2, 16.0);
        let (x, y, w, h) = text_block_mm(&s);
        assert!((x - 10.0).abs() < 1e-9 && (y - 5.0).abs() < 1e-9 && (w - 16.0).abs() < 1e-9 && (h - 10.0).abs() < 1e-9);
    }
}
