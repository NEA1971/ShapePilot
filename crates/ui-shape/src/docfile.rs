//! Drawing files: New, Open, Save, Save As, Save as Template, Close; the question about unsaved
//! changes, recent files, backup copies, automatic recovery files and templates.
//!
//! File dialogs come from the host ([`ShapeApp::file_dialog`]), so this crate needs no dialog
//! library.

use std::path::{Path, PathBuf};

use egui::{Color32, RichText, Ui};
use serde::{Deserialize, Serialize};

use crate::doc::{self, Drawing, Meta, PageFile};
use crate::pages::PageEntry;
use crate::{ShapeApp, tr};

/// Recent files kept.
pub const RECENT_MAX: usize = 10;
/// Seconds between checks whether the drawing changed.
const CHECK_EVERY: f64 = 0.5;
/// Seconds between signs of life next to a recovery file.
const ALIVE_EVERY: f64 = 30.0;

/// What the host's file dialog is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct FileAsk {
    pub save: bool,
    pub title: String,
    pub dir: Option<PathBuf>,
    /// Suggested file name (Save).
    pub name: String,
    /// (label, extensions without dot).
    pub filters: Vec<(String, Vec<String>)>,
}

/// The host's file dialog: the chosen file or `None` when cancelled.
pub type FileDialog = Box<dyn Fn(&FileAsk) -> Option<PathBuf>>;

/// A recent file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct RecentFile {
    pub path: PathBuf,
    pub pinned: bool,
}

/// Save options (Options > Save).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveOpts {
    /// Keep the previous version as backup copy.
    pub backup: bool,
    /// Backup next to the file (else in the program folder).
    pub beside: bool,
    /// Write a recovery file now and then.
    pub auto: bool,
    pub minutes: u32,
    /// Template folder; empty is Documents/ShapePilot/Vorlagen.
    pub template_dir: String,
    /// Stencil folder; empty is Documents/ShapePilot/Schablonen.
    pub stencil_dir: String,
    /// The classes to choose from for the classification (1.22.11); `None`: [`default_classes`].
    pub classes: Option<Vec<Class>>,
    /// The user's name as versions without a signature show it (1.22.15); empty: as the system
    /// knows it.
    pub my_name: String,
}

/// A class with its text in both languages of a drawing (1.22.13).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "ClassIn")]
pub struct Class {
    pub de: String,
    pub en: String,
}

/// A class as it may stand in the settings: until 1.22.12 it was one text.
#[derive(Deserialize)]
#[serde(untagged)]
enum ClassIn {
    One(String),
    Two {
        #[serde(default)]
        de: String,
        #[serde(default)]
        en: String,
    },
}

impl From<ClassIn> for Class {
    fn from(c: ClassIn) -> Class {
        match c {
            ClassIn::Two { de, en } => Class { de, en },
            // One of ours gets both texts back.
            ClassIn::One(t) => default_classes().into_iter().find(|c| c.de == t || c.en == t).unwrap_or(Class { de: t, en: String::new() }),
        }
    }
}

impl Class {
    /// The text in the language of the drawing; a missing one is that of the other language.
    pub fn text(&self, english: bool) -> &str {
        let (a, b) = if english { (&self.en, &self.de) } else { (&self.de, &self.en) };
        if a.trim().is_empty() { b.trim() } else { a.trim() }
    }
}

/// Classification `now` in the language of the drawing, when it is one of `classes`.
pub(crate) fn class_in(classes: &[Class], now: &str, english: bool) -> Option<String> {
    if now.is_empty() || classes.iter().any(|c| c.text(english) == now) {
        return None;
    }
    classes.iter().find(|c| c.text(!english) == now).map(|c| c.text(english).to_string())
}

/// The classes ShapePilot comes with.
pub(crate) fn default_classes() -> Vec<Class> {
    ["class.public", "class.internal", "class.confidential", "class.secret"]
        .iter()
        .map(|k| Class { de: crate::tr(crate::Lang::De, k).to_string(), en: crate::tr(crate::Lang::En, k).to_string() })
        .collect()
}

impl SaveOpts {
    /// The classes to choose from.
    pub(crate) fn all_classes(&self) -> Vec<Class> {
        self.classes.clone().unwrap_or_else(default_classes)
    }
}

impl Default for SaveOpts {
    fn default() -> Self {
        SaveOpts { backup: true, beside: true, auto: true, minutes: 5, template_dir: String::new(), stencil_dir: String::new(), classes: None, my_name: String::new() }
    }
}

/// Stored under [`crate::FILES_KEY`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    opts: SaveOpts,
    recent: Vec<RecentFile>,
    print: crate::output::PrintPrefs,
    stencils: Option<crate::stencils::StencilPrefs>,
}

/// What to do once unsaved changes are dealt with.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    New,
    NewFrom(PathBuf),
    Open(Option<PathBuf>),
    Close,
    Quit,
}

/// Which page the backstage (Datei) shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FilePage {
    New,
    #[default]
    Open,
}

/// A recovery file found at start.
#[derive(Clone, Debug, PartialEq)]
pub struct Recovery {
    pub file: PathBuf,
    /// The drawing it belongs to, if it had a name.
    pub original: Option<PathBuf>,
}

/// File state of the drawing.
#[derive(Default)]
pub struct Files {
    pub path: Option<PathBuf>,
    /// The drawing as last saved (without views), `None` until the first check.
    saved: Option<String>,
    pub dirty: bool,
    last_check: f64,
    pub ask: Option<After>,
    pub recent: Vec<RecentFile>,
    pub opts: SaveOpts,
    /// Folder for recovery files and backups (from the host).
    pub data_dir: Option<PathBuf>,
    last_auto: f64,
    last_alive: f64,
    pub recovery: Vec<Recovery>,
    /// The window may close now.
    pub allow_close: bool,
    /// Quitting to start the CAD interface (1.22.16).
    pub then_cad: bool,
    title: String,
    pub page: FilePage,
    /// Classic menu: the New / Recent window.
    pub window: Option<FilePage>,
    /// An error to show.
    pub error: Option<String>,
    /// The file this window holds the lock of.
    locked: Option<PathBuf>,
    last_lock: f64,
    /// The Visio drawing this one was opened from (not saved as ShapePilot drawing yet).
    pub imported: Option<PathBuf>,
    /// A version opened to look at: what the title shows ("Plan – Version 0.2 Entwurf").
    pub view_label: Option<String>,
    /// 1.19.2: who created, checked and released the version looked at, and whether each
    /// signature fits (for the viewer's band).
    pub view_sigs: Vec<(&'static str, crate::versions::Stamp, bool)>,
}

/// Who has a drawing open, by its lock file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockState {
    Free,
    Own,
    /// Another ShapePilot window (its lock is fresh).
    Other,
}

/// The lock file of a drawing: `.~lock.Name.spdx#` next to it (like LibreOffice).
pub fn lock_path(p: &Path) -> PathBuf {
    let name = format!(".~lock.{}#", file_name(p));
    match p.parent() {
        Some(d) => d.join(name),
        None => PathBuf::from(name),
    }
}

/// Whether `p` is open in this or another window. A lock not refreshed for a while (the window
/// ended without removing it) counts as free.
pub fn lock_state(p: &Path) -> LockState {
    let l = lock_path(p);
    let Ok(text) = std::fs::read_to_string(&l) else { return LockState::Free };
    if text.lines().next().and_then(|t| t.trim().parse::<u32>().ok()) == Some(std::process::id()) {
        return LockState::Own;
    }
    let fresh =
        std::fs::metadata(&l).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs_f64() < 3.0 * ALIVE_EVERY);
    if fresh { LockState::Other } else { LockState::Free }
}

fn documents_dir() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)?;
    // Windows: the Documents folder as Windows has it (it may be moved, e.g. to OneDrive), as the
    // setup's {userdocs}; a ShapePilot folder already in the plain one stays in use.
    if cfg!(windows) {
        let plain = home.join("Documents");
        if plain.join("ShapePilot").is_dir() {
            return Some(plain);
        }
        if let Some(d) = windows_documents().filter(|d| d.is_dir()) {
            return Some(d);
        }
    }
    if !cfg!(windows) {
        // The folder the desktop calls Documents (e.g. Dokumente), from user-dirs.dirs.
        let cfg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
        if let Ok(t) = std::fs::read_to_string(cfg.join("user-dirs.dirs")) {
            for l in t.lines() {
                if let Some(v) = l.trim().strip_prefix("XDG_DOCUMENTS_DIR=") {
                    let v = v.trim().trim_matches('"');
                    let p = match v.strip_prefix("$HOME") {
                        Some(rest) => home.join(rest.trim_start_matches('/')),
                        None => PathBuf::from(v),
                    };
                    if p.is_dir() {
                        return Some(p);
                    }
                }
            }
        }
        for n in ["Dokumente", "Documents"] {
            if home.join(n).is_dir() {
                return Some(home.join(n));
            }
        }
    }
    Some(home.join("Documents"))
}

/// The Documents folder Windows has set for the user (User Shell Folders, "Personal"), read with
/// `reg query`, environment variables filled in.
fn windows_documents() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", "/v", "Personal"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window.
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.trim_start().starts_with("Personal"))?;
    let raw = line.split("REG_").nth(1)?.split_once(char::is_whitespace)?.1.trim();
    // %USERPROFILE% and the like.
    let mut path = String::new();
    let mut rest = raw;
    while let Some(i) = rest.find('%') {
        path.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('%') {
            Some(j) => {
                path.push_str(&std::env::var(&after[..j]).unwrap_or_default());
                rest = &after[j + 1..];
            }
            None => {
                path.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    path.push_str(rest);
    (!path.trim().is_empty()).then(|| PathBuf::from(path.trim()))
}

/// The default template folder: Documents/ShapePilot/Vorlagen.
pub fn default_template_dir() -> Option<PathBuf> {
    documents_dir().map(|d| d.join("ShapePilot").join("Vorlagen"))
}

/// The name shown for a file.
pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string())
}

/// `path` with extension `ext` if it has none of the drawing extensions.
fn with_ext(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        path
    } else {
        doc::with_suffix(&path, &format!(".{ext}"))
    }
}

impl ShapeApp {
    /// The template folder in use.
    pub(crate) fn template_dir(&self) -> Option<PathBuf> {
        let t = self.files.opts.template_dir.trim();
        if t.is_empty() { default_template_dir() } else { Some(PathBuf::from(t)) }
    }

    /// Templates in the template folder, sorted by name.
    pub(crate) fn templates(&self) -> Vec<PathBuf> {
        let Some(d) = self.template_dir() else { return Vec::new() };
        let Ok(rd) = std::fs::read_dir(d) else { return Vec::new() };
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| doc::is_template(p)).collect();
        v.sort();
        v.truncate(200);
        v
    }

    /// The recent files and save options to store under [`crate::FILES_KEY`].
    pub fn files_json(&self) -> String {
        serde_json::to_string(&Stored {
            opts: self.files.opts.clone(),
            recent: self.files.recent.clone(),
            print: self.output.prefs.clone(),
            stencils: Some(self.stencil_prefs()),
        })
        .unwrap_or_default()
    }

    /// Use stored [`Self::files_json`].
    pub fn apply_files_json(&mut self, json: &str) {
        if let Ok(mut s) = serde_json::from_str::<Stored>(json) {
            s.recent.truncate(RECENT_MAX);
            s.opts.minutes = s.opts.minutes.clamp(1, 120);
            self.files.recent = s.recent;
            self.files.opts = s.opts;
            s.print.margins = s.print.margins.map(|m| if m.is_finite() { m.clamp(0.0, 50.0) } else { crate::output::DEFAULT_MARGIN });
            self.output.prefs = s.print;
            if let Some(p) = s.stencils {
                self.apply_stencil_prefs(p);
            }
        }
    }

    /// The folder for recovery files and backups (`None`: no recovery files).
    pub fn set_data_dir(&mut self, dir: Option<PathBuf>) {
        self.files.data_dir = dir;
        self.load_recent();
        self.load_own_words();
        self.load_conns();
    }

    fn recent_file(&self) -> Option<PathBuf> {
        self.files.data_dir.as_ref().map(|d| d.join("recent.json"))
    }

    /// Read the recent files all windows share (another window may have changed them).
    pub(crate) fn load_recent(&mut self) {
        let Some(f) = self.recent_file() else { return };
        if let Ok(t) = std::fs::read_to_string(f)
            && let Ok(mut v) = serde_json::from_str::<Vec<RecentFile>>(&t)
        {
            v.truncate(RECENT_MAX);
            self.files.recent = v;
        }
    }

    fn store_recent(&self) {
        let Some(f) = self.recent_file() else { return };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(t) = serde_json::to_string_pretty(&self.files.recent) {
            let _ = doc::save_file(&f, t.as_bytes(), &doc::Backup::None);
        }
    }

    /// Take the lock of `p` for this window (and give up the previous one).
    fn take_lock(&mut self, p: &Path) {
        if self.files.locked.as_deref() != Some(p) {
            self.release_lock();
        }
        if std::fs::write(lock_path(p), format!("{}\nShapePilot\n", std::process::id())).is_ok() {
            self.files.locked = Some(p.to_path_buf());
        }
    }

    /// Give up this window's lock.
    pub(crate) fn release_lock(&mut self) {
        if let Some(p) = self.files.locked.take()
            && lock_state(&p) == LockState::Own
        {
            let _ = std::fs::remove_file(lock_path(&p));
        }
    }

    /// The drawing is a new, empty one with nothing that would be lost (never saved or taken
    /// from Visio, one page without shapes, no masters, data sets or reports of its own): a file
    /// opened goes into this window, and closing it asks nothing.
    pub(crate) fn is_blank(&self) -> bool {
        self.files.path.is_none()
            && self.files.imported.is_none()
            && self.pages.len() == 1
            && self.shapes.is_empty()
            && self.pages.iter().all(|p| p.shapes.is_empty())
            && self.doc_masters.is_empty()
            && self.data_sets.is_empty()
            && self.reports.is_empty()
            && self.sources.is_empty()
            && self.table_log.is_empty()
    }

    /// Open `p` here if this window is blank, else in a new window; not if it is open elsewhere.
    fn open_where(&mut self, p: &Path, template: bool) {
        let template = template || doc::is_template(p);
        if !template
            && let Some(cur) = &self.files.path
            && cur == p
        {
            return;
        }
        if !template && lock_state(p) == LockState::Other {
            self.files.error = Some(self.t("file.already_open").replace("{}", &p.display().to_string()));
            return;
        }
        if self.is_blank() {
            self.open_path(p, template);
        } else {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            if !template {
                self.add_recent_file(&abs);
            }
            self.requests.spawn.push(Some(abs));
        }
    }

    /// The drawing's name: the file name or "Zeichnung1".
    pub(crate) fn doc_name(&self) -> String {
        if let Some(l) = &self.files.view_label {
            return l.clone();
        }
        match (&self.files.path, &self.files.imported) {
            (Some(p), _) => file_name(p),
            (None, Some(v)) => file_name(v),
            (None, None) => self.t("file.untitled"),
        }
    }

    /// The whole drawing as it is now (the active page from the live state).
    pub(crate) fn drawing(&self) -> Drawing {
        let pages = self
            .pages
            .iter()
            .enumerate()
            .map(|(i, e)| {
                if i == self.current
                    && let Some((settings, shapes, view)) = self.drawing_aside()
                {
                    // A master is being edited: the page as it waits behind it.
                    PageFile { name: e.name.clone(), settings: settings.clone(), frame: e.frame.clone(), view: Some(view), shapes: shapes.to_vec() }
                } else if i == self.current {
                    PageFile {
                        name: e.name.clone(),
                        settings: self.page.clone(),
                        frame: e.frame.clone(),
                        view: Some(self.canvas.view),
                        shapes: self.closed_shapes(),
                    }
                } else {
                    PageFile { name: e.name.clone(), settings: e.settings.clone(), frame: e.frame.clone(), view: e.view, shapes: e.shapes.clone() }
                }
            })
            .collect();
        let meta = Meta {
            program: format!("ShapePilot {}", self.version),
            current: self.current,
            props: self.doc.clone(),
            styles: self.styles.clone(),
            protect: self.protect,
            data_sets: self.data_sets.clone(),
            reports: self.reports.clone(),
            sources: self.sources.clone(),
            seen: self.seen.clone(),
            table_log: self.table_log.clone(),
            dims: self.dims.style.clone(),
            safety: self.cards.safety,
            guard: self.guard.clone(),
            ..Meta::default()
        };
        Drawing { meta, pages, frames: self.frames.clone(), masters: self.doc_masters.clone(), history: Default::default() }
    }

    /// What decides whether the drawing changed: everything but the views.
    fn content_key(&self) -> String {
        let mut d = self.drawing();
        for p in &mut d.pages {
            p.view = None;
        }
        d.meta.current = 0;
        d.meta.program.clear();
        // The texts and ticks of the revision table are kept with the versions.
        let rows: Vec<(bool, &Option<String>)> = self.versions.versions.iter().map(|v| (v.in_revisions, &v.text)).collect();
        serde_json::to_string(&(&d.meta, &d.pages, &d.frames, &d.masters, rows)).unwrap_or_default()
    }

    /// The revision list follows the versions, the language and the date format.
    pub(crate) fn revisions_frame(&mut self) {
        if !self.versions.is_empty() || !self.doc.earlier.is_empty() {
            self.versions.fill_revisions(&mut self.doc);
        }
    }

    /// The current state counts as saved.
    pub(crate) fn mark_saved(&mut self) {
        self.files.saved = Some(self.content_key());
        self.files.dirty = false;
    }

    /// Check now and then whether the drawing changed since it was saved.
    pub(crate) fn check_dirty(&mut self, now: f64) {
        if now - self.files.last_check < CHECK_EVERY && self.files.saved.is_some() {
            return;
        }
        self.files.last_check = now;
        let key = self.content_key();
        match &self.files.saved {
            None => self.files.saved = Some(key),
            Some(s) => self.files.dirty = *s != key,
        }
        // An empty drawing has nothing to save.
        if self.is_blank() {
            self.files.dirty = false;
        }
    }

    /// Put a drawing into the interface.
    pub(crate) fn load_drawing(&mut self, mut d: Drawing, path: Option<PathBuf>) {
        self.finish_text_edit();
        self.cards = Default::default();
        self.files.imported = None;
        self.files.view_label = None;
        self.files.view_sigs.clear();
        self.versions = std::mem::take(&mut d.history);
        self.versions_win = None;
        self.guard = std::mem::take(&mut d.meta.guard);
        self.open_pw = None;
        self.export_plain_ok = false;
        self.protect_win = None;
        let mut max_id = 0;
        self.pages = d
            .pages
            .into_iter()
            .map(|mut p| {
                p.shapes.iter_mut().for_each(crate::shapes::Shape::free_fields_to_data);
                max_id = p.shapes.iter().map(crate::shapes::Shape::max_id).fold(max_id, u64::max);
                PageEntry { name: p.name, settings: p.settings, frame: p.frame, view: p.view, shapes: p.shapes, history: Default::default() }
            })
            .collect();
        if self.pages.is_empty() {
            self.pages.push(PageEntry { name: format!("{}-1", self.t("page.prefix")), settings: self.default_page.clone(), ..PageEntry::default() });
        }
        // Frames from before 1.10 (a frame name on the page) become a frame shape and, with a
        // title block, a docked head.
        let english = d.meta.props.english;
        self.doc_masters.clear();
        let mut next = max_id + 1;
        for e in &mut self.pages {
            let Some(name) = e.frame.take() else { continue };
            let Some(t) = d.frames.iter().find(|f| f.name == name) else { continue };
            let size = e.settings.size_mm();
            let mut add = crate::frames::migrate(t, size, english);
            for s in &mut add {
                s.renumber(&mut next);
            }
            let (frame, heads): (Vec<_>, Vec<_>) = add.into_iter().partition(|s| s.frame.is_some());
            for f in frame {
                e.shapes.insert(0, f);
            }
            for h in heads {
                if let Some(id) = h.master.clone()
                    && !self.doc_masters.iter().any(|m| m.id == id)
                    && let Some(m) = crate::frames::frame_stencil(english).masters.into_iter().find(|m| m.id == id)
                {
                    self.doc_masters.push(m);
                }
                e.shapes.push(h);
            }
            crate::frames::fit_layout(&mut e.shapes, size);
        }
        max_id = next - 1;
        self.current = d.meta.current.min(self.pages.len() - 1);
        self.page = self.pages[self.current].settings.clone();
        self.load_page_shapes();
        match self.pages[self.current].view {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.frames = d.frames;
        for mut m in d.masters {
            m.shape.free_fields_to_data();
            if !self.doc_masters.iter().any(|x| x.id == m.id) {
                self.doc_masters.push(m);
            }
        }
        self.doc = d.meta.props;
        // One list of versions and revisions (1.22.12).
        self.versions.merge_revisions(&mut self.doc);
        self.styles = if d.meta.styles.is_empty() { crate::sheet::default_styles(self.doc.english) } else { d.meta.styles };
        self.protect = d.meta.protect;
        self.data_sets = d.meta.data_sets;
        // Data sets from 1.8 have no number yet.
        let mut next = self.data_sets.iter().map(|s| s.id).max().unwrap_or(0);
        let mut seen: Vec<u32> = Vec::new();
        for s in &mut self.data_sets {
            if s.id == 0 || seen.contains(&s.id) {
                next += 1;
                s.id = next;
            }
            seen.push(s.id);
        }
        self.reports = d.meta.reports;
        self.sources = d.meta.sources;
        self.seen = d.meta.seen;
        self.table_log = d.meta.table_log;
        self.dims = Default::default();
        self.dims.style = d.meta.dims;
        self.cards.safety = d.meta.safety;
        self.dims.style.sanitize();
        self.db.write = None;
        self.db.greet = self.sources.iter().any(|s| s.on_open);
        self.tsheet.fresh = true;
        self.next_id = max_id + 1;
        self.sel.clear();
        self.obj_drag = None;
        self.text_edit = None;
        self.canvas.selected = None;
        self.canvas.drag = crate::canvas::Drag::None;
        self.end_cline_tool();
        self.files.path = path;
        self.forget_page_transfer();
        // Text fields show today's values before the drawing counts as saved.
        self.refresh_fields();
        self.mark_saved();
        // The ShapePilot Viewer starts each drawing on the whole page, with fresh versions.
        if self.standalone {
            self.versions_win = None;
            self.files.view_sigs.clear();
            self.viewer_start();
        }
    }

    /// A new, empty drawing.
    pub(crate) fn new_drawing(&mut self) {
        let page = PageFile { name: format!("{}-1", self.t("page.prefix")), settings: self.default_page.clone(), ..PageFile::default() };
        let props = self.new_props();
        let d = Drawing { meta: Meta { props, ..Meta::default() }, pages: vec![page], frames: Vec::new(), masters: Vec::new(), history: Default::default() };
        self.load_drawing(d, None);
        self.remove_recovery();
        self.release_lock();
    }

    /// Do `after`, asking first about unsaved changes (New and Open go to another window, so only
    /// Close and Quit ask).
    /// The program to start on closing did not start: the window stays, and closing asks again.
    pub fn stay_open(&mut self, message: String) {
        self.files.allow_close = false;
        self.set_status(message);
    }

    pub(crate) fn guard(&mut self, after: After) {
        if self.files.dirty && matches!(after, After::Close | After::Quit) {
            self.files.ask = Some(after);
        } else {
            self.perform(after);
        }
    }

    fn perform(&mut self, after: After) {
        match after {
            After::New => self.requests.spawn.push(None),
            After::Close => self.new_drawing(),
            After::NewFrom(p) => self.open_where(&p, true),
            After::Open(Some(p)) => self.open_where(&p, false),
            After::Open(None) => {
                let ask = FileAsk {
                    save: false,
                    title: self.t("file.open"),
                    dir: self.files.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)),
                    name: String::new(),
                    filters: vec![
                        (self.t("file.filter_any"), vec![doc::EXT.into(), doc::TEMPLATE_EXT.into(), doc::VISIO_EXT.into(), "drawio".into(), "dio".into(), "xml".into()]),
                        (self.t("file.filter_visio"), vec![doc::VISIO_EXT.into()]),
                        (self.t("file.filter_drawio"), doc::DRAWIO_EXTS.iter().map(|e| (*e).to_string()).collect()),
                    ],
                };
                // Cancelled: the File page stays.
                if let Some(p) = self.ask_file(&ask) {
                    self.backstage = false;
                    self.open_where(&p, false);
                }
            }
            After::Quit => {
                if self.ask_stencils_before_quit() {
                    return;
                }
                self.remove_recovery();
                self.release_lock();
                self.files.allow_close = true;
                self.requests.launch = self.sys.launch.take();
                self.requests.open_cad = std::mem::take(&mut self.files.then_cad);
                self.requests.quit = true;
            }
        }
    }

    pub(crate) fn ask_file(&self, ask: &FileAsk) -> Option<PathBuf> {
        match &self.file_dialog {
            Some(f) => f(ask),
            None => None,
        }
    }

    /// Open a file; a template (or `as_template`) becomes a new drawing without a name.
    pub(crate) fn open_path(&mut self, p: &Path, as_template: bool) {
        self.open_path_pw(p, as_template, None);
    }

    /// Open a file; an encrypted drawing with `password` (asked for when missing). False only
    /// when the password does not fit.
    pub(crate) fn open_path_pw(&mut self, p: &Path, as_template: bool, password: Option<String>) -> bool {
        // The ShapePilot Viewer opens drawings only (1.19.3).
        if self.standalone && self.files.view_label.is_none() && !crate::viewer::is_drawing(p) {
            self.files.error = Some(format!("{}\n{}", self.t("viewer.only_drawings"), p.display()));
            return true;
        }
        if self.open_transfer(p) {
            return true;
        }
        if doc::is_visio(p) {
            self.open_visio(p);
            return true;
        }
        if doc::is_drawio(p) {
            self.open_drawio(p);
            return true;
        }
        if !as_template && !doc::is_template(p) && lock_state(p) == LockState::Other {
            self.files.error = Some(self.t("file.already_open").replace("{}", &p.display().to_string()));
            return true;
        }
        match doc::load_file_with(p, password.as_deref()) {
            Err(e) if e == doc::NEEDS_PASSWORD => {
                self.ask_pw(crate::protect_ui::PwFor::Open(p.to_path_buf(), as_template));
                true
            }
            Err(e) if e == doc::WRONG_PASSWORD => false,
            Ok((mut d, warnings)) => {
                // A version opened to look at: no file behind the window.
                if !d.meta.view_only.is_empty() {
                    let label = d.meta.view_only.clone();
                    d.history = Default::default();
                    let sigs = d.meta.view_version.take().map(|v| crate::versions::stamps_of(&v, &d)).unwrap_or_default();
                    d.meta.view_only.clear();
                    self.load_drawing(d, None);
                    self.release_lock();
                    self.files.view_label = Some(label.clone());
                    self.files.view_sigs = sigs;
                    self.viewer_start();
                    self.set_status(self.t("ver.viewing").replace("{}", &label));
                    let _ = std::fs::remove_file(p);
                    return true;
                }
                let template = as_template || doc::is_template(p) || d.meta.template;
                if template {
                    d.history = Default::default();
                }
                self.load_drawing(d, if template { None } else { Some(p.to_path_buf()) });
                if !template {
                    self.open_pw = password;
                }
                self.remove_recovery();
                if template {
                    self.release_lock();
                } else {
                    self.add_recent_file(p);
                    self.take_lock(p);
                }
                let mut msg = self.t(if template { "file.opened_template" } else { "file.opened" }).replace("{}", &file_name(p));
                if warnings.iter().any(|w| w.starts_with("newer:")) {
                    msg = self.t("file.newer");
                } else if !warnings.is_empty() {
                    msg = format!("{msg} ({})", self.t("file.partly"));
                }
                self.set_status(msg);
                // Signatures that do not fit any more: the file was changed outside ShapePilot.
                let bad: Vec<String> = self.versions.invalid().iter().filter_map(|i| self.versions.versions.get(*i)).map(|v| v.label(self.doc.english)).collect();
                if !bad.is_empty() {
                    self.files.error = Some(self.t("ver.bad_signatures").replace("{}", &bad.join(", ")));
                }
                true
            }
            Err(e) => {
                self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.open_failed"), p.display()));
                true
            }
        }
    }

    /// Open a Visio drawing: it becomes a new ShapePilot drawing (saved as .spdx, exported back to
    /// Visio separately); the Visio file stays as it is.
    pub(crate) fn open_visio(&mut self, p: &Path) {
        let result =
            std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| crate::visio::import_vsdx(&b, &self.default_page, &self.t("st.picture")));
        match result {
            Ok((mut d, rep)) => {
                d.meta.props = self.new_props();
                self.load_drawing(d, None);
                self.remove_recovery();
                self.release_lock();
                self.files.imported = Some(p.to_path_buf());
                // Not saved yet: it counts as changed.
                self.files.saved = Some(String::new());
                self.files.dirty = true;
                let msg = self
                    .t("visio.opened")
                    .replace("{f}", &file_name(p))
                    .replace("{p}", &rep.pages.to_string())
                    .replace("{s}", &rep.shapes.to_string())
                    .replace("{c}", &rep.connectors.to_string())
                    .replace("{g}", &rep.glued.to_string())
                    .replace("{b}", &rep.pictures.to_string());
                let msg = if rep.patterns > 0 { format!("{msg} · {}", self.t("visio.patterns").replace("{n}", &rep.patterns.to_string())) } else { msg };
                self.set_status(msg);
            }
            Err(e) => {
                self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.open_failed"), p.display()));
            }
        }
    }

    /// Read a draw.io file into pages (one per draw.io page).
    fn read_drawio(&self, p: &Path) -> Result<(Vec<crate::drawio::DrawioPage>, crate::drawio::ReadReport), String> {
        let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
        if !crate::drawio::looks_like_drawio(&bytes) {
            return Err(self.t("drawio.not_drawio"));
        }
        let svg = |b: &[u8]| crate::pictures::svg_png(b);
        let (picture, layer, page) = (self.t("st.picture"), self.t("drawio.layer"), tr(self.lang, "page.prefix").to_string());
        let opts = crate::drawio::ReadOpts { picture: &picture, layer: &layer, page: &page, svg: &svg };
        crate::drawio::read(&bytes, &self.default_page, &opts)
    }

    /// The status line after reading a draw.io file.
    fn drawio_message(&self, id: &str, p: &Path, rep: &crate::drawio::ReadReport) -> String {
        let mut msg = self
            .t(id)
            .replace("{f}", &file_name(p))
            .replace("{p}", &rep.pages.to_string())
            .replace("{s}", &rep.shapes.to_string())
            .replace("{c}", &rep.connectors.to_string())
            .replace("{g}", &rep.glued.to_string());
        if rep.pictures > 0 {
            msg.push_str(" · ");
            msg.push_str(&self.t("drawio.pictures").replace("{n}", &rep.pictures.to_string()));
        }
        if rep.unknown > 0 {
            msg.push_str(" · ");
            msg.push_str(&self.t("drawio.unknown").replace("{n}", &rep.unknown.to_string()));
        }
        msg
    }

    /// Open a draw.io drawing: it becomes a new ShapePilot drawing, one page per draw.io page;
    /// the draw.io file stays as it is.
    pub(crate) fn open_drawio(&mut self, p: &Path) {
        match self.read_drawio(p) {
            Ok((pages, rep)) => {
                let pages = pages
                    .into_iter()
                    .map(|pg| crate::doc::PageFile { name: pg.name, settings: pg.settings, frame: None, view: None, shapes: pg.shapes })
                    .collect();
                let mut d = crate::doc::Drawing { pages, ..crate::doc::Drawing::default() };
                d.meta.props = self.new_props();
                self.load_drawing(d, None);
                self.remove_recovery();
                self.release_lock();
                self.files.imported = Some(p.to_path_buf());
                self.files.saved = Some(String::new());
                self.files.dirty = true;
                let msg = self.drawio_message("drawio.opened", p, &rep);
                self.set_status(msg);
            }
            Err(e) => {
                self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.open_failed"), p.display()));
            }
        }
    }

    /// Einfügen › draw.io-Zeichnung…: its pages come in after the active page.
    pub(crate) fn insert_drawio(&mut self) {
        let ask = FileAsk {
            save: false,
            title: self.t("insert.drawio"),
            dir: self.files.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)),
            name: String::new(),
            filters: vec![(self.t("file.filter_drawio"), doc::DRAWIO_EXTS.iter().map(|e| (*e).to_string()).collect())],
        };
        let Some(p) = self.ask_file(&ask) else { return };
        match self.read_drawio(&p) {
            Ok((pages, rep)) => {
                if self.pages.len() + pages.len() > 999 {
                    self.files.error = Some(self.t("drawio.too_many"));
                    return;
                }
                self.tab_sel.clear();
                self.sync_page();
                let mut at = (self.current + 1).min(self.pages.len());
                let first = at;
                for pg in pages {
                    let mut shapes = pg.shapes;
                    self.fresh_copy_names(&mut shapes);
                    let top = shapes.iter().map(crate::shapes::Shape::max_id).max().unwrap_or(0);
                    self.next_id = self.next_id.max(top);
                    let base = pg.name;
                    let name = if self.pages.iter().any(|e| e.name == base) {
                        (2..).map(|n| format!("{base} ({n})")).find(|n| !self.pages.iter().any(|e| &e.name == n)).unwrap_or(base)
                    } else {
                        base
                    };
                    self.pages.insert(at, crate::pages::PageEntry { name, settings: pg.settings, shapes, ..crate::pages::PageEntry::default() });
                    at += 1;
                }
                self.current = first;
                self.page = self.pages[first].settings.clone();
                self.load_page_shapes();
                self.canvas.fit = Some(crate::canvas::Fit::WholePage);
                self.canvas.selected = None;
                self.files.dirty = true;
                let msg = self.drawio_message("drawio.inserted", &p, &rep);
                self.set_status(msg);
            }
            Err(e) => {
                self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.open_failed"), p.display()));
            }
        }
    }

    /// Put `p` first in the recent files (pinned ones stay).
    pub(crate) fn add_recent_file(&mut self, p: &Path) {
        self.load_recent();
        let pinned = self.files.recent.iter().any(|r| r.path == p && r.pinned);
        self.files.recent.retain(|r| r.path != p);
        self.files.recent.insert(0, RecentFile { path: p.to_path_buf(), pinned });
        // Drop the oldest unpinned ones beyond the limit.
        while self.files.recent.len() > RECENT_MAX {
            match self.files.recent.iter().rposition(|r| !r.pinned) {
                Some(i) => {
                    self.files.recent.remove(i);
                }
                None => break,
            }
        }
        self.store_recent();
    }

    /// The backup copy as the options say.
    pub(crate) fn backup_mode(&self) -> doc::Backup {
        match (&self.files.opts, &self.files.data_dir) {
            (o, _) if !o.backup => doc::Backup::None,
            (o, _) if o.beside => doc::Backup::Beside,
            (_, Some(dir)) => doc::Backup::Dir(dir.join("backups")),
            (_, None) => doc::Backup::Beside,
        }
    }

    /// Save to `path`; a template does not change the drawing's name. True on success.
    pub(crate) fn save_to(&mut self, path: &Path, template: bool) -> bool {
        if lock_state(path) == LockState::Other {
            self.files.error = Some(self.t("file.already_open").replace("{}", &path.display().to_string()));
            return false;
        }
        self.sync_page();
        let mut d = self.drawing();
        d.meta.template = template;
        // Versions belong to drawings only.
        if !template {
            d.history = self.versions.clone();
        }
        let backup = self.backup_mode();
        if template && let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Templates are never encrypted.
        let pw = if template { None } else { self.open_pw.as_deref() };
        let result = doc::write_with(&d, pw).and_then(|bytes| doc::save_file(path, &bytes, if template { &doc::Backup::None } else { &backup }));
        match result {
            Ok(warning) => {
                if template {
                    self.set_status(self.t("file.saved_template").replace("{}", &file_name(path)));
                } else {
                    self.files.path = Some(path.to_path_buf());
                    self.files.imported = None;
                    // The viewer stays a viewer after Speichern unter (1.19.2).
                    if self.files.view_label.is_none() {
                        self.take_lock(path);
                    }
                    self.mark_saved();
                    self.add_recent_file(path);
                    self.remove_recovery();
                    let mut msg = self.t("file.saved").replace("{}", &file_name(path));
                    if let Some(w) = warning {
                        msg = format!("{msg} – {}: {w}", self.t("file.backup_failed"));
                    }
                    self.set_status(msg);
                }
                true
            }
            Err(e) => {
                self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.save_failed"), path.display()));
                false
            }
        }
    }

    /// Save; without a name like Save As. True if saved.
    pub(crate) fn save(&mut self) -> bool {
        match self.files.path.clone() {
            Some(p) => self.save_to(&p, false),
            None => self.save_as(),
        }
    }

    /// Save under a new name. True if saved.
    pub(crate) fn save_as(&mut self) -> bool {
        let dir = self.files.path.as_ref().or(self.files.imported.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf));
        let name = match (&self.files.path, &self.files.imported) {
            (Some(p), _) => file_name(p),
            // A Visio drawing is saved under its name as ShapePilot drawing.
            (None, Some(v)) => format!("{}.{}", v.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), doc::EXT),
            (None, None) => format!("{}.{}", self.t("file.untitled"), doc::EXT),
        };
        let ask =
            FileAsk { save: true, title: self.t("file.save_as"), dir, name, filters: vec![(self.t("file.filter_drawing"), vec![doc::EXT.into()])] };
        match self.ask_file(&ask) {
            Some(p) => self.save_to(&with_ext(p, doc::EXT), false),
            None => false,
        }
    }

    /// Save as template (into the template folder by default).
    pub(crate) fn save_template(&mut self) {
        let stem =
            self.files.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.t("file.untitled"));
        let dir = self.template_dir();
        if let Some(d) = &dir {
            let _ = std::fs::create_dir_all(d);
        }
        let ask = FileAsk {
            save: true,
            title: self.t("file.save_template"),
            dir,
            name: format!("{stem}.{}", doc::TEMPLATE_EXT),
            filters: vec![(self.t("file.filter_template"), vec![doc::TEMPLATE_EXT.into()])],
        };
        if let Some(p) = self.ask_file(&ask) {
            self.save_to(&with_ext(p, doc::TEMPLATE_EXT), true);
        }
    }

    fn recovery_base(&self) -> Option<PathBuf> {
        self.files.data_dir.as_ref().map(|d| d.join("recovery").join(format!("recovery-{}", std::process::id())))
    }

    /// Open a drawing or template given at start.
    pub fn open_file(&mut self, p: &Path) {
        if self.standalone {
            self.open_path(p, false);
            return;
        }
        // A stencil (double-click in the file manager) opens in the Shapes window.
        let ext = p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        let r = match ext.as_deref() {
            Some(e) if e == crate::stencil::EXT => self.open_stencil(crate::stencils::Source::File(p.to_path_buf())),
            Some("vssx") => self.import_visio(p),
            _ => {
                self.open_path(p, false);
                return;
            }
        };
        match r {
            Ok(()) => {
                if !self.bars.shown(crate::sidebar::Content::Stencils) {
                    self.bars.toggle(crate::sidebar::Content::Stencils);
                }
            }
            Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.open_failed"), p.display())),
        }
    }

    /// Delete this window's recovery file.
    pub(crate) fn remove_recovery(&mut self) {
        if let Some(b) = self.recovery_base() {
            for s in [".spdx", ".json", ".alive"] {
                let _ = std::fs::remove_file(doc::with_suffix(&b, s));
            }
        }
        // The next recovery file comes a full interval after this.
        self.files.last_auto = 0.0;
    }

    /// Write a recovery file now and then while there are unsaved changes.
    pub(crate) fn auto_save(&mut self, now: f64) {
        let Some(base) = self.recovery_base() else { return };
        if !self.files.opts.auto {
            return;
        }
        if self.files.last_auto == 0.0 {
            self.files.last_auto = now;
        }
        if self.files.dirty && now - self.files.last_auto >= f64::from(self.files.opts.minutes.clamp(1, 120)) * 60.0 {
            self.files.last_auto = now;
            if let Some(dir) = base.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let mut d = self.drawing();
            d.history = self.versions.clone();
            if let Ok(bytes) = doc::write_with(&d, self.open_pw.as_deref()) {
                let _ = doc::save_file(&doc::with_suffix(&base, ".spdx"), &bytes, &doc::Backup::None);
                let info = serde_json::json!({ "original": self.files.path });
                let _ = std::fs::write(doc::with_suffix(&base, ".json"), info.to_string());
            }
        }
        // A sign of life, so another window does not offer this file as left over.
        if now - self.files.last_alive >= ALIVE_EVERY && doc::with_suffix(&base, ".spdx").exists() {
            self.files.last_alive = now;
            let _ = std::fs::write(doc::with_suffix(&base, ".alive"), "1");
        }
    }

    /// Recovery files left by windows that ended without saving (call once at start).
    pub fn find_recovery(&mut self) {
        let Some(dir) = self.files.data_dir.as_ref().map(|d| d.join("recovery")) else { return };
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        let own = format!("recovery-{}.spdx", std::process::id());
        let fresh = |p: &Path| {
            std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs_f64() < 3.0 * ALIVE_EVERY)
        };
        let mut found = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            let name = file_name(&p);
            if !name.starts_with("recovery-") || !name.ends_with(".spdx") || name == own {
                continue;
            }
            let base = p.with_extension("");
            if fresh(&doc::with_suffix(&base, ".alive")) {
                continue;
            }
            let original = std::fs::read_to_string(doc::with_suffix(&base, ".json"))
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.get("original").and_then(|o| o.as_str()).map(PathBuf::from));
            found.push(Recovery { file: p, original });
        }
        found.truncate(10);
        self.files.recovery = found;
    }

    /// Take over a recovery file (encrypted ones with `password`); false when it does not fit.
    pub(crate) fn recover_with(&mut self, r: &Recovery, password: Option<String>) -> bool {
        let lang = self.lang;
        match doc::load_file_with(&r.file, password.as_deref()) {
            Err(e) if e == doc::WRONG_PASSWORD => return false,
            Ok((d, _)) => {
                let original = r.original.clone().filter(|p| lock_state(p) != LockState::Other);
                self.load_drawing(d, original.clone());
                self.open_pw = password;
                if let Some(p) = &original {
                    self.take_lock(p);
                }
                // Restored work is not saved yet.
                self.files.saved = Some(String::new());
                self.files.dirty = true;
                self.set_status(tr(lang, "file.recovered"));
            }
            Err(e) => self.files.error = Some(format!("{}\n{e}", tr(lang, "file.open_failed"))),
        }
        Self::drop_recovery_file(r);
        true
    }

    fn drop_recovery_file(r: &Recovery) {
        let base = r.file.with_extension("");
        for s in [".spdx", ".json", ".alive"] {
            let _ = std::fs::remove_file(doc::with_suffix(&base, s));
        }
    }

    /// Run the file part of a frame: dirty check, automatic saving, window title, close request.
    pub(crate) fn files_frame(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.check_dirty(now);
        self.auto_save(now);
        // Keep the lock fresh, so other windows see the drawing is open.
        if now - self.files.last_lock >= ALIVE_EVERY
            && let Some(p) = self.files.locked.clone()
        {
            self.files.last_lock = now;
            let _ = std::fs::write(lock_path(&p), format!("{}\nShapePilot\n", std::process::id()));
        }
        let program = if self.standalone { "ShapePilot Viewer" } else { "ShapePilot" };
        let title = format!("{}{} – {program}", self.doc_name(), if self.files.dirty { "*" } else { "" });
        if title != self.files.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.files.title = title;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if (self.files.dirty || self.stencils_dirty()) && !self.files.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.files.ask.is_none() {
                    self.files.then_cad = false;
                    self.files.ask = Some(After::Quit);
                }
            } else {
                self.remove_recovery();
                self.release_lock();
                self.drop_window_entry();
            }
        }
    }

    /// The windows of this part: unsaved changes, recovery, errors, New/Recent in the classic menu.
    pub(crate) fn file_windows(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        if let Some(after) = self.files.ask.clone() {
            let mut choice = None;
            egui::Window::new(tr(lang, "file.ask_title"))
                .id(egui::Id::new("sp_ask_save"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(tr(lang, "file.ask").replace("{}", &self.doc_name()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "file.ask_save")).clicked() {
                            choice = Some(0);
                        }
                        if ui.button(tr(lang, "file.ask_discard")).clicked() {
                            choice = Some(1);
                        }
                        if ui.button(tr(lang, "dlg.cancel")).clicked() {
                            choice = Some(2);
                        }
                    });
                });
            match choice {
                Some(0) => {
                    self.files.ask = None;
                    if self.save() {
                        self.perform(after);
                    }
                }
                Some(1) => {
                    self.files.ask = None;
                    self.perform(after);
                }
                Some(_) => self.files.ask = None,
                None => {}
            }
        }
        if let Some(r) = self.files.recovery.first().cloned() {
            let mut choice = None;
            egui::Window::new(tr(lang, "file.recover_title"))
                .id(egui::Id::new("sp_recover"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(tr(lang, "file.recover"));
                    ui.add_space(4.0);
                    let name = r.original.as_deref().map(file_name).unwrap_or_else(|| tr(lang, "file.untitled").to_string());
                    ui.strong(name);
                    if let Some(t) = std::fs::metadata(&r.file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()) {
                        ui.label(RichText::new(tr(lang, "file.recover_age").replace("{}", &(t.as_secs() / 60).to_string())).small().weak());
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "file.recover_yes")).clicked() {
                            choice = Some(true);
                        }
                        if ui.button(tr(lang, "file.recover_no")).clicked() {
                            choice = Some(false);
                        }
                    });
                });
            match choice {
                Some(true) => {
                    self.files.recovery.remove(0);
                    if doc::is_encrypted_file(&r.file) {
                        // Encrypted like the drawing: the password first.
                        self.ask_pw(crate::protect_ui::PwFor::Recover(r.clone()));
                    } else {
                        self.recover_with(&r, None);
                    }
                }
                Some(false) => {
                    self.files.recovery.remove(0);
                    Self::drop_recovery_file(&r);
                }
                None => {}
            }
        }
        if let Some(e) = self.files.error.clone() {
            let mut ok = false;
            egui::Window::new(tr(lang, "file.error_title"))
                .id(egui::Id::new("sp_file_error"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(e);
                    ui.add_space(8.0);
                    ok = ui.button(tr(lang, "dlg.ok")).clicked();
                });
            if ok {
                self.files.error = None;
            }
        }
        if let Some(page) = self.files.window {
            let mut open = true;
            let title = tr(lang, if page == FilePage::New { "file.new" } else { "file.recent" });
            let mut act = None;
            egui::Window::new(title).id(egui::Id::new("sp_files_window")).collapsible(false).open(&mut open).default_width(640.0).show(ctx, |ui| {
                act = self.file_page_ui(ui, page);
            });
            if act.is_some() || !open {
                self.files.window = None;
            }
            if let Some(a) = act {
                self.file_act(a);
            }
        }
    }

    /// The New or Open page (backstage, or a window in the classic menu).
    pub(crate) fn file_page_ui(&mut self, ui: &mut Ui, page: FilePage) -> Option<FileAct> {
        let lang = self.lang;
        let mut act = None;
        match page {
            FilePage::New => {
                ui.heading(tr(lang, "file.new"));
                ui.add_space(8.0);
                if ui.button(RichText::new(tr(lang, "file.blank")).size(15.0)).clicked() {
                    act = Some(FileAct::Run(After::New));
                }
                ui.add_space(12.0);
                ui.strong(tr(lang, "file.templates"));
                let dir = self.template_dir();
                ui.label(RichText::new(dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default()).small().weak());
                ui.add_space(4.0);
                let list = self.templates();
                if list.is_empty() {
                    ui.label(RichText::new(tr(lang, "file.no_templates")).weak());
                }
                for t in list {
                    let name = t.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.link(name).on_hover_text(t.display().to_string()).clicked() {
                        act = Some(FileAct::Run(After::NewFrom(t)));
                    }
                }
            }
            FilePage::Open => {
                ui.horizontal(|ui| {
                    ui.heading(tr(lang, "file.recent"));
                    ui.add_space(16.0);
                    if ui.button(tr(lang, "file.browse")).clicked() {
                        act = Some(FileAct::Run(After::Open(None)));
                    }
                });
                ui.add_space(8.0);
                if self.files.recent.is_empty() {
                    ui.label(RichText::new(tr(lang, "backstage.recent_empty")).weak());
                }
                let mut order: Vec<(usize, RecentFile)> = self.files.recent.iter().cloned().enumerate().collect();
                order.sort_by_key(|(i, r)| (!r.pinned, *i));
                // One file per row over the whole width: pin, name with its folder below (cut off
                // with "…" when too long, whole path as a tooltip), remove at the right edge;
                // a scroll bar at the right when the list is longer than the window.
                egui::ScrollArea::vertical().id_salt("sp_recent").auto_shrink([false, true]).show(ui, |ui| {
                    for (k, (_, r)) in order.into_iter().enumerate() {
                        if k > 0 {
                            ui.separator();
                        }
                        let exists = r.path.is_file();
                        ui.horizontal(|ui| {
                            let pin = crate::widgets::icon_button(ui, if r.pinned { "pin" } else { "pin-off" }, true)
                                .on_hover_text(tr(lang, if r.pinned { "file.unpin" } else { "file.pin" }));
                            if pin.clicked() {
                                act = Some(FileAct::Pin(r.path.clone()));
                            }
                            ui.add_space(6.0);
                            // The file type icon, as in the file manager.
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                            if let Some(t) = crate::pictures::file_icon(ui.ctx(), &r.path) {
                                let tint = if exists { Color32::WHITE } else { Color32::from_white_alpha(110) };
                                ui.painter().image(t, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
                            }
                            ui.add_space(4.0);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_space(8.0);
                                if crate::widgets::icon_button(ui, "x", true).on_hover_text(tr(lang, "file.remove_recent")).clicked() {
                                    act = Some(FileAct::Forget(r.path.clone()));
                                }
                                ui.add_space(12.0);
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    let name = RichText::new(file_name(&r.path)).size(14.5);
                                    let name = if exists { name } else { name.strikethrough().color(Color32::from_gray(140)) };
                                    let link = ui.add(egui::Link::new(name)).on_hover_text(r.path.display().to_string());
                                    if link.clicked() && exists {
                                        act = Some(FileAct::Run(After::Open(Some(r.path.clone()))));
                                    }
                                    let parent = r.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                                    let folder = if exists { parent } else { format!("{parent} – {}", tr(lang, "file.missing")) };
                                    ui.add(egui::Label::new(RichText::new(folder).small().weak()).truncate());
                                });
                            });
                        });
                    }
                });
            }
        }
        act
    }

    /// Do what the New / Open page asked for.
    pub(crate) fn file_act(&mut self, a: FileAct) {
        match a {
            FileAct::Run(after) => {
                if after != After::Open(None) {
                    self.backstage = false;
                }
                self.guard(after);
            }
            FileAct::Pin(p) => {
                self.load_recent();
                if let Some(r) = self.files.recent.iter_mut().find(|r| r.path == p) {
                    r.pinned = !r.pinned;
                }
                self.store_recent();
            }
            FileAct::Forget(p) => {
                self.load_recent();
                self.files.recent.retain(|r| r.path != p);
                self.store_recent();
            }
        }
    }
}

/// An action from the New / Open page.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAct {
    Run(After),
    Pin(PathBuf),
    Forget(PathBuf),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{Kind, Shape};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sp-files-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::create_dir_all(&d);
        d
    }

    fn app_with_drawing() -> ShapeApp {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.check_dirty(0.0);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.run("insert.page");
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (5.0, 5.0), (20.0, 10.0)), false);
        a.doc.title = "Plan".into();
        a
    }

    #[test]
    fn changes_make_it_dirty_and_saving_clean() {
        let d = tmp("dirty");
        let mut a = app_with_drawing();
        a.check_dirty(10.0);
        assert!(a.files.dirty);
        let f = d.join("plan.spdx");
        assert!(a.save_to(&f, false));
        assert!(!a.files.dirty && a.files.path.as_deref() == Some(f.as_path()));
        assert_eq!(a.files.recent.first().map(|r| r.path.clone()), Some(f.clone()));
        // A changed view alone is no change.
        a.canvas.view.zoom *= 2.0;
        a.check_dirty(20.0);
        assert!(!a.files.dirty);
        a.shapes.clear();
        a.check_dirty(30.0);
        assert!(a.files.dirty);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_and_open_give_the_same_drawing() {
        let d = tmp("round");
        let mut a = app_with_drawing();
        let f = d.join("plan.spdx");
        assert!(a.save_to(&f, false));
        let before = a.drawing();
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.open_path(&f, false);
        assert_eq!(b.files.error, None);
        let after = b.drawing();
        assert_eq!(after.pages.len(), 2);
        assert_eq!(after.pages.iter().map(|p| &p.shapes).collect::<Vec<_>>(), before.pages.iter().map(|p| &p.shapes).collect::<Vec<_>>());
        assert_eq!(after.meta.props.title, "Plan");
        assert_eq!(b.current, a.current);
        assert!(b.next_id > b.drawing().pages.iter().flat_map(|p| p.shapes.iter()).map(|s| s.id).max().unwrap_or(0));
        assert!(!b.files.dirty);
        // As template: a copy without a name.
        let t = d.join("plan.sptx");
        assert!(a.save_to(&t, true));
        assert_eq!(a.files.path.as_deref(), Some(f.as_path()), "the drawing keeps its name");
        let mut c = ShapeApp::new("t", crate::Lang::De);
        c.open_path(&t, false);
        assert_eq!(c.files.path, None);
        assert_eq!(c.drawing().pages.len(), 2);
        // Broken file: an error, nothing changes.
        let bad = d.join("bad.spdx");
        let _ = std::fs::write(&bad, b"broken");
        c.open_path(&bad, false);
        assert!(c.files.error.is_some());
        assert_eq!(c.drawing().pages.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unsaved_changes_ask_first() {
        let mut a = app_with_drawing();
        a.check_dirty(10.0);
        a.guard(After::Close);
        assert_eq!(a.files.ask, Some(After::Close));
        assert_eq!(a.pages.len(), 2, "nothing happened yet");
        a.files.ask = None;
        a.perform(After::Close);
        assert_eq!(a.pages.len(), 1);
        assert!(a.shapes.is_empty() && a.files.path.is_none());
        a.check_dirty(20.0);
        assert!(!a.files.dirty);
        a.guard(After::Quit);
        assert!(a.requests.quit && a.files.allow_close);
    }

    #[test]
    fn the_cad_interface_waits_for_unsaved_changes() {
        let mut a = app_with_drawing();
        a.check_dirty(10.0);
        a.run("tools.open_cad");
        assert_eq!(a.files.ask, Some(After::Quit));
        assert!(!a.requests.open_cad && !a.requests.quit, "asked first");
        // Cancelled, a later Exit does not start it.
        a.files.ask = None;
        a.run("file.exit");
        a.perform(After::Quit);
        assert!(a.requests.quit && !a.requests.open_cad);
        a.requests = Default::default();
        a.run("tools.open_cad");
        a.perform(After::Quit);
        assert!(a.requests.quit && a.requests.open_cad);
    }

    #[test]
    fn new_and_open_use_another_window_unless_blank() {
        let d = tmp("spawn");
        let mut a = app_with_drawing();
        a.check_dirty(10.0);
        a.guard(After::New);
        assert_eq!(a.files.ask, None, "no question, the drawing stays open");
        assert_eq!(a.requests.spawn, vec![None]);
        assert_eq!(a.pages.len(), 2);
        let f = d.join("x.spdx");
        assert!(a.save_to(&f, false));
        let g = d.join("y.spdx");
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        assert!(b.save_to(&g, false));
        drop(b);
        a.requests.spawn.clear();
        a.guard(After::Open(Some(g.clone())));
        assert_eq!(a.requests.spawn.len(), 1, "not blank: a new window");
        let mut c = ShapeApp::new("t", crate::Lang::De);
        c.check_dirty(0.0);
        assert!(c.is_blank());
        c.guard(After::Open(Some(g.clone())));
        assert!(c.requests.spawn.is_empty());
        assert_eq!(c.files.path.as_deref(), Some(g.as_path()), "blank: opened here");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_drawing_open_elsewhere_is_not_opened_again() {
        let d = tmp("lock");
        let mut a = app_with_drawing();
        let f = d.join("z.spdx");
        assert!(a.save_to(&f, false));
        assert!(lock_path(&f).is_file());
        assert_eq!(lock_state(&f), LockState::Own);
        // Another window holds it.
        let _ = std::fs::write(lock_path(&f), "1\nShapePilot\n");
        assert_eq!(lock_state(&f), LockState::Other);
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.open_path(&f, false);
        assert!(b.files.error.is_some() && b.files.path.is_none());
        b.files.error = None;
        b.guard(After::Open(Some(f.clone())));
        assert!(b.files.error.is_some() && b.requests.spawn.is_empty());
        // A lock not refreshed for long is left over from a crash.
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        if let Ok(fh) = std::fs::File::options().write(true).open(lock_path(&f)) {
            let _ = fh.set_modified(old);
        }
        assert_eq!(lock_state(&f), LockState::Free);
        let mut c = ShapeApp::new("t", crate::Lang::De);
        c.open_path(&f, false);
        assert_eq!(c.files.path.as_deref(), Some(f.as_path()));
        assert_eq!(lock_state(&f), LockState::Own);
        c.new_drawing();
        assert!(!lock_path(&f).exists(), "closing gives the lock up");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn recent_list_is_shared_between_windows() {
        let d = tmp("shared");
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.set_data_dir(Some(d.clone()));
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.set_data_dir(Some(d.clone()));
        a.add_recent_file(Path::new("/one.spdx"));
        b.add_recent_file(Path::new("/two.spdx"));
        a.load_recent();
        assert_eq!(a.files.recent.iter().map(|r| r.path.clone()).collect::<Vec<_>>(), vec![PathBuf::from("/two.spdx"), PathBuf::from("/one.spdx")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn recent_files_keep_pinned_ones() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.add_recent_file(Path::new("/a.spdx"));
        a.file_act(FileAct::Pin(PathBuf::from("/a.spdx")));
        for i in 0..15 {
            a.add_recent_file(&PathBuf::from(format!("/f{i}.spdx")));
        }
        assert_eq!(a.files.recent.len(), RECENT_MAX);
        assert!(a.files.recent.iter().any(|r| r.path == Path::new("/a.spdx") && r.pinned));
        a.file_act(FileAct::Forget(PathBuf::from("/a.spdx")));
        assert!(!a.files.recent.iter().any(|r| r.path == Path::new("/a.spdx")));
        let json = a.files_json();
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.apply_files_json(&json);
        assert_eq!(b.files.recent, a.files.recent);
        assert_eq!(with_ext(PathBuf::from("x"), "spdx"), PathBuf::from("x.spdx"));
        assert_eq!(with_ext(PathBuf::from("x.SPDX"), "spdx"), PathBuf::from("x.SPDX"));
    }

    #[test]
    fn recovery_files_are_written_and_offered() {
        let d = tmp("rec");
        let mut a = app_with_drawing();
        a.set_data_dir(Some(d.clone()));
        a.files.opts.minutes = 1;
        a.check_dirty(1.0);
        a.auto_save(1.0);
        a.auto_save(100.0);
        let base = d.join("recovery").join(format!("recovery-{}", std::process::id()));
        assert!(doc::with_suffix(&base, ".spdx").is_file());
        // Left over by another (ended) window.
        let other = d.join("recovery").join("recovery-1.spdx");
        let _ = std::fs::copy(doc::with_suffix(&base, ".spdx"), &other);
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.set_data_dir(Some(d.clone()));
        b.find_recovery();
        assert_eq!(b.files.recovery.len(), 1, "{:?}", b.files.recovery);
        assert_eq!(b.files.recovery[0].file, other);
        a.remove_recovery();
        assert!(!doc::with_suffix(&base, ".spdx").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}

impl ShapeApp {
    /// The shapes of every page as they go out to Visio or draw.io: frames as groups of their
    /// lines and texts, a picture behind the page at the very back, viewports as pictures, logos
    /// filled in, shapes hidden by a formula left out, names as shown.
    fn export_shapes(&self, d: &Drawing) -> Vec<Vec<crate::shapes::Shape>> {
        // A frame goes out as a group of its lines and texts on its page; title blocks are
        // shapes anyway.
        let lang = self.doc_lang();
        // Text along an outline: Visio and draw.io have none, so each character becomes a turned
        // text shape.
        d
            .pages
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let size = p.settings.size_mm();
                let mut v = p.shapes.clone();
                crate::frames::fit_layout(&mut v, size);
                let info = self.page_info_for(i, &p.settings);
                let mut next = v.iter().map(crate::shapes::Shape::max_id).max().unwrap_or(0) + 1;
                // A picture behind the page goes out as a picture at the very back.
                if let Some(b) = p.settings.background.as_ref()
                    && let Some(pic) = &b.picture
                {
                    let mut s = crate::background::picture_shape(b, pic);
                    s.id = next;
                    next += 1;
                    v.insert(0, s);
                }
                for s in &mut v {
                    let Some(t) = s.frame.take() else { continue };
                    let parts = crate::frames::frame_shapes(&t, size, &d.meta.props, &info, &|id| crate::tr(lang, id).to_string());
                    if parts.is_empty() {
                        continue;
                    }
                    let mut g = crate::shapes::Shape::group(0, parts);
                    g.renumber(&mut next);
                    g.id = s.id;
                    g.name = s.name.clone();
                    g.layers = s.layers.clone();
                    *s = g;
                }
                // Hidden by a formula: not exported.
                fn drop_hidden(v: &mut Vec<crate::shapes::Shape>) {
                    v.retain(|s| !s.hidden);
                    for s in v.iter_mut() {
                        drop_hidden(&mut s.children);
                    }
                }
                drop_hidden(&mut v);
                for s in &mut v {
                    if crate::frames::has_logo(s) {
                        crate::frames::put_logo(s, &d.meta.props.logo, d.meta.props.logo_px);
                    }
                    if let Some(c) = &self.last_ctx {
                        crate::headui::fitted(c, &self.fonts, s);
                    }
                    // A viewport goes out as a picture of what it shows (300 dpi).
                    if s.viewport.is_some() {
                        let png = self.last_ctx.as_ref().and_then(|c| self.viewport_png(c, s, i));
                        s.viewport = None;
                        s.style.fill = None;
                        s.style.gradient = None;
                        s.style.pattern = None;
                        if let Some((bytes, px)) = png
                            && let Some(id) = crate::media::put(bytes)
                        {
                            s.image = Some(crate::media::Picture::new(&id, px));
                        }
                    }
                }
                v
            })
            .map(|v| self.last_ctx.as_ref().map_or_else(|| v.clone(), |c| crate::richtext::letters_for_export(c, &v, &self.fonts)))
            .map(|mut v| {
                // The names as shown in ShapePilot go to Visio too.
                self.name_all(&mut v);
                // The numbers of interfaces as boxes of their own.
                crate::iface::flat(v)
            })
            .collect()
    }

    /// Datei › Als Visio-Zeichnung exportieren: all pages as a .vsdx; frames go out as shapes.
    pub(crate) fn export_visio(&mut self) {
        let d = self.drawing();
        let dir = self.files.path.as_ref().or(self.files.imported.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf));
        let stem = self
            .files
            .path
            .as_ref()
            .or(self.files.imported.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| self.t("file.untitled"));
        let ask = FileAsk {
            save: true,
            title: self.t("file.export_visio"),
            dir,
            name: format!("{stem}.vsdx"),
            filters: vec![(self.t("file.filter_visio"), vec!["vsdx".into()])],
        };
        let Some(path) = self.ask_file(&ask) else { return };
        let path = with_ext(path, "vsdx");
        let (styles, protect) = (self.styles.clone(), self.protect);
        let converted = self.export_shapes(&d);
        // Background sheets become Visio background pages behind the pages that use them.
        let mut backs: Vec<cadcraft_shapes::visio_out::OutBack> = Vec::new();
        let mut back_of: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
        for (p, shapes) in d.pages.iter().zip(&converted) {
            if p.settings.bg_sheet != 0 {
                back_of.insert(p.settings.bg_sheet, backs.len());
                backs.push(cadcraft_shapes::visio_out::OutBack { name: p.name.clone(), settings: p.settings.clone(), shapes: shapes.clone() });
            }
        }
        let page_back: Vec<Option<usize>> = d.pages.iter().map(|p| p.settings.background.as_ref().filter(|b| b.picture.is_none()).and_then(|b| back_of.get(&b.sheet).copied())).collect();
        let pages: Vec<cadcraft_shapes::visio_out::OutPage<'_>> = d
            .pages
            .iter()
            .zip(&page_back)
            .zip(&converted)
            .filter(|((p, _), _)| p.settings.bg_sheet == 0)
            .map(|((p, b), shapes)| cadcraft_shapes::visio_out::OutPage { name: &p.name, settings: &p.settings, shapes, background: *b })
            .collect();
        let to_png = |b: &[u8]| {
            crate::pictures::rgba(b)
                .and_then(|(px, (w, h))| crate::pictures::png_of(&egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px)))
        };
        match cadcraft_shapes::visio_out::export_vsdx_masters(&pages, &backs, &styles, protect, &d.masters, &to_png) {
            Ok((bytes, rep)) => match std::fs::write(&path, bytes) {
                Ok(()) => {
                    let mut msg = self
                        .t("visio.exported")
                        .replace("{p}", &rep.pages.to_string())
                        .replace("{s}", &rep.shapes.to_string())
                        .replace("{c}", &rep.connectors.to_string())
                        .replace("{b}", &rep.pictures.to_string())
                        .replace("{f}", &rep.foreign.to_string());
                    for (n, id) in [
                        (rep.lines_dropped, "visio.lines_dropped"),
                        (rep.loose, "visio.loose"),
                        (rep.converted, "visio.converted"),
                        (rep.missing, "visio.missing"),
                    ] {
                        if n > 0 {
                            msg.push_str(" · ");
                            msg.push_str(&self.t(id).replace("{n}", &n.to_string()));
                        }
                    }
                    self.status = Some(msg);
                }
                Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", self.t("visio.export_failed"), path.display())),
            },
            Err(e) => self.files.error = Some(format!("{}\n{e}", self.t("visio.export_failed"))),
        }
    }

    /// The pages for a program without background sheets: the shapes of a sheet lie at the back of
    /// the pages that use it.
    pub(crate) fn flat_pages(&self, d: &Drawing) -> Vec<crate::drawio::DrawioPage> {
        let converted = self.export_shapes(d);
        let mut sheets: std::collections::HashMap<u64, &Vec<crate::shapes::Shape>> = std::collections::HashMap::new();
        for (p, shapes) in d.pages.iter().zip(&converted) {
            if p.settings.bg_sheet != 0 {
                sheets.insert(p.settings.bg_sheet, shapes);
            }
        }
        let mut pages: Vec<crate::drawio::DrawioPage> = Vec::new();
        for (p, shapes) in d.pages.iter().zip(&converted) {
            if p.settings.bg_sheet != 0 {
                continue;
            }
            let mut v: Vec<crate::shapes::Shape> = Vec::new();
            if let Some(back) = p.settings.background.as_ref().filter(|b| b.picture.is_none()).and_then(|b| sheets.get(&b.sheet)) {
                let mut next = shapes.iter().map(crate::shapes::Shape::max_id).max().unwrap_or(0) + 1;
                for s in back.iter() {
                    // Fresh ids (the page's own may be the same); glue inside the sheet is let go.
                    let mut c = s.clone();
                    c.renumber(&mut next);
                    c.link = c.link.take().map(|mut l| {
                        l.begin = None;
                        l.end = None;
                        l
                    });
                    c.layers.clear();
                    v.push(c);
                }
            }
            v.extend(shapes.iter().cloned());
            let mut settings = p.settings.clone();
            settings.background = None;
            pages.push(crate::drawio::DrawioPage { name: p.name.clone(), settings, shapes: v });
        }
        pages
    }

    /// Datei › Exportieren › draw.io: all pages as an uncompressed .drawio file; frames, title
    /// blocks, viewports and backgrounds go out as plain shapes and pictures, formulas as their
    /// values.
    pub(crate) fn export_drawio(&mut self) {
        let d = self.drawing();
        let dir = self.files.path.as_ref().or(self.files.imported.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf));
        let stem = self
            .files
            .path
            .as_ref()
            .or(self.files.imported.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| self.t("file.untitled"));
        let ask = FileAsk {
            save: true,
            title: self.t("file.export_drawio"),
            dir,
            name: format!("{stem}.drawio"),
            filters: vec![(self.t("file.filter_drawio"), vec!["drawio".into()])],
        };
        let Some(path) = self.ask_file(&ask) else { return };
        let path = with_ext(path, "drawio");
        let pages = self.flat_pages(&d);
        let to_png = |b: &[u8]| {
            crate::pictures::rgba(b)
                .and_then(|(px, (w, h))| crate::pictures::png_of(&egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px)))
        };
        let (xml, rep) = crate::drawio::write(&pages, &to_png);
        match std::fs::write(&path, xml) {
            Ok(()) => {
                let msg = self
                    .t("drawio.exported")
                    .replace("{f}", &file_name(&path))
                    .replace("{p}", &rep.pages.to_string())
                    .replace("{s}", &rep.shapes.to_string())
                    .replace("{c}", &rep.connectors.to_string())
                    .replace("{b}", &rep.pictures.to_string());
                self.status = Some(msg);
            }
            Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", self.t("drawio.export_failed"), path.display())),
        }
    }
}
