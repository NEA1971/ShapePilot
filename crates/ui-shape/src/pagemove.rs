//! Seiten verschieben oder kopieren nach … (1.15.3): the selected page tabs go to another
//! ShapePilot window, a drawing on disk or a new drawing, with what they need: masters into the
//! target's document stencil, the styles and data sets they use, their background sheet.
//!
//! Every file opens in a window of its own (its own process), so windows find each other through
//! small files in the data folder: `windows/<pid>.json` says which drawing a window holds, the
//! pages go as a drawing file into `inbox/`, and the target answers with a `.done` file. Moving
//! deletes the pages here only once the target has taken them in.

use std::path::{Path, PathBuf};

use egui::{Color32, RichText};
use serde::{Deserialize, Serialize};

use crate::doc::{self, Drawing, Meta, PageFile};
use crate::page::PageSettings;
use crate::pages::PageEntry;
use crate::shapes::{DataSet, Shape};
use crate::sheet::StyleDef;
use crate::stencil::Master;
use crate::{ShapeApp, tr};

/// Seconds between the window's own entry being written again.
const REG_EVERY: f64 = 10.0;
/// An entry older than this is from a window that is gone.
const REG_FRESH: f64 = 3.0 * REG_EVERY;
/// Seconds between looks into the inbox.
const POLL_EVERY: f64 = 1.0;
/// How long a target window (or a new window starting up) may take to answer.
const WAIT_WINDOW: f64 = 20.0;
const WAIT_NEW: f64 = 45.0;
const MAX_PAGES: usize = 999;

/// What a window tells the others about itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WinEntry {
    pub pid: u32,
    pub name: String,
    pub path: Option<PathBuf>,
    pub pages: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Window(u32),
    File,
    New,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Place {
    End,
    Before,
    After,
}

impl Place {
    /// Where the pages go among `n` pages, `at` being the chosen page.
    pub(crate) fn index(self, at: usize, n: usize) -> usize {
        match self {
            Place::End => n,
            Place::Before => at.min(n),
            Place::After => (at + 1).min(n),
        }
    }
}

/// The dialog.
pub(crate) struct MoveDlg {
    /// The pages chosen (indices here).
    pub pages: Vec<usize>,
    pub target: Target,
    pub copy: bool,
    pub place: Place,
    /// The page of the target the pages go before or after.
    pub at: usize,
    pub windows: Vec<WinEntry>,
    /// The drawing on disk and its page names.
    pub file: Option<(PathBuf, Vec<String>)>,
    seen: f64,
}

/// What goes with the pages in the inbox.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Ticket {
    place: Place,
    at: usize,
    from: String,
}

/// A transfer waiting for the target's answer.
pub(crate) struct Pending {
    base: PathBuf,
    since: f64,
    wait: f64,
    /// Pages to delete here once the target took them (moving), by name.
    remove: Vec<String>,
    target: String,
    count: usize,
}

/// The pages and document parts before a page transfer, for one undo step.
#[derive(Clone)]
pub(crate) struct PageSnap {
    pages: Vec<PageEntry>,
    current: usize,
    masters: Vec<Master>,
    styles: Vec<StyleDef>,
    sets: Vec<DataSet>,
}

/// State of this part in the app.
#[derive(Default)]
pub(crate) struct PageMove {
    pub dlg: Option<MoveDlg>,
    pub pending: Option<Pending>,
    pub undo: Option<PageSnap>,
    pub redo: Option<PageSnap>,
    last_reg: f64,
    reg_sig: String,
    last_poll: f64,
    seq: u32,
}

/// What the target has: page names, pages with settings and shapes, masters, styles, data sets.
pub(crate) struct Have<'a> {
    pub pages: Vec<(&'a str, &'a PageSettings, &'a [Shape])>,
    pub masters: &'a [Master],
    pub styles: &'a [StyleDef],
    pub sets: &'a [DataSet],
}

/// The incoming pages made fit for the target, and what the target has to add.
#[derive(Debug, Default)]
pub(crate) struct Prepared {
    pub pages: Vec<PageFile>,
    pub masters: Vec<Master>,
    pub styles: Vec<StyleDef>,
    pub sets: Vec<DataSet>,
    pub frames: Vec<crate::frames::FrameTemplate>,
}

fn each(v: &mut [Shape], f: &mut dyn FnMut(&mut Shape)) {
    for s in v.iter_mut() {
        f(s);
        each(&mut s.children, f);
    }
}

fn each_ref(v: &[Shape], f: &mut dyn FnMut(&Shape)) {
    for s in v {
        f(s);
        each_ref(&s.children, f);
    }
}

/// `base`, or `base (2)`, `base (3)` … whichever is not in `taken` (compared without case).
fn free_name(base: &str, taken: &[String]) -> String {
    let lower = |s: &str| s.to_lowercase();
    if !taken.iter().any(|t| lower(t) == lower(base)) {
        return base.to_string();
    }
    (2..100_000).map(|n| format!("{base} ({n})")).find(|c| !taken.iter().any(|t| lower(t) == lower(c))).unwrap_or_else(|| base.to_string())
}

/// Make the pages of `inc` fit into a drawing that has `have`: styles, data sets and masters the
/// target has the same of are used from there, others come along (a name or id already there
/// for something different gets "(2)"); background sheets the target has the same of are used,
/// others come with a free id; named views get free ids; page names and shape names that are
/// taken get "(2)".
pub(crate) fn prepare(have: &Have, inc: Drawing) -> Prepared {
    let Drawing { meta, mut pages, frames, masters, .. } = inc;
    let mut out = Prepared::default();
    // Styles, by name.
    let mut style_map: Vec<(u32, u32)> = Vec::new();
    let mut next_style = have.styles.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    for st in &meta.styles {
        let neutral = |s: &StyleDef| StyleDef { id: 0, based_on: None, ..s.clone() };
        if let Some(h) = have.styles.iter().find(|h| h.name.to_lowercase() == st.name.to_lowercase()) {
            if neutral(h) == neutral(st) {
                style_map.push((st.id, h.id));
                continue;
            }
        }
        let taken: Vec<String> = have.styles.iter().chain(out.styles.iter()).map(|s| s.name.clone()).collect();
        let id = if have.styles.iter().chain(out.styles.iter()).any(|s| s.id == st.id) || st.id == 0 { next_style } else { st.id };
        next_style = next_style.max(id + 1);
        style_map.push((st.id, id));
        out.styles.push(StyleDef { id, name: free_name(&st.name, &taken), ..st.clone() });
    }
    let map_style = |id: u32| style_map.iter().find(|m| m.0 == id).map_or(id, |m| m.1);
    for st in &mut out.styles {
        st.based_on = st.based_on.map(map_style);
    }
    // Data sets, by name.
    let mut set_map: Vec<(u32, u32)> = Vec::new();
    let mut next_set = have.sets.iter().map(|s| s.id).max().unwrap_or(0) + 1;
    for ds in &meta.data_sets {
        if let Some(h) = have.sets.iter().find(|h| h.name.to_lowercase() == ds.name.to_lowercase()) {
            if h.fields == ds.fields {
                set_map.push((ds.id, h.id));
                continue;
            }
        }
        let taken: Vec<String> = have.sets.iter().chain(out.sets.iter()).map(|s| s.name.clone()).collect();
        let id = if have.sets.iter().chain(out.sets.iter()).any(|s| s.id == ds.id) || ds.id == 0 { next_set } else { ds.id };
        next_set = next_set.max(id + 1);
        set_map.push((ds.id, id));
        out.sets.push(DataSet { id, name: free_name(&ds.name, &taken), fields: ds.fields.clone() });
    }
    let map_set = |id: u32| set_map.iter().find(|m| m.0 == id).map_or(id, |m| m.1);
    // Masters, by id.
    let mut master_map: Vec<(String, String)> = Vec::new();
    for m in masters {
        match have.masters.iter().find(|h| h.id == m.id) {
            Some(h) if *h == m => {}
            Some(_) => {
                let ids: Vec<String> = have.masters.iter().chain(out.masters.iter()).map(|x| x.id.clone()).collect();
                let id = (2..100_000).map(|n| format!("{}-{n}", m.id)).find(|c| !ids.contains(c)).unwrap_or_else(|| m.id.clone());
                let taken: Vec<String> = have.masters.iter().chain(out.masters.iter()).map(|x| x.name.clone()).collect();
                master_map.push((m.id.clone(), id.clone()));
                out.masters.push(Master { id, name: free_name(&m.name, &taken), ..m });
            }
            None => {
                if !out.masters.iter().any(|x| x.id == m.id) {
                    out.masters.push(m);
                }
            }
        }
    }
    let mut remap = |s: &mut Shape| {
        for r in [&mut s.styles.line, &mut s.styles.fill, &mut s.styles.text] {
            *r = r.map(map_style);
        }
        for f in &mut s.data {
            f.set = f.set.map(map_set);
        }
        if let Some(m) = &s.master
            && let Some((_, to)) = master_map.iter().find(|(from, _)| from == m)
        {
            s.master = Some(to.clone());
        }
    };
    for p in &mut pages {
        each(&mut p.shapes, &mut remap);
    }
    for m in &mut out.masters {
        each(std::slice::from_mut(&mut m.shape), &mut remap);
    }
    // Background sheets: the same one in the target is used, others get a free id.
    let mut sheet_map: Vec<(u64, u64)> = Vec::new();
    let mut next_sheet = have.pages.iter().map(|p| p.1.bg_sheet).chain(pages.iter().map(|p| p.settings.bg_sheet)).max().unwrap_or(0) + 1;
    pages.retain(|p| {
        let id = p.settings.bg_sheet;
        if id == 0 {
            return true;
        }
        if let Some(h) = have.pages.iter().find(|h| h.1.bg_sheet != 0 && h.0.to_lowercase() == p.name.to_lowercase() && h.2 == p.shapes.as_slice()) {
            sheet_map.push((id, h.1.bg_sheet));
            return false;
        }
        if have.pages.iter().any(|h| h.1.bg_sheet == id) {
            sheet_map.push((id, next_sheet));
            next_sheet += 1;
        }
        true
    });
    let map_sheet = |id: u64| sheet_map.iter().find(|m| m.0 == id).map_or(id, |m| m.1);
    for p in &mut pages {
        p.settings.bg_sheet = map_sheet(p.settings.bg_sheet);
        if let Some(b) = &mut p.settings.background {
            b.sheet = map_sheet(b.sheet);
        }
    }
    // Named views: ids unique in the drawing.
    let mut used: Vec<u64> = have.pages.iter().flat_map(|p| p.1.views.iter().map(|v| v.id)).collect();
    let mut view_map: Vec<(u64, u64)> = Vec::new();
    let mut next_view = used.iter().copied().chain(pages.iter().flat_map(|p| p.settings.views.iter().map(|v| v.id))).max().unwrap_or(0) + 1;
    for p in &mut pages {
        for v in &mut p.settings.views {
            if used.contains(&v.id) {
                view_map.push((v.id, next_view));
                v.id = next_view;
                next_view += 1;
            }
            used.push(v.id);
        }
    }
    for p in &mut pages {
        each(&mut p.shapes, &mut |s| {
            if let Some(vp) = &mut s.viewport
                && let Some(m) = view_map.iter().find(|m| m.0 == vp.view)
            {
                vp.view = m.1;
            }
        });
    }
    // Page names and shape names.
    let mut page_names: Vec<String> = have.pages.iter().map(|p| p.0.to_string()).collect();
    let mut shape_names: Vec<String> = Vec::new();
    for p in &have.pages {
        each_ref(p.2, &mut |s| {
            if let Some(n) = s.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                shape_names.push(n.to_string());
            }
        });
    }
    for p in &mut pages {
        p.name = free_name(&p.name, &page_names);
        page_names.push(p.name.clone());
        p.view = None;
        each(&mut p.shapes, &mut |s| {
            if let Some(n) = s.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string) {
                let free = free_name(&n, &shape_names);
                shape_names.push(free.clone());
                s.name = Some(free);
            }
        });
    }
    out.pages = pages;
    out.frames = frames;
    out
}

/// Put `p` into the drawing `d` before page `at`.
pub(crate) fn insert_into(d: &mut Drawing, p: Prepared, at: usize) {
    let at = at.min(d.pages.len());
    d.pages.splice(at..at, p.pages);
    d.masters.extend(p.masters);
    d.meta.styles.extend(p.styles);
    d.meta.data_sets.extend(p.sets);
    for f in p.frames {
        if !d.frames.iter().any(|x| x.name == f.name) {
            d.frames.push(f);
        }
    }
}

/// Note the master, styles and data sets `s` uses.
fn note_uses(s: &Shape, masters: &mut Vec<String>, styles: &mut Vec<u32>, sets: &mut Vec<u32>) {
    if let Some(m) = &s.master
        && !masters.contains(m)
    {
        masters.push(m.clone());
    }
    for r in [s.styles.line, s.styles.fill, s.styles.text].into_iter().flatten() {
        if !styles.contains(&r) {
            styles.push(r);
        }
    }
    for f in &s.data {
        if let Some(id) = f.set
            && !sets.contains(&id)
        {
            sets.push(id);
        }
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(p: &Path) -> Option<T> {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok())
}

fn fresh(p: &Path, secs: f64) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs_f64() < secs)
}

impl ShapeApp {
    fn pm_dir(&self, part: &str) -> PathBuf {
        self.files.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("shapepilot-pages").join(part)
    }

    /// The other ShapePilot windows that are open.
    fn other_windows(&self) -> Vec<WinEntry> {
        let own = std::process::id();
        let Ok(rd) = std::fs::read_dir(self.pm_dir("windows")) else { return Vec::new() };
        let mut v: Vec<WinEntry> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json") && fresh(p, REG_FRESH))
            .filter_map(|p| read_json::<WinEntry>(&p))
            .filter(|w| w.pid != own)
            .collect();
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.pid.cmp(&b.pid)));
        v
    }

    /// Take this window's entry out (the window closes).
    pub(crate) fn drop_window_entry(&mut self) {
        let _ = std::fs::remove_file(self.pm_dir("windows").join(format!("{}.json", std::process::id())));
    }

    /// Before a change to pages (Seite drehen): the state for its undo step.
    pub(crate) fn remember_pages(&mut self) -> PageSnap {
        self.page_snap()
    }

    /// After a change to pages: `snap` (from [`ShapeApp::remember_pages`]) is its undo step.
    pub(crate) fn pages_changed(&mut self, snap: PageSnap) {
        self.pm.undo = Some(snap);
        self.pm.redo = None;
    }

    /// The pages and document parts now, for undo.
    fn page_snap(&mut self) -> PageSnap {
        self.close_all_groups();
        self.sync_page();
        PageSnap {
            pages: self.pages.clone(),
            current: self.current,
            masters: self.doc_masters.clone(),
            styles: self.styles.clone(),
            sets: self.data_sets.clone(),
        }
    }

    fn restore_snap(&mut self, s: PageSnap) {
        self.pages = s.pages;
        if self.pages.is_empty() {
            self.pages.push(PageEntry { name: self.new_page_name(), settings: self.default_page.clone(), ..PageEntry::default() });
        }
        self.doc_masters = s.masters;
        self.styles = s.styles;
        self.data_sets = s.sets;
        self.show_page(s.current);
        self.files.dirty = true;
    }

    /// Make page `i` the active one after the pages changed (nothing is synced first).
    fn show_page(&mut self, i: usize) {
        self.tab_sel.clear();
        self.current = i.min(self.pages.len().saturating_sub(1));
        if let Some(e) = self.pages.get(self.current) {
            self.page = e.settings.clone();
        }
        self.load_page_shapes();
        match self.pages.get(self.current).and_then(|e| e.view) {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.canvas.selected = None;
        self.tsheet.fresh = true;
    }

    /// Undo the last page transfer, if it is the last change. True if it did.
    pub(crate) fn undo_page_transfer(&mut self) -> bool {
        let Some(s) = self.pm.undo.take() else { return false };
        let now = self.page_snap();
        self.restore_snap(s);
        self.pm.redo = Some(now);
        true
    }

    pub(crate) fn redo_page_transfer(&mut self) -> bool {
        let Some(s) = self.pm.redo.take() else { return false };
        let now = self.page_snap();
        self.restore_snap(s);
        self.pm.undo = Some(now);
        true
    }

    /// Another change was made: the page transfer can no longer be undone on its own.
    pub(crate) fn forget_page_transfer(&mut self) {
        self.pm.undo = None;
        self.pm.redo = None;
    }

    /// A viewport as a picture of what it shows (it lies on page `host`).
    fn as_picture(&self, mut s: Shape, host: usize) -> Shape {
        let png = self.last_ctx.as_ref().and_then(|c| self.viewport_png(c, &s, host));
        s.viewport = None;
        s.style.fill = None;
        s.style.gradient = None;
        s.style.pattern = None;
        if let Some((bytes, px)) = png
            && let Some(id) = crate::media::put(bytes)
        {
            s.image = Some(crate::media::Picture::new(&id, px));
        }
        s
    }

    /// The chosen pages as a drawing to send, with the background sheets they lie on, the masters,
    /// styles and data sets they use. Viewports showing a page that does not go along become
    /// pictures. Also the indices of the background sheets that came along on their own.
    fn outgoing(&mut self, list: &[usize]) -> (Drawing, Vec<usize>) {
        self.close_all_groups();
        self.sync_page();
        let d = self.drawing();
        let mut chosen: Vec<usize> = list.iter().copied().filter(|&i| i < d.pages.len()).collect();
        chosen.sort_unstable();
        chosen.dedup();
        let mut extra: Vec<usize> = Vec::new();
        for &i in &chosen {
            if let Some(b) = &d.pages[i].settings.background
                && b.sheet != 0
                && let Some(j) = d.pages.iter().position(|p| p.settings.bg_sheet == b.sheet)
                && !chosen.contains(&j)
                && !extra.contains(&j)
            {
                extra.push(j);
            }
        }
        let mut all: Vec<usize> = chosen.iter().chain(extra.iter()).copied().collect();
        all.sort_unstable();
        let views: Vec<u64> = all.iter().flat_map(|&i| d.pages[i].settings.views.iter().map(|v| v.id)).collect();
        let mut pages: Vec<PageFile> = Vec::new();
        for &i in &all {
            let mut p = d.pages[i].clone();
            p.shapes = p
                .shapes
                .into_iter()
                .map(|s| if s.viewport.as_ref().is_some_and(|v| !views.contains(&v.view)) { self.as_picture(s, i) } else { s })
                .collect();
            pages.push(p);
        }
        // What the pages use.
        let mut masters: Vec<String> = Vec::new();
        let mut styles: Vec<u32> = Vec::new();
        let mut sets: Vec<u32> = Vec::new();
        for p in &pages {
            each_ref(&p.shapes, &mut |s| note_uses(s, &mut masters, &mut styles, &mut sets));
        }
        let used_masters: Vec<Master> = d.masters.iter().filter(|m| masters.contains(&m.id)).cloned().collect();
        for m in &used_masters {
            each_ref(std::slice::from_ref(&m.shape), &mut |s| note_uses(s, &mut masters, &mut styles, &mut sets));
        }
        // Styles they build on come too.
        let mut k = 0;
        while k < styles.len() {
            if let Some(b) = d.meta.styles.iter().find(|s| s.id == styles[k]).and_then(|s| s.based_on)
                && !styles.contains(&b)
            {
                styles.push(b);
            }
            k += 1;
        }
        let meta = Meta {
            program: format!("ShapePilot {}", self.version),
            props: self.doc.clone(),
            styles: d.meta.styles.iter().filter(|s| styles.contains(&s.id)).cloned().collect(),
            data_sets: d.meta.data_sets.iter().filter(|s| sets.contains(&s.id)).cloned().collect(),
            ..Meta::default()
        };
        (Drawing { meta, pages, frames: d.frames.clone(), masters: used_masters, history: Default::default() }, extra)
    }

    /// Take pages in: they go before page `at`, the first of them becomes the active page.
    /// The number of pages taken in.
    pub(crate) fn receive_pages(&mut self, inc: Drawing, at: usize) -> Result<usize, String> {
        let snap = self.page_snap();
        let have = Have {
            pages: self.pages.iter().map(|e| (e.name.as_str(), &e.settings, e.shapes.as_slice())).collect(),
            masters: &self.doc_masters,
            styles: &self.styles,
            sets: &self.data_sets,
        };
        let p = prepare(&have, inc);
        let n = p.pages.len();
        if n == 0 {
            return Ok(0);
        }
        if self.pages.len() + n > MAX_PAGES {
            return Err(self.t("pm.too_many"));
        }
        let at = at.min(self.pages.len());
        for (k, pg) in p.pages.into_iter().enumerate() {
            let top = pg.shapes.iter().map(Shape::max_id).max().unwrap_or(0);
            self.next_id = self.next_id.max(top + 1);
            self.pages.insert(at + k, PageEntry { name: pg.name, settings: pg.settings, frame: pg.frame, shapes: pg.shapes, ..PageEntry::default() });
        }
        self.doc_masters.extend(p.masters);
        self.styles.extend(p.styles);
        self.data_sets.extend(p.sets);
        for f in p.frames {
            if !self.frames.iter().any(|x| x.name == f.name) {
                self.frames.push(f);
            }
        }
        self.show_page(at);
        self.files.dirty = true;
        self.pm.undo = Some(snap);
        self.pm.redo = None;
        Ok(n)
    }

    /// Moving: delete the pages called `names` here. A background sheet that pages staying here
    /// still lie on stays; viewports here that show a page that goes become pictures; if no page
    /// would be left, an empty one comes. One undo step.
    fn remove_moved(&mut self, names: &[String]) {
        let snap = self.page_snap();
        let all: Vec<usize> = self.pages.iter().enumerate().filter(|(_, e)| names.contains(&e.name)).map(|(i, _)| i).collect();
        let del: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| {
                let id = self.pages[i].settings.bg_sheet;
                id == 0
                    || !self.pages.iter().enumerate().any(|(j, p)| !all.contains(&j) && p.settings.background.as_ref().is_some_and(|b| b.sheet == id))
            })
            .collect();
        if del.is_empty() {
            return;
        }
        let gone: Vec<u64> = del.iter().flat_map(|&i| self.pages[i].settings.views.iter().map(|v| v.id)).collect();
        for j in 0..self.pages.len() {
            if del.contains(&j) {
                continue;
            }
            for k in 0..self.pages[j].shapes.len() {
                if self.pages[j].shapes[k].viewport.as_ref().is_some_and(|v| gone.contains(&v.view)) {
                    let s = self.pages[j].shapes[k].clone();
                    let pic = self.as_picture(s, j);
                    self.pages[j].shapes[k] = pic;
                }
            }
        }
        if del.len() >= self.pages.len() {
            let blank = PageEntry { name: self.new_page_name(), settings: self.default_page.clone(), ..PageEntry::default() };
            self.pages.push(blank);
        }
        let first = del[0];
        for &i in del.iter().rev() {
            self.pages.remove(i);
        }
        let cur = if del.contains(&self.current) { first } else { self.current - del.iter().filter(|&&i| i < self.current).count() };
        self.show_page(cur);
        self.files.dirty = true;
        self.pm.undo = Some(snap);
        self.pm.redo = None;
    }

    /// Open the dialog for these pages.
    pub(crate) fn open_pagemove(&mut self, pages: Vec<usize>) {
        if pages.is_empty() {
            return;
        }
        let windows = self.other_windows();
        let target = windows.first().map_or(Target::New, |w| Target::Window(w.pid));
        self.pm.dlg = Some(MoveDlg { pages, target, copy: false, place: Place::End, at: 0, windows, file: None, seen: 0.0 });
    }

    /// The file part of the dialog: choose a drawing on disk.
    fn pick_target_file(&mut self) {
        let ask = crate::docfile::FileAsk {
            save: false,
            title: self.t("pm.pick_file"),
            dir: self.files.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)),
            name: String::new(),
            filters: vec![(self.t("file.filter_drawing"), vec![doc::EXT.into()])],
        };
        let Some(p) = self.ask_file(&ask) else { return };
        let abs = std::fs::canonicalize(&p).unwrap_or(p);
        if self.files.path.as_ref().is_some_and(|own| std::fs::canonicalize(own).unwrap_or_else(|_| own.clone()) == abs) {
            self.files.error = Some(self.t("pm.own_file"));
            return;
        }
        // Open in another window: the pages go there.
        let windows = self.other_windows();
        if let Some(w) = windows.iter().find(|w| w.path.as_ref().is_some_and(|q| std::fs::canonicalize(q).unwrap_or_else(|_| q.clone()) == abs)) {
            let pid = w.pid;
            if let Some(d) = &mut self.pm.dlg {
                d.windows = windows;
                d.target = Target::Window(pid);
                d.at = 0;
            }
            self.set_status(self.t("pm.file_in_window"));
            return;
        }
        if crate::docfile::lock_state(&abs) == crate::docfile::LockState::Other {
            self.files.error = Some(self.t("file.already_open").replace("{}", &abs.display().to_string()));
            return;
        }
        match doc::load_file(&abs) {
            Ok((d, _)) => {
                let names = d.pages.iter().map(|p| p.name.clone()).collect();
                if let Some(dlg) = &mut self.pm.dlg {
                    dlg.file = Some((abs, names));
                    dlg.target = Target::File;
                    dlg.at = 0;
                }
            }
            Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", self.t("file.open_failed"), abs.display())),
        }
    }

    /// Run the dialog's OK.
    fn apply_pagemove(&mut self, dlg: MoveDlg) {
        if self.pm.pending.is_some() {
            self.set_status(self.t("pm.busy"));
            return;
        }
        let (d, extra) = self.outgoing(&dlg.pages);
        let count = d.pages.len();
        if count == 0 {
            return;
        }
        // Moving deletes the chosen pages (not the background sheets that came along on their own).
        let remove: Vec<String> = if dlg.copy {
            Vec::new()
        } else {
            self.pages.iter().enumerate().filter(|(i, _)| dlg.pages.contains(i) && !extra.contains(i)).map(|(_, e)| e.name.clone()).collect()
        };
        let bytes = match doc::write(&d) {
            Ok(b) => b,
            Err(e) => {
                self.files.error = Some(format!("{}\n{e}", self.t("pm.failed")));
                return;
            }
        };
        match dlg.target {
            Target::File => {
                let Some((path, names)) = dlg.file.clone() else { return };
                let result = doc::load_file(&path).and_then(|(mut t, _)| {
                    if t.meta.styles.is_empty() {
                        t.meta.styles = crate::sheet::default_styles(t.meta.props.english);
                    }
                    let have = Have {
                        pages: t.pages.iter().map(|p| (p.name.as_str(), &p.settings, p.shapes.as_slice())).collect(),
                        masters: &t.masters,
                        styles: &t.meta.styles,
                        sets: &t.meta.data_sets,
                    };
                    let prep = prepare(&have, d);
                    if t.pages.len() + prep.pages.len() > MAX_PAGES {
                        return Err(self.t("pm.too_many"));
                    }
                    insert_into(&mut t, prep, dlg.place.index(dlg.at, names.len()));
                    let backup = self.backup_mode();
                    doc::write(&t).and_then(|b| doc::save_file(&path, &b, &backup))
                });
                match result {
                    Ok(_) => {
                        if !remove.is_empty() {
                            self.remove_moved(&remove);
                        }
                        self.done_message(count, !remove.is_empty(), &crate::docfile::file_name(&path));
                    }
                    Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", self.t("pm.failed"), path.display())),
                }
            }
            Target::Window(pid) => {
                let Some(w) = dlg.windows.iter().find(|w| w.pid == pid).cloned() else { return };
                let dir = self.pm_dir("inbox");
                self.pm.seq += 1;
                let base = dir.join(format!("to-{pid}-from-{}-{}", std::process::id(), self.pm.seq));
                let ticket = Ticket { place: dlg.place, at: dlg.at, from: self.doc_name() };
                if let Err(e) = self.send_files(&base, &bytes, &ticket) {
                    self.files.error = Some(format!("{}\n{e}", self.t("pm.failed")));
                    return;
                }
                let now = self.last_ctx.as_ref().map_or(0.0, |c| c.input(|i| i.time));
                self.pm.pending = Some(Pending { base, since: now, wait: WAIT_WINDOW, remove, target: w.name, count });
                self.set_status(self.t("pm.waiting"));
            }
            Target::New => {
                let dir = self.pm_dir("transfer");
                self.pm.seq += 1;
                let base = dir.join(format!("new-{}-{}", std::process::id(), self.pm.seq));
                let ticket = Ticket { place: Place::End, at: 0, from: self.doc_name() };
                if let Err(e) = self.send_files(&base, &bytes, &ticket) {
                    self.files.error = Some(format!("{}\n{e}", self.t("pm.failed")));
                    return;
                }
                self.requests.spawn.push(Some(doc::with_suffix(&base, ".spdx")));
                let now = self.last_ctx.as_ref().map_or(0.0, |c| c.input(|i| i.time));
                self.pm.pending = Some(Pending { base, since: now, wait: WAIT_NEW, remove, target: self.t("pm.new_drawing"), count });
                self.set_status(self.t("pm.waiting"));
            }
        }
    }

    /// Write the ticket, then the pages (the pages file appears last, whole).
    fn send_files(&self, base: &Path, bytes: &[u8], ticket: &Ticket) -> Result<(), String> {
        if let Some(dir) = base.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string(ticket).map_err(|e| e.to_string())?;
        std::fs::write(doc::with_suffix(base, ".json"), text).map_err(|e| e.to_string())?;
        let tmp = doc::with_suffix(base, ".part");
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, doc::with_suffix(base, ".spdx")).map_err(|e| e.to_string())
    }

    fn done_message(&mut self, count: usize, moved: bool, target: &str) {
        let key = if moved { "pm.moved" } else { "pm.copied" };
        let msg = self.t(key).replacen("{}", &count.to_string(), 1).replacen("{}", target, 1);
        self.set_status(msg);
    }

    /// Take in pages that came from another window; answer with `.done`.
    fn take_in(&mut self, file: &Path) {
        let base = file.with_extension("");
        let ticket: Option<Ticket> = read_json(&doc::with_suffix(&base, ".json"));
        let result = doc::load_file(file).and_then(|(d, _)| {
            let t = ticket.clone().unwrap_or(Ticket { place: Place::End, at: 0, from: String::new() });
            let at = t.place.index(t.at, self.pages.len());
            self.receive_pages(d, at)
        });
        let _ = std::fs::remove_file(file);
        let _ = std::fs::remove_file(doc::with_suffix(&base, ".json"));
        let answer = match &result {
            Ok(_) => "ok".to_string(),
            Err(e) => format!("err\n{e}"),
        };
        let _ = std::fs::write(doc::with_suffix(&base, ".done"), answer);
        match result {
            Ok(n) => {
                let from = ticket.map(|t| t.from).unwrap_or_default();
                let msg = self.t("pm.received").replacen("{}", &n.to_string(), 1).replacen("{}", &from, 1);
                self.set_status(msg);
            }
            Err(e) => self.files.error = Some(format!("{}\n{e}", self.t("pm.failed"))),
        }
    }

    /// A new window started for pages (Verschieben/Kopieren nach › Neue Zeichnung): true if `p`
    /// is such a file; the pages become the new drawing.
    pub(crate) fn open_transfer(&mut self, p: &Path) -> bool {
        let dir = self.pm_dir("transfer");
        let canon = |q: &Path| std::fs::canonicalize(q).unwrap_or_else(|_| q.to_path_buf());
        let is_ours = p.parent().is_some_and(|d| canon(d) == canon(&dir)) && crate::docfile::file_name(p).starts_with("new-");
        if !is_ours {
            return false;
        }
        self.new_drawing();
        let base = p.with_extension("");
        let result = doc::load_file(p).and_then(|(d, _)| self.receive_pages(d, self.pages.len()));
        let _ = std::fs::remove_file(p);
        let _ = std::fs::remove_file(doc::with_suffix(&base, ".json"));
        let answer = match &result {
            Ok(_) => "ok".to_string(),
            Err(e) => format!("err\n{e}"),
        };
        let _ = std::fs::write(doc::with_suffix(&base, ".done"), answer);
        if let Ok(n) = result
            && n > 0
            && self.pages.len() > n
        {
            // The empty first page of the new drawing goes.
            self.pages.remove(0);
            self.show_page(0);
        }
        self.forget_page_transfer();
        self.files.dirty = true;
        true
    }

    /// Each frame: the window's entry, the inbox, an answer to wait for, the dialog.
    pub(crate) fn pagemove_frame(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // This window's entry.
        let entry = WinEntry {
            pid: std::process::id(),
            name: self.doc_name(),
            path: self.files.path.clone(),
            pages: self.pages.iter().map(|e| e.name.clone()).collect(),
        };
        let sig = serde_json::to_string(&entry).unwrap_or_default();
        if sig != self.pm.reg_sig || now - self.pm.last_reg >= REG_EVERY {
            let dir = self.pm_dir("windows");
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::write(dir.join(format!("{}.json", entry.pid)), &sig).is_ok() {
                self.pm.reg_sig = sig;
                self.pm.last_reg = now;
            }
        }
        if now - self.pm.last_poll >= POLL_EVERY {
            self.pm.last_poll = now;
            // Pages for this window.
            let prefix = format!("to-{}-", std::process::id());
            let mut files: Vec<PathBuf> = std::fs::read_dir(self.pm_dir("inbox"))
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.path())
                        .filter(|p| crate::docfile::file_name(p).starts_with(&prefix) && p.extension().is_some_and(|e| e == "spdx"))
                        .collect()
                })
                .unwrap_or_default();
            files.sort();
            if let Some(f) = files.first() {
                self.take_in(f);
            }
            self.check_pending(now);
            if let Some(d) = &mut self.pm.dlg
                && now - d.seen >= 2.0
            {
                d.seen = now;
                let windows = self.other_windows();
                if let Some(d) = &mut self.pm.dlg {
                    d.windows = windows;
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(POLL_EVERY));
        self.pagemove_window(ctx);
    }

    fn check_pending(&mut self, now: f64) {
        let Some(p) = &self.pm.pending else { return };
        let done = doc::with_suffix(&p.base, ".done");
        if let Ok(answer) = std::fs::read_to_string(&done) {
            let _ = std::fs::remove_file(&done);
            let Some(p) = self.pm.pending.take() else { return };
            if answer.starts_with("ok") {
                if !p.remove.is_empty() {
                    self.remove_moved(&p.remove);
                }
                self.done_message(p.count, !p.remove.is_empty(), &p.target);
            } else {
                let why = answer.split_once('\n').map_or("", |x| x.1).to_string();
                self.files.error = Some(format!("{}\n{why}", self.t("pm.failed")));
            }
            return;
        }
        if now - p.since > p.wait {
            let Some(p) = self.pm.pending.take() else { return };
            for s in [".spdx", ".json", ".part"] {
                let _ = std::fs::remove_file(doc::with_suffix(&p.base, s));
            }
            self.files.error = Some(self.t("pm.no_answer").replace("{}", &p.target));
        }
    }

    fn pagemove_window(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let Some(mut dlg) = self.pm.dlg.take() else { return };
        let names: Vec<String> = dlg.pages.iter().filter_map(|&i| self.pages.get(i).map(|e| e.name.clone())).collect();
        if names.is_empty() {
            return;
        }
        // Background sheets that come along on their own.
        let sheets: Vec<String> = dlg
            .pages
            .iter()
            .filter_map(|&i| self.pages.get(i).and_then(|e| e.settings.background.as_ref()).map(|b| b.sheet))
            .filter(|&id| id != 0)
            .filter_map(|id| {
                self.pages.iter().enumerate().find(|(j, e)| e.settings.bg_sheet == id && !dlg.pages.contains(j)).map(|(_, e)| e.name.clone())
            })
            .fold(Vec::new(), |mut v, n| {
                if !v.contains(&n) {
                    v.push(n);
                }
                v
            });
        let busy = self.pm.pending.is_some();
        let mut open = true;
        let mut ok = false;
        let mut cancel = false;
        let mut pick = false;
        egui::Window::new(tr(lang, "pm.title"))
            .id(egui::Id::new("sp_pagemove_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.label(format!("{} {}", tr(lang, "pm.pages"), names.join(", ")));
                if !sheets.is_empty() {
                    ui.label(RichText::new(tr(lang, "pm.sheet_along").replace("{}", &sheets.join(", "))).small().color(Color32::GRAY));
                }
                ui.add_space(6.0);
                ui.strong(tr(lang, "pm.target"));
                for w in &dlg.windows {
                    let label = format!("{} {}", tr(lang, "pm.window"), w.name);
                    if ui.radio(dlg.target == Target::Window(w.pid), label).clicked() && dlg.target != Target::Window(w.pid) {
                        dlg.target = Target::Window(w.pid);
                        dlg.at = 0;
                    }
                }
                if dlg.windows.is_empty() {
                    ui.label(RichText::new(tr(lang, "pm.no_windows")).small().color(Color32::GRAY));
                }
                ui.horizontal(|ui| {
                    let label = match &dlg.file {
                        Some((p, _)) => format!("{} {}", tr(lang, "pm.file"), crate::docfile::file_name(p)),
                        None => tr(lang, "pm.file_none").to_string(),
                    };
                    if ui.add_enabled(dlg.file.is_some(), egui::RadioButton::new(dlg.target == Target::File, label)).clicked() {
                        dlg.target = Target::File;
                        dlg.at = 0;
                    }
                    if ui.button(tr(lang, "pm.pick_file")).clicked() {
                        pick = true;
                    }
                });
                if ui.radio(dlg.target == Target::New, tr(lang, "pm.new_drawing")).clicked() {
                    dlg.target = Target::New;
                    dlg.place = Place::End;
                }
                ui.add_space(6.0);
                let target_pages: Vec<String> = match dlg.target {
                    Target::Window(pid) => dlg.windows.iter().find(|w| w.pid == pid).map(|w| w.pages.clone()).unwrap_or_default(),
                    Target::File => dlg.file.as_ref().map(|f| f.1.clone()).unwrap_or_default(),
                    Target::New => Vec::new(),
                };
                if target_pages.is_empty() {
                    dlg.place = Place::End;
                }
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "pm.place"));
                    ui.add_enabled_ui(!target_pages.is_empty(), |ui| {
                        egui::ComboBox::from_id_salt("sp_pm_place")
                            .selected_text(tr(
                                lang,
                                match dlg.place {
                                    Place::End => "pm.end",
                                    Place::Before => "pm.before",
                                    Place::After => "pm.after",
                                },
                            ))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut dlg.place, Place::End, tr(lang, "pm.end"));
                                ui.selectable_value(&mut dlg.place, Place::Before, tr(lang, "pm.before"));
                                ui.selectable_value(&mut dlg.place, Place::After, tr(lang, "pm.after"));
                            });
                        if dlg.place != Place::End {
                            dlg.at = dlg.at.min(target_pages.len().saturating_sub(1));
                            egui::ComboBox::from_id_salt("sp_pm_at").selected_text(target_pages.get(dlg.at).cloned().unwrap_or_default()).show_ui(
                                ui,
                                |ui| {
                                    for (i, n) in target_pages.iter().enumerate() {
                                        ui.selectable_value(&mut dlg.at, i, n.as_str());
                                    }
                                },
                            );
                        }
                    });
                });
                ui.checkbox(&mut dlg.copy, tr(lang, "pm.copy"));
                if !dlg.copy {
                    ui.label(RichText::new(tr(lang, "pm.move_note")).small().color(Color32::GRAY));
                }
                if busy {
                    ui.label(RichText::new(tr(lang, "pm.waiting")).small());
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ready = !busy && (dlg.target != Target::File || dlg.file.is_some());
                    if ui.add_enabled(ready, egui::Button::new(tr(lang, "dlg.ok"))).clicked() {
                        ok = true;
                    }
                    if ui.button(tr(lang, "dlg.cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if ok {
            self.apply_pagemove(dlg);
        } else if open && !cancel {
            self.pm.dlg = Some(dlg);
            if pick {
                self.pick_target_file();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::NamedView;
    use crate::shapes::{Kind, Viewport};

    fn shape(id: u64, name: Option<&str>) -> Shape {
        let mut s = Shape::from_drag(id, Kind::Rect, (0.0, 0.0), (10.0, 5.0));
        s.name = name.map(str::to_string);
        s
    }

    fn style(id: u32, name: &str, line: bool) -> StyleDef {
        StyleDef { id, name: name.into(), based_on: None, line, ..crate::sheet::default_styles(false)[0].clone() }
    }

    #[test]
    fn names_and_styles_get_free_ones() {
        let have_pages = [PageFile { name: "Seite-1".into(), shapes: vec![shape(1, Some("Pumpe"))], ..PageFile::default() }];
        let have_styles = vec![style(1, "Normal", true), style(2, "Rot", true)];
        let have = Have {
            pages: have_pages.iter().map(|p| (p.name.as_str(), &p.settings, p.shapes.as_slice())).collect(),
            masters: &[],
            styles: &have_styles,
            sets: &[],
        };
        let mut s = shape(1, Some("Pumpe"));
        s.styles.line = Some(7);
        s.styles.fill = Some(1);
        let inc = Drawing {
            meta: Meta { styles: vec![style(7, "Rot", false), style(1, "Normal", true)], ..Meta::default() },
            pages: vec![PageFile { name: "Seite-1".into(), shapes: vec![s], ..PageFile::default() }],
            ..Drawing::default()
        };
        let p = prepare(&have, inc);
        assert_eq!(p.pages[0].name, "Seite-1 (2)");
        assert_eq!(p.pages[0].shapes[0].name.as_deref(), Some("Pumpe (2)"));
        // "Normal" is the same: used from the target; "Rot" differs: comes as "Rot (2)".
        assert_eq!(p.styles.len(), 1);
        assert_eq!(p.styles[0].name, "Rot (2)");
        assert_eq!(p.pages[0].shapes[0].styles.fill, Some(1));
        assert_eq!(p.pages[0].shapes[0].styles.line, Some(p.styles[0].id));
        assert!(p.styles[0].id > 2);
    }

    #[test]
    fn masters_with_a_taken_id_get_a_new_one() {
        let mut m = Master { id: "pump".into(), name: "Pumpe".into(), shape: shape(0, None) };
        let have_m = vec![m.clone()];
        let have = Have { pages: Vec::new(), masters: &have_m, styles: &[], sets: &[] };
        m.shape.style.line_w = 3.0;
        let mut inst = shape(5, None);
        inst.master = Some("pump".into());
        let same = Master { id: "valve".into(), name: "Ventil".into(), shape: shape(0, None) };
        let inc = Drawing {
            pages: vec![PageFile { name: "A".into(), shapes: vec![inst], ..PageFile::default() }],
            masters: vec![m, same],
            ..Drawing::default()
        };
        let p = prepare(&have, inc);
        assert_eq!(p.masters.len(), 2);
        assert_eq!(p.masters[0].id, "pump-2");
        assert_eq!(p.masters[0].name, "Pumpe (2)");
        assert_eq!(p.pages[0].shapes[0].master.as_deref(), Some("pump-2"));
        assert_eq!(p.masters[1].id, "valve");
    }

    #[test]
    fn views_and_sheets_get_free_ids() {
        let mut hs = PageSettings::default();
        hs.bg_sheet = 1;
        hs.views.push(NamedView { id: 4, name: "Detail".into(), ..NamedView::default() });
        let hshapes = vec![shape(1, None)];
        let have = Have { pages: vec![("Hintergrund", &hs, hshapes.as_slice())], masters: &[], styles: &[], sets: &[] };
        // An equal sheet with the same name is used from the target.
        let mut same = PageSettings::default();
        same.bg_sheet = 1;
        let mut other = PageSettings::default();
        other.bg_sheet = 3;
        let mut page = PageSettings::default();
        page.views.push(NamedView { id: 4, name: "Detail".into(), ..NamedView::default() });
        page.background = Some(crate::page::Background { sheet: 1, ..crate::page::Background::default() });
        let mut vp = shape(9, None);
        vp.viewport = Some(Viewport { view: 4, scale: None, show_frame: false });
        let inc = Drawing {
            pages: vec![
                PageFile { name: "Hintergrund".into(), settings: same, shapes: vec![shape(1, None)], ..PageFile::default() },
                PageFile { name: "Blatt 2".into(), settings: other, ..PageFile::default() },
                PageFile { name: "Plan".into(), settings: page, shapes: vec![vp], ..PageFile::default() },
            ],
            ..Drawing::default()
        };
        let p = prepare(&have, inc);
        assert_eq!(p.pages.len(), 2, "the equal background sheet is not taken twice");
        assert_eq!(p.pages[0].settings.bg_sheet, 3);
        assert_eq!(p.pages[1].settings.background.as_ref().map(|b| b.sheet), Some(1));
        let v = p.pages[1].settings.views[0].id;
        assert_ne!(v, 4);
        assert_eq!(p.pages[1].shapes[0].viewport.as_ref().map(|x| x.view), Some(v));
    }

    #[test]
    fn insert_goes_to_the_place() {
        let mut d = Drawing {
            pages: vec![PageFile { name: "A".into(), ..PageFile::default() }, PageFile { name: "B".into(), ..PageFile::default() }],
            ..Drawing::default()
        };
        let p = Prepared { pages: vec![PageFile { name: "X".into(), ..PageFile::default() }], ..Prepared::default() };
        insert_into(&mut d, p, Place::After.index(0, 2));
        let names: Vec<&str> = d.pages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["A", "X", "B"]);
        assert_eq!(Place::End.index(0, 3), 3);
        assert_eq!(Place::Before.index(1, 3), 1);
    }
}
