//! New shapes from the rows of a linked table (1.21.1): which master a row gets, where its shape
//! goes (a grid that keeps clear of what is there, or X/Y columns, on one page or on pages named
//! in a column) and its label. Everything is planned first ([`Plan`]); the window shows the plan
//! on the page, and "Anlegen" carries it out.

use std::collections::{BTreeMap, HashSet};

use egui::{Color32, RichText, Stroke, Ui};
use shapepilot_data::Rows;

use crate::dblink::{GREEN, ORANGE, key_at};
use crate::link::{DataLink, OWN_KEY, Place, SKIP, Source, State};
use crate::rich::TextField;
use crate::shapes::{Kind, P, Shape};
use crate::stencil::Master;
use crate::{ShapeApp, tr};

/// Most shapes made at once.
const MOST: usize = 2000;
/// The plain rectangle and the heading of a group, in mm.
const RECT: (f64, f64) = (40.0, 20.0);
const HEAD: f64 = 8.0;
/// Free space kept at the edge of the page, and between the page and what does not fit on it.
const MARGIN: f64 = 12.0;
const BESIDE: f64 = 10.0;

type Bounds = (f64, f64, f64, f64);

/// The window.
#[derive(Clone)]
pub(crate) struct PlaceDlg {
    source: String,
    /// 0 every free row, 1 those the filter shows, 2 the marked ones.
    which: u8,
    p: Place,
}

/// A page shapes go to: one that is there, or a new one by name.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    Page(usize),
    New(String),
}

/// What "Anlegen" would do.
#[derive(Default)]
pub(crate) struct Plan {
    pages: Vec<(Target, Vec<Shape>)>,
    masters: Vec<Master>,
    /// Shapes for rows (without headings).
    count: usize,
    /// Beside the page because it is full, or because X/Y say so.
    outside: usize,
    /// Rows left out: their master is "auslassen".
    skipped: usize,
    /// More rows than are made at once.
    more: usize,
}

/// A place for boxes on a page: from the top left, row by row, clear of what is there; what no
/// longer fits goes to the right of the page.
struct Shelf {
    size: (f64, f64),
    cell: (f64, f64),
    gap: f64,
    cols: usize,
    taken: Vec<Bounds>,
    /// Left edge and top of the current row; how many of it are used; shelf number.
    x0: f64,
    y: f64,
    col: usize,
    beside: usize,
}

impl Shelf {
    fn new(size: (f64, f64), cell: (f64, f64), gap: f64, cols: usize, taken: Vec<Bounds>) -> Self {
        let fit = ((size.0 - 2.0 * MARGIN + gap) / (cell.0 + gap)).floor().max(1.0) as usize;
        Shelf { size, cell, gap, cols: cols.clamp(1, fit), taken, x0: MARGIN, y: size.1 - MARGIN, col: 0, beside: 0 }
    }

    fn width(&self) -> f64 {
        self.cols as f64 * (self.cell.0 + self.gap) - self.gap
    }

    fn free(&self, b: Bounds) -> bool {
        let g = self.gap / 2.0;
        !self.taken.iter().any(|t| b.0 < t.2 + g && b.2 > t.0 - g && b.1 < t.3 + g && b.3 > t.1 - g)
    }

    /// Start another column of rows when `h` no longer fits below.
    fn room(&mut self, h: f64) {
        let top = self.size.1 - MARGIN;
        if self.y - h < MARGIN - 1e-6 && self.y < top - 1e-6 {
            self.x0 = if self.beside == 0 { self.size.0 + BESIDE } else { self.x0 + self.width() + BESIDE };
            self.beside += 1;
            self.y = top;
            self.col = 0;
        }
    }

    fn line(&mut self) {
        if self.col > 0 {
            self.col = 0;
            self.y -= self.cell.1 + self.gap;
        }
    }

    /// The middle of the next free place.
    fn next(&mut self) -> P {
        loop {
            if self.col >= self.cols {
                self.line();
            }
            if self.col == 0 {
                self.room(self.cell.1);
            }
            let x = self.x0 + self.col as f64 * (self.cell.0 + self.gap);
            let b = (x, self.y - self.cell.1, x + self.cell.0, self.y);
            self.col += 1;
            if self.free(b) {
                return ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
            }
        }
    }

    /// The box of a heading above the next row; it stays together with that row.
    fn heading(&mut self) -> Bounds {
        self.line();
        loop {
            self.room(HEAD + self.gap / 2.0 + self.cell.1);
            let b = (self.x0, self.y - HEAD, self.x0 + self.width(), self.y);
            let row = (b.0, b.1 - self.gap / 2.0 - self.cell.1, b.2, b.3);
            if self.free(row) {
                self.y = b.1 - self.gap / 2.0;
                return b;
            }
            self.y -= self.cell.1 + self.gap;
        }
    }
}

fn number(v: &str) -> Option<f64> {
    v.trim().replacen(',', ".", 1).parse::<f64>().ok().filter(|x| x.is_finite() && x.abs() < 1e5)
}

fn cell<'a>(rows: &'a Rows, r: usize, col: Option<usize>) -> &'a str {
    col.and_then(|c| rows.rows.get(r)?.get(c)?.as_deref()).map_or("", str::trim)
}

/// Move `s` so that the middle of its box is at `p`.
fn centre(s: &mut Shape, p: P) {
    let b = s.bounds();
    s.pin = (s.pin.0 + p.0 - (b.0 + b.2) / 2.0, s.pin.1 + p.1 - (b.1 + b.3) / 2.0);
}

fn any_fields(s: &Shape) -> bool {
    s.rich.has_fields() || s.children.iter().any(any_fields)
}

/// The first setting for a table: what its columns suggest.
fn suggest(src: &Source, rows: &Rows) -> Place {
    let col = |names: &[&str]| {
        rows.columns.iter().find(|c| names.iter().any(|n| c.name.trim().eq_ignore_ascii_case(n))).map(|c| c.name.clone()).unwrap_or_default()
    };
    let filled = |c: &str| rows.column(c).is_some_and(|k| (0..rows.rows.len()).any(|r| !cell(rows, r, Some(k)).is_empty()));
    let (x, y) = (col(&["x"]), col(&["y"]));
    let label = if !src.key.eq_ignore_ascii_case(OWN_KEY) && src.fields.iter().any(|m| m.column == src.key) {
        src.key.clone()
    } else {
        src.fields.first().map(|m| m.column.clone()).unwrap_or_default()
    };
    let by = Some(col(&["master"])).filter(|c| !c.is_empty() && filled(c)).unwrap_or_default();
    Place { by_column: by, use_xy: !x.is_empty() && !y.is_empty(), x, y, label, ..Place::default() }
}

impl ShapeApp {
    /// Every master at hand: the drawing's, then those of the open stencils.
    fn masters_at_hand(&self) -> Vec<Master> {
        let mut v: Vec<Master> = self.doc_masters.clone();
        let mut ids: HashSet<String> = v.iter().map(|m| m.id.clone()).collect();
        for m in self.stencils.open.iter().flat_map(|o| &o.stencil.masters) {
            if ids.insert(m.id.clone()) {
                v.push(m.clone());
            }
        }
        v
    }

    /// The master for a value of the master column: as chosen, else the one with that name;
    /// `None` is the rectangle.
    fn master_for<'a>(p: &Place, value: &str, all: &'a [Master]) -> Option<&'a Master> {
        let id = if p.by_column.is_empty() {
            p.master.as_str()
        } else {
            match p.map.iter().find(|(v, _)| v == value) {
                Some((_, id)) => id.as_str(),
                None => return all.iter().find(|m| !value.is_empty() && m.name.trim().eq_ignore_ascii_case(value)),
            }
        };
        all.iter().find(|m| m.id == id)
    }

    /// The shape for a row, in the middle at (0, 0), linked and labelled; the number is given
    /// when it goes onto the page.
    fn shape_for(&self, src: &Source, rows: &Rows, r: usize, key: &str, p: &Place, master: Option<&Master>) -> Shape {
        let mut s = match master {
            Some(m) => m.instance((0.0, 0.0)),
            None => {
                let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), RECT);
                s.style = self.default_style.clone();
                self.on_active_layer(&mut s);
                s.sanitize();
                s.base_size = Some((s.w, s.h));
                s
            }
        };
        // A label that follows the table, unless the master has fields of its own.
        if let Some(m) = src.fields.iter().find(|m| m.column == p.label).filter(|_| !any_fields(&s)) {
            let len = s.text.chars().count();
            let mut text = std::mem::take(&mut s.text);
            s.rich.replace(&mut text, 0, len, "");
            s.rich.insert_field(
                &mut text,
                0,
                cell(rows, r, rows.column(&p.label)),
                TextField { id: 1, formula: format!("Prop.{}", m.field), format: String::new() },
            );
            s.text = text;
        }
        s.row = Some(DataLink { source: src.id.clone(), key: key.into(), state: State::Linked });
        centre(&mut s, (0.0, 0.0));
        s
    }

    /// Rows of `src` no shape shows, in the order of the table.
    fn free_rows(&self, src: &Source, rows: &Rows) -> Vec<(usize, String)> {
        let Some(kc) = rows.column(&src.key) else { return Vec::new() };
        let mut seen: HashSet<String> =
            self.rows_shown().into_iter().filter(|(_, _, l)| l.source == src.id && l.state != State::Off).map(|(_, _, l)| l.key).collect();
        (0..rows.rows.len()).filter_map(|r| key_at(rows, kc, r).map(|k| (r, k.to_string()))).filter(|(_, k)| seen.insert(k.clone())).collect()
    }

    /// The rows the window is about.
    fn chosen_rows(&self, which: u8, src: &Source, rows: &Rows) -> Vec<(usize, String)> {
        let mut v = self.free_rows(src, rows);
        match which {
            1 => {
                let want = self.db.filter.trim().to_lowercase();
                v.retain(|(r, _)| crate::dblink::row_has(rows, *r, &want));
            }
            2 => v.retain(|(_, k)| self.db.marked.contains(k)),
            _ => {}
        }
        v
    }

    fn plan_shapes(&self, d: &PlaceDlg) -> Plan {
        let mut plan = Plan::default();
        let Some(src) = self.source(&d.source) else { return plan };
        let Some(rows) = self.db.rows.get(&d.source) else { return plan };
        let p = &d.p;
        let all = self.masters_at_hand();
        let mut chosen = self.chosen_rows(d.which, src, rows);
        plan.more = chosen.len().saturating_sub(MOST);
        chosen.truncate(MOST);
        let col = |name: &str| if name.is_empty() { None } else { rows.column(name) };
        let (by, group, page) = (col(&p.by_column), col(&p.group), col(&p.page));
        // The pages in the order the table names them.
        let mut pages: Vec<(Target, Vec<(usize, Shape)>)> = Vec::new();
        for (r, key) in chosen {
            let value = cell(rows, r, by);
            if by.is_some() && p.map.iter().any(|(v, id)| v == value && id == SKIP) {
                plan.skipped += 1;
                continue;
            }
            let m = Self::master_for(p, value, &all);
            if let Some(m) = m
                && !plan.masters.iter().any(|x| x.id == m.id)
            {
                plan.masters.push(m.clone());
            }
            let s = self.shape_for(src, rows, r, &key, p, m);
            let name: String = cell(rows, r, page).chars().filter(|c| !c.is_control()).collect();
            let mut short = name.trim().to_string();
            while short.len() > 60 {
                short.pop();
            }
            short.truncate(short.trim_end().len());
            let to = if short.is_empty() {
                Target::Page(self.current)
            } else {
                match self.pages.iter().position(|e| e.name.trim().eq_ignore_ascii_case(&short)) {
                    Some(i) => Target::Page(i),
                    None => pages
                        .iter()
                        .find_map(|(t, _)| if let Target::New(n) = t { n.eq_ignore_ascii_case(&short).then(|| t.clone()) } else { None })
                        .unwrap_or(Target::New(short)),
                }
            };
            plan.count += 1;
            match pages.iter_mut().find(|(t, _)| *t == to) {
                Some((_, v)) => v.push((r, s)),
                None => pages.push((to, vec![(r, s)])),
            }
        }
        for (to, items) in pages {
            let (size, there): ((f32, f32), Vec<&Shape>) = match &to {
                Target::Page(i) if *i == self.current => (self.page.size_mm(), self.shapes.iter().collect()),
                Target::Page(i) => match self.pages.get(*i) {
                    Some(e) => (e.settings.size_mm(), e.shapes.iter().collect()),
                    None => continue,
                },
                // A new page gets the frame and title blocks of this one.
                Target::New(_) => (self.default_page.size_mm(), self.shapes.iter().filter(|s| s.dock.is_some()).collect()),
            };
            let size = (f64::from(size.0), f64::from(size.1));
            let mut taken: Vec<Bounds> = there.iter().filter(|s| s.frame.is_none()).map(|s| s.bounds()).collect();
            let mut out: Vec<Shape> = Vec::new();
            let mut grid: Vec<(usize, Shape)> = Vec::new();
            for (r, mut s) in items {
                let xy = if p.use_xy { number(cell(rows, r, col(&p.x))).zip(number(cell(rows, r, col(&p.y)))) } else { None };
                match xy {
                    Some(at) => {
                        centre(&mut s, at);
                        taken.push(s.bounds());
                        out.push(s);
                    }
                    None => grid.push((r, s)),
                }
            }
            let big = grid.iter().map(|(_, s)| s.bounds()).fold((1.0_f64, 1.0_f64), |a, b| (a.0.max(b.2 - b.0), a.1.max(b.3 - b.1)));
            let mut shelf = Shelf::new(size, big, f64::from(p.gap), p.cols.max(1) as usize, taken);
            let mut groups: BTreeMap<String, Vec<Shape>> = BTreeMap::new();
            for (r, s) in grid {
                groups.entry(cell(rows, r, group).to_string()).or_default().push(s);
            }
            for (name, shapes) in groups {
                if group.is_some() {
                    let b = shelf.heading();
                    let mut h = Shape::from_drag(0, Kind::Text, (b.0, b.1), (b.2, b.3));
                    h.style = self.default_style.for_text();
                    self.on_active_layer(&mut h);
                    h.text = if name.is_empty() { self.t("db.no_group") } else { name };
                    h.sanitize();
                    h.base_size = Some((h.w, h.h));
                    out.push(h);
                }
                for mut s in shapes {
                    centre(&mut s, shelf.next());
                    out.push(s);
                }
            }
            plan.outside += out
                .iter()
                .filter(|s| s.row.is_some())
                .filter(|s| {
                    let b = s.bounds();
                    let (x, y) = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
                    x < 0.0 || y < 0.0 || x > size.0 || y > size.1
                })
                .count();
            plan.pages.push((to, out));
        }
        plan
    }

    /// Put planned shapes onto the current page, as one undo step.
    fn put_shapes(&mut self, shapes: Vec<Shape>) -> Vec<u64> {
        self.remember();
        let mut next = self.next_id + 1;
        let mut ids = Vec::new();
        for mut s in shapes {
            if let Some(l) = s.row.clone() {
                self.forget_seen(&l.source, std::iter::once(l.key.as_str()));
            }
            s.renumber(&mut next);
            ids.push(s.id);
            self.shapes.push(s);
        }
        self.next_id = next - 1;
        ids
    }

    fn keep_masters(&mut self, masters: &[Master]) {
        for m in masters {
            if !self.doc_masters.iter().any(|d| d.id == m.id) {
                self.doc_masters.push(m.clone());
            }
        }
    }

    /// Carry out the plan; how many shapes and pages were made.
    fn make_shapes(&mut self, d: &PlaceDlg) -> (usize, usize) {
        let plan = self.plan_shapes(d);
        if let Some(s) = self.sources.iter_mut().find(|s| s.id == d.source) {
            s.place = Some(d.p.clone());
        }
        self.finish_text_edit();
        self.keep_masters(&plan.masters);
        let home = self.current;
        // New pages go behind this one: made from the last to the first they end up in order.
        let names: Vec<String> = plan.pages.iter().filter_map(|(t, _)| if let Target::New(n) = t { Some(n.clone()) } else { None }).collect();
        let was = self.pages.len();
        for n in names.iter().rev() {
            self.switch_page(home);
            let before = self.pages.len();
            self.add_page();
            if self.pages.len() > before {
                self.rename_page(self.current, n);
            }
        }
        let made = self.pages.len().saturating_sub(was);
        let mut here = Vec::new();
        for (to, shapes) in plan.pages {
            let i = match &to {
                // Pages behind this one have moved.
                Target::Page(i) => Some(if *i > home { *i + made } else { *i }),
                Target::New(n) => self.pages.iter().position(|e| e.name == *n),
            };
            // No room for another page: here, rather than nowhere.
            let i = i.unwrap_or(home);
            self.switch_page(i);
            let ids = self.put_shapes(shapes);
            if i == home {
                here.extend(ids);
            }
        }
        self.switch_page(home);
        self.sel = here;
        self.fill_quietly(&d.source);
        self.files.dirty = true;
        (plan.count, made)
    }

    /// A row dropped where no shape is: a new one, there.
    pub(crate) fn shape_from_row(&mut self, source: &str, key: &str, at: P) {
        if self.editing_master() {
            return;
        }
        let Some(src) = self.source(source).cloned() else { return };
        let Some(rows) = self.db.rows.get(source).cloned() else { return };
        let Some(r) = self.free_rows(&src, &rows).into_iter().find(|(_, k)| k == key).map(|(r, _)| r) else { return };
        let p = src.place.clone().unwrap_or_else(|| suggest(&src, &rows));
        let all = self.masters_at_hand();
        let value = if p.by_column.is_empty() { "" } else { cell(&rows, r, rows.column(&p.by_column)) };
        let m = Self::master_for(&p, value, &all).cloned();
        let mut s = self.shape_for(&src, &rows, r, key, &p, m.as_ref());
        centre(&mut s, at);
        self.finish_text_edit();
        self.keep_masters(m.as_slice());
        self.sel = self.put_shapes(vec![s]);
        self.fill_quietly(source);
        self.set_status(self.t("db.linked_one").replace("{}", key));
    }

    /// Externe Daten › Shapes aus Zeilen anlegen….
    pub(crate) fn open_place(&mut self, source: &str) {
        let Some(src) = self.source(source) else { return };
        let Some(rows) = self.db.rows.get(source) else { return };
        let p = src.place.clone().unwrap_or_else(|| suggest(src, rows));
        let which = if self.db.marked.len() > 1 {
            2
        } else if self.db.filter.trim().is_empty() {
            0
        } else {
            1
        };
        self.db.place = Some(PlaceDlg { source: source.into(), which, p });
    }

    /// Outlines on the page of what the window would make.
    pub(crate) fn paint_place_preview(&self, painter: &egui::Painter, center: (f32, f32)) {
        let Some(d) = &self.db.place else { return };
        let v = self.canvas.view;
        let to = |q: P| {
            let s = v.to_screen(center, (q.0 as f32, q.1 as f32));
            egui::pos2(s.0, s.1)
        };
        let col = Color32::from_rgba_unmultiplied(30, 120, 230, 200);
        let clip = painter.clip_rect();
        for s in self.plan_shapes(d).pages.iter().filter(|(t, _)| *t == Target::Page(self.current)).flat_map(|(_, s)| s) {
            let b = s.bounds();
            let r = egui::Rect::from_two_pos(to((b.0, b.1)), to((b.2, b.3)));
            if !r.intersects(clip) {
                continue;
            }
            // The outline of the shape itself, a box for groups and headings.
            let mut pts: Vec<egui::Pos2> =
                if matches!(s.kind, Kind::Group | Kind::Text) { Vec::new() } else { s.outline().into_iter().map(to).collect() };
            if pts.len() < 2 {
                pts = vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
            }
            pts.extend(pts.first().copied());
            painter.extend(egui::Shape::dashed_line(&pts, Stroke::new(1.2, col), 5.0, 3.0));
            if r.height() > 9.0 && !s.text.trim().is_empty() {
                painter.with_clip_rect(r.intersect(clip)).text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    s.text.trim(),
                    egui::FontId::proportional(11.0),
                    col,
                );
            }
        }
    }

    pub(crate) fn place_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.db.place.take() else { return };
        let Some(src) = self.source(&d.source).cloned() else { return };
        let Some(rows) = self.db.rows.get(&d.source).cloned() else { return };
        let lang = self.lang;
        let all = self.masters_at_hand();
        let counts = [0, 1, 2].map(|w| self.chosen_rows(w, &src, &rows).len());
        let plan = self.plan_shapes(&d);
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new(tr(lang, "db.place_title")).id(egui::Id::new("sp_db_place")).collapsible(true).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.set_width(500.0);
                egui::Grid::new("sp_db_place_g").num_columns(2).spacing([12.0, 7.0]).show(ui, |ui| {
                    ui.label(tr(lang, "db.place_rows"));
                    ui.horizontal(|ui| {
                        for (k, id) in [(0u8, "db.place_all"), (1, "db.place_filtered"), (2, "db.place_marked")] {
                            let n = counts.get(usize::from(k)).copied().unwrap_or(0);
                            ui.radio_value(&mut d.which, k, format!("{} ({n})", tr(lang, id)));
                        }
                    });
                    ui.end_row();
                    ui.label(tr(lang, "db.master"));
                    ui.vertical(|ui| {
                        self.master_ui(ui, &mut d, &src, &rows, &all);
                        ui.label(RichText::new(tr(lang, "db.place_master_hint")).small().weak());
                    });
                    ui.end_row();
                    ui.label(tr(lang, "db.place_label"));
                    let fields: Vec<&str> = src.fields.iter().map(|m| m.column.as_str()).collect();
                    ui.vertical(|ui| {
                        column_choice(ui, "sp_db_place_t", &mut d.p.label, &fields, tr(lang, "db.place_none"));
                        ui.label(RichText::new(tr(lang, "db.place_label_hint")).small().weak());
                    });
                    ui.end_row();
                    let cols: Vec<&str> = rows.columns.iter().map(|c| c.name.as_str()).collect();
                    ui.label(tr(lang, "db.place_where"));
                    ui.vertical(|ui| {
                        ui.radio_value(&mut d.p.use_xy, false, tr(lang, "db.place_grid"));
                        ui.radio_value(&mut d.p.use_xy, true, tr(lang, "db.place_xy"));
                        if d.p.use_xy {
                            ui.horizontal(|ui| {
                                ui.label("X");
                                column_choice(ui, "sp_db_place_x", &mut d.p.x, &cols, tr(lang, "db.choose"));
                                ui.label("Y");
                                column_choice(ui, "sp_db_place_y", &mut d.p.y, &cols, tr(lang, "db.choose"));
                            });
                            ui.label(RichText::new(tr(lang, "db.place_xy_hint")).small().weak());
                        }
                        ui.horizontal(|ui| {
                            ui.label(tr(lang, "arr.cols"));
                            ui.add(egui::DragValue::new(&mut d.p.cols).range(1..=100));
                            ui.add_space(8.0);
                            ui.label(tr(lang, "db.place_gap"));
                            ui.add(egui::DragValue::new(&mut d.p.gap).range(0..=500).suffix(" mm"));
                        });
                    });
                    ui.end_row();
                    ui.label(tr(lang, "db.place_group"));
                    column_choice(ui, "sp_db_place_gr", &mut d.p.group, &cols, tr(lang, "db.place_none"));
                    ui.end_row();
                    ui.label(tr(lang, "db.place_page"));
                    column_choice(ui, "sp_db_place_p", &mut d.p.page, &cols, tr(lang, "db.place_here"));
                    ui.end_row();
                });
                ui.separator();
                ui.label(RichText::new(tr(lang, "db.place_n").replace("{}", &plan.count.to_string())).strong().color(GREEN));
                let new: Vec<&str> = plan.pages.iter().filter_map(|(t, _)| if let Target::New(n) = t { Some(n.as_str()) } else { None }).collect();
                if !new.is_empty() {
                    let mut names = new.iter().take(6).copied().collect::<Vec<_>>().join(", ");
                    if new.len() > 6 {
                        names.push_str(", …");
                    }
                    ui.label(tr(lang, "db.place_new_pages").replacen("{}", &new.len().to_string(), 1).replacen("{}", &names, 1));
                }
                for (n, id) in [(plan.outside, "db.place_outside"), (plan.skipped, "db.place_skipped"), (plan.more, "db.place_more")] {
                    if n > 0 {
                        ui.label(RichText::new(tr(lang, id).replace("{}", &n.to_string())).color(ORANGE));
                    }
                }
                ui.horizontal(|ui| {
                    ok = ui.add_enabled(plan.count > 0 && !self.editing_master(), egui::Button::new(tr(lang, "db.make_go"))).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            },
        );
        if ok {
            let (n, pages) = self.make_shapes(&d);
            let mut t = self.t("db.placed").replace("{}", &n.to_string());
            if pages > 0 {
                t = format!("{t} {}", self.t("db.placed_pages").replace("{}", &pages.to_string()));
            }
            self.db.marked.clear();
            self.db.note = Some((t.clone(), GREEN));
            self.set_status(t);
        } else if open && !cancel {
            self.db.place = Some(d);
        }
    }

    /// Which master: one for all, or by the values of a column.
    fn master_ui(&self, ui: &mut Ui, d: &mut PlaceDlg, src: &Source, rows: &Rows, all: &[Master]) {
        let lang = self.lang;
        let mut by = !d.p.by_column.is_empty();
        let cols: Vec<&str> = rows.columns.iter().map(|c| c.name.as_str()).collect();
        ui.horizontal(|ui| {
            if ui.radio_value(&mut by, false, tr(lang, "db.place_one")).clicked() {
                d.p.by_column.clear();
            }
            if ui.radio_value(&mut by, true, tr(lang, "db.place_by")).clicked() && d.p.by_column.is_empty() {
                d.p.by_column = kind_column(src, rows);
            }
        });
        if !by {
            master_choice(ui, "sp_db_place_m", &mut d.p.master, all, tr(lang, "db.place_rect"), None);
            return;
        }
        let before = d.p.by_column.clone();
        column_choice(ui, "sp_db_place_by", &mut d.p.by_column, &cols, tr(lang, "db.choose"));
        if d.p.by_column.is_empty() {
            d.p.by_column.clone_from(&before);
        }
        if d.p.by_column != before {
            d.p.map.clear();
        }
        let k = rows.column(&d.p.by_column);
        let mut values: Vec<&str> = self.chosen_rows(d.which, src, rows).iter().map(|(r, _)| cell(rows, *r, k)).collect();
        values.sort_unstable();
        values.dedup();
        let many = values.len() > 200;
        values.truncate(200);
        egui::ScrollArea::vertical().id_salt("sp_db_place_map").max_height(130.0).min_scrolled_height(130.0).show(ui, |ui| {
            egui::Grid::new("sp_db_place_map_g").num_columns(2).show(ui, |ui| {
                for v in &values {
                    ui.label(if v.is_empty() { tr(lang, "db.place_empty") } else { v });
                    let now = match d.p.map.iter().find(|(x, _)| x == v) {
                        Some((_, id)) => id.clone(),
                        None => Self::master_for(&d.p, v, all).map(|m| m.id.clone()).unwrap_or_default(),
                    };
                    let mut id = now.clone();
                    master_choice(ui, &format!("sp_db_place_v_{v}"), &mut id, all, tr(lang, "db.place_rect"), Some(tr(lang, "db.place_skip")));
                    if id != now {
                        d.p.map.retain(|(x, _)| x != v);
                        d.p.map.push((v.to_string(), id));
                    }
                    ui.end_row();
                }
            });
        });
        if many {
            ui.label(RichText::new(tr(lang, "db.place_many")).small().color(ORANGE));
        }
    }
}

/// The column that looks like a kind of device: by its name, else the first text that repeats.
fn kind_column(src: &Source, rows: &Rows) -> String {
    let others = || rows.columns.iter().enumerate().filter(|(_, c)| c.name != src.key);
    let named = |c: &str| ["master", "typ", "kategorie", "category", "klasse"].iter().any(|n| c.to_lowercase().contains(n));
    let repeats = |k: usize| {
        let v: Vec<&str> = (0..rows.rows.len()).map(|r| cell(rows, r, Some(k))).filter(|v| !v.is_empty()).collect();
        let n = v.iter().collect::<HashSet<_>>().len();
        n > 1 && n < v.len()
    };
    let found = others().find(|(_, c)| named(&c.name)).or_else(|| others().find(|(k, c)| c.kind == shapepilot_data::ColKind::Text && repeats(*k)));
    found.map_or_else(|| src.key.clone(), |(_, c)| c.name.clone())
}

fn column_choice(ui: &mut Ui, salt: &str, now: &mut String, cols: &[&str], none: &str) {
    egui::ComboBox::from_id_salt(salt).width(170.0).selected_text(if now.is_empty() { none } else { now.as_str() }).show_ui(ui, |ui| {
        ui.selectable_value(now, String::new(), none);
        for c in cols {
            ui.selectable_value(now, (*c).to_string(), *c);
        }
    });
}

fn master_choice(ui: &mut Ui, salt: &str, now: &mut String, all: &[Master], rect: &str, skip: Option<&str>) {
    let shown = if skip.is_some() && now == SKIP { skip.unwrap_or("") } else { all.iter().find(|m| m.id == *now).map_or(rect, |m| m.name.as_str()) };
    egui::ComboBox::from_id_salt(salt).width(230.0).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(now, String::new(), rect);
        if let Some(t) = skip {
            ui.selectable_value(now, SKIP.to_string(), t);
        }
        ui.separator();
        for m in all {
            ui.selectable_value(now, m.id.clone(), &m.name);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Map;
    use shapepilot_data::{ColKind, Column};

    fn table(lines: &[&str]) -> Rows {
        let mut l = lines.iter().map(|l| l.split(';'));
        let columns = l.next().into_iter().flatten().map(|n| Column { name: n.into(), kind: ColKind::Text }).collect();
        Rows { columns, rows: l.map(|r| r.map(|v| (!v.is_empty()).then(|| v.to_string())).collect()).collect(), cut: false }
    }

    fn app(lines: &[&str]) -> ShapeApp {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let rows = table(lines);
        let fields = rows.columns.iter().map(|c| Map { column: c.name.clone(), field: c.name.clone(), label: c.name.clone() }).collect();
        a.sources.push(Source { id: "q".into(), name: "Q".into(), key: "Nr".into(), fields, ..Default::default() });
        a.db.rows.insert("q".into(), rows);
        a.shapes.clear();
        a
    }

    fn master(id: &str, name: &str) -> Master {
        let mut s = Shape::from_drag(1, Kind::Ellipse, (0.0, 0.0), (30.0, 10.0));
        s.sanitize();
        Master { id: id.into(), name: name.into(), shape: s }
    }

    fn rows_of(shapes: &[Shape]) -> Vec<String> {
        shapes.iter().filter_map(|s| s.row.as_ref().map(|l| l.key.clone())).collect()
    }

    fn mid(s: &Shape) -> (i64, i64) {
        let b = s.bounds();
        (((b.0 + b.2) / 2.0).round() as i64, ((b.1 + b.3) / 2.0).round() as i64)
    }

    #[test]
    fn a_dropped_row_makes_one_labelled_shape() {
        let mut a = app(&["Nr;Typ", "K1;Kamera", "K2;Tor"]);
        a.shape_from_row("q", "K1", (100.0, 80.0));
        assert_eq!((rows_of(&a.shapes), mid(&a.shapes[0])), (vec!["K1".to_string()], (100, 80)));
        assert_eq!(a.shapes[0].text, "K1");
        assert!(a.shapes[0].rich.has_fields());
        assert!(a.shapes[0].data.iter().any(|f| f.name == "Typ"));
        // Not twice.
        a.shape_from_row("q", "K1", (50.0, 50.0));
        assert_eq!(a.shapes.len(), 1);
        a.undo();
        assert!(a.shapes.is_empty(), "one step");
    }

    #[test]
    fn masters_by_column() {
        let mut a = app(&["Nr;Typ", "1;Kamera", "2;Tor", "3;Switch", "4;", "5;kamera"]);
        a.doc_masters = vec![master("m1", "Kamera"), master("m2", "Schranke")];
        a.open_place("q");
        let mut d = a.db.place.take().expect("window");
        assert_eq!((d.which, d.p.label.as_str()), (0, "Nr"));
        assert_eq!(kind_column(&a.sources[0], &a.db.rows["q"]), "Typ");
        d.p.by_column = "Typ".into();
        d.p.map = vec![("Tor".into(), "m2".into()), ("Switch".into(), SKIP.into())];
        let plan = a.plan_shapes(&d);
        assert_eq!((plan.count, plan.skipped, plan.outside), (4, 1, 0));
        assert_eq!(a.make_shapes(&d), (4, 0));
        let kinds: Vec<Kind> = a.shapes.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Kind::Ellipse, Kind::Ellipse, Kind::Rect, Kind::Ellipse]);
        // Nothing overlaps, and the setting is kept with the table.
        for (i, x) in a.shapes.iter().enumerate() {
            for y in a.shapes.iter().skip(i + 1) {
                let (p, q) = (x.bounds(), y.bounds());
                assert!(p.2 <= q.0 || q.2 <= p.0 || p.3 <= q.1 || q.3 <= p.1);
            }
        }
        assert_eq!(a.sources[0].place.as_ref().map(|p| p.map.len()), Some(2));
        // Again: only the row left out is still free.
        assert_eq!(a.plan_shapes(&d).count, 0);
        // A master with its own field keeps its text.
        let mut m = master("m3", "Eigen");
        let mut t = String::new();
        m.shape.rich.insert_field(&mut t, 0, "x", TextField { id: 1, formula: "Prop.Typ".into(), format: String::new() });
        m.shape.text = t;
        a.doc_masters.push(m);
        d.p.map = vec![("Switch".into(), "m3".into())];
        assert_eq!(a.make_shapes(&d), (1, 0));
        a.refresh_fields();
        assert_eq!(a.shapes.last().map(|s| s.text.clone()), Some("Switch".into()));
    }

    #[test]
    fn places_from_columns_and_beside_the_page() {
        let mut lines = vec!["Nr;X;Y".to_string(), "a;100;50,5".into(), "b;;".into(), "c;9000;5".into()];
        lines.extend((0..200).map(|i| format!("g{i};;")));
        let mut a = app(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        a.open_place("q");
        let d = a.db.place.take().expect("window");
        assert!(d.p.use_xy, "columns X and Y");
        let plan = a.plan_shapes(&d);
        assert_eq!(plan.count, 203);
        assert!(plan.outside > 1);
        a.make_shapes(&d);
        assert_eq!(mid(&a.shapes[0]).0, 100);
        let (w, h) = a.page.size_mm();
        let grid: Vec<_> = a.shapes.iter().skip(2).map(Shape::bounds).collect();
        assert!(grid.iter().all(|b| b.1 >= 0.0 && b.3 <= f64::from(h)));
        assert!(grid.iter().all(|b| b.2 <= f64::from(w) || b.0 >= f64::from(w)), "none across the edge");
        // Clear of the shape set by X/Y.
        let first = a.shapes[0].bounds();
        assert!(grid.iter().all(|b| b.2 <= first.0 || b.0 >= first.2 || b.3 <= first.1 || b.1 >= first.3));
    }

    #[test]
    fn pages_and_groups() {
        let mut a = app(&["Nr;Ort;Blatt", "1;Halle;Nord", "2;Dach;Nord", "3;Halle;", "4;;Süd", "5;Dach;nord"]);
        a.add_page();
        a.rename_page(1, "Süd");
        a.switch_page(0);
        a.open_place("q");
        let mut d = a.db.place.take().expect("window");
        d.p.group = "Ort".into();
        d.p.page = "Blatt".into();
        assert_eq!(a.make_shapes(&d), (5, 1));
        a.sync_page();
        let names: Vec<&str> = a.pages.iter().skip(1).map(|p| p.name.as_str()).collect();
        assert_eq!((a.current, names), (0, vec!["Nord", "Süd"]));
        let keys: Vec<Vec<String>> = a.pages.iter().map(|p| rows_of(&p.shapes)).collect();
        assert_eq!(keys, [vec!["3".to_string()], vec!["2".into(), "5".into(), "1".into()], vec!["4".into()]]);
        let heads: Vec<&str> = a.pages[1].shapes.iter().filter(|s| s.row.is_none()).map(|s| s.text.as_str()).collect();
        assert_eq!(heads, ["Dach", "Halle"]);
        // The labels on the other pages are there, and the data.
        assert!(a.pages[2].shapes.iter().any(|s| s.text == "4" && s.data.iter().any(|f| f.name == "Blatt")));
        // Ids are unique in the drawing.
        let ids: Vec<u64> = a.pages.iter().flat_map(|p| p.shapes.iter().map(|s| s.id)).collect();
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    }

    #[test]
    fn marked_and_filtered_rows_and_new_ones() {
        let mut a = app(&["Nr;Typ", "1;Kamera", "2;Tor", "3;Kamera"]);
        a.db.filter = "kam".into();
        a.open_place("q");
        assert_eq!(a.db.place.as_ref().map(|d| (d.which, a.plan_shapes(d).count)), Some((1, 2)));
        a.db.marked = ["2", "3"].map(String::from).into();
        a.open_place("q");
        let d = a.db.place.take().expect("window");
        assert_eq!((d.which, a.make_shapes(&d)), (2, (2, 0)));
        let src = a.sources[0].clone();
        let now = table(&["Nr;Typ", "1;Kamera", "2;Tor", "3;Kamera", "4;Tor", "5;Tor"]);
        assert_eq!(a.new_rows(&src, &now), 2, "row 1 was free before");
        a.db.rows.clear();
        assert_eq!(a.new_rows(&Source { rows: 3, ..src.clone() }, &now), 2);
        assert_eq!(a.new_rows(&src, &now), 0, "never read before");
    }

    #[test]
    fn a_big_table_is_planned_quickly() {
        let mut lines = vec!["Nr;Ort".to_string()];
        lines.extend((0..5000).map(|i| format!("{i};{}", i % 20)));
        let mut a = app(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        a.open_place("q");
        let mut d = a.db.place.take().expect("window");
        d.p.group = "Ort".into();
        let t = std::time::Instant::now();
        let plan = a.plan_shapes(&d);
        println!("plan: {:?}", t.elapsed());
        assert_eq!((plan.count, plan.more), (MOST, 3000));
    }
}
