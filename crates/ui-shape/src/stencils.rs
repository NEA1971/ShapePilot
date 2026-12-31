//! The Shapes window: open stencils as collapsible bars (built-in ones, stencil files, new ones,
//! the drawing's document stencil), a search field, three views; masters go onto the page by drag
//! and drop or double click. Own stencils take shapes dragged from the page or masters from other
//! stencils, can be sorted, renamed and saved.

use std::path::{Path, PathBuf};

use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::shapes::Shape;
use crate::stencil::{self, Master, Stencil};
use crate::{ShapeApp, tr};

/// What is dragged from the Shapes window: the master and where it sits (stencil, index) if in an
/// open stencil.
#[derive(Clone, Debug)]
pub struct MasterDrop {
    pub master: Master,
    pub from: Option<(usize, usize)>,
}

/// How masters are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    #[default]
    IconsNames,
    Icons,
    Names,
}

/// Where an open stencil comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// Built-in stencil number (read-only).
    Builtin(usize),
    File(PathBuf),
    /// A new stencil not saved yet.
    New(u32),
}

impl Source {
    /// Own stencils take masters.
    pub fn editable(&self) -> bool {
        !matches!(self, Source::Builtin(_))
    }
}

/// An open stencil.
#[derive(Clone, Debug)]
pub struct Open {
    pub source: Source,
    pub stencil: Stencil,
    /// Changed since it was saved.
    pub dirty: bool,
}

/// What follows the question about unsaved stencils.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// Just save (a new stencil needs its name).
    Save,
    /// Close the stencil.
    Close,
    /// End ShapePilot.
    Quit,
}

/// The question about unsaved stencils: which ones (with a name for new ones) and what follows.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub items: Vec<(usize, String)>,
    pub then: Then,
}

/// State of the Shapes window.
#[derive(Clone, Debug)]
pub struct Stencils {
    pub open: Vec<Open>,
    pub search: String,
    pub view: View,
    /// Show the document stencil.
    pub show_doc: bool,
    /// Kept for settings from before 1.9.9.
    #[allow(dead_code)]
    english: bool,
    next_new: u32,
    /// The shipped stencils were copied and the kept ones opened (once at the start).
    pub started: bool,
    /// Shipped stencils whose copies the user changed: what to do is asked.
    pub shipped_ask: Vec<crate::shipped::Conflict>,
    /// Stencil whose title is being renamed, with the text.
    pub renaming: Option<(usize, String)>,
    /// Master being renamed (stencil, index, text).
    pub rename_master: Option<(usize, usize, String)>,
    pub ask: Option<Ask>,
    /// Screen areas of own stencils (for drops from the page), from the last frame.
    pub zones: Vec<(usize, Rect)>,
    /// Open (true) or close all stencils at the next drawing ("Alle aus-/einklappen").
    pub set_all: Option<bool>,
    /// The stencil folder as read when the menu was opened last (or at the start).
    pub folder: Option<Folder>,
}

impl Default for Stencils {
    fn default() -> Self {
        Stencils {
            open: Vec::new(),
            started: false,
            shipped_ask: Vec::new(),
            search: String::new(),
            view: View::IconsNames,
            show_doc: false,
            english: false,
            next_new: 1,
            renaming: None,
            rename_master: None,
            ask: None,
            zones: Vec::new(),
            set_all: None,
            folder: None,
        }
    }
}

/// What is kept between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StencilPrefs {
    pub open: Vec<Source>,
    pub view: View,
    pub show_doc: bool,
    /// How many built-in stencils there were: ones added since open once by themselves.
    pub builtins: usize,
}

impl Default for StencilPrefs {
    fn default() -> Self {
        StencilPrefs { open: vec![Source::Builtin(0), Source::Builtin(1)], view: View::IconsNames, show_doc: false, builtins: 2 }
    }
}

/// What a click in the window asks for.
enum Act {
    Place(Master),
    /// A master clicked once (the stamp takes it).
    Pick(Master),
    Close(usize),
    Open(Source),
    /// Open all stencils of a folder.
    OpenAll(Vec<Source>),
    Browse,
    NewStencil,
    ImportVisio,
    Save(usize),
    Rename(usize),
    /// Put a dragged master into stencil `to` before index `at` (at the end if `None`).
    Insert { to: usize, at: Option<usize>, drop: MasterDrop },
    RenameMaster(usize, usize),
    DeleteMaster(usize, usize),
    /// Master bearbeiten (stencil, index).
    EditMaster(usize, usize),
    /// Copy a master of a built-in stencil into own stencil `to` (a new one if `None`) and edit it.
    CopyEdit(Master, Option<usize>),
    /// Bring back the shipped stencils.
    Restore,
}

/// A new id for a master made here.
pub(crate) fn new_master_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("u-{t:x}-{}", N.fetch_add(1, Ordering::Relaxed))
}

/// A master from shapes of the page: one shape as it is, several as a group; named after the first
/// text in it, else "Master N".
pub fn master_from(shapes: &[Shape], n: usize, prefix: &str) -> Option<Master> {
    let mut s = match shapes {
        [] => return None,
        [one] => one.clone(),
        many => Shape::group(0, many.to_vec()),
    };
    let text = std::iter::once(&s).chain(s.children.iter()).chain(shapes.iter()).map(|x| x.text.lines().next().unwrap_or("").trim().to_string()).find(|t| !t.is_empty());
    let name = text.map(|t| t.chars().take(40).collect()).unwrap_or_else(|| format!("{prefix} {}", n + 1));
    let pin = s.pin;
    s.shift((-pin.0, -pin.1));
    s.id = 0;
    s.master = None;
    // Members are numbered within the master.
    let mut next = 1;
    for c in &mut s.children {
        c.renumber(&mut next);
    }
    Some(Master { id: new_master_id(), name, shape: s })
}

/// Paint a master's shape small into `rect` (without text).
pub fn paint_icon(painter: &egui::Painter, s: &Shape, rect: Rect, fonts: &crate::fonts::FontStore) {
    let (x0, y0, x1, y1) = s.bounds();
    let (bw, bh) = ((x1 - x0).max(1e-6), (y1 - y0).max(1e-6));
    let k = ((f64::from(rect.width()) / bw).min(f64::from(rect.height()) / bh) * 0.85) as f32;
    let (cx, cy) = (((x0 + x1) / 2.0) as f32, ((y0 + y1) / 2.0) as f32);
    let c = rect.center();
    let to = |p: crate::shapes::P| pos2(c.x + (p.0 as f32 - cx) * k, c.y - (p.1 as f32 - cy) * k);
    crate::format::paint_shape(painter, s, &to, k * 0.4, fonts, true);
}

/// Stencil files in a folder, sorted.
pub fn stencil_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(stencil::EXT))).collect();
    v.sort();
    v.truncate(500);
    v
}

/// The stencil folder as the menu shows it: its stencils and its subfolders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub name: String,
    pub files: Vec<PathBuf>,
    pub sub: Vec<Folder>,
}

/// How deep subfolders are looked at, and how many folders at most.
const FOLDER_DEPTH: usize = 8;
const FOLDERS: usize = 500;

/// Read the stencil folder with its subfolders; those without any stencil are left out. Links to
/// other folders are not followed.
pub fn stencil_tree(dir: &Path) -> Folder {
    fn read(dir: &Path, depth: usize, left: &mut usize) -> Folder {
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let mut sub = Vec::new();
        if depth < FOLDER_DEPTH
            && let Ok(rd) = std::fs::read_dir(dir)
        {
            let mut dirs: Vec<PathBuf> = rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !e.file_name().to_string_lossy().starts_with('.')).map(|e| e.path()).collect();
            dirs.sort_by_key(|p| p.to_string_lossy().to_lowercase());
            for d in dirs {
                if *left == 0 {
                    break;
                }
                *left -= 1;
                let f = read(&d, depth + 1, left);
                if !f.files.is_empty() || !f.sub.is_empty() {
                    sub.push(f);
                }
            }
        }
        Folder { name, files: stencil_files(dir), sub }
    }
    let mut left = FOLDERS;
    read(dir, 0, &mut left)
}

/// The stencils of folder `f` and its subfolders as submenus; an open one has a tick, a click
/// closes it again.
fn folder_ui(ui: &mut Ui, lang: crate::Lang, f: &Folder, open: &[Source], root: bool, act: &mut Option<Act>) {
    let is_open = |p: &PathBuf| open.iter().any(|s| matches!(s, Source::File(q) if q == p));
    if !root && f.files.len() > 1 {
        let rest: Vec<Source> = f.files.iter().filter(|p| !is_open(p)).map(|p| Source::File(p.clone())).collect();
        if ui.add_enabled(!rest.is_empty(), egui::Button::new(tr(lang, "st.open_all"))).on_hover_text(tr(lang, "st.open_all_tip")).clicked() {
            *act = Some(Act::OpenAll(rest));
            ui.close();
        }
        ui.separator();
    }
    for d in &f.sub {
        ui.menu_button(&d.name, |ui| {
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| folder_ui(ui, lang, d, open, false, act));
        });
    }
    for p in &f.files {
        let mut on = is_open(p);
        let name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if ui.checkbox(&mut on, name).on_hover_text(p.display().to_string()).clicked() {
            *act = if on { Some(Act::Open(Source::File(p.clone()))) } else { open.iter().position(|s| matches!(s, Source::File(q) if q == p)).map(Act::Close) };
            ui.close();
        }
    }
}

impl ShapeApp {
    /// The stencil folder in use.
    pub(crate) fn stencil_dir(&self) -> Option<PathBuf> {
        let t = self.files.opts.stencil_dir.clone();
        if t.trim().is_empty() { crate::docfile::default_template_dir().and_then(|d| d.parent().map(|p| p.join("Schablonen"))) } else { Some(PathBuf::from(t.trim())) }
    }

    /// The settings of the Shapes window to keep (new, unsaved stencils are not kept).
    pub(crate) fn stencil_prefs(&self) -> StencilPrefs {
        StencilPrefs {
            open: self.stencils.open.iter().map(|o| o.source.clone()).filter(|s| !matches!(s, Source::New(_))).collect(),
            view: self.stencils.view,
            show_doc: self.stencils.show_doc,
            builtins: crate::shipped::NAMES_DE.len(),
        }
    }

    /// Use kept settings: copy the shipped stencils (the first time), then open the stencils
    /// again. Stencils named by number (before 1.9.9 built in) are the shipped files now.
    pub(crate) fn apply_stencil_prefs(&mut self, p: StencilPrefs) {
        if !self.stencils.started {
            self.stencils.started = true;
            self.deploy_shipped(false);
        }
        self.stencils.view = p.view;
        self.stencils.show_doc = p.show_doc;
        self.stencils.open.retain(|o| matches!(o.source, Source::New(_)));
        for s in p.open.into_iter().take(50) {
            let s = match s {
                Source::Builtin(i) => match self.shipped_file(i) {
                    Some(f) => Source::File(f),
                    None => continue,
                },
                other => other,
            };
            let _ = self.open_stencil(s);
        }
    }

    /// At the start without kept settings: copy the shipped stencils, open the first two.
    pub(crate) fn start_stencils(&mut self) {
        if !self.stencils.started {
            self.apply_stencil_prefs(StencilPrefs::default());
        }
    }

    /// Open a stencil (again); an error text if a file cannot be read.
    pub(crate) fn open_stencil(&mut self, source: Source) -> Result<(), String> {
        if self.stencils.open.iter().any(|o| o.source == source) {
            return Ok(());
        }
        let stencil = match &source {
            Source::Builtin(i) => {
                let f = self.shipped_file(*i).ok_or("?")?;
                return self.open_stencil(Source::File(f));
            }
            Source::File(p) => {
                let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
                let mut s = stencil::read(&bytes)?;
                if s.name.trim().is_empty() {
                    s.name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                }
                s
            }
            Source::New(_) => return Err("?".into()),
        };
        self.stencils.open.push(Open { source, stencil, dirty: false });
        Ok(())
    }

    /// A new, empty stencil (saved later).
    pub(crate) fn new_stencil(&mut self) {
        let n = self.stencils.next_new;
        self.stencils.next_new += 1;
        let name = format!("{} {n}", self.t("st.new_name"));
        self.stencils.open.push(Open { source: Source::New(n), stencil: Stencil { name, masters: Vec::new() }, dirty: false });
    }

    /// Import a Visio stencil: it opens as a new stencil named like the file and is saved in the
    /// stencil folder; when that name is taken, the name is asked for.
    pub(crate) fn import_visio(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Visio".into());
        let (st, rep) = crate::visio::import_vssx(&bytes, &name, &self.t("st.picture"))?;
        let n = self.stencils.next_new;
        self.stencils.next_new += 1;
        self.stencils.open.push(Open { source: Source::New(n), stencil: st, dirty: true });
        let i = self.stencils.open.len() - 1;
        if self.save_stencil(i, Some(&name)).is_err() {
            self.stencils.ask = Some(Ask { items: vec![(i, format!("{name} (Visio)"))], then: Then::Save });
        }
        let msg = self.t("st.imported").replace("{n}", &rep.masters.to_string()).replace("{p}", &rep.pictures.to_string());
        let msg = if rep.patterns > 0 { format!("{msg} · {}", self.t("visio.patterns").replace("{n}", &rep.patterns.to_string())) } else { msg };
        self.set_status(msg);
        Ok(())
    }

    /// Whether any own stencil has unsaved changes.
    pub(crate) fn stencils_dirty(&self) -> bool {
        self.stencils.open.iter().any(|o| o.dirty)
    }

    /// Ask about unsaved stencils before ending ShapePilot; true if asked (do not end yet).
    pub(crate) fn ask_stencils_before_quit(&mut self) -> bool {
        let items: Vec<(usize, String)> = self.stencils.open.iter().enumerate().filter(|(_, o)| o.dirty).map(|(i, o)| (i, o.stencil.name.clone())).collect();
        if items.is_empty() {
            return false;
        }
        self.stencils.ask = Some(Ask { items, then: Then::Quit });
        true
    }

    /// Save stencil `i` (a new one under `name` in the stencil folder).
    pub(crate) fn save_stencil(&mut self, i: usize, name: Option<&str>) -> Result<(), String> {
        let dir = self.stencil_dir();
        let o = self.stencils.open.get(i).ok_or("?")?;
        let path = match &o.source {
            Source::Builtin(_) => return Err("?".into()),
            Source::File(p) => p.clone(),
            Source::New(_) => {
                let name = name.unwrap_or(&o.stencil.name).trim().to_string();
                if name.is_empty() || name.contains(['/', '\\', ':']) {
                    return Err(self.t("st.bad_name"));
                }
                let dir = dir.ok_or("?")?;
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let p = dir.join(format!("{name}.{}", stencil::EXT));
                if p.exists() {
                    return Err(self.t("st.exists").replace("{}", &p.display().to_string()));
                }
                p
            }
        };
        let mut st = o.stencil.clone();
        if let Some(n) = name {
            st.name = n.trim().to_string();
        }
        let bytes = stencil::write(&st)?;
        crate::doc::save_file(&path, &bytes, &crate::doc::Backup::None)?;
        if let Some(o) = self.stencils.open.get_mut(i) {
            o.stencil = st;
            o.source = Source::File(path);
            o.dirty = false;
        }
        Ok(())
    }

    /// Rename stencil `i`; a saved one gets a new file name too.
    pub(crate) fn rename_stencil(&mut self, i: usize, name: &str) -> Result<(), String> {
        let name = name.trim().to_string();
        if name.is_empty() || name.contains(['/', '\\', ':']) {
            return Err(self.t("st.bad_name"));
        }
        let Some(o) = self.stencils.open.get(i) else { return Ok(()) };
        match o.source.clone() {
            Source::Builtin(_) => Ok(()),
            Source::New(_) => {
                if let Some(o) = self.stencils.open.get_mut(i) {
                    o.stencil.name = name;
                }
                Ok(())
            }
            Source::File(p) => {
                let to = p.with_file_name(format!("{name}.{}", stencil::EXT));
                if to != p {
                    if to.exists() {
                        return Err(self.t("st.exists").replace("{}", &to.display().to_string()));
                    }
                    std::fs::rename(&p, &to).map_err(|e| e.to_string())?;
                }
                if let Some(o) = self.stencils.open.get_mut(i) {
                    o.source = Source::File(to);
                    o.stencil.name = name;
                }
                self.save_stencil(i, None)
            }
        }
    }

    /// Put a master into stencil `to` before `at`: moved within the same stencil, copied otherwise.
    pub(crate) fn insert_master(&mut self, to: usize, at: Option<usize>, drop: MasterDrop) {
        let Some(target) = self.stencils.open.get(to) else { return };
        if !target.source.editable() {
            return;
        }
        let len = target.stencil.masters.len();
        let mut at = at.unwrap_or(len).min(len);
        if let Some((from, idx)) = drop.from
            && from == to
        {
            if idx == at || idx + 1 == at {
                return;
            }
            if let Some(o) = self.stencils.open.get_mut(to)
                && idx < o.stencil.masters.len()
            {
                let m = o.stencil.masters.remove(idx);
                if idx < at {
                    at -= 1;
                }
                o.stencil.masters.insert(at.min(o.stencil.masters.len()), m);
                o.dirty = true;
            }
            return;
        }
        if let Some(o) = self.stencils.open.get_mut(to) {
            let mut m = drop.master;
            if o.stencil.masters.iter().any(|x| x.id == m.id) {
                m.id = new_master_id();
            }
            o.stencil.masters.insert(at, m);
            o.dirty = true;
        }
    }

    /// Shapes dragged from the page onto own stencil `to` become a master there.
    pub(crate) fn shapes_to_stencil(&mut self, to: usize, shapes: &[Shape]) {
        let n = self.stencils.open.get(to).map(|o| o.stencil.masters.len()).unwrap_or(0);
        let prefix = self.t("st.master");
        if let Some(m) = master_from(shapes, n, &prefix) {
            self.insert_master(to, None, MasterDrop { master: m, from: None });
            self.set_status(self.t("st.added"));
        }
    }

    /// The own stencil under the pointer while shapes are dragged from the page.
    pub(crate) fn stencil_zone_at(&self, p: Pos2) -> Option<usize> {
        self.stencils.zones.iter().find(|(_, r)| r.contains(p)).map(|(i, _)| *i)
    }

    /// Put a copy of master `m` on the page at `at`; the master goes into the document stencil.
    pub(crate) fn place_master(&mut self, m: &Master, at: crate::shapes::P) {
        self.finish_text_edit();
        self.remember();
        let mut s = m.instance(at);
        if s.plan.is_some() && !self.editing_master() {
            let scale = self.page_scale();
            crate::plan::at_scale(&mut s, scale);
            // A page of 1:1 has no room for buildings.
            if crate::plan::scale_for(scale) != scale {
                self.set_status(self.t("plan.no_scale"));
            }
        }
        crate::wired::onto_grid(&mut s);
        let mut next = self.next_id + 1;
        s.renumber(&mut next);
        self.next_id = next - 1;
        let id = s.id;
        self.shapes.push(s);
        self.sel = vec![id];
        // The drawing's copy follows the master as it is now (renamed, changed); not while a
        // master is edited (the drawing waits).
        if self.editing_master() {
            return;
        }
        match self.doc_masters.iter_mut().find(|d| d.id == m.id) {
            Some(d) => *d = m.clone(),
            None => self.doc_masters.push(m.clone()),
        }
    }

    /// Drop from the Shapes window onto the canvas, and the outline while hovering.
    pub(crate) fn master_drop_input(&mut self, resp: &egui::Response) {
        self.drop_hover = resp.dnd_hover_payload::<MasterDrop>().map(|p| p.master.clone());
        // Asking for the release would also take a dragged table row away.
        if egui::DragAndDrop::has_payload_of_type::<MasterDrop>(&resp.ctx)
            && let Some(p) = resp.dnd_release_payload::<MasterDrop>()
            && let Some(c) = self.canvas.cursor
        {
            self.place_master(&p.master, (f64::from(c.0), f64::from(c.1)));
            // Dropped near a connection point of another shape: it snaps on and sticks there.
            if let Some(id) = self.sel.first().copied() {
                self.snap_on_dropped(id);
            }
            self.drop_hover = None;
        }
    }

    /// The name of the dragged master next to the pointer, wherever it is.
    pub(crate) fn drag_label(&self, ctx: &egui::Context) {
        let Some(p) = egui::DragAndDrop::payload::<MasterDrop>(ctx) else { return };
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else { return };
        egui::Area::new(egui::Id::new("sp_master_drag")).order(egui::Order::Tooltip).fixed_pos(at + vec2(14.0, 10.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(&p.master.name).small());
            });
        });
    }

    /// The Shapes window.
    pub(crate) fn stencils_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut act: Option<Act> = None;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.stencils.search).hint_text(tr(lang, "st.search")).desired_width(ui.available_width() - 30.0));
            let more = crate::widgets::icon_button(ui, "settings", true).on_hover_text(tr(lang, "st.more"));
            if more.clicked() || self.stencils.folder.is_none() {
                self.stencils.folder = Some(self.stencil_dir().as_deref().map(stencil_tree).unwrap_or_default());
            }
            let folder = self.stencils.folder.clone().unwrap_or_default();
            let open: Vec<Source> = self.stencils.open.iter().map(|o| o.source.clone()).collect();
            let view = &mut self.stencils.view;
            let show_doc = &mut self.stencils.show_doc;
            egui::Popup::menu(&more).show(|ui| {
                ui.set_min_width(220.0);
                if ui.button(tr(lang, "st.browse")).clicked() {
                    act = Some(Act::Browse);
                    ui.close();
                }
                if ui.button(tr(lang, "st.new")).clicked() {
                    act = Some(Act::NewStencil);
                    ui.close();
                }
                if ui.button(tr(lang, "st.import_visio")).on_hover_text(tr(lang, "st.import_visio_tip")).clicked() {
                    act = Some(Act::ImportVisio);
                    ui.close();
                }
                if ui.button(tr(lang, "st.restore")).on_hover_text(tr(lang, "st.restore_tip")).clicked() {
                    act = Some(Act::Restore);
                    ui.close();
                }
                ui.separator();
                ui.label(RichText::new(tr(lang, "st.folder")).small().weak());
                if folder == (Folder { name: folder.name.clone(), ..Folder::default() }) {
                    ui.label(RichText::new(tr(lang, "st.folder_empty")).small().weak());
                }
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| folder_ui(ui, lang, &folder, &open, true, &mut act));
                ui.separator();
                ui.radio_value(view, View::IconsNames, tr(lang, "st.view_both"));
                ui.radio_value(view, View::Icons, tr(lang, "st.view_icons"));
                ui.radio_value(view, View::Names, tr(lang, "st.view_names"));
                ui.separator();
                ui.checkbox(show_doc, tr(lang, "st.doc"));
            });
        });
        ui.add_space(4.0);
        let search = self.stencils.search.trim().to_lowercase();
        let set_all = self.stencils.set_all.take();
        let view = self.stencils.view;
        let fonts = self.fonts.clone();
        // Own stencils, offered for copies of built-in masters.
        let own: Vec<(usize, String)> = self.stencils.open.iter().enumerate().filter(|(_, o)| o.source.editable()).map(|(i, o)| (i, o.stencil.name.clone())).collect();
        // Shapes from the page dragged over the window.
        let page_drag = matches!(self.obj_drag, Some(crate::objects::ObjDrag::Move { .. }));
        let pointer = ui.ctx().input(|i| i.pointer.latest_pos());
        let released = ui.ctx().input(|i| i.pointer.any_released());
        let mut zones = Vec::new();
        egui::ScrollArea::vertical().id_salt("sp_stencils_scroll").auto_shrink([false, true]).show(ui, |ui| {
            if !search.is_empty() {
                let hits: Vec<Master> = self.stencils.open.iter().flat_map(|o| o.stencil.masters.iter()).chain(self.doc_masters.iter()).filter(|m| m.name.to_lowercase().contains(&search)).cloned().collect();
                ui.label(RichText::new(tr(lang, "st.results").replace("{}", &hits.len().to_string())).small().weak());
                if let Some(a) = masters_ui(ui, None, &hits, view, &fonts, lang, &own) {
                    act = Some(a);
                }
                return;
            }
            if self.stencils.show_doc {
                let docm = self.doc_masters.clone();
                let r = egui::CollapsingHeader::new(RichText::new(tr(lang, "st.doc_name")).strong()).id_salt("sp_st_doc").default_open(true).open(set_all).show(ui, |ui| {
                    if docm.is_empty() {
                        ui.label(RichText::new(tr(lang, "st.doc_empty")).small().weak());
                    }
                    masters_ui(ui, None, &docm, view, &fonts, lang, &own)
                });
                if let Some(Some(a)) = r.body_returned {
                    act = Some(a);
                }
            }
            let renaming = self.stencils.renaming.clone();
            let mut rename_text = renaming.as_ref().map(|r| r.1.clone());
            for (i, o) in self.stencils.open.iter().enumerate() {
                let editable = o.source.editable();
                let key = match &o.source {
                    Source::Builtin(b) => format!("b{b}"),
                    Source::File(p) => p.display().to_string(),
                    Source::New(n) => format!("n{n}"),
                };
                let id = ui.make_persistent_id(("sp_st", key));
                let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
                if let Some(open) = set_all {
                    state.set_open(open);
                }
                let (_, header, body) = state
                    .show_header(ui, |ui| {
                        if let (Some((ri, _)), Some(text)) = (&renaming, rename_text.as_mut())
                            && *ri == i
                        {
                            let r = ui.add(egui::TextEdit::singleline(text).desired_width(150.0));
                            let fid = egui::Id::new("sp_stencil_rename_focus");
                            if !ui.ctx().data(|d| d.get_temp::<bool>(fid)).unwrap_or(false) {
                                r.request_focus();
                                ui.ctx().data_mut(|d| d.insert_temp(fid, true));
                            }
                            if r.lost_focus() {
                                act = Some(Act::Rename(i));
                            }
                            return;
                        }
                        let title = format!("{}{}", o.stencil.name, if o.dirty { "*" } else { "" });
                        let r = ui.add(egui::Label::new(RichText::new(title).strong()).sense(Sense::click()));
                        if editable && r.double_clicked() {
                            act = Some(Act::Rename(usize::MAX - i));
                        }
                        r.context_menu(|ui| {
                            if editable && ui.button(tr(lang, "st.rename")).clicked() {
                                act = Some(Act::Rename(usize::MAX - i));
                                ui.close();
                            }
                            if ui.button(tr(lang, "st.close")).clicked() {
                                act = Some(Act::Close(i));
                                ui.close();
                            }
                            crate::sidebar::bar_menu_tail(ui, lang);
                        });
                        if editable && (o.dirty || matches!(o.source, Source::New(_))) {
                            if crate::widgets::icon_button(ui, "save", true).on_hover_text(tr(lang, "st.save")).clicked() {
                                act = Some(Act::Save(i));
                            }
                        }
                    })
                    .body(|ui| {
                        if editable && o.stencil.masters.is_empty() {
                            ui.label(RichText::new(tr(lang, "st.drop_here")).small().weak());
                        }
                        masters_ui(ui, Some((i, editable)), &o.stencil.masters, view, &fonts, lang, &own)
                    });
                let mut zone = header.response.rect;
                if let Some(b) = &body {
                    zone = zone.union(b.response.rect);
                }
                if let Some(b) = body
                    && let Some(a) = b.inner
                {
                    act = Some(a);
                }
                if editable {
                    zones.push((i, zone));
                    let over = pointer.is_some_and(|p| zone.contains(p));
                    let master_drag = egui::DragAndDrop::has_payload_of_type::<MasterDrop>(ui.ctx());
                    if over && (page_drag || master_drag) {
                        ui.painter().rect_stroke(zone.expand(2.0), 4.0, Stroke::new(2.0, crate::widgets::accent()), egui::StrokeKind::Outside);
                        if master_drag && released
                            && let Some(p) = egui::DragAndDrop::take_payload::<MasterDrop>(ui.ctx())
                        {
                            act = Some(Act::Insert { to: i, at: None, drop: (*p).clone() });
                        }
                    }
                }
            }
            if let (Some((ri, _)), Some(t)) = (renaming, rename_text) {
                self.stencils.renaming = Some((ri, t));
            }
        });
        self.stencils.zones = zones;
        match act {
            Some(Act::Place(m) | Act::Pick(m)) if self.opsui.tool == Some(crate::shapeops::OpTool::Stamp) => {
                self.set_status(self.t("ops.stamp_on").replace("{}", &m.name));
                self.opsui.stamp = Some(m);
            }
            Some(Act::Pick(_)) => {}
            Some(Act::Place(m)) => {
                let c = self.canvas.view.center;
                self.place_master(&m, (f64::from(c.0), f64::from(c.1)));
            }
            Some(Act::Close(i)) => {
                if self.stencils.open.get(i).is_some_and(|o| o.dirty) {
                    let name = self.stencils.open[i].stencil.name.clone();
                    self.stencils.ask = Some(Ask { items: vec![(i, name)], then: Then::Close });
                } else if i < self.stencils.open.len() {
                    self.stencils.open.remove(i);
                }
            }
            Some(Act::Open(s)) => {
                if let Err(e) = self.open_stencil(s) {
                    self.files.error = Some(format!("{}\n{e}", tr(lang, "st.open_failed")));
                }
            }
            Some(Act::OpenAll(list)) => {
                let bad: Vec<String> = list.into_iter().filter_map(|s| self.open_stencil(s).err()).collect();
                if !bad.is_empty() {
                    self.files.error = Some(format!("{}\n{}", tr(lang, "st.open_failed"), bad.join("\n")));
                }
            }
            Some(Act::Browse) => {
                let ask = crate::docfile::FileAsk {
                    save: false,
                    title: tr(lang, "st.browse").to_string(),
                    dir: self.stencil_dir(),
                    name: String::new(),
                    filters: vec![(tr(lang, "st.filter").to_string(), vec![stencil::EXT.into()])],
                };
                if let Some(p) = self.file_dialog.as_ref().and_then(|f| f(&ask))
                    && let Err(e) = self.open_stencil(Source::File(p))
                {
                    self.files.error = Some(format!("{}\n{e}", tr(lang, "st.open_failed")));
                }
            }
            Some(Act::NewStencil) => self.new_stencil(),
            Some(Act::ImportVisio) => {
                let ask = crate::docfile::FileAsk {
                    save: false,
                    title: tr(lang, "st.import_visio").to_string(),
                    dir: None,
                    name: String::new(),
                    filters: vec![(tr(lang, "st.visio_filter").to_string(), vec!["vssx".into()])],
                };
                if let Some(p) = self.file_dialog.as_ref().and_then(|f| f(&ask))
                    && let Err(e) = self.import_visio(&p)
                {
                    self.files.error = Some(format!("{}\n{e}", tr(lang, "st.import_failed")));
                }
            }
            Some(Act::Save(i)) => {
                if matches!(self.stencils.open.get(i).map(|o| &o.source), Some(Source::New(_))) {
                    let name = self.stencils.open[i].stencil.name.clone();
                    self.stencils.ask = Some(Ask { items: vec![(i, name)], then: Then::Save });
                } else if let Err(e) = self.save_stencil(i, None) {
                    self.files.error = Some(format!("{}\n{e}", tr(lang, "st.save_failed")));
                }
            }
            Some(Act::Rename(i)) if i > usize::MAX / 2 => {
                // Start renaming.
                let i = usize::MAX - i;
                if let Some(o) = self.stencils.open.get(i) {
                    self.stencils.renaming = Some((i, o.stencil.name.clone()));
                }
            }
            Some(Act::Rename(i)) => {
                // Renaming done.
                ui.ctx().data_mut(|d| d.remove::<bool>(egui::Id::new("sp_stencil_rename_focus")));
                if let Some((ri, text)) = self.stencils.renaming.take()
                    && ri == i
                    && let Err(e) = self.rename_stencil(i, &text)
                {
                    self.files.error = Some(format!("{}\n{e}", tr(lang, "st.save_failed")));
                }
            }
            Some(Act::Insert { to, at, drop }) => self.insert_master(to, at, drop),
            Some(Act::RenameMaster(s, m)) => {
                if let Some(x) = self.stencils.open.get(s).and_then(|o| o.stencil.masters.get(m)) {
                    self.stencils.rename_master = Some((s, m, x.name.clone()));
                }
            }
            Some(Act::DeleteMaster(s, m)) => {
                if let Some(o) = self.stencils.open.get_mut(s)
                    && m < o.stencil.masters.len()
                {
                    o.stencil.masters.remove(m);
                    o.dirty = true;
                }
            }
            Some(Act::EditMaster(s, m)) => self.start_master_edit(s, m),
            Some(Act::CopyEdit(m, to)) => self.copy_master_to_edit(&m, to),
            Some(Act::Restore) => {
                self.deploy_shipped(true);
                let lang = self.stencil_lang();
                let n = crate::shipped::source_dir(lang).map(|d| stencil_files(&d).len()).unwrap_or(0);
                self.set_status(if n == 0 { self.t("st.restore_none") } else { self.t("st.restore_done") });
            }
            None => {}
        }
    }

    /// The windows of the Shapes window: master name, unsaved stencils.
    pub(crate) fn stencil_windows(&mut self, ctx: &egui::Context) {
        self.shipped_window(ctx);
        let lang = self.lang;
        if let Some((s, m, mut text)) = self.stencils.rename_master.clone() {
            let mut done = None;
            egui::Window::new(tr(lang, "st.rename_master")).id(egui::Id::new("sp_rename_master")).collapsible(false).resizable(false).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(220.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    done = Some(true);
                }
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "dlg.ok")).clicked() {
                        done = Some(true);
                    }
                    if ui.button(tr(lang, "dlg.cancel")).clicked() {
                        done = Some(false);
                    }
                });
            });
            match done {
                Some(true) => {
                    if let Some(o) = self.stencils.open.get_mut(s)
                        && let Some(x) = o.stencil.masters.get_mut(m)
                        && !text.trim().is_empty()
                    {
                        x.name = text.trim().chars().take(200).collect();
                        o.dirty = true;
                    }
                    self.stencils.rename_master = None;
                }
                Some(false) => self.stencils.rename_master = None,
                None => self.stencils.rename_master = Some((s, m, text)),
            }
        }
        let Some(mut ask) = self.stencils.ask.clone() else { return };
        let mut choice = None;
        let title = tr(lang, if ask.then == Then::Save { "st.save_title" } else { "st.ask_title" });
        egui::Window::new(title).id(egui::Id::new("sp_stencil_ask")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            if ask.then != Then::Save {
                ui.label(tr(lang, "st.ask"));
                ui.add_space(4.0);
            }
            for (i, name) in &mut ask.items {
                let new = matches!(self.stencils.open.get(*i).map(|o| &o.source), Some(Source::New(_)));
                ui.horizontal(|ui| {
                    if new {
                        ui.label(tr(lang, "st.name"));
                        ui.add(egui::TextEdit::singleline(name).desired_width(200.0));
                    } else {
                        ui.strong(name.as_str());
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "file.ask_save")).clicked() {
                    choice = Some(0);
                }
                if ask.then != Then::Save && ui.button(tr(lang, "file.ask_discard")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr(lang, "dlg.cancel")).clicked() {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => {
                self.stencils.ask = None;
                for (i, name) in &ask.items {
                    let new = matches!(self.stencils.open.get(*i).map(|o| &o.source), Some(Source::New(_)));
                    if let Err(e) = self.save_stencil(*i, new.then_some(name.as_str())) {
                        self.files.error = Some(format!("{}\n{e}", tr(lang, "st.save_failed")));
                        // Keep asking, so nothing is lost.
                        self.stencils.ask = Some(ask.clone());
                        return;
                    }
                }
                self.after_stencil_ask(&ask);
            }
            Some(1) => {
                self.stencils.ask = None;
                for (i, _) in &ask.items {
                    if let Some(o) = self.stencils.open.get_mut(*i) {
                        o.dirty = false;
                    }
                }
                self.after_stencil_ask(&ask);
            }
            Some(_) => self.stencils.ask = None,
            None => self.stencils.ask = Some(ask),
        }
    }

    fn after_stencil_ask(&mut self, ask: &Ask) {
        match ask.then {
            Then::Save => {}
            Then::Close => {
                if let Some((i, _)) = ask.items.first()
                    && *i < self.stencils.open.len()
                {
                    self.stencils.open.remove(*i);
                }
            }
            Then::Quit => self.guard(crate::docfile::After::Quit),
        }
    }
}

/// The masters of one stencil in the chosen view: drag starts a drop, double click places; in own
/// stencils (`stencil` = (index, editable)) drops land before an item and items have a menu.
fn masters_ui(ui: &mut Ui, stencil: Option<(usize, bool)>, masters: &[Master], view: View, fonts: &crate::fonts::FontStore, lang: crate::Lang, own: &[(usize, String)]) -> Option<Act> {
    let mut act = None;
    let cell = match view {
        View::IconsNames => vec2(72.0, 64.0),
        View::Icons => vec2(44.0, 44.0),
        View::Names => vec2(ui.available_width(), 22.0),
    };
    let editable = stencil.is_some_and(|s| s.1);
    let mut item = |ui: &mut Ui, k: usize, m: &Master| {
        let (rect, resp) = ui.allocate_exact_size(cell, Sense::click_and_drag());
        let p = ui.painter_at(rect);
        if resp.hovered() || resp.dragged() {
            p.rect_filled(rect, 3.0, Color32::from_rgb(225, 236, 250));
        }
        match view {
            View::IconsNames => {
                let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 22.0), vec2(40.0, 36.0));
                paint_icon(&p, &m.shape, icon, fonts);
                let g = ui.painter().layout(m.name.clone(), egui::FontId::proportional(10.5), Color32::from_gray(40), cell.x - 4.0);
                let at = pos2(rect.center().x - g.size().x / 2.0, rect.top() + 42.0);
                p.galley(at, g, Color32::from_gray(40));
            }
            View::Icons => paint_icon(&p, &m.shape, rect.shrink(4.0), fonts),
            View::Names => {
                let icon = Rect::from_min_size(rect.left_top() + vec2(2.0, 2.0), vec2(18.0, 18.0));
                paint_icon(&p, &m.shape, icon, fonts);
                p.text(Pos2::new(rect.left() + 26.0, rect.center().y), egui::Align2::LEFT_CENTER, &m.name, egui::FontId::proportional(12.0), Color32::from_gray(30));
            }
        }
        // Where a drop would go: a bar before this item.
        if editable && let Some(dragged) = resp.dnd_hover_payload::<MasterDrop>() {
            let _ = dragged;
            let x = if view == View::Names { rect.left() } else { rect.left() - 1.0 };
            if view == View::Names {
                ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(2.0, crate::widgets::accent()));
            } else {
                ui.painter().vline(x, rect.y_range(), Stroke::new(2.0, crate::widgets::accent()));
            }
        }
        if editable
            && let Some((si, _)) = stencil
            && let Some(d) = resp.dnd_release_payload::<MasterDrop>()
        {
            act = Some(Act::Insert { to: si, at: Some(k), drop: (*d).clone() });
        }
        let resp = resp.on_hover_text(&m.name);
        resp.dnd_set_drag_payload(MasterDrop { master: m.clone(), from: stencil.map(|s| (s.0, k)) });
        if resp.double_clicked() {
            act = Some(Act::Place(m.clone()));
        } else if resp.clicked() {
            act = Some(Act::Pick(m.clone()));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if editable && let Some((si, _)) = stencil {
            resp.context_menu(|ui| {
                if ui.button(tr(lang, "st.edit_master")).clicked() {
                    act = Some(Act::EditMaster(si, k));
                    ui.close();
                }
                if ui.button(tr(lang, "st.rename_master")).clicked() {
                    act = Some(Act::RenameMaster(si, k));
                    ui.close();
                }
                if ui.button(tr(lang, "st.delete_master")).clicked() {
                    act = Some(Act::DeleteMaster(si, k));
                    ui.close();
                }
                crate::sidebar::bar_menu_tail(ui, lang);
            });
        } else if stencil.is_some() {
            // Built-in stencils stay as they are: their masters are edited as a copy in an own one.
            resp.context_menu(|ui| {
                ui.menu_button(tr(lang, "st.copy_edit"), |ui| {
                    for (i, name) in own {
                        if ui.button(name.as_str()).clicked() {
                            act = Some(Act::CopyEdit(m.clone(), Some(*i)));
                            ui.close();
                        }
                    }
                    if !own.is_empty() {
                        ui.separator();
                    }
                    if ui.button(tr(lang, "st.copy_edit_new")).clicked() {
                        act = Some(Act::CopyEdit(m.clone(), None));
                        ui.close();
                    }
                });
                crate::sidebar::bar_menu_tail(ui, lang);
            });
        }
    };
    if view == View::Names {
        for (k, m) in masters.iter().enumerate() {
            item(ui, k, m);
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for (k, m) in masters.iter().enumerate() {
                item(ui, k, m);
            }
        });
    }
    act
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Kind;

    #[test]
    fn placing_a_master_adds_it_to_the_document_stencil() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let m = stencil::builtin(false)[0].masters[5].clone();
        a.place_master(&m, (50.0, 60.0));
        a.place_master(&m, (80.0, 60.0));
        assert_eq!(a.shapes.len(), 2);
        assert_eq!(a.doc_masters.len(), 1, "once in the document stencil");
        assert_eq!(a.shapes[1].pin, (80.0, 60.0));
        assert_eq!(a.shapes[1].master.as_deref(), Some(m.id.as_str()));
        assert_ne!(a.shapes[0].id, a.shapes[1].id);
        a.undo();
        assert_eq!(a.shapes.len(), 1);
    }

    #[test]
    fn stencils_open_close_and_keep() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        assert!(a.stencils.open.is_empty(), "ShapePilot has no stencils of its own");
        let dir = std::env::temp_dir().join(format!("sp-stencil-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        a.files.opts.stencil_dir = dir.display().to_string();
        // The shipped files (here: two of them) are what the settings name by number.
        for i in 0..2 {
            let st = Stencil { name: crate::shipped::NAMES_DE[i].into(), masters: stencil::builtin(false)[i].masters.clone() };
            let _ = std::fs::write(dir.join(format!("{}.spss", st.name)), stencil::write(&st).unwrap_or_default());
        }
        a.apply_stencil_prefs(StencilPrefs::default());
        let n = a.stencils.open.len();
        assert_eq!(n, 2, "settings from before 1.9.9 open the shipped files");
        let f = dir.join("Meine.spss");
        let st = Stencil { name: String::new(), masters: stencil::builtin(false)[1].masters.clone() };
        let _ = std::fs::write(&f, stencil::write(&st).unwrap_or_default());
        assert!(stencil_files(&dir).contains(&f));
        assert!(a.open_stencil(Source::File(f.clone())).is_ok());
        assert_eq!(a.stencils.open.last().map(|o| o.stencil.name.as_str()), Some("Meine"), "named after the file");
        a.new_stencil();
        let prefs = a.stencil_prefs();
        assert_eq!(prefs.open.len(), n + 1, "a new, unsaved stencil is not kept");
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.files.opts.stencil_dir = dir.display().to_string();
        b.apply_stencil_prefs(prefs);
        assert_eq!(b.stencils.open.len(), n + 1);
        let old = StencilPrefs { open: vec![Source::Builtin(0)], builtins: 2, ..StencilPrefs::default() };
        b.apply_stencil_prefs(old);
        assert_eq!(b.stencils.open.len(), 1, "only basic shapes");
        assert!(b.open_stencil(Source::File(dir.join("missing.spss"))).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_folder_is_read_with_its_subfolders() {
        let dir = std::env::temp_dir().join(format!("sp-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let put = |p: &str| {
            let f = dir.join(p);
            let _ = std::fs::create_dir_all(f.parent().expect("folder"));
            let _ = std::fs::write(&f, "x");
        };
        for p in ["Oben.spss", "Alt/B.spss", "Alt/A.spss", "Alt/Bahn/Signale.spss", "Leer/notiz.txt", ".weg/X.spss"] {
            put(p);
        }
        let t = stencil_tree(&dir);
        assert_eq!(t.files, [dir.join("Oben.spss")]);
        assert_eq!(t.sub.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Alt"], "only folders with stencils");
        assert_eq!(t.sub[0].files, [dir.join("Alt").join("A.spss"), dir.join("Alt").join("B.spss")]);
        assert_eq!(t.sub[0].sub[0].files, [dir.join("Alt").join("Bahn").join("Signale.spss")]);
        assert_eq!(stencil_tree(&dir.join("fehlt")).files.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn own_stencils_take_shapes_and_save() {
        let dir = std::env::temp_dir().join(format!("sp-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.files.opts.stencil_dir = dir.display().to_string();
        a.new_stencil();
        let i = a.stencils.open.len() - 1;
        assert!(a.stencils.open[i].source.editable() && !Source::Builtin(0).editable());
        let mut r = Shape::from_drag(7, Kind::Rect, (10.0, 10.0), (30.0, 20.0));
        r.text = "Pumpe\nP-101".into();
        let e = Shape::from_drag(8, Kind::Ellipse, (40.0, 10.0), (50.0, 20.0));
        a.shapes_to_stencil(i, &[r.clone()]);
        a.shapes_to_stencil(i, &[e.clone(), Shape::from_drag(9, Kind::Rect, (0.0, 0.0), (5.0, 5.0))]);
        let ms = &a.stencils.open[i].stencil.masters;
        assert_eq!(ms.len(), 2);
        assert_eq!(ms[0].name, "Pumpe");
        assert_eq!(ms[1].name, "Master 2");
        assert_eq!(ms[1].shape.kind, Kind::Group);
        assert_eq!(ms[0].shape.pin, (0.0, 0.0));
        assert_ne!(ms[0].id, ms[1].id);
        assert!(a.stencils.open[i].dirty && a.stencils_dirty());
        // Move the second before the first, copy a built-in master in.
        let second = MasterDrop { master: ms[1].clone(), from: Some((i, 1)) };
        a.insert_master(i, Some(0), second);
        assert_eq!(a.stencils.open[i].stencil.masters[0].name, "Master 2");
        let tri = MasterDrop { master: stencil::builtin(false)[0].masters[5].clone(), from: None };
        a.insert_master(i, None, tri);
        assert_eq!(a.stencils.open[i].stencil.masters.len(), 3);
        // Save under a name, rename (file too).
        assert!(a.save_stencil(i, Some("Anlage")).is_ok());
        let f = dir.join("Anlage.spss");
        assert!(f.is_file() && !a.stencils.open[i].dirty);
        assert!(a.rename_stencil(i, "Anlage neu").is_ok());
        assert!(!f.exists() && dir.join("Anlage neu.spss").is_file());
        let back = stencil::read(&std::fs::read(dir.join("Anlage neu.spss")).unwrap_or_default()).unwrap_or_default();
        assert_eq!(back.name, "Anlage neu");
        assert_eq!(back.masters.len(), 3);
        a.new_stencil();
        let j = a.stencils.open.len() - 1;
        a.shapes_to_stencil(j, &[e]);
        assert!(a.save_stencil(j, Some("Anlage neu")).is_err(), "does not overwrite");
        assert!(a.save_stencil(j, Some("a/b")).is_err());
        // Ending asks about the unsaved one.
        a.guard(crate::docfile::After::Quit);
        assert!(!a.requests.quit);
        assert_eq!(a.stencils.ask.as_ref().map(|q| q.then), Some(Then::Quit));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
