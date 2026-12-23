//! Linked tables (1.21): the window "Externe Daten", linking shapes to rows, refreshing, making a
//! list from the drawing, the connections of this computer and their passwords.
//!
//! Everything that talks to a server or a file runs in the background, one task after the other
//! ([`Task`]); the interface never waits.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{Receiver, channel};

use egui::{Color32, Pos2, Rect, RichText, Sense, Ui, pos2, vec2};
use shapepilot_data::{self as data, ColKind, Column, Conn, Fail, Kind, NewRows, Query, Rows, TableRef, vault};

use crate::datax::{find, find_mut, normalize};
use crate::docfile::FileAsk;
use crate::link::{self, DataLink, Map, OWN_KEY, Source, State};
use crate::shapes::Shape;
use crate::textui::{Hit, Where};
use crate::{ShapeApp, tr};

/// The connections, in the settings folder.
const CONN_FILE: &str = "Verbindungen.json";
/// Width of a column and height of a row in the window.
const COL: f32 = 130.0;
const ROW: f32 = 20.0;
pub(crate) const ORANGE: Color32 = Color32::from_rgb(225, 120, 0);
pub(crate) const GREEN: Color32 = Color32::from_rgb(20, 120, 40);
pub(crate) const RED: Color32 = Color32::from_rgb(170, 30, 30);

/// Something for the background.
#[derive(Clone)]
pub(crate) enum Task {
    /// Read the rows of a source; `apply` brings the linked shapes up to date.
    Read {
        source: String,
        apply: bool,
    },
    /// Read the rows of a source before changes go back into it.
    Check {
        source: String,
    },
    /// Write changed cells.
    Write {
        source: String,
        changes: Box<data::Changes>,
        sent: Vec<crate::dbwrite::Sent>,
    },
    Tables {
        conn: String,
    },
    /// The columns of a table or query being set up.
    Probe {
        conn: String,
        query: Query,
    },
    Test {
        conn: Box<Conn>,
        password: Option<String>,
    },
    Add {
        conn: String,
        new: Box<NewRows>,
        then: Box<After>,
    },
}

/// What follows once rows were added: a new source, and the shapes with their keys.
#[derive(Clone)]
pub(crate) struct After {
    source: Source,
    links: Vec<(u64, String)>,
}

enum Got {
    Rows(Rows),
    Tables(Vec<TableRef>),
    Text(String),
    Added(usize),
    Written(Vec<Option<String>>),
}

struct Out {
    task: Task,
    result: Result<Got, Fail>,
}

/// A row dragged onto a shape.
#[derive(Clone)]
pub struct RowDrop {
    source: String,
    key: String,
}

/// Setting up a source.
#[derive(Clone, Default)]
struct SourceDlg {
    src: Source,
    is_new: bool,
    use_sql: bool,
    tables: Option<Vec<TableRef>>,
    probe: Option<Rows>,
    /// Which columns are taken, with the label of the field.
    take: Vec<(String, bool, String)>,
    error: Option<String>,
}

/// Making a list from the drawing, or adding the shapes it misses.
#[derive(Clone)]
struct MakeDlg {
    /// Add to this source instead of making a table.
    to: Option<String>,
    conn: String,
    table: String,
    /// 0 drawing, 1 page, 2 selection.
    scope: u8,
    master: String,
    fields: Vec<(String, String, bool)>,
    extras: bool,
    error: Option<String>,
}

#[derive(Clone, Default)]
struct ConnDlg {
    list: Vec<(Conn, String, bool)>,
    at: usize,
    result: Option<Result<String, String>>,
}

#[derive(Clone)]
struct Ask {
    conn: String,
    password: String,
    keep: bool,
    again: bool,
    task: Task,
}

/// State of this module.
#[derive(Default)]
pub struct Db {
    conns: Vec<Conn>,
    /// Passwords given in this session.
    given: HashMap<String, String>,
    pub(crate) rows: HashMap<String, Rows>,
    job: Option<Receiver<Out>>,
    queue: VecDeque<Task>,
    sealing: Vec<(String, Receiver<Result<String, String>>)>,
    open: bool,
    pub(crate) at: String,
    pub(crate) filter: String,
    only_free: bool,
    picked: Option<String>,
    /// Marked rows (Ctrl and Shift take several).
    pub(crate) marked: HashSet<String>,
    pub(crate) place: Option<crate::dbplace::PlaceDlg>,
    pub(crate) note: Option<(String, Color32)>,
    /// Changes to write back, and the list of those written.
    pub(crate) write: Option<crate::dbwrite::WriteDlg>,
    pub(crate) log: bool,
    /// The connection a source names is not set up on this computer.
    missing: Option<String>,
    source: Option<SourceDlg>,
    make: Option<MakeDlg>,
    conn: Option<ConnDlg>,
    ask: Option<Ask>,
    /// Drawing just opened: ask about refreshing.
    pub(crate) greet: bool,
    tidied: f64,
}

pub(crate) fn field_kind(k: ColKind) -> i32 {
    match k {
        ColKind::Text => 0,
        ColKind::Number => 2,
        ColKind::Bool => 3,
        ColKind::Date => 5,
    }
}

/// The type for a column of a new list: the field's, when all its values fit.
fn column_kind(kind: i32, values: &[String]) -> ColKind {
    let all = |f: &dyn Fn(&str) -> bool| values.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).all(f);
    let day = |v: &str| {
        let b = v.as_bytes();
        b.len() >= 10
            && b.iter().take(10).enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
            && (b.len() == 10 || b.get(10) == Some(&b'T') && b.len() == 19)
    };
    match kind {
        2 | 6 | 7 if all(&|v| v.parse::<f64>().is_ok_and(f64::is_finite)) => ColKind::Number,
        3 => ColKind::Bool,
        5 if all(&day) => ColKind::Date,
        _ => ColKind::Text,
    }
}

/// A column name every database takes, not used yet.
fn column_name(want: &str, used: &[Column]) -> String {
    let base: String = want.trim().chars().filter(|c| !c.is_control()).take(50).collect();
    let base = if base.is_empty() { "Feld".to_string() } else { base };
    let taken = |n: &str| used.iter().any(|c| c.name.to_lowercase() == n.to_lowercase());
    let mut n = base.clone();
    let mut k = 2;
    while taken(&n) {
        n = format!("{base}_{k}");
        k += 1;
    }
    n
}

fn query_of(s: &Source) -> Query {
    if s.sql.trim().is_empty() {
        Query::Table(TableRef { schema: s.schema.clone(), name: s.table.clone(), view: false })
    } else {
        Query::Sql(s.sql.clone())
    }
}

/// The key of a row; rows without one cannot be linked.
pub(crate) fn key_at(r: &Rows, col: usize, row: usize) -> Option<&str> {
    r.rows.get(row)?.get(col)?.as_deref().map(str::trim).filter(|k| !k.is_empty())
}

/// Whether a cell of row `row` contains `want` (small letters; empty: always).
pub(crate) fn row_has(r: &Rows, row: usize, want: &str) -> bool {
    want.is_empty() || r.rows.get(row).is_some_and(|x| x.iter().flatten().any(|v| v.to_lowercase().contains(want)))
}

fn run_task(task: &Task, conn: &Conn, given: Option<String>) -> Result<Got, Fail> {
    let pw = given.unwrap_or_else(|| if conn.kind.is_server() { vault::open(&conn.sealed).unwrap_or_default() } else { String::new() });
    match task {
        Task::Read { .. } | Task::Check { .. } => Err(Fail::NotReading),
        Task::Write { changes, .. } => data::update(conn, &pw, changes).map(Got::Written),
        Task::Tables { .. } => data::tables(conn, &pw).map(Got::Tables),
        Task::Probe { query, .. } => data::read(conn, &pw, query).map(Got::Rows),
        Task::Test { .. } => data::test(conn, &pw).map(Got::Text),
        Task::Add { new, .. } => data::add(conn, &pw, new).map(Got::Added),
    }
}

impl ShapeApp {
    // ---- Shapes and rows ----------------------------------------------------------------

    pub(crate) fn source(&self, id: &str) -> Option<&Source> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// Do `f` with the shapes of every page.
    pub(crate) fn all_pages(&mut self, f: &mut dyn FnMut(usize, &mut Vec<Shape>)) {
        let cur = self.current;
        f(cur, &mut self.shapes);
        for (i, p) in self.pages.iter_mut().enumerate() {
            if i != cur {
                f(i, &mut p.shapes);
            }
        }
    }

    /// Every link of the drawing: page, shape id, link.
    pub(crate) fn rows_shown(&self) -> Vec<(usize, u64, DataLink)> {
        let mut v = Vec::new();
        for (i, p) in self.pages.iter().enumerate() {
            let shapes = if i == self.current { &self.shapes } else { &p.shapes };
            link::each(shapes, &mut |s| {
                if let Some(l) = &s.row {
                    v.push((i, s.id, l.clone()));
                }
            });
        }
        v
    }

    fn holder(&self, source: &str, key: &str) -> Option<(usize, u64)> {
        self.rows_shown().into_iter().find(|(_, _, l)| l.source == source && l.key == key && l.state != State::Off).map(|(p, id, _)| (p, id))
    }

    /// One undo step on page `i`.
    pub(crate) fn remember_page(&mut self, i: usize) {
        if i == self.current {
            self.remember();
        } else if let Some(e) = self.pages.get_mut(i) {
            e.history.push(e.shapes.clone());
        }
    }

    /// Bring every shape linked to `source` up to date with the rows read: values changed and
    /// shapes whose row is gone.
    fn apply_source(&mut self, source: &str) -> (usize, usize) {
        let Some(src) = self.source(source).cloned() else { return (0, 0) };
        let Some(rows) = self.db.rows.get(source).cloned() else { return (0, 0) };
        let Some(kc) = rows.column(&src.key) else { return (0, 0) };
        let mut at: HashMap<&str, usize> = HashMap::new();
        for r in 0..rows.rows.len() {
            if let Some(k) = key_at(&rows, kc, r) {
                at.entry(k).or_insert(r);
            }
        }
        // A column that is gone leaves its field alone.
        let cols: Vec<(&Map, usize, i32)> =
            src.fields.iter().filter_map(|m| rows.column(&m.column).and_then(|c| rows.columns.get(c).map(|k| (m, c, field_kind(k.kind))))).collect();
        let (mut changed, mut lost) = (0, 0);
        let mut touched: Vec<(usize, Vec<Shape>)> = Vec::new();
        // What the table holds, to tell later what was changed here.
        let mut seen = self.seen.remove(source).unwrap_or_default();
        self.all_pages(&mut |i, shapes| {
            let mut new = shapes.clone();
            let mut any = false;
            link::each_mut(&mut new, &mut |s| {
                let Some(l) = s.row.as_mut().filter(|l| l.source == source && l.state != State::Off) else { return };
                match at.get(l.key.as_str()) {
                    Some(r) => {
                        any |= l.state != State::Linked;
                        l.state = State::Linked;
                        let key = l.key.clone();
                        let mut v: Vec<(&Map, String, i32)> = Vec::new();
                        for (m, c, k) in &cols {
                            let cell = rows.rows.get(*r).and_then(|x| x.get(*c)).cloned().flatten();
                            if src.write && m.column != src.key {
                                let own = link::changed(s, &src, &seen, m, &normalize);
                                let same = s
                                    .data
                                    .iter()
                                    .any(|d| d.name == m.field && normalize(d.kind, &d.value) == normalize(d.kind, cell.as_deref().unwrap_or("")));
                                // A change not written back yet stays, and what it started from.
                                if own && !same {
                                    continue;
                                }
                                let known = seen.entry(key.clone()).or_default().entry(m.field.clone()).or_default();
                                if known.table != cell {
                                    *known = link::Cell { table: cell.clone(), sent: None };
                                }
                            }
                            v.push((*m, cell.unwrap_or_default(), *k));
                        }
                        let n = link::put(s, &v, &normalize);
                        changed += n;
                        any |= n > 0;
                    }
                    // Of a table cut short nobody knows what is missing.
                    None if !rows.cut => {
                        any |= l.state != State::Lost;
                        l.state = State::Lost;
                        lost += 1;
                    }
                    None => {}
                }
            });
            if any {
                touched.push((i, new));
            }
        });
        if src.write {
            self.seen.insert(source.into(), seen);
        }
        for (i, new) in touched {
            self.remember_page(i);
            if i == self.current {
                self.shapes = new;
            } else if let Some(p) = self.pages.get_mut(i) {
                p.shapes = new;
            }
        }
        (changed, lost)
    }

    /// Link shape `id` on page `page` to a row and fill in its values.
    fn link_shape(&mut self, page: usize, id: u64, source: &str, key: &str) -> bool {
        if let Some((p, other)) = self.holder(source, key) {
            if other != id {
                self.show_hit(&Hit { at: Where::Shape(p, other, Vec::new()), a: 0, b: 0 });
                self.db.note = Some((self.t("db.row_taken"), ORANGE));
                self.set_status(self.t("db.row_taken"));
            }
            return false;
        }
        self.remember_page(page);
        self.forget_seen(source, std::iter::once(key));
        let l = DataLink { source: source.into(), key: key.into(), state: State::Linked };
        let shapes = if page == self.current { Some(&mut self.shapes) } else { self.pages.get_mut(page).map(|p| &mut p.shapes) };
        let Some(s) = shapes.and_then(|v| find_mut(v, id)) else { return false };
        s.row = Some(l);
        self.fill_quietly(source);
        true
    }

    /// The values of linked shapes from the rows at hand, as part of the undo step just made.
    pub(crate) fn fill_quietly(&mut self, source: &str) {
        let depth: Vec<_> = self.pages.iter().map(|p| p.history.clone()).collect();
        let mine = self.history.clone();
        self.apply_source(source);
        self.history = mine;
        for (p, h) in self.pages.iter_mut().zip(depth) {
            p.history = h;
        }
    }

    /// Link every free shape whose field holds the key of a free row: linked, and values found
    /// at several shapes.
    fn link_by_field(&mut self, source: &str) -> (usize, usize) {
        let Some(src) = self.source(source).cloned() else { return (0, 0) };
        let Some(rows) = self.db.rows.get(source) else { return (0, 0) };
        let Some(kc) = rows.column(&src.key) else { return (0, 0) };
        let keys: HashSet<String> = (0..rows.rows.len()).filter_map(|r| key_at(rows, kc, r)).map(String::from).collect();
        let field = src.fields.iter().find(|m| m.column == src.key).cloned().unwrap_or_else(|| Map::of(&src.key));
        let taken: HashSet<String> =
            self.rows_shown().into_iter().filter(|(_, _, l)| l.source == source && l.state != State::Off).map(|(_, _, l)| l.key).collect();
        let mut found: HashMap<String, Vec<(usize, u64)>> = HashMap::new();
        for (i, p) in self.pages.iter().enumerate() {
            let shapes = if i == self.current { &self.shapes } else { &p.shapes };
            link::each(shapes, &mut |s| {
                if s.row.is_some() {
                    return;
                }
                let d = s.data.iter().find(|d| d.name.eq_ignore_ascii_case(&field.field) || d.label.trim().eq_ignore_ascii_case(src.key.trim()));
                if let Some(k) = d.map(|d| d.value.trim().to_string()).filter(|k| keys.contains(k) && !taken.contains(k)) {
                    found.entry(k).or_default().push((i, s.id));
                }
            });
        }
        let double = found.values().filter(|v| v.len() > 1).count();
        let links: Vec<(usize, u64, String)> =
            found.into_iter().filter(|(_, v)| v.len() == 1).filter_map(|(k, v)| v.first().map(|(p, id)| (*p, *id, k))).collect();
        self.set_links(source, &links);
        (links.len(), double)
    }

    fn set_links(&mut self, source: &str, links: &[(usize, u64, String)]) {
        let mut pages: Vec<usize> = links.iter().map(|l| l.0).collect();
        pages.sort_unstable();
        pages.dedup();
        for p in pages {
            self.remember_page(p);
        }
        self.forget_seen(source, links.iter().map(|l| l.2.as_str()));
        for (p, id, k) in links {
            let shapes = if *p == self.current { Some(&mut self.shapes) } else { self.pages.get_mut(*p).map(|p| &mut p.shapes) };
            if let Some(s) = shapes.and_then(|v| find_mut(v, *id)) {
                s.row = Some(DataLink { source: source.into(), key: k.clone(), state: State::Linked });
            }
        }
        self.fill_quietly(source);
    }

    /// Whether the field is kept by a table and so not changed here.
    pub(crate) fn field_locked(&self, s: &Shape, name: &str) -> bool {
        link::locked(s, &self.sources, name)
    }

    /// Change the links of the selected shapes (context menu).
    fn change_selected(&mut self, f: &dyn Fn(&mut Option<DataLink>)) {
        self.remember();
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            link::each_mut(std::slice::from_mut(s), &mut |x| f(&mut x.row));
        }
    }

    /// Context menu › Objekteigenschaften › Externe Daten.
    pub(crate) fn db_menu(&mut self, ui: &mut Ui) {
        let mut have: Vec<DataLink> = Vec::new();
        for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
            link::each(std::slice::from_ref(s), &mut |x| have.extend(x.row.clone()));
        }
        if have.is_empty() {
            return;
        }
        let lang = self.lang;
        ui.menu_button(tr(lang, "db.title"), |ui| {
            if let [l] = have.as_slice()
                && ui.button(tr(lang, "db.show_row")).clicked()
            {
                self.db.open = true;
                self.db.at.clone_from(&l.source);
                self.db.picked = Some(l.key.clone());
                self.db.marked = HashSet::from([l.key.clone()]);
                self.db.filter.clone_from(&l.key);
                self.db.only_free = false;
                ui.close();
            }
            if have.iter().any(|l| l.state != State::Off) && ui.button(tr(lang, "db.unlink")).on_hover_text(tr(lang, "db.unlink_tip")).clicked() {
                self.change_selected(&|l| {
                    if let Some(l) = l {
                        l.state = State::Off;
                    }
                });
                ui.close();
            }
            if have.iter().any(|l| l.state == State::Off) {
                if ui.button(tr(lang, "db.relink")).clicked() {
                    let busy: HashSet<(String, String)> =
                        self.rows_shown().into_iter().filter(|(_, _, l)| l.state != State::Off).map(|(_, _, l)| (l.source, l.key)).collect();
                    self.change_selected(&|l| {
                        if let Some(l) = l.as_mut().filter(|l| l.state == State::Off && !busy.contains(&(l.source.clone(), l.key.clone()))) {
                            l.state = State::Linked;
                        }
                    });
                    for l in have.iter().filter(|l| l.state == State::Off && !busy.contains(&(l.source.clone(), l.key.clone()))) {
                        self.forget_seen(&l.source, std::iter::once(l.key.as_str()));
                    }
                    for l in have.iter().map(|l| l.source.clone()).collect::<HashSet<_>>() {
                        self.fill_quietly(&l);
                    }
                    ui.close();
                }
                if ui.button(tr(lang, "db.forget")).on_hover_text(tr(lang, "db.forget_tip")).clicked() {
                    self.change_selected(&|l| {
                        if l.as_ref().is_some_and(|l| l.state == State::Off) {
                            *l = None;
                        }
                    });
                    ui.close();
                }
            }
        });
    }

    /// The signs at the corners of linked shapes; only on screen.
    pub(crate) fn paint_rows(&self, painter: &egui::Painter, center: (f32, f32)) {
        if self.viewing() || !self.toggles.contains("view.data_links") {
            return;
        }
        for (r, state, own) in self.row_signs(center) {
            if !r.intersects(painter.clip_rect()) {
                continue;
            }
            let (icon, color) = match state {
                State::Linked if own => ("pencil-line", crate::dbwrite::VIOLET),
                State::Linked => ("link-2", crate::widgets::accent()),
                State::Lost => ("link-2-off", ORANGE),
                State::Off => ("link-2-off", Color32::from_gray(130)),
            };
            painter.rect(r, 3.0, Color32::from_white_alpha(235), egui::Stroke::new(1.0, color), egui::StrokeKind::Inside);
            crate::icons::paint(painter, icon, r.shrink(2.0), color);
        }
    }

    fn row_signs(&self, center: (f32, f32)) -> Vec<(Rect, State, bool)> {
        fn walk(s: &Shape, depth: usize, f: &mut dyn FnMut(&Shape, State)) {
            if s.hidden || depth > 32 {
                return;
            }
            if let Some(l) = &s.row {
                f(s, l.state);
            }
            let any = {
                let mut n = false;
                link::each(&s.children, &mut |c| n |= c.row.is_some());
                n
            };
            if any {
                for m in s.members() {
                    walk(&m, depth + 1, f);
                }
            }
        }
        let v = self.canvas.view;
        let mut out = Vec::new();
        for s in self.shapes.iter().filter(|s| self.page.layers.visible(&s.layers)) {
            walk(s, 0, &mut |s, state| {
                let b = s.bounds();
                let c = [(b.0, b.1), (b.2, b.1), (b.2, b.3), (b.0, b.3)].map(|p| {
                    let q = v.to_screen(center, (p.0 as f32, p.1 as f32));
                    pos2(q.0, q.1)
                });
                let r = Rect::from_points(&c);
                // Too small to tell which shape it belongs to.
                if r.width().max(r.height()) >= 22.0 {
                    out.push((Rect::from_center_size(r.right_top(), vec2(16.0, 16.0)), state, self.has_own_changes(s)));
                }
            });
        }
        out
    }

    /// A row dropped onto the drawing.
    pub(crate) fn row_drop_input(&mut self, resp: &egui::Response) {
        // Asking for the release takes what is dragged away, whatever it is: look at the kind first.
        if !egui::DragAndDrop::has_payload_of_type::<RowDrop>(&resp.ctx) {
            return;
        }
        let Some(d) = resp.dnd_release_payload::<RowDrop>() else { return };
        let Some(c) = self.canvas.cursor else { return };
        match self.shape_at((f64::from(c.0), f64::from(c.1))) {
            Some(id) => self.link_picked(id, &d.source, &d.key),
            None => self.shape_from_row(&d.source, &d.key, (f64::from(c.0), f64::from(c.1))),
        }
    }

    fn link_picked(&mut self, id: u64, source: &str, key: &str) {
        if self.link_shape(self.current, id, source, key) {
            self.sel = vec![id];
            self.set_status(self.t("db.linked_one").replace("{}", key));
            self.db.note = None;
        }
    }

    // ---- Background ---------------------------------------------------------------------

    fn conn_of(&self, t: &Task) -> Option<Conn> {
        let name = match t {
            Task::Test { conn, .. } => return Some((**conn).clone()),
            Task::Read { source, .. } | Task::Check { source } | Task::Write { source, .. } => self.source(source)?.conn.clone(),
            Task::Tables { conn } | Task::Probe { conn, .. } | Task::Add { conn, .. } => conn.clone(),
        };
        self.db.conns.iter().find(|c| c.name == name).cloned()
    }

    pub(crate) fn db_busy(&self) -> bool {
        self.db.job.is_some() || !self.db.queue.is_empty()
    }

    pub(crate) fn start(&mut self, t: Task) {
        self.db.queue.push_back(t);
    }

    fn next_task(&mut self, ctx: Option<&egui::Context>) {
        if self.db.job.is_some() || self.db.ask.is_some() {
            return;
        }
        let Some(task) = self.db.queue.pop_front() else { return };
        let Some(conn) = self.conn_of(&task) else {
            if let Task::Read { source, .. } | Task::Check { source } | Task::Write { source, .. } = &task {
                self.db.missing = self.source(source).map(|s| s.conn.clone());
            }
            return;
        };
        let given = match &task {
            Task::Test { password: Some(p), .. } => Some(p.clone()),
            _ => self.db.given.get(&conn.name).cloned(),
        };
        // Reading a source is reading its query.
        let work = match &task {
            Task::Read { source, .. } | Task::Check { source } => match self.source(source) {
                Some(s) => Task::Probe { conn: conn.name.clone(), query: query_of(s) },
                None => return,
            },
            t => t.clone(),
        };
        let (tx, rx) = channel();
        let ctx = ctx.cloned();
        std::thread::spawn(move || {
            let result = run_task(&work, &conn, given);
            let _ = tx.send(Out { task, result });
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.db.job = Some(rx);
    }

    pub(crate) fn fail_text(&self, f: &Fail) -> String {
        match f {
            Fail::Password => self.t("db.fail_password"),
            Fail::NoFile => self.t("db.fail_nofile"),
            Fail::FileExists => self.t("db.fail_exists"),
            Fail::NotReading => self.t("db.fail_reading"),
            Fail::NotWritable => self.t("db.fail_view"),
            Fail::NoUndo => self.t("db.fail_undo"),
            Fail::Changed(k) => self.t("db.fail_changed").replace("{}", k),
            Fail::Row(k) => self.t("db.fail_row").replace("{}", k),
            Fail::Refused(k, c, e) => format!("{} {e}", self.t("db.fail_refused").replacen("{}", k, 1).replacen("{}", c, 1)),
            Fail::Other(e) => format!("{}: {e}", self.t("db.fail")),
        }
    }

    /// How many rows without a shape came since the table was read last.
    pub(crate) fn new_rows(&self, src: &Source, now: &Rows) -> usize {
        let Some(kc) = now.column(&src.key) else { return 0 };
        let shown: HashSet<String> =
            self.rows_shown().into_iter().filter(|(_, _, l)| l.source == src.id && l.state != State::Off).map(|(_, _, l)| l.key).collect();
        let free = (0..now.rows.len()).filter_map(|r| key_at(now, kc, r)).filter(|k| !shown.contains(*k));
        match self.db.rows.get(&src.id).and_then(|old| old.column(&src.key).map(|c| (old, c))) {
            Some((old, c)) => {
                let had: HashSet<&str> = (0..old.rows.len()).filter_map(|r| key_at(old, c, r)).collect();
                free.filter(|k| !had.contains(k)).count()
            }
            // Not read since the drawing was opened: by the number of rows.
            None if src.rows > 0 => free.count().min(now.rows.len().saturating_sub(src.rows)),
            None => 0,
        }
    }

    fn take_result(&mut self) {
        let Some(r) = self.db.job.as_ref().map(|j| j.try_recv()) else { return };
        let out = match r {
            Ok(o) => o,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.db.job = None;
                return;
            }
        };
        self.db.job = None;
        if out.result.as_ref().is_err_and(|e| *e == Fail::Password)
            && !matches!(out.task, Task::Test { .. })
            && let Some(c) = self.conn_of(&out.task)
        {
            let again = self.db.given.remove(&c.name).is_some() || !c.sealed.is_empty();
            self.db.ask = Some(Ask { conn: c.name, password: String::new(), keep: true, again, task: out.task });
            return;
        }
        let failed = out.result.as_ref().err().map(|e| self.fail_text(e));
        match (out.task, out.result) {
            (Task::Read { source, apply }, Ok(Got::Rows(rows))) => {
                let Some(src) = self.source(&source).cloned() else { return };
                self.db.missing = None;
                if rows.column(&src.key).is_none() {
                    self.db.note = Some((self.t("db.no_key").replace("{}", &src.key), RED));
                    self.db.rows.insert(source, rows);
                    return;
                }
                let gone: Vec<String> = src.fields.iter().filter(|m| rows.column(&m.column).is_none()).map(|m| m.column.clone()).collect();
                let cut = rows.cut;
                let new = self.new_rows(&src, &rows);
                if let Some(s) = self.sources.iter_mut().find(|s| s.id == source) {
                    s.rows = rows.rows.len();
                }
                self.db.rows.insert(source.clone(), rows);
                let mut text = String::new();
                let mut color = GREEN;
                if apply {
                    let (n, lost) = self.apply_source(&source);
                    text = self.t("db.refreshed").replace("{}", &n.to_string());
                    if lost > 0 {
                        text = format!("{text} {}", self.t("db.lost_n").replace("{}", &lost.to_string()));
                        color = ORANGE;
                    }
                }
                let own = self.own_changes(&source);
                if own > 0 {
                    text = format!("{text} {}", self.t("db.own_n").replace("{}", &own.to_string()));
                }
                if new > 0 {
                    text = format!("{text} {}", self.t("db.new_rows").replace("{}", &new.to_string()));
                }
                if !gone.is_empty() {
                    text = format!("{text} {}", self.t("db.no_columns").replace("{}", &gone.join(", ")));
                    color = ORANGE;
                }
                if cut {
                    text = format!("{text} {}", self.t("db.cut").replace("{}", &data::MAX_ROWS.to_string()));
                    color = ORANGE;
                }
                let text = text.trim().to_string();
                if apply {
                    self.set_status(text.clone());
                }
                self.db.note = (!text.is_empty()).then_some((text, color));
            }
            (Task::Check { source }, Ok(Got::Rows(rows))) => {
                let error = self.db.write.take().and_then(|d| d.error);
                self.rows_checked(&source, rows, error);
            }
            (Task::Write { source, changes, sent }, r) => match r {
                Ok(Got::Written(after)) => self.written(&source, &changes, sent, after),
                Err(e) => self.not_written(&source, &e),
                _ => {}
            },
            (Task::Tables { conn }, r) => {
                if let Some(d) = self.db.source.as_mut().filter(|d| d.src.conn == conn) {
                    match r {
                        Ok(Got::Tables(t)) => {
                            // A file has one table: take it.
                            let only = if let [t] = t.as_slice() { Some(t.clone()) } else { None };
                            d.tables = Some(t);
                            d.error = None;
                            if let Some(t) = only
                                && d.src.table.is_empty()
                                && !d.use_sql
                            {
                                d.src.schema = t.schema;
                                d.src.table = t.name;
                                self.probe();
                            }
                        }
                        _ => {
                            d.tables = Some(Vec::new());
                            d.error = failed;
                        }
                    }
                }
            }
            (Task::Probe { conn, .. }, r) => {
                if let Some(d) = self.db.source.as_mut().filter(|d| d.src.conn == conn) {
                    match r {
                        Ok(Got::Rows(rows)) => {
                            d.error = None;
                            d.set_probe(rows);
                        }
                        _ => d.error = failed,
                    }
                }
            }
            (Task::Test { .. }, r) => {
                if let Some(d) = &mut self.db.conn {
                    d.result = Some(match r {
                        Ok(Got::Text(t)) => Ok(t),
                        _ => Err(failed.unwrap_or_default()),
                    });
                }
            }
            (Task::Add { then, .. }, r) => match r {
                Ok(Got::Added(n)) => {
                    self.db.make = None;
                    let id = then.source.id.clone();
                    if self.source(&id).is_none() {
                        self.sources.push(then.source.clone());
                    }
                    let mut links = Vec::new();
                    for (i, p) in self.pages.iter().enumerate() {
                        let shapes = if i == self.current { &self.shapes } else { &p.shapes };
                        links.extend(then.links.iter().filter(|(s, _)| find(shapes, *s).is_some()).map(|(s, k)| (i, *s, k.clone())));
                    }
                    self.db.rows.remove(&id);
                    self.set_links(&id, &links);
                    self.db.at.clone_from(&id);
                    self.db.open = true;
                    self.set_status(self.t("db.added").replace("{}", &n.to_string()));
                    self.start(Task::Read { source: id, apply: true });
                }
                _ => {
                    if let Some(d) = &mut self.db.make {
                        d.error = failed;
                    }
                }
            },
            (_, _) => {
                if let Some(e) = failed {
                    self.set_status(e.clone());
                    self.db.note = Some((e, RED));
                }
            }
        }
    }

    /// Refresh every table of the drawing.
    pub(crate) fn refresh_sources(&mut self) {
        let ids: Vec<String> = self.sources.iter().map(|s| s.id.clone()).collect();
        for source in ids {
            self.start(Task::Read { source, apply: true });
        }
    }

    // ---- Connections --------------------------------------------------------------------

    fn conn_file(&self) -> Option<std::path::PathBuf> {
        self.files.data_dir.as_ref().map(|d| d.join(CONN_FILE))
    }

    pub(crate) fn load_conns(&mut self) {
        if let Some(c) = self.conn_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()) {
            self.db.conns = c;
        }
    }

    fn save_conns(&mut self) {
        let Some(f) = self.conn_file() else { return };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = f.with_extension("tmp");
        let r = serde_json::to_vec_pretty(&self.db.conns)
            .map_err(|e| e.to_string())
            .and_then(|b| std::fs::write(&tmp, b).and_then(|()| std::fs::rename(&tmp, &f)).map_err(|e| e.to_string()));
        if let Err(e) = r {
            self.set_status(format!("{}: {e}", self.t("db.not_saved")));
        }
    }

    /// Keep a password for a connection, encrypted (in the background: the key store may ask).
    fn keep_password(&mut self, conn: &str, password: &str, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (p, ctx) = (password.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(vault::seal(&p));
            ctx.request_repaint();
        });
        self.db.sealing.push((conn.to_string(), rx));
    }

    fn take_sealed(&mut self) {
        let mut done = Vec::new();
        self.db.sealing.retain(|(n, rx)| match rx.try_recv() {
            Ok(r) => {
                done.push((n.clone(), r));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        for (n, r) in done {
            match r {
                Ok(s) => {
                    // Another window may have changed the list.
                    self.load_conns();
                    if let Some(c) = self.db.conns.iter_mut().find(|c| c.name == n) {
                        c.sealed = s;
                        self.save_conns();
                    }
                }
                Err(_) => self.set_status(self.t("db.no_vault")),
            }
        }
    }

    fn open_conns(&mut self, want: Option<&str>) {
        self.load_conns();
        let mut d = ConnDlg {
            list: self.db.conns.iter().map(|c| (c.clone(), String::new(), !c.sealed.is_empty() || c.user.is_empty())).collect(),
            ..Default::default()
        };
        if let Some(n) = want {
            match d.list.iter().position(|(c, _, _)| c.name == n) {
                Some(k) => d.at = k,
                None => {
                    d.at = d.list.len();
                    d.list.push((Conn { name: n.into(), kind: Kind::File, ..Default::default() }, String::new(), true));
                }
            }
        } else if d.list.is_empty() {
            d.list.push((Conn { name: self.t("db.conn_new"), kind: Kind::File, ..Default::default() }, String::new(), true));
        }
        self.db.conn = Some(d);
    }

    // ---- Windows ------------------------------------------------------------------------

    pub(crate) fn open_db(&mut self) {
        self.db.open = true;
        self.db.note = None;
        if self.source(&self.db.at).is_none() {
            self.db.at = self.sources.first().map(|s| s.id.clone()).unwrap_or_default();
        }
    }

    /// Once a frame: results, links of copies, the windows.
    pub(crate) fn db_frame(&mut self, ctx: &egui::Context) {
        self.take_result();
        self.take_sealed();
        self.next_task(Some(ctx));
        let now = ctx.input(|i| i.time);
        if now - self.db.tidied > 0.4 && !self.editing_master() {
            self.db.tidied = now;
            self.tidy_rows();
        }
        self.row_label(ctx);
        self.db_window(ctx);
        self.source_window(ctx);
        self.make_window(ctx);
        self.place_window(ctx);
        self.write_window(ctx);
        self.log_window(ctx);
        self.conn_window(ctx);
        self.ask_window(ctx);
        self.greet_window(ctx);
    }

    /// Copies do not keep the row of the original.
    pub(crate) fn tidy_rows(&mut self) {
        let sources = std::mem::take(&mut self.sources);
        let cur = self.current;
        let mut pages: Vec<&mut Vec<Shape>> = vec![&mut self.shapes];
        pages.extend(self.pages.iter_mut().enumerate().filter(|(i, _)| *i != cur).map(|(_, p)| &mut p.shapes));
        link::tidy(&mut pages, &sources);
        self.sources = sources;
    }

    /// The key next to the pointer while a row is dragged.
    fn row_label(&self, ctx: &egui::Context) {
        let Some(p) = egui::DragAndDrop::payload::<RowDrop>(ctx) else { return };
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else { return };
        egui::Area::new(egui::Id::new("sp_row_drag")).order(egui::Order::Tooltip).fixed_pos(at + vec2(14.0, 10.0)).interactable(false).show(
            ctx,
            |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| ui.add(egui::Label::new(RichText::new(&p.key).small()).extend()));
            },
        );
    }

    fn greet_window(&mut self, ctx: &egui::Context) {
        if !self.db.greet || self.files.ask.is_some() || self.files.error.is_some() {
            return;
        }
        let names: Vec<String> = self.sources.iter().filter(|s| s.on_open).map(|s| s.name.clone()).collect();
        if names.is_empty() || self.viewing() {
            self.db.greet = false;
            return;
        }
        let lang = self.lang;
        let mut go = None;
        egui::Window::new(tr(lang, "db.title"))
            .id(egui::Id::new("sp_db_greet"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.label(tr(lang, "db.greet").replace("{}", &names.join(", ")));
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "db.refresh")).clicked() {
                        go = Some(true);
                    }
                    if ui.button(tr(lang, "db.not_now")).clicked() {
                        go = Some(false);
                    }
                });
            });
        if let Some(yes) = go {
            self.db.greet = false;
            if yes {
                let ids: Vec<String> = self.sources.iter().filter(|s| s.on_open).map(|s| s.id.clone()).collect();
                for source in ids {
                    self.start(Task::Read { source, apply: true });
                }
            }
        }
    }

    fn ask_window(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.db.ask.take() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new(tr(lang, "db.password"))
            .id(egui::Id::new("sp_db_pw"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.label(tr(lang, "db.ask_password").replace("{}", &a.conn));
                if a.again {
                    ui.label(RichText::new(tr(lang, "db.wrong_password")).color(RED));
                }
                let r = ui.add(egui::TextEdit::singleline(&mut a.password).password(true).desired_width(240.0));
                ok = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.checkbox(&mut a.keep, tr(lang, "db.keep_password"));
                ui.horizontal(|ui| {
                    ok |= ui.button(tr(lang, "dlg.ok")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
        if ok {
            self.db.given.insert(a.conn.clone(), a.password.clone());
            if a.keep {
                self.keep_password(&a.conn, &a.password, ctx);
            }
            self.db.queue.push_front(a.task);
        } else if !cancel {
            self.db.ask = Some(a);
        } else {
            // Without a password the rest for this drawing would only ask again.
            self.db.queue.clear();
            if let Some(d) = &mut self.db.source {
                d.tables.get_or_insert_default();
            }
        }
    }

    fn db_window(&mut self, ctx: &egui::Context) {
        if !self.db.open {
            return;
        }
        let lang = self.lang;
        let mut open = true;
        egui::Window::new(tr(lang, "db.title"))
            .id(egui::Id::new("sp_db"))
            .collapsible(true)
            .resizable(true)
            .default_size(vec2(640.0, 380.0))
            .open(&mut open)
            .show(ctx, |ui| {
                if self.sources.is_empty() {
                    ui.label(tr(lang, "db.intro"));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "db.link_table")).clicked() {
                            self.new_source();
                        }
                        if ui.button(tr(lang, "db.make_list")).clicked() {
                            self.new_list(None);
                        }
                        if ui.button(tr(lang, "db.conns")).clicked() {
                            self.open_conns(None);
                        }
                    });
                    return;
                }
                self.db_head(ui);
                ui.separator();
                self.db_rows(ui);
            });
        self.db.open = open;
    }

    fn db_head(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        if self.source(&self.db.at).is_none() {
            self.db.at = self.sources.first().map(|s| s.id.clone()).unwrap_or_default();
        }
        let id = self.db.at.clone();
        let Some(src) = self.source(&id).cloned() else { return };
        let busy = self.db.job.is_some();
        ui.horizontal_wrapped(|ui| {
            let was = self.db.at.clone();
            egui::ComboBox::from_id_salt("sp_db_src").width(115.0).selected_text(&src.name).show_ui(ui, |ui| {
                for s in &self.sources {
                    ui.selectable_value(&mut self.db.at, s.id.clone(), &s.name);
                }
            });
            if self.db.at != was {
                self.db.marked.clear();
                self.db.picked = None;
            }
            if ui.add_enabled(!busy, egui::Button::new(RichText::new(tr(lang, "db.refresh")).strong())).clicked() {
                self.start(Task::Read { source: id.clone(), apply: true });
            }
            let own = src.key.eq_ignore_ascii_case(OWN_KEY);
            let r = ui.add_enabled(!busy && !own && self.db.rows.contains_key(&id), egui::Button::new(tr(lang, "db.auto")));
            if r.on_hover_text(tr(lang, "db.auto_tip").replace("{}", &src.key)).on_disabled_hover_text(tr(lang, "db.auto_off")).clicked() {
                let (n, double) = self.link_by_field(&id);
                let mut t = self.t("db.linked_n").replace("{}", &n.to_string());
                if double > 0 {
                    t = format!("{t} {}", self.t("db.double").replace("{}", &double.to_string()));
                }
                self.db.note = Some((t, if double > 0 { ORANGE } else { GREEN }));
            }
            let r = ui.add_enabled(!busy && self.db.rows.contains_key(&id), egui::Button::new(tr(lang, "db.place")));
            if r.on_hover_text(tr(lang, "db.place_tip")).on_disabled_hover_text(tr(lang, "db.not_read")).clicked() {
                self.open_place(&id);
            }
            ui.menu_button(tr(lang, "db.more"), |ui| {
                if ui.button(tr(lang, "db.edit")).clicked() {
                    self.edit_source(&src);
                    ui.close();
                }
                let file = self.db.conns.iter().any(|c| c.name == src.conn && c.kind == Kind::File);
                if ui
                    .add_enabled(src.sql.is_empty() && !file, egui::Button::new(tr(lang, "db.add_missing")))
                    .on_disabled_hover_text(tr(lang, "db.add_missing_off"))
                    .clicked()
                {
                    self.new_list(Some(&src));
                    ui.close();
                }
                if ui.button(tr(lang, "db.remove")).on_hover_text(tr(lang, "db.remove_tip")).clicked() {
                    self.sources.retain(|s| s.id != id);
                    self.db.rows.remove(&id);
                    self.seen.remove(&id);
                    self.tidy_rows();
                    ui.close();
                }
                ui.separator();
                if ui.button(tr(lang, "db.link_table")).clicked() {
                    self.new_source();
                    ui.close();
                }
                if ui.button(tr(lang, "db.make_list")).clicked() {
                    self.new_list(None);
                    ui.close();
                }
                ui.separator();
                if ui.button(tr(lang, "db.conns")).clicked() {
                    self.open_conns(None);
                    ui.close();
                }
            });
            if busy {
                ui.spinner();
            }
        });
        self.write_line(ui, &src);
        if let Some(n) = self.db.missing.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr(lang, "db.conn_missing").replace("{}", &n)).color(ORANGE));
                if ui.button(tr(lang, "db.set_up")).clicked() {
                    self.db.missing = None;
                    self.open_conns(Some(&n));
                }
            });
        } else if let Some((t, c)) = &self.db.note {
            ui.label(RichText::new(t.as_str()).color(*c));
        }
        // Shapes whose row is gone: one click each shows them.
        let lost: Vec<(usize, u64, String)> =
            self.rows_shown().into_iter().filter(|(_, _, l)| l.source == id && l.state == State::Lost).map(|(p, s, l)| (p, s, l.key)).collect();
        if !lost.is_empty() {
            egui::CollapsingHeader::new(RichText::new(tr(lang, "db.lost_list").replace("{}", &lost.len().to_string())).color(ORANGE))
                .id_salt("sp_db_lost")
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("sp_db_lost_s").max_height(90.0).show(ui, |ui| {
                        for (p, s, k) in &lost {
                            let shapes = if *p == self.current { &self.shapes } else { self.pages.get(*p).map_or(&self.shapes, |x| &x.shapes) };
                            let name = find(shapes, *s).map(|s| self.shape_name(s)).unwrap_or_default();
                            let page = self.pages.get(*p).map(|x| x.name.clone()).unwrap_or_default();
                            if ui.link(format!("{name} · {page} · {k}")).clicked() {
                                self.show_hit(&Hit { at: Where::Shape(*p, *s, Vec::new()), a: 0, b: 0 });
                            }
                        }
                    });
                });
        }
    }

    fn db_rows(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let id = self.db.at.clone();
        let Some(src) = self.source(&id).cloned() else { return };
        let Some(rows) = self.db.rows.get(&id).cloned() else {
            ui.label(RichText::new(tr(lang, "db.not_read")).weak());
            return;
        };
        let Some(kc) = rows.column(&src.key) else { return };
        let held: HashMap<String, (usize, u64)> =
            self.rows_shown().into_iter().filter(|(_, _, l)| l.source == id && l.state != State::Off).map(|(p, s, l)| (l.key, (p, s))).collect();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.db.filter).desired_width(170.0).hint_text(tr(lang, "db.filter")));
            ui.checkbox(&mut self.db.only_free, tr(lang, "db.only_free"));
            let one = if let [s] = self.sel.as_slice() { Some(*s) } else { None };
            let free = self.db.picked.clone().filter(|k| !held.contains_key(k));
            let r = ui.add_enabled(one.is_some() && free.is_some(), egui::Button::new(tr(lang, "db.link_sel")));
            if r.on_disabled_hover_text(tr(lang, "db.link_sel_off")).clicked()
                && let (Some(s), Some(k)) = (one, free)
            {
                self.link_picked(s, &id, &k);
            }
        });
        let want = self.db.filter.trim().to_lowercase();
        let shown: Vec<usize> = (0..rows.rows.len())
            .filter(|r| {
                let k = key_at(&rows, kc, *r).unwrap_or("");
                (!self.db.only_free || !held.contains_key(k)) && row_has(&rows, *r, &want)
            })
            .collect();
        ui.label(
            RichText::new(tr(lang, "db.drag_hint").replacen("{}", &shown.len().to_string(), 1).replacen("{}", &held.len().to_string(), 1))
                .small()
                .weak(),
        );
        // The key first, then the other columns in their order.
        let order: Vec<usize> = std::iter::once(kc).chain((0..rows.columns.len()).filter(|c| *c != kc)).collect();
        let width = 24.0 + COL * order.len() as f32;
        let cell = |ui: &Ui, r: Rect, k: usize, text: &str, strong: bool| {
            let x = r.left() + 24.0 + COL * k as f32;
            let c = Rect::from_min_size(pos2(x, r.top()), vec2(COL - 8.0, r.height())).intersect(ui.clip_rect());
            let color = if strong { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
            ui.painter().with_clip_rect(c).text(pos2(x, r.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), color);
        };
        egui::ScrollArea::horizontal().id_salt("sp_db_h").show(ui, |ui| {
            ui.set_min_width(width);
            let (r, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
            ui.painter().rect_filled(r, 0.0, ui.visuals().faint_bg_color);
            for (k, c) in order.iter().enumerate() {
                cell(ui, r, k, rows.columns.get(*c).map_or("", |c| c.name.as_str()), true);
            }
            let mut show = None;
            egui::ScrollArea::vertical().id_salt("sp_db_v").auto_shrink([false, false]).show_rows(ui, ROW, shown.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for r in shown.get(range).unwrap_or(&[]) {
                    let key = key_at(&rows, kc, *r).map(String::from);
                    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
                    let resp = ui.interact(rect, ui.id().with(("sp_db_row", r)), Sense::click_and_drag());
                    let holder = key.as_ref().and_then(|k| held.get(k)).copied();
                    if key.as_ref().is_some_and(|k| self.db.marked.contains(k)) {
                        ui.painter().rect_filled(rect, 3.0, ui.visuals().selection.bg_fill.gamma_multiply(0.5));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    }
                    if holder.is_some() {
                        crate::icons::paint(
                            ui.painter(),
                            "link-2",
                            Rect::from_center_size(pos2(rect.left() + 11.0, rect.center().y), vec2(14.0, 14.0)),
                            crate::widgets::accent(),
                        );
                    }
                    for (k, c) in order.iter().enumerate() {
                        cell(ui, rect, k, rows.rows.get(*r).and_then(|x| x.get(*c)).and_then(Option::as_deref).unwrap_or(""), false);
                    }
                    if resp.clicked() {
                        let m = ui.input(|i| i.modifiers);
                        if m.command {
                            if let Some(k) = &key
                                && !self.db.marked.remove(k)
                            {
                                self.db.marked.insert(k.clone());
                            }
                        } else if m.shift && self.db.picked.is_some() {
                            // From the row clicked last to this one, as shown.
                            let at = |k: &Option<String>| shown.iter().position(|x| key_at(&rows, kc, *x) == k.as_deref());
                            if let (Some(a), Some(b)) = (at(&self.db.picked), at(&key)) {
                                let span = shown.get(a.min(b)..=a.max(b)).unwrap_or(&[]);
                                self.db.marked = span.iter().filter_map(|x| key_at(&rows, kc, *x)).map(String::from).collect();
                            }
                        } else {
                            self.db.marked = key.iter().cloned().collect();
                            show = holder;
                        }
                        if !m.shift {
                            self.db.picked.clone_from(&key);
                        }
                    }
                    if let Some(k) = key.filter(|_| holder.is_none()) {
                        resp.dnd_set_drag_payload(RowDrop { source: id.clone(), key: k });
                    }
                }
            });
            if let Some((p, s)) = show {
                self.show_hit(&Hit { at: Where::Shape(p, s, Vec::new()), a: 0, b: 0 });
            }
        });
    }

    fn conn_choice(&mut self, ui: &mut Ui, now: &mut String, salt: &str) -> bool {
        let lang = self.lang;
        let before = now.clone();
        egui::ComboBox::from_id_salt(salt).width(220.0).selected_text(if now.is_empty() { tr(lang, "db.choose") } else { now.as_str() }).show_ui(
            ui,
            |ui| {
                for c in &self.db.conns {
                    ui.selectable_value(now, c.name.clone(), &c.name);
                }
            },
        );
        if ui.button(tr(lang, "db.conns")).clicked() {
            self.open_conns(None);
        }
        *now != before
    }

    // ---- Setting up a source ------------------------------------------------------------

    fn new_source(&mut self) {
        self.load_conns();
        let Some(id) = crate::secure::uuid() else { return };
        self.db.source = Some(SourceDlg { src: Source { id, on_open: true, ..Default::default() }, is_new: true, ..Default::default() });
        if self.db.conns.is_empty() {
            self.open_conns(None);
        }
    }

    fn edit_source(&mut self, s: &Source) {
        self.load_conns();
        self.db.source = Some(SourceDlg {
            src: s.clone(),
            use_sql: !s.sql.is_empty(),
            take: s.fields.iter().map(|m| (m.column.clone(), true, m.label.clone())).collect(),
            ..Default::default()
        });
        self.start(Task::Tables { conn: s.conn.clone() });
        self.probe();
    }

    /// Read the columns of the table or query in the dialog.
    fn probe(&mut self) {
        if let Some(d) = &self.db.source {
            let q = if d.use_sql {
                Query::Sql(d.src.sql.clone())
            } else {
                Query::Table(TableRef { schema: d.src.schema.clone(), name: d.src.table.clone(), view: false })
            };
            let conn = d.src.conn.clone();
            self.start(Task::Probe { conn, query: q });
        }
    }

    fn source_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.db.source.take() else { return };
        let lang = self.lang;
        let (mut open, mut ok, mut cancel, mut tables, mut probe) = (true, false, false, false, false);
        let busy = self.db.job.is_some();
        egui::Window::new(tr(lang, "db.source_title")).id(egui::Id::new("sp_db_source")).collapsible(false).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.set_width(520.0);
                egui::Grid::new("sp_db_source_g").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(tr(lang, "db.conn"));
                    ui.horizontal(|ui| {
                        if self.conn_choice(ui, &mut d.src.conn, "sp_db_source_c") {
                            d.tables = None;
                            d.probe = None;
                            d.src.table.clear();
                            d.src.schema.clear();
                            tables = true;
                        }
                    });
                    ui.end_row();
                    let file = self.db.conns.iter().any(|c| c.name == d.src.conn && c.kind == Kind::File);
                    ui.label(tr(lang, "db.table"));
                    ui.vertical(|ui| {
                        if file {
                            d.use_sql = false;
                            ui.label(tr(lang, "db.first_sheet"));
                        } else {
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut d.use_sql, false, tr(lang, "db.a_table"));
                                ui.radio_value(&mut d.use_sql, true, tr(lang, "db.a_query"));
                            });
                            if d.use_sql {
                                ui.add(
                                    egui::TextEdit::multiline(&mut d.src.sql)
                                        .code_editor()
                                        .desired_rows(4)
                                        .desired_width(380.0)
                                        .hint_text("SELECT …"),
                                );
                                if ui
                                    .add_enabled(
                                        !busy && !d.src.sql.trim().is_empty() && !d.src.conn.is_empty(),
                                        egui::Button::new(tr(lang, "db.run")),
                                    )
                                    .clicked()
                                {
                                    probe = true;
                                }
                            } else {
                                let full = |t: &str, s: &str| if t.is_empty() || t == "public" { s.to_string() } else { format!("{t}.{s}") };
                                egui::ComboBox::from_id_salt("sp_db_table")
                                    .width(300.0)
                                    .selected_text(if d.src.table.is_empty() {
                                        tr(lang, "db.choose").to_string()
                                    } else {
                                        full(&d.src.schema, &d.src.table)
                                    })
                                    .show_ui(ui, |ui| {
                                        for t in d.tables.iter().flatten() {
                                            let name = if t.view {
                                                format!("{} ({})", full(&t.schema, &t.name), tr(lang, "db.view"))
                                            } else {
                                                full(&t.schema, &t.name)
                                            };
                                            if ui.selectable_label(t.name == d.src.table && t.schema == d.src.schema, name).clicked() {
                                                d.src.schema.clone_from(&t.schema);
                                                d.src.table.clone_from(&t.name);
                                                probe = true;
                                            }
                                        }
                                    });
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(tr(lang, "db.name"));
                    ui.add(egui::TextEdit::singleline(&mut d.src.name).desired_width(300.0));
                    ui.end_row();
                    if let Some(p) = d.probe.clone() {
                        ui.label(tr(lang, "db.key"));
                        ui.vertical(|ui| {
                            egui::ComboBox::from_id_salt("sp_db_key")
                                .width(220.0)
                                .selected_text(if d.src.key.is_empty() { tr(lang, "db.choose") } else { d.src.key.as_str() })
                                .show_ui(ui, |ui| {
                                    for c in &p.columns {
                                        ui.selectable_value(&mut d.src.key, c.name.clone(), &c.name);
                                    }
                                });
                            ui.label(RichText::new(tr(lang, "db.key_hint")).small().weak());
                            if d.key_trouble() {
                                ui.label(RichText::new(tr(lang, "db.key_double")).color(ORANGE));
                            }
                        });
                        ui.end_row();
                        ui.label(tr(lang, "db.columns"));
                        ui.vertical(|ui| {
                            egui::ScrollArea::vertical().id_salt("sp_db_cols").max_height(190.0).show(ui, |ui| {
                                egui::Grid::new("sp_db_cols_g").num_columns(2).show(ui, |ui| {
                                    for (c, on, label) in &mut d.take {
                                        ui.checkbox(on, c.as_str());
                                        ui.add_enabled(*on, egui::TextEdit::singleline(label).desired_width(190.0));
                                        ui.end_row();
                                    }
                                });
                            });
                            ui.label(RichText::new(tr(lang, "db.columns_hint")).small().weak());
                        });
                        ui.end_row();
                    }
                });
                ui.checkbox(&mut d.src.on_open, tr(lang, "db.on_open"));
                let file = self.db.conns.iter().any(|c| c.name == d.src.conn && c.kind == Kind::File);
                let view = d.tables.iter().flatten().any(|t| t.view && t.name == d.src.table && t.schema == d.src.schema);
                let can = !file && !d.use_sql && !view;
                d.src.write &= can;
                ui.add_enabled(can, egui::Checkbox::new(&mut d.src.write, tr(lang, "db.write_allow")))
                    .on_hover_text(tr(lang, "db.write_allow_tip"))
                    .on_disabled_hover_text(tr(lang, "db.write_allow_off"));
                let own = if d.src.write { 0 } else { self.own_changes(&d.src.id) };
                if own > 0 {
                    ui.label(RichText::new(tr(lang, "db.write_lost").replace("{}", &own.to_string())).color(ORANGE));
                }
                if let Some(e) = &d.error {
                    ui.label(RichText::new(e.as_str()).color(RED));
                }
                ui.separator();
                ui.horizontal(|ui| {
                    let ready = d.probe.is_some() && !d.src.key.is_empty() && !d.src.name.trim().is_empty() && d.take.iter().any(|t| t.1);
                    ok = ui.add_enabled(ready, egui::Button::new(tr(lang, "dlg.ok"))).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                    if busy {
                        ui.spinner();
                    }
                });
            },
        );
        if ok {
            self.source_done(&d);
            return;
        }
        if cancel || !open {
            return;
        }
        let conn = d.src.conn.clone();
        self.db.source = Some(d);
        if tables {
            self.start(Task::Tables { conn });
        }
        if probe {
            self.probe();
        }
    }

    fn source_done(&mut self, d: &SourceDlg) {
        let mut s = d.src.clone();
        s.name = s.name.trim().to_string();
        if d.use_sql {
            s.table.clear();
            s.schema.clear();
        } else {
            s.sql.clear();
        }
        let mut fields: Vec<Map> = Vec::new();
        for (c, _, label) in d.take.iter().filter(|t| t.1) {
            // A field keeps its name when only the label changes.
            let mut m =
                d.src.fields.iter().find(|m| m.column == *c).cloned().unwrap_or_else(|| Map::of(if label.trim().is_empty() { c } else { label }));
            m.column.clone_from(c);
            m.label = if label.trim().is_empty() { c.clone() } else { label.trim().to_string() };
            let base = m.field.clone();
            let mut k = 2;
            while fields.iter().any(|x| x.field.eq_ignore_ascii_case(&m.field)) {
                m.field = format!("{base}_{k}");
                k += 1;
            }
            fields.push(m);
        }
        s.fields = fields;
        let id = s.id.clone();
        // Another table or key: what was known of the old one counts no more.
        if self.source(&id).is_some_and(|o| (&o.conn, &o.schema, &o.table, &o.key) != (&s.conn, &s.schema, &s.table, &s.key)) {
            self.seen.remove(&id);
        }
        match self.sources.iter_mut().find(|x| x.id == id) {
            Some(x) => *x = s,
            None => self.sources.push(s),
        }
        if let Some(p) = &d.probe {
            self.db.rows.insert(id.clone(), p.clone());
        }
        self.db.at = id.clone();
        self.db.open = true;
        self.db.note = None;
        self.apply_source(&id);
    }

    // ---- A list from the drawing --------------------------------------------------------

    fn new_list(&mut self, to: Option<&Source>) {
        self.load_conns();
        let census = self.census();
        let mut fields: Vec<(String, String, bool)> = Vec::new();
        for i in &census.items {
            for f in &i.data {
                if !f.name.starts_with('_') && !fields.iter().any(|(n, _, _)| *n == f.name) {
                    fields.push((f.name.clone(), if f.label.trim().is_empty() { f.name.clone() } else { f.label.trim().to_string() }, !f.invisible));
                }
            }
        }
        self.db.make = Some(MakeDlg {
            to: to.map(|s| s.id.clone()),
            conn: to.map(|s| s.conn.clone()).unwrap_or_default(),
            table: self.t("db.list_name"),
            scope: 0,
            master: String::new(),
            fields,
            extras: true,
            error: None,
        });
        if to.is_none() && self.db.conns.is_empty() {
            self.open_conns(None);
        }
    }

    /// What would be written: the rows, the shapes with their keys, the source; and shapes left
    /// out because they have no key.
    fn plan_list(&self, d: &MakeDlg) -> Option<(NewRows, After, usize)> {
        let census = self.census();
        let linked: HashSet<u64> = self.rows_shown().into_iter().filter(|(_, _, l)| l.state != State::Off).map(|(_, id, _)| id).collect();
        let items: Vec<_> = self
            .scoped_items(&census, d.scope)
            .into_iter()
            .filter(|i| !linked.contains(&i.id) && i.data.iter().any(|f| !f.name.starts_with('_')) && (d.master.is_empty() || i.master == d.master))
            .collect();
        let text = |i: &crate::dataui::Item, name: &str| {
            i.data.iter().find(|f| f.name == name).map(|f| (f.kind, normalize(f.kind, f.value.trim()))).filter(|(_, v)| !v.is_empty())
        };
        if let Some(id) = &d.to {
            let src = self.source(id)?;
            let own = src.key.eq_ignore_ascii_case(OWN_KEY);
            let known = self.db.rows.get(id);
            let kind = |c: &str| known.and_then(|r| r.column(c).and_then(|k| r.columns.get(k))).map_or(ColKind::Text, |c| c.kind);
            let maps: Vec<&Map> = src.fields.iter().filter(|m| m.column != src.key).collect();
            let key_field = src.fields.iter().find(|m| m.column == src.key).map(|m| m.field.clone());
            let mut columns = vec![Column { name: src.key.clone(), kind: ColKind::Text }];
            columns.extend(maps.iter().map(|m| Column { name: m.column.clone(), kind: kind(&m.column) }));
            let (mut rows, mut links, mut skipped) = (Vec::new(), Vec::new(), 0);
            for i in &items {
                let key = if own { crate::secure::uuid() } else { key_field.as_ref().and_then(|f| text(i, f)).map(|(_, v)| v) };
                let Some(key) = key else {
                    skipped += 1;
                    continue;
                };
                let mut r = vec![Some(key.clone())];
                r.extend(maps.iter().map(|m| text(i, &m.field).map(|(_, v)| v)));
                rows.push(r);
                links.push((i.id, key));
            }
            let new = NewRows { table: TableRef { schema: src.schema.clone(), name: src.table.clone(), view: false }, create: false, columns, rows };
            return Some((new, After { source: src.clone(), links }, skipped));
        }
        let mut columns = vec![Column { name: OWN_KEY.into(), kind: ColKind::Text }];
        let mut cells: Vec<Vec<Option<String>>> = Vec::new();
        if d.extras {
            for (id, f) in [("datax.col_name", 0), ("db.master", 1), ("datax.col_page", 2)] {
                columns.push(Column { name: column_name(&self.t(id), &columns), kind: ColKind::Text });
                cells.push(
                    items
                        .iter()
                        .map(|i| {
                            Some(if f == 0 {
                                i.name.clone()
                            } else if f == 1 {
                                i.master.clone()
                            } else {
                                i.page_name.clone()
                            })
                            .filter(|v| !v.is_empty())
                        })
                        .collect(),
                );
            }
        }
        let mut fields = Vec::new();
        for (name, label, _) in d.fields.iter().filter(|f| f.2) {
            let v: Vec<Option<(i32, String)>> = items.iter().map(|i| text(i, name)).collect();
            if v.iter().all(Option::is_none) && !items.iter().any(|i| i.data.iter().any(|f| f.name == *name)) {
                continue;
            }
            let kind = items.iter().find_map(|i| i.data.iter().find(|f| f.name == *name)).map_or(0, |f| f.kind);
            let values: Vec<String> = v.iter().flatten().map(|(_, v)| v.clone()).collect();
            let column = column_name(label, &columns);
            columns.push(Column { name: column.clone(), kind: column_kind(kind, &values) });
            cells.push(v.into_iter().map(|v| v.map(|(_, v)| v)).collect());
            fields.push(Map { column, field: name.clone(), label: label.clone() });
        }
        let (mut rows, mut links) = (Vec::new(), Vec::new());
        for (n, i) in items.iter().enumerate() {
            let key = crate::secure::uuid()?;
            let mut r = vec![Some(key.clone())];
            r.extend(cells.iter().map(|c| c.get(n).cloned().flatten()));
            rows.push(r);
            links.push((i.id, key));
        }
        let name = d.table.trim().to_string();
        let source = Source {
            id: crate::secure::uuid()?,
            name: name.clone(),
            conn: d.conn.clone(),
            table: name.clone(),
            key: OWN_KEY.into(),
            fields,
            on_open: true,
            ..Default::default()
        };
        Some((NewRows { table: TableRef { name, ..Default::default() }, create: true, columns, rows }, After { source, links }, 0))
    }

    fn make_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.db.make.take() else { return };
        let lang = self.lang;
        let (mut open, mut ok, mut cancel) = (true, false, false);
        let busy = self.db.job.is_some() || !self.db.queue.is_empty();
        let plan = self.plan_list(&d);
        let n = plan.as_ref().map_or(0, |p| p.0.rows.len());
        let to = d.to.as_ref().and_then(|t| self.source(t)).map(|s| s.name.clone());
        let title = if to.is_some() { "db.add_title" } else { "db.make_title" };
        egui::Window::new(tr(lang, title)).id(egui::Id::new("sp_db_make")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            ui.set_width(500.0);
            ui.label(tr(lang, if to.is_some() { "db.add_intro" } else { "db.make_intro" }).replace("{}", to.as_deref().unwrap_or("")));
            ui.add_space(6.0);
            egui::Grid::new("sp_db_make_g").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                if to.is_none() {
                    ui.label(tr(lang, "db.conn"));
                    ui.horizontal(|ui| self.conn_choice(ui, &mut d.conn, "sp_db_make_c"));
                    ui.end_row();
                    ui.label(tr(lang, "db.table_name"));
                    ui.add(egui::TextEdit::singleline(&mut d.table).desired_width(300.0));
                    ui.end_row();
                }
                ui.label("");
                ui.horizontal(|ui| Self::scope_choice(ui, lang, &mut d.scope, !self.sel.is_empty()));
                ui.end_row();
                ui.label(tr(lang, "datax.only_master"));
                egui::ComboBox::from_id_salt("sp_db_make_m")
                    .width(220.0)
                    .selected_text(if d.master.is_empty() { tr(lang, "datax.any") } else { d.master.as_str() })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.master, String::new(), tr(lang, "datax.any"));
                        for m in &self.doc_masters {
                            ui.selectable_value(&mut d.master, m.name.clone(), &m.name);
                        }
                    });
                ui.end_row();
                if to.is_none() {
                    ui.label(tr(lang, "db.columns"));
                    ui.vertical(|ui| {
                        egui::ScrollArea::vertical().id_salt("sp_db_make_f").max_height(170.0).show(ui, |ui| {
                            if d.fields.is_empty() {
                                ui.label(RichText::new(tr(lang, "db.no_fields")).weak());
                            }
                            for (_, label, on) in &mut d.fields {
                                ui.checkbox(on, label.as_str());
                            }
                        });
                        ui.checkbox(&mut d.extras, tr(lang, "db.extras"));
                    });
                    ui.end_row();
                }
            });
            ui.label(RichText::new(tr(lang, "db.make_n").replace("{}", &n.to_string())).strong());
            if let Some((_, _, s)) = plan.as_ref().filter(|p| p.2 > 0) {
                ui.label(RichText::new(tr(lang, "db.make_skipped").replace("{}", &s.to_string())).color(ORANGE));
            }
            ui.label(RichText::new(tr(lang, "db.make_hint")).small().weak());
            if let Some(e) = &d.error {
                ui.label(RichText::new(e.as_str()).color(RED));
            }
            ui.separator();
            ui.horizontal(|ui| {
                let ready = n > 0 && !busy && self.db.conns.iter().any(|c| c.name == d.conn) && (to.is_some() || !d.table.trim().is_empty());
                ok = ui.add_enabled(ready, egui::Button::new(tr(lang, if to.is_some() { "db.add_go" } else { "db.make_go" }))).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                if busy {
                    ui.spinner();
                }
            });
        });
        if ok && let Some((new, then, _)) = plan {
            d.error = None;
            self.start(Task::Add { conn: d.conn.clone(), new: Box::new(new), then: Box::new(then) });
        }
        if !cancel && open {
            self.db.make = Some(d);
        }
    }

    // ---- Connections of this computer ---------------------------------------------------

    fn conn_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.db.conn.take() else { return };
        let lang = self.lang;
        let (mut open, mut ok, mut cancel) = (true, false, false);
        let mut test = false;
        let mut pick: Option<(bool, bool)> = None;
        let busy = self.db.job.is_some();
        egui::Window::new(tr(lang, "db.conns_title")).id(egui::Id::new("sp_db_conns")).collapsible(false).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.set_width(600.0);
                ui.label(RichText::new(tr(lang, "db.conns_hint")).small().weak());
                // As high as the most fields need; the line between would take the whole screen.
                ui.allocate_ui_with_layout(vec2(600.0, 345.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(160.0);
                        egui::ScrollArea::vertical().id_salt("sp_db_conn_l").max_height(230.0).auto_shrink([false, true]).show(ui, |ui| {
                            for (k, (c, _, _)) in d.list.iter().enumerate() {
                                if ui.selectable_label(d.at == k, &c.name).clicked() {
                                    d.at = k;
                                    d.result = None;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button(tr(lang, "data.new_field")).clicked() {
                                let base = tr(lang, "db.conn_new").to_string();
                                let mut name = base.clone();
                                let mut k = 2;
                                while d.list.iter().any(|(c, _, _)| c.name == name) {
                                    name = format!("{base} {k}");
                                    k += 1;
                                }
                                d.at = d.list.len();
                                d.list.push((Conn { name, kind: Kind::File, ..Default::default() }, String::new(), true));
                                d.result = None;
                            }
                            if ui.add_enabled(d.at < d.list.len(), egui::Button::new(tr(lang, "data.remove")).small()).clicked()
                                && d.at < d.list.len()
                            {
                                d.list.remove(d.at);
                                d.at = d.at.min(d.list.len().saturating_sub(1));
                                d.result = None;
                            }
                        });
                    });
                    ui.separator();
                    let Some((c, pw, keep)) = d.list.get_mut(d.at) else { return };
                    let before = (c.clone(), pw.clone());
                    ui.vertical(|ui| {
                        egui::Grid::new("sp_db_conn_g").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            let line = |ui: &mut Ui, id: &str, v: &mut String, hint: &str| {
                                ui.label(tr(lang, id));
                                ui.add(egui::TextEdit::singleline(v).desired_width(270.0).hint_text(hint));
                                ui.end_row();
                            };
                            line(ui, "db.name", &mut c.name, "");
                            ui.label(tr(lang, "db.kind"));
                            egui::ComboBox::from_id_salt("sp_db_kind").width(220.0).selected_text(tr(lang, kind_id(c.kind))).show_ui(ui, |ui| {
                                for k in Kind::ALL {
                                    ui.selectable_value(&mut c.kind, k, tr(lang, kind_id(k)));
                                }
                            });
                            ui.end_row();
                            if c.kind.is_server() {
                                line(ui, "db.host", &mut c.host, "192.168.1.10");
                                ui.label(tr(lang, "db.port"));
                                let mut port = if c.port == 0 { String::new() } else { c.port.to_string() };
                                if ui.add(egui::TextEdit::singleline(&mut port).desired_width(70.0).hint_text(c.kind.port().to_string())).changed() {
                                    c.port = port.trim().parse().unwrap_or(0);
                                }
                                ui.end_row();
                                line(ui, "db.database", &mut c.database, "");
                                line(ui, "db.user", &mut c.user, "");
                                ui.label(tr(lang, "db.password"));
                                ui.vertical(|ui| {
                                    let hint = if c.sealed.is_empty() { "" } else { tr(lang, "db.password_kept") };
                                    ui.add(egui::TextEdit::singleline(pw).password(true).desired_width(270.0).hint_text(hint));
                                    ui.checkbox(keep, tr(lang, "db.keep_password"));
                                });
                                ui.end_row();
                                ui.label("");
                                ui.checkbox(&mut c.tls, tr(lang, "db.tls"));
                                ui.end_row();
                                if c.tls {
                                    line(ui, "db.ca", &mut c.ca, tr(lang, "db.ca_hint"));
                                }
                            } else {
                                ui.label(tr(lang, "db.file"));
                                ui.vertical(|ui| {
                                    ui.add(egui::TextEdit::singleline(&mut c.path).desired_width(300.0));
                                    ui.horizontal(|ui| {
                                        if ui.button(tr(lang, "db.file_open")).clicked() {
                                            pick = Some((false, c.kind == Kind::File));
                                        }
                                        if ui.button(tr(lang, "db.file_new")).on_hover_text(tr(lang, "db.file_new_tip")).clicked() {
                                            pick = Some((true, c.kind == Kind::File));
                                        }
                                    });
                                });
                                ui.end_row();
                            }
                        });
                        if c.kind.is_server() && !c.tls {
                            ui.label(RichText::new(tr(lang, "db.tls_hint")).small().weak());
                        }
                        ui.horizontal_wrapped(|ui| {
                            test = ui.add_enabled(!busy, egui::Button::new(tr(lang, "spell.lt_test"))).clicked();
                            if busy {
                                ui.spinner();
                            }
                            match &d.result {
                                Some(Ok(t)) => ui.label(RichText::new(format!("{} ({t})", tr(lang, "spell.lt_ok"))).color(GREEN)),
                                Some(Err(e)) => ui.label(RichText::new(e.as_str()).color(RED)),
                                None => ui.label(""),
                            };
                        });
                    });
                    if before != (c.clone(), pw.clone()) {
                        d.result = None;
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let names: HashSet<String> = d.list.iter().map(|(c, _, _)| c.name.trim().to_string()).collect();
                    let fine = names.len() == d.list.len() && !names.contains("");
                    ok = ui.add_enabled(fine, egui::Button::new(tr(lang, "dlg.ok"))).on_disabled_hover_text(tr(lang, "db.names_differ")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            },
        );
        if let Some((save, sheet)) = pick {
            let ext: Vec<String> =
                if sheet { ["xlsx", "ods", "csv"].map(String::from).to_vec() } else { ["sqlite", "sqlite3", "db", "db3"].map(String::from).to_vec() };
            let ask = FileAsk {
                save,
                title: tr(lang, if sheet { "db.kind_file" } else { "db.kind_sqlite" }).to_string(),
                dir: None,
                name: if save { format!("{}.{}", tr(lang, "db.list_name"), ext.first().cloned().unwrap_or_default()) } else { String::new() },
                filters: vec![(tr(lang, if sheet { "db.kind_file" } else { "db.kind_sqlite" }).to_string(), ext)],
            };
            if let Some(p) = self.ask_file(&ask)
                && let Some((c, _, _)) = d.list.get_mut(d.at)
            {
                c.path = p.to_string_lossy().to_string();
                d.result = None;
            }
        }
        if test && let Some((c, pw, _)) = d.list.get(d.at) {
            let given = if pw.is_empty() { self.db.given.get(&c.name).cloned() } else { Some(pw.clone()) };
            self.start(Task::Test { conn: Box::new(c.clone()), password: given });
        }
        if ok {
            self.conns_done(&d, ctx);
        } else if !cancel && open {
            self.db.conn = Some(d);
        }
    }

    fn conns_done(&mut self, d: &ConnDlg, ctx: &egui::Context) {
        let mut keep_these = Vec::new();
        let mut list = Vec::new();
        for (c, pw, keep) in &d.list {
            let mut c = c.clone();
            c.name = c.name.trim().to_string();
            if !*keep || !c.kind.is_server() {
                c.sealed.clear();
            }
            if !pw.is_empty() && c.kind.is_server() {
                self.db.given.insert(c.name.clone(), pw.clone());
                if *keep {
                    keep_these.push((c.name.clone(), pw.clone()));
                }
            }
            list.push(c);
        }
        self.db.conns = list;
        self.save_conns();
        for (n, p) in keep_these {
            self.keep_password(&n, &p, ctx);
        }
        self.db.missing = None;
        // A dialog waiting for a connection takes the only one, or the one just looked at.
        let name = d.list.get(d.at).map(|(c, _, _)| c.name.trim().to_string()).unwrap_or_default();
        if let Some(s) = self.db.source.as_mut().filter(|s| s.is_new && s.src.conn.is_empty()) {
            s.src.conn.clone_from(&name);
            self.start(Task::Tables { conn: name });
        } else if let Some(m) = self.db.make.as_mut().filter(|m| m.conn.is_empty()) {
            m.conn = name;
        }
    }
}

fn kind_id(k: Kind) -> &'static str {
    match k {
        Kind::Sqlite => "db.kind_sqlite",
        Kind::File => "db.kind_file",
        Kind::Postgres => "db.kind_pg",
        Kind::Mysql => "db.kind_my",
    }
}

impl SourceDlg {
    /// Take over the columns read: known choices stay, new columns are taken.
    fn set_probe(&mut self, rows: Rows) {
        let had = std::mem::take(&mut self.take);
        let first = had.is_empty();
        self.take = rows
            .columns
            .iter()
            .map(|c| {
                had.iter()
                    .find(|h| h.0 == c.name)
                    .cloned()
                    .unwrap_or_else(|| (c.name.clone(), first && !c.name.eq_ignore_ascii_case(OWN_KEY), c.name.trim().to_string()))
            })
            .collect();
        if rows.column(&self.src.key).is_none() || self.src.key.is_empty() {
            // The list's own identifier, else the first column without gaps and repeats.
            let one = |k: usize| {
                let mut seen = HashSet::new();
                !rows.rows.is_empty() && (0..rows.rows.len()).all(|r| key_at(&rows, k, r).is_some_and(|v| seen.insert(v)))
            };
            let own = rows.columns.iter().position(|c| c.name.eq_ignore_ascii_case(OWN_KEY));
            let k = own.or_else(|| (0..rows.columns.len()).find(|k| one(*k)));
            self.src.key = k.and_then(|k| rows.columns.get(k)).map(|c| c.name.clone()).unwrap_or_default();
        }
        if self.src.name.trim().is_empty() {
            self.src.name = if self.use_sql { self.src.conn.clone() } else { self.src.table.clone() };
        }
        self.probe = Some(rows);
    }

    /// The key column has gaps or the same value twice.
    fn key_trouble(&self) -> bool {
        let Some(p) = &self.probe else { return false };
        let Some(k) = p.column(&self.src.key) else { return false };
        let mut seen = HashSet::new();
        (0..p.rows.len()).any(|r| key_at(p, k, r).is_none_or(|v| !seen.insert(v)))
    }
}

#[cfg(test)]
impl ShapeApp {
    /// Work off everything in the background.
    fn db_wait(&mut self) {
        for _ in 0..2000 {
            self.take_result();
            self.next_task(None);
            if self.db.job.is_none() && self.db.queue.is_empty() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }

    pub(crate) fn db_all_windows(&mut self) {
        self.new_source();
        self.new_list(None);
        self.open_conns(None);
        for s in &self.sources {
            let rows = Rows {
                columns: s.fields.iter().map(|m| Column { name: m.column.clone(), kind: ColKind::Text }).collect(),
                rows: vec![vec![Some("1".into())], vec![Some("2".into())]],
                cut: false,
            };
            self.db.rows.insert(s.id.clone(), rows);
        }
        if let Some(id) = self.sources.first().map(|s| s.id.clone()) {
            self.open_place(&id);
            self.db.log = true;
            // A change to write back, and one written before.
            for s in &mut self.sources {
                s.write = true;
                s.fields.push(Map::of("Ort"));
            }
            self.table_log.push(link::LogLine { at: "2026-12-23 10:00".into(), who: "x".into(), ..Default::default() });
            if let Some(s) = self.shapes.iter_mut().find(|s| s.row.is_some()) {
                s.data.push(crate::shapes::DataField { name: "Ort".into(), value: "neu".into(), ..Default::default() });
                let key = s.row.as_ref().map(|l| l.key.clone()).unwrap_or_default();
                self.seen.entry(id.clone()).or_default().entry(key).or_default().insert("Ort".into(), Default::default());
            }
            if let Some(r) = self.db.rows.get(&id).cloned() {
                self.rows_checked(&id, r, Some("Fehler".into()));
            }
        }
        self.db.greet = true;
        for s in &mut self.sources {
            s.on_open = true;
        }
    }

    pub(crate) fn db_signs(&self) -> Vec<(Pos2, bool)> {
        self.row_signs(self.canvas.center).into_iter().map(|(r, s, own)| (r.center(), s == State::Linked && !own)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::shapes::{DataField, Kind as ShapeKind};

    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sp_db_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("folder");
        d
    }

    fn app(dir: &std::path::Path, kind: Kind, file: &str) -> ShapeApp {
        let mut a = ShapeApp::new("t", Lang::De);
        a.set_data_dir(Some(dir.to_path_buf()));
        a.db.conns = vec![Conn { name: "Geräte".into(), kind, path: dir.join(file).to_string_lossy().into(), ..Default::default() }];
        a
    }

    fn device(a: &mut ShapeApp, no: &str, kw: &str) -> u64 {
        let mut s = Shape::from_drag(0, ShapeKind::Rect, (0.0, 0.0), (20.0, 10.0));
        let f = |n: &str, v: &str, kind| DataField { name: n.into(), label: n.into(), value: v.into(), kind, ..Default::default() };
        s.data = vec![f("Nummer", no, 0), f("Leistung", kw, 2)];
        a.add_shape(s, false);
        a.shapes.last().map(|s| s.id).unwrap_or(0)
    }

    fn value(a: &ShapeApp, id: u64, name: &str) -> String {
        find(&a.shapes, id).and_then(|s| s.data.iter().find(|d| d.name == name)).map(|d| d.value.clone()).unwrap_or_default()
    }

    fn state(a: &ShapeApp, id: u64) -> Option<State> {
        find(&a.shapes, id).and_then(|s| s.row.as_ref()).map(|r| r.state)
    }

    fn sql(dir: &std::path::Path, text: &str) {
        // The list as somebody else changes it.
        let ok = std::process::Command::new("python3")
            .args(["-I", "-c", "import sqlite3,sys\nc=sqlite3.connect(sys.argv[1]);c.executescript(sys.argv[2]);c.commit()"])
            .arg(dir.join("l.sqlite"))
            .arg(text)
            .status()
            .is_ok_and(|s| s.success());
        assert!(ok, "{text}");
    }

    /// The drawing comes first: a list is made from it, changed outside, and read again.
    #[test]
    fn a_list_from_the_drawing_and_back() {
        if std::process::Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let dir = folder("list");
        let mut a = app(&dir, Kind::Sqlite, "l.sqlite");
        let (x, y) = (device(&mut a, "=A1+E01", "7.5"), device(&mut a, "=A1+E02", ""));
        a.new_list(None);
        let mut d = a.db.make.clone().expect("dialog");
        d.conn = "Geräte".into();
        let (new, then, _) = a.plan_list(&d).expect("plan");
        assert_eq!(new.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Kennung", "Name", "Master", "Seite", "Nummer", "Leistung"]);
        assert_eq!(new.columns[5].kind, ColKind::Number);
        assert!(state(&a, x).is_none(), "nothing before it is done");
        a.start(Task::Add { conn: d.conn.clone(), new: Box::new(new), then: Box::new(then) });
        a.db_wait();
        assert_eq!((state(&a, x), state(&a, y)), (Some(State::Linked), Some(State::Linked)));
        let src = a.sources[0].clone();
        assert_eq!((src.name.as_str(), src.key.as_str(), src.fields.len()), ("Geraeteliste", OWN_KEY, 2));
        assert!(!serde_json::to_string(&a.sources).unwrap_or_default().contains("l.sqlite"), "the drawing does not say where the list is");
        // Changed outside.
        sql(&dir, "UPDATE Geraeteliste SET Leistung=11 WHERE Nummer='=A1+E01'; DELETE FROM Geraeteliste WHERE Nummer='=A1+E02'");
        a.refresh_sources();
        a.db_wait();
        assert_eq!(value(&a, x, "Leistung"), "11");
        assert_eq!(value(&a, x, "Nummer"), "=A1+E01", "no formula");
        assert_eq!((state(&a, y), value(&a, y, "Nummer").as_str()), (Some(State::Lost), "=A1+E02"));
        a.undo();
        assert_eq!((value(&a, x, "Leistung").as_str(), state(&a, y)), ("7.5", Some(State::Linked)), "one undo step");
        // Locked here.
        let s = find(&a.shapes, x).cloned().expect("x");
        assert!(a.field_locked(&s, "Leistung") && !a.field_locked(&s, "Ort"));
        // A copy is free; the original keeps its row.
        a.sel = vec![x];
        a.run("edit.duplicate");
        a.tidy_rows();
        assert_eq!(a.shapes.iter().filter(|s| s.row.is_some()).count(), 2);
        assert_eq!(state(&a, x), Some(State::Linked));
        // The copy joins the list.
        a.new_list(Some(&src));
        let d = a.db.make.clone().expect("dialog");
        let (new, then, skipped) = a.plan_list(&d).expect("plan");
        assert_eq!((new.rows.len(), skipped, new.create), (1, 0, false));
        a.start(Task::Add { conn: d.conn.clone(), new: Box::new(new), then: Box::new(then) });
        a.db_wait();
        assert_eq!(a.shapes.iter().filter(|s| s.row.as_ref().is_some_and(|r| r.state == State::Linked)).count(), 2, "the copy; y's row is gone");
        // Saved and opened again: linked, and it asks about refreshing.
        let bytes = crate::doc::write(&a.drawing()).expect("written");
        let mut b = app(&dir, Kind::Sqlite, "l.sqlite");
        b.load_drawing(crate::doc::read(&bytes).expect("read").0, None);
        assert!(b.db.greet && b.sources.len() == 1 && state(&b, x) == Some(State::Linked));
        // Without the connection everything stays.
        b.db.conns.clear();
        b.refresh_sources();
        b.db_wait();
        assert_eq!(b.db.missing.as_deref(), Some("Geräte"));
        assert_eq!(value(&b, x, "Leistung"), value(&a, x, "Leistung"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Change field `name` as the shape data window does.
    fn put(a: &mut ShapeApp, id: u64, name: &str, v: &str) {
        a.set_data_value(name, v, &[id]);
    }

    /// Changes go back into the table: only allowed ones, after a look, never over others'.
    #[test]
    fn changes_go_back_into_the_table() {
        use crate::dbwrite::Choice;
        if std::process::Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let dir = folder("write");
        sql(
            &dir,
            "CREATE TABLE G (Nr TEXT PRIMARY KEY, Ort TEXT, Leistung REAL, Aktiv TEXT, Summe REAL); INSERT INTO G VALUES ('K1','Nord',5,'ja',1),('K2','Süd',6,'nein',2),('K3',NULL,7,'ja',3)",
        );
        let mut a = app(&dir, Kind::Sqlite, "l.sqlite");
        let ids: Vec<u64> = ["K1", "K2", "K3"].iter().map(|k| device(&mut a, k, "")).collect();
        let (x, y, z) = (ids[0], ids[1], ids[2]);
        a.sources.push(Source {
            id: "q".into(),
            name: "Geräte".into(),
            conn: "Geräte".into(),
            table: "G".into(),
            key: "Nr".into(),
            fields: ["Nr", "Ort", "Leistung", "Aktiv", "Summe"].iter().map(|c| Map::of(c)).collect(),
            ..Default::default()
        });
        a.refresh_sources();
        a.db_wait();
        a.set_links("q", &[(0, x, "K1".into()), (0, y, "K2".into()), (0, z, "K3".into())]);
        assert_eq!(value(&a, x, "Ort"), "Nord");
        // Locked until allowed.
        put(&mut a, x, "Ort", "West");
        assert_eq!((value(&a, x, "Ort").as_str(), a.own_changes("q")), ("Nord", 0));
        assert!(a.seen.is_empty(), "nothing is kept for tables that are only read");
        a.sources[0].write = true;
        a.refresh_sources();
        a.db_wait();
        put(&mut a, x, "Ort", "West");
        put(&mut a, x, "Nr", "K9");
        put(&mut a, x, "Leistung", "5,5");
        put(&mut a, y, "Ort", "");
        put(&mut a, z, "Leistung", "viel");
        assert_eq!((value(&a, x, "Nr").as_str(), a.own_changes("q")), ("K1", 4), "the key stays");
        put(&mut a, y, "Leistung", "6,0");
        assert_eq!(a.own_changes("q"), 4, "the same number");
        // Refreshing leaves them; what others changed comes in elsewhere.
        sql(&dir, "UPDATE G SET Ort='Ost' WHERE Nr='K1'; UPDATE G SET Aktiv='ja' WHERE Nr='K2'");
        a.refresh_sources();
        a.db_wait();
        assert_eq!((value(&a, x, "Ort").as_str(), value(&a, y, "Aktiv").as_str(), a.own_changes("q")), ("West", "ja", 4));
        assert!(a.db.note.as_ref().is_some_and(|n| n.0.contains("zurückgeschrieben: 4")));
        // Saved and opened again they are still known.
        let bytes = crate::doc::write(&a.drawing()).expect("written");
        let mut b = app(&dir, Kind::Sqlite, "l.sqlite");
        b.load_drawing(crate::doc::read(&bytes).expect("read").0, None);
        assert_eq!(b.own_changes("q"), 4);
        // The look before writing: one conflict, one value that does not fit.
        a.run("data.write_back");
        a.db_wait();
        let d = a.db.write.clone().expect("window");
        let got: Vec<(&str, &str, Option<&str>, &str, Choice)> =
            d.items.iter().map(|i| (i.key.as_str(), i.column.as_str(), i.now.as_deref(), i.new.as_str(), i.choice)).collect();
        assert_eq!(got.len(), 4, "{got:?}");
        assert_eq!(got[0], ("K1", "Ort", Some("Ost"), "West", Choice::Ask));
        assert!(got.contains(&("K1", "Leistung", Some("5"), "5.5", Choice::Write)));
        assert!(got.contains(&("K2", "Ort", Some("Süd"), "", Choice::Write)));
        assert_eq!(d.items.iter().filter(|i| i.trouble == Some("db.trouble_value")).count(), 1);
        assert_eq!(a.table_log.len(), 0, "nothing written so far");
        // Without an answer the conflict waits.
        a.do_write(&d);
        a.db_wait();
        assert_eq!((a.table_log.len(), a.own_changes("q")), (2, 2));
        let l = &a.table_log[0];
        assert!(!l.at.is_empty() && !l.who.is_empty());
        assert!(a.table_log.iter().any(|l| (l.key.as_str(), l.column.as_str(), l.old.as_str(), l.new.as_str()) == ("K1", "Leistung", "5", "5.5")));
        // Undo changes the drawing, not the table or the log: the old value is a change again.
        a.undo();
        assert_eq!((a.table_log.len(), a.own_changes("q") > 2), (2, true));
        a.redo();
        assert_eq!(a.own_changes("q"), 2);
        // Decided for the table's value.
        a.run("data.write_back");
        a.db_wait();
        let mut d = a.db.write.clone().expect("window");
        d.items[0].choice = Choice::Table;
        a.do_write(&d);
        assert_eq!((value(&a, x, "Ort").as_str(), a.own_changes("q"), a.table_log.len()), ("Ost", 1, 2));
        // Changed by somebody between the look and the writing: nothing is written, look again.
        put(&mut a, x, "Ort", "Mitte");
        put(&mut a, y, "Aktiv", "nein");
        put(&mut a, z, "Leistung", "7");
        a.run("data.write_back");
        a.db_wait();
        let d = a.db.write.clone().expect("window");
        sql(&dir, "UPDATE G SET Ort='Tunnel' WHERE Nr='K1'");
        a.do_write(&d);
        a.db_wait();
        let d = a.db.write.clone().expect("still open");
        assert!(d.error.is_some() && a.table_log.len() == 2);
        assert_eq!((d.items[0].conflict, d.items[0].now.as_deref()), (true, Some("Tunnel")));
        let rows = data::read(&a.db.conns[0], "", &query_of(&a.sources[0])).expect("rows");
        assert_eq!(rows.rows[1][3].as_deref(), Some("ja"), "not half of it");
        // A row that is gone is only told about.
        sql(&dir, "DELETE FROM G WHERE Nr='K2'");
        a.db.write = None;
        a.run("data.write_back");
        a.db_wait();
        let d = a.db.write.clone().expect("window");
        assert!(d.items.iter().any(|i| i.key == "K2" && i.trouble == Some("db.trouble_row") && i.choice == Choice::Later));
        // The log stays when the table is removed.
        a.sources.clear();
        assert_eq!(a.drawing().meta.table_log.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Results of formulas are written, also when the database rounds them.
    #[test]
    fn calculated_values_go_back_too() {
        if std::process::Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let dir = folder("calc");
        sql(
            &dir,
            "CREATE TABLE G (Nr TEXT PRIMARY KEY, Summe REAL); INSERT INTO G VALUES ('K1',1); \
             CREATE TRIGGER r AFTER UPDATE ON G BEGIN UPDATE G SET Summe = round(NEW.Summe, 1) WHERE Nr = NEW.Nr; END",
        );
        let mut a = app(&dir, Kind::Sqlite, "l.sqlite");
        let x = device(&mut a, "K1", "10");
        a.sources.push(Source {
            id: "q".into(),
            name: "G".into(),
            conn: "Geräte".into(),
            table: "G".into(),
            key: "Nr".into(),
            fields: ["Nr", "Summe"].iter().map(|c| Map::of(c)).collect(),
            write: true,
            ..Default::default()
        });
        a.refresh_sources();
        a.db_wait();
        a.set_links("q", &[(0, x, "K1".into())]);
        find_mut(&mut a.shapes, x).expect("x").formulas.insert("data:Summe".into(), "PROP(\"Leistung\")/3".into());
        a.refresh_formulas();
        assert!(value(&a, x, "Summe").starts_with("3.33"), "{}", value(&a, x, "Summe"));
        a.run("data.write_back");
        a.db_wait();
        let d = a.db.write.clone().expect("window");
        assert!(d.items.len() == 1 && d.items[0].calc && !d.items[0].conflict);
        a.do_write(&d);
        a.db_wait();
        assert_eq!((a.table_log[0].new.as_str(), a.own_changes("q")), ("3.3", 0));
        assert!(a.db.note.as_ref().is_some_and(|n| n.0.contains("angepasst")));
        a.refresh_sources();
        a.db_wait();
        assert_eq!(a.own_changes("q"), 0, "the rounded value is no change of somebody else");
        assert!(value(&a, x, "Summe").starts_with("3.33"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The list comes first, with a key column of its own.
    #[test]
    fn a_spreadsheet_with_device_numbers() {
        let dir = folder("sheet");
        std::fs::write(dir.join("g.csv"), "Nummer;IP Adresse;Leistung\nK1;10.0.0.1;5\nK2;10.0.0.2;6,5\nK3;10.0.0.3;\n").expect("written");
        let mut a = app(&dir, Kind::File, "g.csv");
        let (x, y, z) = (device(&mut a, "K1", ""), device(&mut a, "K3", "9"), device(&mut a, "K3", ""));
        let w = device(&mut a, "", "");
        a.new_source();
        if let Some(d) = &mut a.db.source {
            d.src.conn = "Geräte".into();
        }
        a.start(Task::Tables { conn: "Geräte".into() });
        a.db_wait();
        let d = a.db.source.take().expect("dialog");
        assert_eq!((d.src.key.as_str(), d.src.name.as_str(), d.take.len(), d.key_trouble()), ("Nummer", "g.csv", 3, false));
        a.source_done(&d);
        let id = a.sources[0].id.clone();
        assert_eq!(a.link_by_field(&id), (1, 1), "K3 stands at two shapes");
        assert_eq!((value(&a, x, "IP_Adresse").as_str(), value(&a, x, "Leistung").as_str()), ("10.0.0.1", "5"));
        assert_eq!((state(&a, y), state(&a, z)), (None, None));
        // By hand; a row belongs to one shape.
        assert!(a.link_shape(0, w, &id, "K2"));
        assert_eq!(value(&a, w, "Leistung"), "6.5", "decimal comma");
        assert!(!a.link_shape(0, y, &id, "K2"));
        assert_eq!(a.sel, [w], "shows who has it");
        a.undo();
        assert_eq!((state(&a, w), value(&a, w, "Leistung").as_str()), (None, ""), "one undo step");
        // Cut loose: the field can be changed, the row is free again.
        a.sel = vec![x];
        a.change_selected(&|l| {
            if let Some(l) = l {
                l.state = State::Off
            }
        });
        let s = find(&a.shapes, x).cloned().expect("x");
        assert!(!a.field_locked(&s, "Leistung"));
        assert!(a.link_shape(0, y, &id, "K1"));
        a.tidy_rows();
        assert_eq!((state(&a, x), state(&a, y)), (Some(State::Off), Some(State::Linked)));
        // Existing files are not written to.
        a.new_list(None);
        let mut m = a.db.make.clone().expect("dialog");
        m.conn = "Geräte".into();
        let (new, then, _) = a.plan_list(&m).expect("plan");
        a.start(Task::Add { conn: m.conn.clone(), new: Box::new(new), then: Box::new(then) });
        a.db_wait();
        assert!(a.db.make.as_ref().is_some_and(|m| m.error.is_some()));
        assert_eq!(a.sources.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn connections_keep_passwords_encrypted() {
        vault::use_key([7; 32]);
        let dir = folder("conns");
        let mut a = app(&dir, Kind::Sqlite, "x");
        let c = Conn { name: " Server ".into(), kind: Kind::Postgres, host: "nas".into(), user: "d".into(), ..Default::default() };
        let ctx = egui::Context::default();
        a.conns_done(&ConnDlg { list: vec![(c, "geheim".into(), true)], ..Default::default() }, &ctx);
        for _ in 0..500 {
            a.take_sealed();
            if a.db.sealing.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let text = std::fs::read_to_string(dir.join(CONN_FILE)).unwrap_or_default();
        assert!(text.contains("nas") && !text.contains("geheim"), "{text}");
        let mut b = ShapeApp::new("t", Lang::De);
        b.set_data_dir(Some(dir.clone()));
        assert_eq!(b.db.conns[0].name, "Server");
        assert_eq!(vault::open(&b.db.conns[0].sealed).as_deref(), Ok("geheim"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn column_types_and_names() {
        let v = |t: &[&str]| t.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(column_kind(2, &v(&["1.5", ""])), ColKind::Number);
        assert_eq!(column_kind(2, &v(&["1.5", "k. A."])), ColKind::Text);
        assert_eq!(column_kind(5, &v(&["2026-12-23", "2026-12-23T10:00:00"])), ColKind::Date);
        assert_eq!(column_kind(5, &v(&["morgen"])), ColKind::Text);
        let used = vec![Column { name: "Kennung".into(), kind: ColKind::Text }];
        assert_eq!(column_name("kennung", &used), "kennung_2");
    }
}
