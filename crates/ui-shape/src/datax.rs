//! Shape data II (1.9): export to and import from Excel, LibreOffice and CSV, and reports (as a
//! file or as a table on the page).

use egui::{RichText, Ui};

use crate::dataui::{Census, Item, item_field};
use crate::docfile::FileAsk;
use crate::shapes::{DataField, Kind, Shape, data_name};
use crate::table::{self, ReportDef, Table};
use crate::{ShapeApp, tr};

/// Name of the hidden field that marks a report table on the page.
const REPORT_MARK: &str = "_Bericht";

/// The special report columns.
const SPECIAL: [&str; 5] = ["@page", "@id", "@name", "@master", "@layers"];

/// State of the windows of this module.
#[derive(Default)]
pub(crate) struct DataxUi {
    /// The format of exports and reports as files (kept in the settings).
    pub kind: table::Kind,
    export: Option<ExportDlg>,
    import: Option<ImportPlan>,
    report: Option<ReportDlg>,
}

#[derive(Clone)]
struct ExportDlg {
    /// 0 drawing, 1 page, 2 selection.
    scope: u8,
    with_empty: bool,
}

/// What an import will change.
#[derive(Clone, Default)]
struct ImportPlan {
    file: String,
    /// Per shape: page, id, new name, (field name or new, label, value, new field).
    changes: Vec<(usize, u64, Option<String>, Vec<(String, String, String, bool)>)>,
    values: usize,
    new_fields: usize,
    /// Rows (1 = first data row) without a matching shape.
    skipped: Vec<usize>,
}

#[derive(Clone)]
struct ReportDlg {
    list: Vec<ReportDef>,
    at: usize,
}

/// Find shape `id` among `shapes` and their members.
pub(crate) fn find_mut(shapes: &mut [Shape], id: u64) -> Option<&mut Shape> {
    for s in shapes {
        if s.id == id {
            return Some(s);
        }
        if let Some(x) = find_mut(&mut s.children, id) {
            return Some(x);
        }
    }
    None
}

pub(crate) fn find<'a>(shapes: &'a [Shape], id: u64) -> Option<&'a Shape> {
    for s in shapes {
        if s.id == id {
            return Some(s);
        }
        if let Some(x) = find(&s.children, id) {
            return Some(x);
        }
    }
    None
}

/// A typed value as the field keeps it (numbers with a point, dates as Visio writes them).
pub(crate) fn normalize(kind: i32, typed: &str) -> String {
    match kind {
        2 | 6 | 7 => {
            typed.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| typed.to_string(), |x| format!("{x}"))
        }
        3 => {
            let t = typed.trim().to_lowercase();
            if t.is_empty() {
                String::new()
            } else if matches!(t.as_str(), "true" | "1" | "wahr" | "ja" | "yes" | "x") {
                "TRUE".into()
            } else {
                "FALSE".into()
            }
        }
        5 => crate::formula::parse_date(typed).map_or_else(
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
    }
}

/// The heading of a field column: its label, with the name when two fields share a label.
fn heading(d: &DataField, all: &[DataField]) -> String {
    let label = if d.label.trim().is_empty() { d.name.clone() } else { d.label.trim().to_string() };
    let twice = all
        .iter()
        .filter(|x| x.name != d.name && (if x.label.trim().is_empty() { &x.name } else { x.label.trim() }).eq_ignore_ascii_case(&label))
        .count()
        > 0;
    if twice { format!("{label} ({})", d.name) } else { label }
}

impl ShapeApp {
    /// Run a command of this module; false if it is not one.
    pub(crate) fn run_datax(&mut self, id: &str) -> bool {
        match id {
            "data.export" => self.tdatax.export = Some(ExportDlg { scope: if self.sel.is_empty() { 0 } else { 2 }, with_empty: false }),
            "data.import" => self.start_import(),
            "data.link" => self.open_db(),
            "data.refresh" => {
                if self.sources.is_empty() {
                    self.open_db();
                } else {
                    self.refresh_sources();
                }
            }
            "data.write_back" => self.start_write(),
            "data.report" => {
                let list = self.reports.clone();
                self.tdatax.report = Some(ReportDlg { list, at: 0 });
            }
            _ => return false,
        }
        true
    }

    /// The windows of this module.
    pub(crate) fn datax_windows(&mut self, ctx: &egui::Context) {
        self.export_window(ctx);
        self.import_window(ctx);
        self.report_window(ctx);
    }

    /// The ids of the selected shapes and their members.
    fn selected_all(&self) -> Vec<u64> {
        fn add(s: &Shape, out: &mut Vec<u64>) {
            out.push(s.id);
            for c in &s.children {
                add(c, out);
            }
        }
        let mut out = Vec::new();
        for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
            add(s, &mut out);
        }
        out
    }

    /// The shapes of scope `scope` (0 drawing, 1 page, 2 selection).
    pub(crate) fn scoped_items(&self, census: &Census, scope: u8) -> Vec<Item> {
        let sel = self.selected_all();
        census
            .items
            .iter()
            .filter(|i| match scope {
                1 => i.page == self.current,
                2 => i.page == self.current && sel.contains(&i.id),
                _ => true,
            })
            .cloned()
            .collect()
    }

    fn file_stem(&self) -> String {
        self.files
            .path
            .as_ref()
            .or(self.files.imported.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| self.t("file.untitled"))
    }

    fn table_filters(&self) -> Vec<(String, Vec<String>)> {
        vec![
            (self.t("datax.filter_xlsx"), vec!["xlsx".into()]),
            (self.t("datax.filter_ods"), vec!["ods".into()]),
            (self.t("datax.filter_csv"), vec!["csv".into()]),
        ]
    }

    /// The text id of a file format.
    fn kind_text(k: table::Kind) -> &'static str {
        match k {
            table::Kind::Xlsx => "datax.filter_xlsx",
            table::Kind::Ods => "datax.filter_ods",
            table::Kind::Csv => "datax.filter_csv",
        }
    }

    /// The choice of the file format.
    fn kind_choice(ui: &mut Ui, lang: crate::Lang, kind: &mut table::Kind, salt: &str) {
        let shown = format!("{} (.{})", tr(lang, Self::kind_text(*kind)), kind.ext());
        egui::ComboBox::from_id_salt(salt).width(190.0).selected_text(shown).show_ui(ui, |ui| {
            for k in [table::Kind::Xlsx, table::Kind::Ods, table::Kind::Csv] {
                ui.selectable_value(kind, k, format!("{} (.{})", tr(lang, Self::kind_text(k)), k.ext()));
            }
        });
    }

    /// Save `t` in the format chosen before, in a file the user picks.
    fn save_table(&mut self, t: &Table, name: &str, title: &str) {
        self.save_table_as(t, self.tdatax.kind, name, title);
    }

    pub(crate) fn save_table_as(&mut self, t: &Table, kind: table::Kind, name: &str, title: &str) {
        let dir = self.files.path.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
        let filters = vec![(self.t(Self::kind_text(kind)), vec![kind.ext().to_string()])];
        let ask = FileAsk { save: true, title: title.to_string(), dir, name: format!("{name}.{}", kind.ext()), filters };
        let Some(path) = self.ask_file(&ask) else { return };
        // The chosen format gets its ending (unless it is there already).
        let typed = path.extension().and_then(|e| table::Kind::from_ext(&e.to_string_lossy()));
        let path = if typed == Some(kind) { path } else { std::path::PathBuf::from(format!("{}.{}", path.display(), kind.ext())) };
        match table::write(t, kind, &self.t("datax.sheet")).and_then(|b| crate::doc::save_file(&path, &b, &crate::doc::Backup::None).map(|_| ())) {
            Ok(()) => self.set_status(format!("{}: {}", self.t("datax.saved"), path.display())),
            Err(e) => self.set_status(format!("{}: {e}", self.t("datax.failed"))),
        }
    }

    /// The table of the shape data of scope `scope`.
    fn export_table(&self, scope: u8, with_empty: bool) -> Table {
        let census = self.census();
        let items: Vec<Item> = self.scoped_items(&census, scope).into_iter().filter(|i| with_empty || !i.data.is_empty()).collect();
        let mut fields: Vec<DataField> = Vec::new();
        for i in &items {
            for d in &i.data {
                if !fields.iter().any(|f| f.name == d.name) {
                    fields.push(d.clone());
                }
            }
        }
        let mut head = vec![self.t("datax.col_page"), "ID".to_string(), self.t("datax.col_name"), "Master".to_string()];
        head.extend(fields.iter().map(|f| heading(f, &fields)));
        let mut rows = vec![head];
        for i in &items {
            let mut r = vec![i.page_name.clone(), i.id.to_string(), i.name.clone(), i.master.clone()];
            r.extend(fields.iter().map(|f| i.data.iter().find(|d| d.name == f.name).map(|d| d.value.clone()).unwrap_or_default()));
            rows.push(r);
        }
        Table { rows }
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tdatax.export.clone() else { return };
        let lang = self.lang;
        let (mut go, mut cancel, mut open) = (false, false, true);
        let mut kind = self.tdatax.kind;
        egui::Window::new(tr(lang, "data.export")).id(egui::Id::new("sp_data_export")).collapsible(false).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                Self::scope_choice(ui, lang, &mut d.scope, !self.sel.is_empty());
                ui.checkbox(&mut d.with_empty, tr(lang, "datax.with_empty"));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(lang, "datax.format")).strong());
                    Self::kind_choice(ui, lang, &mut kind, "sp_export_kind");
                });
                ui.label(RichText::new(tr(lang, "datax.export_hint")).small().weak());
                ui.separator();
                ui.horizontal(|ui| {
                    go = ui.button(tr(lang, "datax.export_go")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            },
        );
        self.tdatax.kind = kind;
        if go {
            let t = self.export_table(d.scope, d.with_empty);
            let name = format!("{}_{}", self.file_stem(), self.t("datax.sheet"));
            self.save_table(&t, &name, &self.t("data.export"));
        }
        self.tdatax.export = if go || cancel || !open { None } else { Some(d) };
    }

    pub(crate) fn scope_choice(ui: &mut Ui, lang: crate::Lang, scope: &mut u8, any_sel: bool) {
        ui.label(RichText::new(tr(lang, "datax.scope")).strong());
        ui.radio_value(scope, 0, tr(lang, "datax.scope_doc"));
        ui.radio_value(scope, 1, tr(lang, "datax.scope_page"));
        ui.add_enabled_ui(any_sel, |ui| ui.radio_value(scope, 2, tr(lang, "datax.scope_sel")));
    }

    fn start_import(&mut self) {
        let dir = self.files.path.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
        let mut filters = vec![(self.t("datax.filter_all"), vec!["xlsx".into(), "ods".into(), "csv".into()])];
        filters.extend(self.table_filters());
        let ask = FileAsk { save: false, title: self.t("data.import"), dir, name: String::new(), filters };
        let Some(path) = self.ask_file(&ask) else { return };
        let kind = path.extension().and_then(|e| table::Kind::from_ext(&e.to_string_lossy())).unwrap_or(table::Kind::Csv);
        let t = match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| table::read(&b, kind)) {
            Ok(t) => t,
            Err(e) => {
                self.set_status(format!("{}: {e}", self.t("datax.failed")));
                return;
            }
        };
        let mut plan = self.plan_import(&t);
        plan.file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.tdatax.import = Some(plan);
    }

    /// What importing table `t` would change.
    fn plan_import(&self, t: &Table) -> ImportPlan {
        let mut plan = ImportPlan::default();
        let Some(head) = t.rows.first() else { return plan };
        let low: Vec<String> = head.iter().map(|h| h.trim().to_lowercase()).collect();
        let col = |names: &[&str]| low.iter().position(|h| names.contains(&h.as_str()));
        let (c_page, c_id, c_name, c_master) = (col(&["seite", "page"]), col(&["id"]), col(&["name"]), col(&["master"]));
        let fixed = [c_page, c_id, c_name, c_master];
        for (n, row) in t.rows.iter().enumerate().skip(1) {
            let cell = |c: Option<usize>| c.and_then(|c| row.get(c)).map(|v| v.trim().to_string()).unwrap_or_default();
            let Some(id) = cell(c_id).parse::<f64>().ok().filter(|x| *x >= 0.0).map(|x| x as u64) else {
                plan.skipped.push(n);
                continue;
            };
            let page_name = cell(c_page);
            // The page by its name; without one, the shape is looked for on every page.
            let pages: Vec<usize> =
                (0..self.pages.len()).filter(|i| page_name.is_empty() || self.pages.get(*i).is_some_and(|p| p.name == page_name)).collect();
            let found = pages.into_iter().find_map(|i| {
                let shapes = if i == self.current { &self.shapes } else { &self.pages.get(i)?.shapes };
                find(shapes, id).map(|s| (i, s))
            });
            let Some((pi, s)) = found else {
                plan.skipped.push(n);
                continue;
            };
            let mut ch: Vec<(String, String, String, bool)> = Vec::new();
            let mut new_names: Vec<String> = Vec::new();
            for (k, h) in head.iter().enumerate() {
                if fixed.contains(&Some(k)) || h.trim().is_empty() {
                    continue;
                }
                let v = row.get(k).cloned().unwrap_or_default();
                let h = h.trim();
                let f = s
                    .data
                    .iter()
                    .find(|d| heading(d, &s.data).eq_ignore_ascii_case(h))
                    .or_else(|| s.data.iter().find(|d| d.name.eq_ignore_ascii_case(h) || d.label.trim().eq_ignore_ascii_case(h)));
                match f {
                    // What a linked table fills in is changed there.
                    Some(d) if self.field_locked(s, &d.name) => {}
                    Some(d) => {
                        let nv = normalize(d.kind, &v);
                        if nv != d.value {
                            ch.push((d.name.clone(), d.label.clone(), nv, false));
                            plan.values += 1;
                        }
                    }
                    None if !v.trim().is_empty() => {
                        let base = data_name(h);
                        let mut name = base.clone();
                        let mut k2 = 2;
                        while s.data.iter().any(|d| d.name.eq_ignore_ascii_case(&name)) || new_names.contains(&name) {
                            name = format!("{base}_{k2}");
                            k2 += 1;
                        }
                        new_names.push(name.clone());
                        ch.push((name, h.to_string(), v, true));
                        plan.values += 1;
                        plan.new_fields += 1;
                    }
                    None => {}
                }
            }
            let name = cell(c_name);
            let rename = (!name.is_empty() && name != self.shape_name(s)).then_some(name);
            if !ch.is_empty() || rename.is_some() {
                plan.changes.push((pi, id, rename, ch));
            }
        }
        plan
    }

    fn import_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.tdatax.import.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        egui::Window::new(tr(lang, "data.import")).id(egui::Id::new("sp_data_import")).collapsible(false).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.label(RichText::new(&p.file).strong());
                egui::Grid::new("sp_import_g").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label(tr(lang, "datax.n_shapes"));
                    ui.label(p.changes.len().to_string());
                    ui.end_row();
                    ui.label(tr(lang, "datax.n_values"));
                    ui.label(p.values.to_string());
                    ui.end_row();
                    ui.label(tr(lang, "datax.n_new"));
                    ui.label(p.new_fields.to_string());
                    ui.end_row();
                    ui.label(tr(lang, "datax.n_skipped"));
                    let rows: Vec<String> = p.skipped.iter().take(20).map(|r| (r + 1).to_string()).collect();
                    let more = if p.skipped.len() > 20 { " …" } else { "" };
                    ui.label(if p.skipped.is_empty() {
                        "0".to_string()
                    } else {
                        format!("{} ({} {}{more})", p.skipped.len(), tr(lang, "datax.rows"), rows.join(", "))
                    });
                    ui.end_row();
                });
                ui.label(RichText::new(tr(lang, "datax.import_hint")).small().weak());
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.add_enabled(!p.changes.is_empty(), egui::Button::new(tr(lang, "datax.import_go"))).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            },
        );
        if ok {
            self.apply_import(&p);
        }
        self.tdatax.import = if ok || cancel || !open { None } else { Some(p) };
    }

    fn apply_import(&mut self, p: &ImportPlan) {
        let mut pages: Vec<usize> = p.changes.iter().map(|c| c.0).collect();
        pages.sort_unstable();
        pages.dedup();
        for i in pages {
            if i == self.current {
                self.remember();
            } else if let Some(e) = self.pages.get_mut(i) {
                e.history.push(e.shapes.clone());
            }
        }
        for (pi, id, rename, ch) in &p.changes {
            let shapes = if *pi == self.current {
                &mut self.shapes
            } else {
                match self.pages.get_mut(*pi) {
                    Some(e) => &mut e.shapes,
                    None => continue,
                }
            };
            let Some(s) = find_mut(shapes, *id) else { continue };
            if let Some(n) = rename {
                s.name = Some(n.chars().take(200).collect());
            }
            for (name, label, value, new) in ch {
                if *new {
                    s.data.push(DataField { name: name.clone(), label: label.clone(), value: value.clone(), ..Default::default() });
                } else if let Some(f) = s.data.iter_mut().find(|d| d.name == *name) {
                    f.value = value.clone();
                }
            }
        }
        self.set_status(self.t("datax.imported").replace("{}", &p.changes.len().to_string()));
    }

    /// The names of all fields in the drawing with their labels.
    fn all_fields(census: &Census) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = Vec::new();
        for i in &census.items {
            for d in &i.data {
                if !d.name.starts_with('_') && !v.iter().any(|(n, _)| *n == d.name) {
                    v.push((d.name.clone(), if d.label.trim().is_empty() { d.name.clone() } else { d.label.clone() }));
                }
            }
        }
        v
    }

    fn column_title(&self, c: &str, fields: &[(String, String)]) -> String {
        match c {
            "@page" => self.t("datax.col_page"),
            "@id" => "ID".into(),
            "@name" => self.t("datax.col_name"),
            "@master" => "Master".into(),
            "@layers" => self.t("datax.col_layers"),
            "@count" => self.t("datax.col_count"),
            f => fields.iter().find(|(n, _)| n == f).map_or_else(|| f.to_string(), |(_, l)| l.clone()),
        }
    }

    /// The table of report `r`.
    pub(crate) fn report_table(&self, r: &ReportDef) -> Table {
        let census = self.census();
        let fields = Self::all_fields(&census);
        let items: Vec<Item> = self
            .scoped_items(&census, r.scope)
            .into_iter()
            .filter(|i| !i.data.iter().any(|d| d.name == REPORT_MARK))
            .filter(|i| r.master.trim().is_empty() || i.master.eq_ignore_ascii_case(r.master.trim()))
            .filter(|i| r.layer.trim().is_empty() || i.layers.iter().any(|l| l.eq_ignore_ascii_case(r.layer.trim())))
            .filter(|i| r.field.trim().is_empty() || item_field(i, &r.field).is_some_and(|d| d.value.trim().eq_ignore_ascii_case(r.value.trim())))
            .collect();
        let value = |i: &Item, c: &str| -> String {
            match c {
                "@page" => i.page_name.clone(),
                "@id" => i.id.to_string(),
                "@name" => i.name.clone(),
                "@master" => i.master.clone(),
                "@layers" => i.layers.join(", "),
                f => item_field(i, f).map(|d| d.value.clone()).unwrap_or_default(),
            }
        };
        let cols: Vec<String> = r.columns.iter().filter(|c| !c.trim().is_empty()).cloned().collect();
        // Shapes with nothing in the field columns (or in the column summed up by) stay out.
        let field_cols: Vec<&String> = cols.iter().filter(|c| !c.starts_with('@')).collect();
        let items: Vec<Item> = items
            .into_iter()
            .filter(|i| field_cols.is_empty() || field_cols.iter().any(|c| item_field(i, c).is_some_and(|d| !d.value.trim().is_empty())))
            .filter(|i| r.group_by.trim().is_empty() || !value(i, &r.group_by).trim().is_empty())
            .collect();
        if r.group_by.trim().is_empty() {
            let mut rows = vec![cols.iter().map(|c| self.column_title(c, &fields)).collect::<Vec<_>>()];
            for i in &items {
                rows.push(cols.iter().map(|c| value(i, c)).collect());
            }
            return Table { rows };
        }
        // Summed up: the group column, the count, and the sums of the number columns.
        let g = r.group_by.clone();
        let nums: Vec<String> = cols
            .iter()
            .filter(|c| **c != g && !c.starts_with('@'))
            .filter(|c| {
                items.iter().any(|i| {
                    item_field(i, c)
                        .is_some_and(|d| matches!(d.kind, 2 | 6 | 7) || (!d.value.trim().is_empty() && d.value.trim().parse::<f64>().is_ok()))
                })
            })
            .cloned()
            .collect();
        let mut head = vec![self.column_title(&g, &fields), self.column_title("@count", &fields)];
        head.extend(nums.iter().map(|c| format!("{} ({})", self.column_title(c, &fields), self.t("datax.sum"))));
        let mut groups: Vec<(String, usize, Vec<f64>)> = Vec::new();
        for i in &items {
            let key = value(i, &g);
            let add: Vec<f64> =
                nums.iter().map(|c| item_field(i, c).and_then(|d| d.value.trim().replace(',', ".").parse::<f64>().ok()).unwrap_or(0.0)).collect();
            match groups.iter_mut().find(|x| x.0 == key) {
                Some(x) => {
                    x.1 += 1;
                    for (a, b) in x.2.iter_mut().zip(&add) {
                        *a += b;
                    }
                }
                None => groups.push((key, 1, add)),
            }
        }
        let mut rows = vec![head];
        for (k, n, sums) in groups {
            let mut row = vec![k, n.to_string()];
            row.extend(sums.iter().map(|x| crate::formula::format_value(&crate::formula::Value::Num(*x), "", false)));
            rows.push(row);
        }
        Table { rows }
    }

    /// Report `r` as a table of shapes on the current page: where it stood before, else in the
    /// middle of the page.
    fn report_on_page(&mut self, r: &ReportDef) {
        let t = self.report_table(r);
        let size = self.default_style.text.size_mm().max(2.0);
        let row_h = (size * 1.9).max(6.0);
        let ncols = t.rows.iter().map(Vec::len).max().unwrap_or(0);
        if ncols == 0 {
            return;
        }
        let widths: Vec<f64> = (0..ncols)
            .map(|c| t.rows.iter().map(|r| r.get(c).map_or(0, |v| v.chars().count())).max().unwrap_or(0) as f64 * size * 0.62 + 4.0)
            .map(|w| w.clamp(12.0, 90.0))
            .collect();
        self.remember();
        let mut cells: Vec<Shape> = Vec::new();
        let mut y = 0.0;
        for (ri, row) in t.rows.iter().enumerate() {
            let mut x = 0.0;
            for (c, w) in widths.iter().enumerate() {
                let id = self.new_id();
                let mut s = Shape::from_drag(id, Kind::Rect, (x, y - row_h), (x + w, y));
                s.style = self.default_style.clone();
                s.style.fill = Some(if ri == 0 { [225, 225, 225] } else { [255, 255, 255] });
                s.style.text.bold = ri == 0;
                s.text = row.get(c).cloned().unwrap_or_default();
                cells.push(s);
                x += w;
            }
            y -= row_h;
        }
        let gid = self.new_id();
        let mut g = Shape::group(gid, cells);
        g.name = Some(format!("{}: {}", self.t("data.report").trim_end_matches('…'), r.name));
        g.data.push(DataField { name: REPORT_MARK.into(), label: REPORT_MARK.into(), value: r.name.clone(), invisible: true, ..Default::default() });
        let b = g.bounds();
        let at = self.shapes.iter().position(|s| s.data.iter().any(|d| d.name == REPORT_MARK && d.value == r.name));
        let target = match at.and_then(|i| self.shapes.get(i)) {
            Some(old) => {
                let ob = old.bounds();
                (ob.0, ob.3)
            }
            None => {
                let (pw, ph) = self.page.size_mm();
                let (pw, ph) = (f64::from(pw), f64::from(ph));
                (pw / 2.0 - (b.2 - b.0) / 2.0, ph / 2.0 + (b.3 - b.1) / 2.0)
            }
        };
        g.shift((target.0 - b.0, target.1 - b.3));
        self.on_active_layer(&mut g);
        let id = g.id;
        match at {
            Some(i) => {
                if let Some(slot) = self.shapes.get_mut(i) {
                    *slot = g;
                }
            }
            None => self.shapes.push(g),
        }
        self.sel = vec![id];
        self.set_status(self.t("datax.report_placed"));
    }

    fn report_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tdatax.report.clone() else { return };
        let lang = self.lang;
        let census = self.census();
        let fields = Self::all_fields(&census);
        let masters: Vec<String> = {
            let mut v: Vec<String> = census.items.iter().map(|i| i.master.clone()).filter(|m| !m.is_empty()).collect();
            v.sort();
            v.dedup();
            v
        };
        let layers: Vec<String> = {
            let mut v: Vec<String> = census.items.iter().flat_map(|i| i.layers.clone()).collect();
            v.sort();
            v.dedup();
            v
        };
        let any_sel = !self.sel.is_empty();
        let mut kind = self.tdatax.kind;
        let (mut close, mut open) = (false, true);
        let mut run: Option<(ReportDef, bool)> = None;
        egui::Window::new(tr(lang, "datax.report_title"))
            .id(egui::Id::new("sp_data_report"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        for (i, r) in d.list.iter().enumerate() {
                            if ui.selectable_label(d.at == i, &r.name).clicked() {
                                d.at = i;
                            }
                        }
                        if d.list.is_empty() {
                            ui.label(RichText::new(tr(lang, "datax.no_reports")).small().weak());
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button(tr(lang, "data.new_set")).clicked() {
                                let base = tr(lang, "datax.report_prefix").to_string();
                                let name = (1..1000).map(|k| format!("{base} {k}")).find(|n| !d.list.iter().any(|r| r.name == *n)).unwrap_or(base);
                                d.list.push(ReportDef { name, columns: vec!["@master".into()], group_by: "@master".into(), ..Default::default() });
                                d.at = d.list.len() - 1;
                            }
                            if ui.add_enabled(d.at < d.list.len(), egui::Button::new(tr(lang, "data.remove")).small()).clicked() {
                                d.list.remove(d.at);
                                d.at = d.at.min(d.list.len().saturating_sub(1));
                            }
                        });
                    });
                    ui.add_space(12.0);
                    let Some(r) = d.list.get_mut(d.at) else { return };
                    ui.vertical(|ui| {
                        egui::Grid::new("sp_report_g").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                            ui.label(tr(lang, "data.set_name"));
                            ui.add(egui::TextEdit::singleline(&mut r.name).desired_width(220.0));
                            ui.end_row();
                            ui.label(tr(lang, "datax.scope"));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut r.scope, 0, tr(lang, "datax.scope_doc"));
                                ui.radio_value(&mut r.scope, 1, tr(lang, "datax.scope_page"));
                                ui.add_enabled_ui(any_sel, |ui| ui.radio_value(&mut r.scope, 2, tr(lang, "datax.scope_sel")));
                            });
                            ui.end_row();
                            let any = tr(lang, "datax.any").to_string();
                            ui.label(tr(lang, "datax.only_master"));
                            egui::ComboBox::from_id_salt("sp_rep_master")
                                .width(220.0)
                                .selected_text(if r.master.is_empty() { any.clone() } else { r.master.clone() })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut r.master, String::new(), &any);
                                    for m in &masters {
                                        ui.selectable_value(&mut r.master, m.clone(), m);
                                    }
                                });
                            ui.end_row();
                            ui.label(tr(lang, "datax.only_layer"));
                            egui::ComboBox::from_id_salt("sp_rep_layer")
                                .width(220.0)
                                .selected_text(if r.layer.is_empty() { any.clone() } else { r.layer.clone() })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut r.layer, String::new(), &any);
                                    for l in &layers {
                                        ui.selectable_value(&mut r.layer, l.clone(), l);
                                    }
                                });
                            ui.end_row();
                            ui.label(tr(lang, "datax.only_field"));
                            ui.horizontal(|ui| {
                                let shown = if r.field.is_empty() {
                                    any.clone()
                                } else {
                                    fields.iter().find(|(n, _)| *n == r.field).map_or_else(|| r.field.clone(), |(_, l)| l.clone())
                                };
                                egui::ComboBox::from_id_salt("sp_rep_field").width(120.0).selected_text(shown).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut r.field, String::new(), &any);
                                    for (n, l) in &fields {
                                        ui.selectable_value(&mut r.field, n.clone(), l);
                                    }
                                });
                                ui.label("=");
                                ui.add_enabled(!r.field.is_empty(), egui::TextEdit::singleline(&mut r.value).desired_width(90.0));
                            });
                            ui.end_row();
                        });
                        ui.separator();
                        ui.label(RichText::new(tr(lang, "datax.columns")).strong());
                        let avail: Vec<String> = SPECIAL.iter().map(|s| (*s).to_string()).chain(fields.iter().map(|(n, _)| n.clone())).collect();
                        egui::ScrollArea::vertical().auto_shrink([false, true]).id_salt("sp_rep_cols").max_height(160.0).show(ui, |ui| {
                            egui::Grid::new("sp_rep_cols_g").num_columns(2).show(ui, |ui| {
                                for (k, c) in avail.iter().enumerate() {
                                    let mut on = r.columns.contains(c);
                                    if ui.checkbox(&mut on, self.column_title(c, &fields)).changed() {
                                        if on {
                                            r.columns.push(c.clone());
                                            // In the order of the list.
                                            r.columns.sort_by_key(|x| avail.iter().position(|a| a == x).unwrap_or(usize::MAX));
                                        } else {
                                            r.columns.retain(|x| x != c);
                                            if r.group_by == *c {
                                                r.group_by.clear();
                                            }
                                        }
                                    }
                                    if k % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(tr(lang, "datax.group_by"));
                            let none = tr(lang, "datax.no_group").to_string();
                            let shown = if r.group_by.is_empty() { none.clone() } else { self.column_title(&r.group_by, &fields) };
                            egui::ComboBox::from_id_salt("sp_rep_group").width(160.0).selected_text(shown).show_ui(ui, |ui| {
                                ui.selectable_value(&mut r.group_by, String::new(), &none);
                                for c in &r.columns.clone() {
                                    ui.selectable_value(&mut r.group_by, c.clone(), self.column_title(c, &fields));
                                }
                            });
                        });
                        ui.label(RichText::new(tr(lang, "datax.group_hint")).small().weak());
                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!r.columns.is_empty(), egui::Button::new(tr(lang, "datax.to_file"))).clicked() {
                                run = Some((r.clone(), false));
                            }
                            Self::kind_choice(ui, lang, &mut kind, "sp_report_kind");
                            if ui
                                .add_enabled(!r.columns.is_empty(), egui::Button::new(tr(lang, "datax.to_page")))
                                .on_hover_text(tr(lang, "datax.to_page_tip"))
                                .clicked()
                            {
                                run = Some((r.clone(), true));
                            }
                        });
                    });
                });
                ui.separator();
                close = ui.button(tr(lang, "datax.close")).clicked();
            });
        self.tdatax.kind = kind;
        // Reports are kept in the drawing as they are set here.
        if self.reports != d.list {
            self.reports = d.list.clone();
        }
        if let Some((r, page)) = run {
            if page {
                self.report_on_page(&r);
            } else {
                let t = self.report_table(&r);
                self.save_table(&t, &format!("{}_{}", self.file_stem(), r.name), &self.t("data.report"));
            }
        }
        self.tdatax.report = if close || !open { None } else { Some(d) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(a: &mut ShapeApp, typ: &str, kw: &str) -> u64 {
        let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        s.master = Some("m1".into());
        s.data = vec![
            DataField { name: "Typ".into(), label: "Typ".into(), value: typ.into(), ..Default::default() },
            DataField { name: "Leistung".into(), label: "Leistung".into(), kind: 2, value: kw.into(), ..Default::default() },
        ];
        a.add_shape(s, false);
        a.shapes.last().map_or(0, |s| s.id)
    }

    #[test]
    fn counting_reports_and_import() {
        let mut a = ShapeApp::new("x", crate::Lang::De);
        a.doc_masters.push(crate::stencil::Master {
            id: "m1".into(),
            name: "Kamera".into(),
            shape: Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (1.0, 1.0)),
        });
        let c1 = cam(&mut a, "Kamera", "2.5");
        cam(&mut a, "Kamera", "1.5");
        cam(&mut a, "Monitor", "10");
        // A text field that counts and sums.
        let mut t = Shape::from_drag(0, Kind::Rect, (50.0, 0.0), (90.0, 10.0));
        let mut text = String::new();
        t.rich.insert_field(
            &mut text,
            0,
            "?",
            crate::rich::TextField {
                id: 1,
                formula: "COUNT(\"Kamera\") & \"/\" & COUNTIF(\"Typ\"; \"kamera\") & \"/\" & SUMIF(\"Leistung\"; \"Typ\"; \"Kamera\")".into(),
                format: String::new(),
            },
        );
        t.text = text;
        a.add_shape(t, false);
        a.refresh_fields();
        assert_eq!(a.shapes.last().map(|s| s.text.as_str()), Some("3/2/4"));
        // The new names: kinds, a field of another shape by its name, drawing properties.
        let mut t2 = Shape::from_drag(0, Kind::Rect, (50.0, 20.0), (90.0, 30.0));
        let mut text = String::new();
        let formula = format!("COUNTKIND(\"Rechteck\") & \"/\" & PROP(\"Typ\"; \"Kamera.{c1}\") & \"/\" & PAGEPROPERTY(\"pages\") & \"/\" & DOCPROPERTY(\"filename\")");
        t2.rich.insert_field(&mut text, 0, "?", crate::rich::TextField { id: 1, formula, format: String::new() });
        t2.text = text;
        a.add_shape(t2, false);
        a.refresh_fields();
        assert_eq!(a.shapes.last().map(|s| s.text.as_str()), Some("5/Kamera/1/"));
        // A bill of materials by type.
        let r = ReportDef { name: "B".into(), columns: vec!["Typ".into(), "Leistung".into()], group_by: "Typ".into(), ..Default::default() };
        let tb = a.report_table(&r);
        assert_eq!(tb.rows.len(), 3, "{:?}", tb.rows);
        assert_eq!(tb.rows[1], vec!["Kamera".to_string(), "2".into(), "4".into()]);
        // Export and import: a changed value and a new column.
        let mut ex = a.export_table(0, false);
        assert_eq!(ex.rows[0][4], "Typ");
        let row = ex.rows.iter().position(|r| r.get(1) == Some(&c1.to_string())).unwrap_or(0);
        ex.rows[row][5] = "3,5".into();
        ex.rows[0].push("Ort".into());
        ex.rows[row].push("Halle 1".into());
        let plan = a.plan_import(&ex);
        assert_eq!((plan.changes.len(), plan.values, plan.new_fields), (1, 2, 1));
        a.apply_import(&plan);
        let s = a.shapes.iter().find(|s| s.id == c1).cloned().unwrap_or_else(|| Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (1.0, 1.0)));
        assert_eq!(s.data.iter().find(|d| d.name == "Leistung").map(|d| d.value.as_str()), Some("3.5"));
        assert_eq!(s.data.iter().find(|d| d.name == "Ort").map(|d| d.value.as_str()), Some("Halle 1"));
        // On the page as a table, renewed in place.
        a.report_on_page(&r);
        let n = a.shapes.len();
        a.report_on_page(&r);
        assert_eq!(a.shapes.len(), n);
    }

    #[test]
    fn values_are_kept_as_visio_keeps_them() {
        assert_eq!(normalize(2, "12,50"), "12.5");
        assert_eq!(normalize(2, "viele"), "viele");
        assert_eq!(normalize(3, "Ja"), "TRUE");
        assert_eq!(normalize(3, "nein"), "FALSE");
        assert_eq!(normalize(5, "09.12.2026"), "2026-12-09");
        assert_eq!(normalize(0, " so "), " so ");
        let a = DataField { name: "A".into(), label: "Typ".into(), ..Default::default() };
        let b = DataField { name: "B".into(), label: "Typ".into(), ..Default::default() };
        assert_eq!(heading(&a, &[a.clone(), b.clone()]), "Typ (A)");
        assert_eq!(heading(&a, std::slice::from_ref(&a)), "Typ");
    }
}
