//! Writing changes back into a linked table (1.21.2): the table is read again, the window shows
//! what would be written ([`Item`]), and only then the chosen cells go to the database, all or
//! none. Every value written is noted in the drawing ([`crate::link::LogLine`]).

use std::collections::HashMap;

use egui::{Color32, RichText, Ui};
use shapepilot_data::{Change, Changes, ColKind, Fail, Rows, TableRef};

use crate::datax::{find_mut, normalize};
use crate::dblink::{GREEN, ORANGE, RED, Task, field_kind, key_at};
use crate::link::{self, Cell, LogLine, Source, State};
use crate::shapes::Shape;
use crate::table::{self, Table};
use crate::{ShapeApp, tr};

/// Changed in the drawing, not written back yet.
pub(crate) const VIOLET: Color32 = Color32::from_rgb(130, 60, 180);

/// What happens to a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Both sides changed: not decided yet.
    Ask,
    Write,
    Later,
    /// The shape takes the table's value.
    Table,
}

/// A value changed in the drawing.
#[derive(Clone, Debug)]
pub(crate) struct Item {
    page: usize,
    id: u64,
    shape: String,
    /// The key as linked, and as it stands in the table.
    pub(crate) key: String,
    raw: String,
    field: String,
    pub(crate) column: String,
    /// What the table holds now, and what it held when the drawing last looked.
    pub(crate) now: Option<String>,
    before: Option<String>,
    /// The shape's value, and the value for the column.
    value: String,
    pub(crate) new: String,
    /// A formula works it out.
    pub(crate) calc: bool,
    pub(crate) conflict: bool,
    /// Why it cannot be written (a text id).
    pub(crate) trouble: Option<&'static str>,
    pub(crate) choice: Choice,
}

/// The window.
#[derive(Clone, Default)]
pub(crate) struct WriteDlg {
    source: String,
    pub(crate) items: Vec<Item>,
    pub(crate) error: Option<String>,
}

/// A cell being written, to note it once it is done.
#[derive(Clone, Debug)]
pub(crate) struct Sent {
    key: String,
    field: String,
    /// The shape's value.
    value: String,
    line: LogLine,
}

/// `v` for a column of `kind` that holds `now`: yes and no in the table's own words.
fn for_column(kind: ColKind, field: i32, v: &str, now: Option<&str>) -> String {
    if kind == ColKind::Text {
        if field == 3 && !v.is_empty() {
            let yes = normalize(3, v) == "TRUE";
            let now = now.unwrap_or("").trim();
            for (a, b) in [
                ("Ja", "Nein"),
                ("ja", "nein"),
                ("Yes", "No"),
                ("yes", "no"),
                ("Wahr", "Falsch"),
                ("WAHR", "FALSCH"),
                ("true", "false"),
                ("1", "0"),
                ("x", ""),
            ] {
                if now == a || (now == b && !b.is_empty()) {
                    return if yes { a } else { b }.to_string();
                }
            }
        }
        return v.to_string();
    }
    normalize(field_kind(kind), v)
}

/// Whether a column of `kind` can hold `v`.
fn fits(kind: ColKind, v: &str) -> bool {
    v.is_empty()
        || match kind {
            ColKind::Text | ColKind::Bool => true,
            ColKind::Number => v.parse::<f64>().is_ok_and(f64::is_finite),
            ColKind::Date => crate::formula::parse_date(v).is_some(),
        }
}

/// How a cell is shown: a day and a number as usual here.
fn shown(kind: ColKind, v: &str, lang: crate::Lang, comma: bool) -> String {
    match kind {
        ColKind::Bool if !v.is_empty() => tr(lang, if normalize(3, v) == "TRUE" { "db.yes" } else { "db.no" }).to_string(),
        ColKind::Number if comma => v.replacen('.', ",", 1),
        ColKind::Date if comma => match (v.get(0..4), v.get(5..7), v.get(8..10)) {
            (Some(y), Some(m), Some(d)) => format!("{d}.{m}.{y}{}", v.get(10..).unwrap_or("").replacen('T', " ", 1)),
            _ => v.to_string(),
        },
        _ => v.to_string(),
    }
}

impl ShapeApp {
    /// What the table held for field `name` when the shape's value was changed; `None` if it was not.
    pub(crate) fn own_change(&self, s: &Shape, name: &str) -> Option<String> {
        let src = link::followed(s, &self.sources)?;
        let seen = self.seen.get(&src.id)?;
        let m = src.fields.iter().find(|m| m.field == name)?;
        if !link::changed(s, src, seen, m, &normalize) {
            return None;
        }
        let key = &s.row.as_ref()?.key;
        Some(seen.get(key)?.get(name)?.table.clone().unwrap_or_default())
    }

    /// Whether a shape has values that were not written back yet.
    pub(crate) fn has_own_changes(&self, s: &Shape) -> bool {
        let Some(src) = link::followed(s, &self.sources).filter(|s| s.write) else { return false };
        self.seen.get(&src.id).is_some_and(|seen| src.fields.iter().any(|m| link::changed(s, src, seen, m, &normalize)))
    }

    /// How many values linked to `source` were changed here and not written back.
    pub(crate) fn own_changes(&self, source: &str) -> usize {
        let Some(src) = self.source(source).filter(|s| s.write) else { return 0 };
        let Some(seen) = self.seen.get(source) else { return 0 };
        let mut n = 0;
        for (i, p) in self.pages.iter().enumerate() {
            link::each(if i == self.current { &self.shapes } else { &p.shapes }, &mut |s| {
                if s.row.as_ref().is_some_and(|l| l.source == source) {
                    n += src.fields.iter().filter(|m| link::changed(s, src, seen, m, &normalize)).count();
                }
            });
        }
        n
    }

    /// Newly linked shapes take the table's values: what was known of the rows counts no more.
    pub(crate) fn forget_seen<'a>(&mut self, source: &str, keys: impl Iterator<Item = &'a str>) {
        if let Some(seen) = self.seen.get_mut(source) {
            for k in keys {
                seen.remove(k);
            }
        }
    }

    /// Änderungen zurückschreiben…: read the table again first.
    pub(crate) fn start_write(&mut self) {
        self.open_db();
        self.finish_text_edit();
        self.refresh_formulas();
        if self.own_changes(&self.db.at.clone()) == 0
            && let Some(id) = self.sources.iter().map(|s| s.id.clone()).find(|id| self.own_changes(id) > 0)
        {
            self.db.at = id;
        }
        let id = self.db.at.clone();
        let Some(src) = self.source(&id) else { return };
        if self.own_changes(&id) == 0 {
            let t = if src.write { "db.write_none" } else { "db.write_off" };
            self.db.note = Some((self.t(t), if src.write { GREEN } else { ORANGE }));
            return;
        }
        self.db.write = None;
        self.start(Task::Check { source: id });
    }

    /// The table was read: work out what there is to write.
    pub(crate) fn rows_checked(&mut self, source: &str, rows: Rows, error: Option<String>) {
        let items = self.plan_write(source, &rows);
        self.db.rows.insert(source.to_string(), rows);
        if items.is_empty() {
            self.db.write = None;
            self.db.note = Some((self.t("db.write_none"), GREEN));
            return;
        }
        self.db.write = Some(WriteDlg { source: source.into(), items, error });
    }

    fn plan_write(&mut self, source: &str, rows: &Rows) -> Vec<Item> {
        let Some(src) = self.source(source).cloned() else { return Vec::new() };
        let Some(seen) = self.seen.get(source) else { return Vec::new() };
        let kc = rows.column(&src.key);
        let at: HashMap<&str, usize> =
            kc.map(|kc| (0..rows.rows.len()).rev().filter_map(|r| key_at(rows, kc, r).map(|k| (k, r))).collect()).unwrap_or_default();
        let mut items = Vec::new();
        // The table holds the shape's value already.
        let mut same: Vec<(String, String, Option<String>)> = Vec::new();
        for (page, p) in self.pages.iter().enumerate() {
            link::each(if page == self.current { &self.shapes } else { &p.shapes }, &mut |s| {
                let Some(l) = s.row.as_ref().filter(|l| l.source == source && l.state != State::Off) else { return };
                for m in &src.fields {
                    if !link::changed(s, &src, seen, m, &normalize) {
                        continue;
                    }
                    let Some(d) = s.data.iter().find(|d| d.name == m.field) else { continue };
                    let before = seen.get(&l.key).and_then(|r| r.get(&m.field)).and_then(|c| c.table.clone());
                    let row = at.get(l.key.as_str()).and_then(|r| rows.rows.get(*r));
                    let col = rows.column(&m.column);
                    let now = row.zip(col).and_then(|(r, c)| r.get(c).cloned().flatten());
                    let column = col.and_then(|c| rows.columns.get(c));
                    let kind = column.map(|c| c.kind).unwrap_or_default();
                    let new = for_column(kind, d.kind, &d.value, now.as_deref().or(before.as_deref()));
                    let clean = |v: &Option<String>| normalize(d.kind, v.as_deref().unwrap_or(""));
                    if row.is_some()
                        && column.is_some()
                        && (new == for_column(kind, d.kind, now.as_deref().unwrap_or(""), now.as_deref())
                            || clean(&now) == normalize(d.kind, &d.value))
                    {
                        same.push((l.key.clone(), m.field.clone(), now));
                        continue;
                    }
                    let trouble = if row.is_none() {
                        Some("db.trouble_row")
                    } else if column.is_none() {
                        Some("db.trouble_column")
                    } else if !fits(kind, &new) {
                        Some("db.trouble_value")
                    } else {
                        None
                    };
                    let conflict = trouble.is_none() && clean(&now) != clean(&before);
                    items.push(Item {
                        page,
                        id: s.id,
                        shape: self.shape_name(s),
                        key: l.key.clone(),
                        raw: row.zip(kc).and_then(|(r, c)| r.get(c).cloned().flatten()).unwrap_or_default(),
                        field: m.field.clone(),
                        column: column.map_or(&m.column, |c| &c.name).clone(),
                        now,
                        before,
                        value: d.value.clone(),
                        new,
                        calc: s.formulas.contains_key(&format!("data:{}", m.field)),
                        conflict,
                        trouble,
                        choice: match (trouble, conflict) {
                            (Some(_), _) => Choice::Later,
                            (None, true) => Choice::Ask,
                            (None, false) => Choice::Write,
                        },
                    });
                }
            });
        }
        if let Some(seen) = self.seen.get_mut(source) {
            for (k, f, now) in same {
                seen.entry(k).or_default().insert(f, Cell { table: now, sent: None });
            }
        }
        // Conflicts first: they need an answer.
        items.sort_by_key(|i| (!i.conflict, i.trouble.is_none()));
        items
    }

    /// Carry out what was chosen: values taken from the table at once, the others go to the
    /// database in the background.
    pub(crate) fn do_write(&mut self, d: &WriteDlg) {
        let Some(src) = self.source(&d.source).cloned() else { return };
        let take: Vec<&Item> = d.items.iter().filter(|i| i.choice == Choice::Table).collect();
        let mut pages: Vec<usize> = take.iter().map(|i| i.page).collect();
        pages.sort_unstable();
        pages.dedup();
        for p in pages {
            self.remember_page(p);
        }
        for i in take {
            let shapes = if i.page == self.current { Some(&mut self.shapes) } else { self.pages.get_mut(i.page).map(|p| &mut p.shapes) };
            if let Some(f) = shapes.and_then(|v| find_mut(v, i.id)).and_then(|s| s.data.iter_mut().find(|f| f.name == i.field)) {
                f.value = normalize(f.kind, i.now.as_deref().unwrap_or(""));
            }
            self.saw(&d.source, &i.key, &i.field, Cell { table: i.now.clone(), sent: None });
        }
        let u = crate::versions_ui::os_user();
        let who = if u.login.is_empty() {
            self.t("ver.no_user")
        } else if u.name == u.login || u.name.is_empty() {
            u.login
        } else {
            format!("{} ({})", u.name, u.login)
        };
        let mut list = Vec::new();
        let mut sent = Vec::new();
        for i in d.items.iter().filter(|i| i.choice == Choice::Write && i.trouble.is_none()) {
            list.push(Change {
                key: i.raw.clone(),
                column: i.column.clone(),
                from: i.now.clone(),
                to: Some(i.new.clone()).filter(|v| !v.is_empty()),
            });
            let line = LogLine {
                who: who.clone(),
                table: src.name.clone(),
                key: i.key.clone(),
                shape: i.shape.clone(),
                column: i.column.clone(),
                old: i.now.clone().unwrap_or_default(),
                ..Default::default()
            };
            sent.push(Sent { key: i.key.clone(), field: i.field.clone(), value: i.value.clone(), line });
        }
        if list.is_empty() {
            self.db.write = None;
            self.db.note = Some((self.t("db.write_taken"), GREEN));
            return;
        }
        let table = TableRef { schema: src.schema.clone(), name: src.table.clone(), view: false };
        let key =
            self.db.rows.get(&d.source).and_then(|r| r.column(&src.key).and_then(|k| r.columns.get(k))).map_or(src.key.clone(), |c| c.name.clone());
        self.db.write = Some(WriteDlg { items: d.items.iter().filter(|i| i.choice != Choice::Table).cloned().collect(), error: None, ..d.clone() });
        self.start(Task::Write { source: d.source.clone(), changes: Box::new(Changes { table, key, list }), sent });
    }

    fn saw(&mut self, source: &str, key: &str, field: &str, c: Cell) {
        self.seen.entry(source.into()).or_default().entry(key.into()).or_default().insert(field.into(), c);
    }

    /// The database took the values; `after` is what it holds now.
    pub(crate) fn written(&mut self, source: &str, changes: &Changes, sent: Vec<Sent>, after: Vec<Option<String>>) {
        let at = crate::versions_ui::now();
        let (n, mut other) = (sent.len(), 0);
        for ((s, c), v) in sent.into_iter().zip(&changes.list).zip(after) {
            if let Some(rows) = self.db.rows.get_mut(source)
                && let (Some(kc), Some(col)) = (rows.column(&changes.key), rows.column(&c.column))
            {
                if let Some(kind) = rows.columns.get(col).map(|c| field_kind(c.kind)) {
                    other += usize::from(normalize(kind, v.as_deref().unwrap_or("")) != normalize(kind, c.to.as_deref().unwrap_or("")));
                }
                for r in rows.rows.iter_mut().filter(|r| r.get(kc).and_then(Option::as_ref) == Some(&c.key)) {
                    if let Some(x) = r.get_mut(col) {
                        x.clone_from(&v);
                    }
                }
            }
            // The shape shows what the database made of it; the rest waits for a refresh.
            let text = v.clone().unwrap_or_default();
            self.all_pages(&mut |_, shapes| {
                link::each_mut(shapes, &mut |x| {
                    if x.row.as_ref().is_some_and(|l| l.source == source && l.key == s.key && l.state != State::Off)
                        && !x.formulas.contains_key(&format!("data:{}", s.field))
                        && let Some(f) = x.data.iter_mut().find(|f| f.name == s.field && f.value == s.value)
                    {
                        f.value = normalize(f.kind, &text);
                    }
                });
            });
            self.table_log.push(LogLine { at: at.clone(), new: v.clone().unwrap_or_default(), ..s.line });
            self.saw(source, &s.key, &s.field, Cell { table: v, sent: Some(s.value) });
        }
        self.db.write = None;
        self.files.dirty = true;
        let mut t = self.t("db.written").replace("{}", &n.to_string());
        if other > 0 {
            t = format!("{t} {}", self.t("db.written_other").replace("{}", &other.to_string()));
        }
        self.set_status(t.clone());
        self.db.note = Some((t, if other > 0 { ORANGE } else { GREEN }));
    }

    /// Nothing was written.
    pub(crate) fn not_written(&mut self, source: &str, f: &Fail) {
        let e = self.fail_text(f);
        if let Fail::Changed(_) = f {
            // Look again: what changed there is a conflict now.
            self.start(Task::Check { source: source.into() });
        }
        match &mut self.db.write {
            Some(d) => d.error = Some(e),
            None => self.db.note = Some((e, RED)),
        }
    }

    /// The line with the changes made here, under the buttons of the window.
    pub(crate) fn write_line(&mut self, ui: &mut Ui, src: &Source) {
        if !src.write && self.table_log.is_empty() {
            return;
        }
        let lang = self.lang;
        ui.horizontal(|ui| {
            if src.write {
                let n = self.own_changes(&src.id);
                let text = RichText::new(format!("{} ({n})", tr(lang, "data.write_back")));
                let b = egui::Button::new(if n > 0 { text.color(VIOLET).strong() } else { text });
                if ui.add_enabled(n > 0 && !self.db_busy(), b).on_disabled_hover_text(tr(lang, "db.write_none")).clicked() {
                    self.start_write();
                }
            }
            if ui
                .add_enabled(!self.table_log.is_empty(), egui::Button::new(tr(lang, "db.log")))
                .on_disabled_hover_text(tr(lang, "db.log_none"))
                .clicked()
            {
                self.db.log = true;
            }
        });
    }

    pub(crate) fn write_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.db.write.take() else { return };
        let lang = self.lang;
        let comma = !self.doc.english;
        let busy = self.db_busy();
        let kinds: HashMap<String, ColKind> =
            self.db.rows.get(&d.source).map(|r| r.columns.iter().map(|c| (c.name.clone(), c.kind)).collect()).unwrap_or_default();
        let name = self.source(&d.source).map(|s| s.name.clone()).unwrap_or_default();
        let (mut open, mut ok, mut cancel, mut show) = (true, false, false, None);
        egui::Window::new(format!("{} – {name}", tr(lang, "db.write_title")))
            .id(egui::Id::new("sp_db_write"))
            .collapsible(true)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(760.0);
                if d.items.iter().any(|i| i.conflict) {
                    ui.label(RichText::new(tr(lang, "db.write_conflict_hint")).color(ORANGE));
                }
                ui.horizontal(|ui| {
                    let free = |i: &Item| i.trouble.is_none() && !i.conflict;
                    if ui.small_button(tr(lang, "db.write_all")).clicked() {
                        d.items.iter_mut().filter(|i| free(i)).for_each(|i| i.choice = Choice::Write);
                    }
                    if ui.small_button(tr(lang, "db.write_later_all")).clicked() {
                        d.items.iter_mut().filter(|i| free(i)).for_each(|i| i.choice = Choice::Later);
                    }
                });
                const W: [f32; 5] = [120.0, 120.0, 150.0, 150.0, 170.0];
                let cell = |ui: &mut Ui, w: f32, t: RichText| {
                    ui.allocate_ui_with_layout(egui::vec2(w, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(w);
                        ui.set_max_width(w);
                        ui.add(egui::Label::new(t).truncate().sense(egui::Sense::click()))
                    })
                    .inner
                };
                ui.horizontal(|ui| {
                    for (w, t) in W.iter().zip(["db.col_device", "db.col_field", "db.col_table", "db.col_drawing", "db.col_do"]) {
                        cell(ui, *w, RichText::new(tr(lang, t)).strong());
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("sp_db_write_s")
                    .max_height(260.0)
                    .min_scrolled_height(260.0)
                    .auto_shrink([false, true])
                    .show_rows(ui, 24.0, d.items.len(), |ui, range| {
                        for (k, i) in d.items.iter_mut().enumerate().skip(range.start).take(range.len()) {
                            let kind = kinds.get(&i.column).copied().unwrap_or_default();
                            let text = |v: &str| if v.is_empty() { tr(lang, "db.place_empty").to_string() } else { shown(kind, v, lang, comma) };
                            ui.horizontal(|ui| {
                                if cell(ui, W[0], RichText::new(&i.key)).on_hover_text(&i.shape).clicked() {
                                    show = Some((i.page, i.id));
                                }
                                cell(ui, W[1], RichText::new(&i.column));
                                let r = cell(
                                    ui,
                                    W[2],
                                    if i.conflict {
                                        RichText::new(text(i.now.as_deref().unwrap_or(""))).color(ORANGE)
                                    } else {
                                        RichText::new(text(i.now.as_deref().unwrap_or("")))
                                    },
                                );
                                if i.conflict {
                                    r.on_hover_text(tr(lang, "db.write_before").replace("{}", &text(i.before.as_deref().unwrap_or(""))));
                                }
                                let new = if i.calc { format!("{} ({})", text(&i.new), tr(lang, "db.calculated")) } else { text(&i.new) };
                                cell(ui, W[3], RichText::new(new.clone()).color(VIOLET)).on_hover_text(new);
                                if let Some(t) = i.trouble {
                                    cell(ui, W[4], RichText::new(tr(lang, t)).color(RED)).on_hover_text(tr(lang, t));
                                    return;
                                }
                                let word = |c: Choice| {
                                    tr(
                                        lang,
                                        match c {
                                            Choice::Ask => "db.do_ask",
                                            Choice::Write => "db.do_write",
                                            Choice::Later => "db.do_later",
                                            Choice::Table => "db.do_table",
                                        },
                                    )
                                };
                                let now = RichText::new(word(i.choice));
                                egui::ComboBox::from_id_salt(("sp_db_write_c", k))
                                    .width(W[4] - 8.0)
                                    .selected_text(if i.choice == Choice::Ask { now.color(ORANGE) } else { now })
                                    .show_ui(ui, |ui| {
                                        for c in [Choice::Write, Choice::Table, Choice::Later] {
                                            // A formula would only work it out again.
                                            if c != Choice::Table || !i.calc {
                                                ui.selectable_value(&mut i.choice, c, word(c));
                                            }
                                        }
                                    });
                            });
                        }
                    });
                if let Some(e) = &d.error {
                    ui.label(RichText::new(e.as_str()).color(RED));
                }
                ui.separator();
                let n = |c: Choice| d.items.iter().filter(|i| i.choice == c).count();
                let (write, take, ask) = (n(Choice::Write), n(Choice::Table), n(Choice::Ask));
                if ask > 0 {
                    ui.label(RichText::new(tr(lang, "db.write_open").replace("{}", &ask.to_string())).color(ORANGE));
                }
                ui.horizontal(|ui| {
                    let label = if write > 0 || take == 0 {
                        tr(lang, "db.write_go").replace("{}", &write.to_string())
                    } else {
                        tr(lang, "db.write_take").replace("{}", &take.to_string())
                    };
                    ok = ui.add_enabled(!busy && write + take > 0, egui::Button::new(RichText::new(label).strong())).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                    if busy {
                        ui.spinner();
                    }
                    ui.label(RichText::new(tr(lang, "db.write_note")).small().weak());
                });
            });
        if ok {
            self.do_write(&d);
        } else if open && !cancel {
            self.db.write = Some(d);
        }
        if let Some((p, id)) = show {
            self.show_hit(&crate::textui::Hit { at: crate::textui::Where::Shape(p, id, Vec::new()), a: 0, b: 0 });
        }
    }

    /// The log as a table, oldest first.
    fn log_table(&self) -> Table {
        let head = ["db.log_at", "db.log_who", "db.log_table", "db.col_device", "db.log_shape", "db.col_field", "db.log_old", "db.log_new"];
        let mut t = Table { rows: vec![head.iter().map(|h| self.t(h)).collect()] };
        t.rows.extend(
            self.table_log.iter().map(|l| [&l.at, &l.who, &l.table, &l.key, &l.shape, &l.column, &l.old, &l.new].map(String::clone).to_vec()),
        );
        t
    }

    pub(crate) fn log_window(&mut self, ctx: &egui::Context) {
        if !self.db.log {
            return;
        }
        let lang = self.lang;
        let (mut open, mut save) = (true, false);
        egui::Window::new(tr(lang, "db.log_title"))
            .id(egui::Id::new("sp_db_log"))
            .collapsible(true)
            .resizable(true)
            .default_size(egui::vec2(860.0, 320.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    save = ui.add_enabled(!self.table_log.is_empty(), egui::Button::new(tr(lang, "db.log_save"))).clicked();
                    ui.label(RichText::new(tr(lang, "db.log_note")).small().weak());
                });
                let t = self.log_table();
                const W: [f32; 8] = [120.0, 140.0, 90.0, 90.0, 100.0, 100.0, 90.0, 90.0];
                let line = |ui: &mut Ui, r: &[String], strong: bool| {
                    ui.horizontal(|ui| {
                        for (w, v) in W.iter().zip(r) {
                            ui.allocate_ui_with_layout(egui::vec2(*w, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(*w);
                                ui.set_max_width(*w);
                                let t = RichText::new(v.as_str());
                                ui.add(egui::Label::new(if strong { t.strong() } else { t }).truncate()).on_hover_text(v);
                            });
                        }
                    });
                };
                egui::ScrollArea::horizontal().id_salt("sp_db_log_h").show(ui, |ui| {
                    line(ui, t.rows.first().map_or(&[][..], Vec::as_slice), true);
                    // The newest on top.
                    let n = t.rows.len().saturating_sub(1);
                    egui::ScrollArea::vertical().id_salt("sp_db_log_v").auto_shrink([false, false]).show_rows(ui, 18.0, n, |ui, range| {
                        for k in range {
                            line(ui, t.rows.get(n - k).map_or(&[][..], Vec::as_slice), false);
                        }
                    });
                });
            });
        self.db.log = open;
        if save {
            let t = self.log_table();
            let title = self.t("db.log_title");
            self.save_table_as(&t, table::Kind::Csv, &self.t("db.log_file"), &title);
        }
    }
}
