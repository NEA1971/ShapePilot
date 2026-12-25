//! CAD drawings in the interface (1.22.2): the window that brings a DXF or DWG file onto the page
//! (preview, scale, layers, shapes or picture), and the one that writes pages as DXF or DWG. Files
//! are read and previews drawn in the background.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use egui::{Color32, Rect, RichText, Stroke, Ui, pos2, vec2};

use cadcraft_shapes::vecpic::VecPic;
use shapepilot_cad::read::{self, LayerInfo, Made, Opts, Source, SpaceInfo};
use shapepilot_cad::write::{self, Page};

use crate::docfile::FileAsk;
use crate::media;
use crate::page::CLine;
use crate::shapes::{Kind, P, Shape};
use crate::sheet::Layer;
use crate::{Lang, ShapeApp, tr};

/// Largest file read, bytes.
const MAX_FILE: u64 = 300 << 20;
/// More objects than this: better as a picture.
pub(crate) const MANY: usize = 5000;

/// The units offered: text id and mm.
const UNITS: [(&str, f64); 6] =
    [("cad.u_mm", 1.0), ("cad.u_cm", 10.0), ("cad.u_m", 1000.0), ("cad.u_km", 1_000_000.0), ("cad.u_inch", 25.4), ("cad.u_foot", 304.8)];

/// How big the drawing comes onto the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Size {
    /// By the scale of the page (a layout: 1:1).
    Page,
    /// As large as fits.
    Fit,
    /// 1 : this.
    Own(f64),
}

/// The window for a drawing to insert.
pub(crate) struct CadIn {
    path: PathBuf,
    /// Where it goes (the pointer, for a file dropped); `None`: the middle of the page.
    at: Option<P>,
    reading: Option<Receiver<Result<Source, String>>>,
    pub(crate) ready: Option<Ready>,
}

/// A file read, and what was chosen for it.
pub(crate) struct Ready {
    src: Source,
    pub(crate) spaces: Vec<SpaceInfo>,
    pub(crate) space: usize,
    pub(crate) layers: Vec<(LayerInfo, bool)>,
    /// mm per drawing unit, and whether the file says it.
    pub(crate) unit: f64,
    unit_known: bool,
    pub(crate) size: Size,
    pub(crate) picture: bool,
    /// Picture or shapes was chosen by hand.
    chosen: bool,
    pub(crate) group: bool,
    pub(crate) black: bool,
    /// The preview, its middle in drawing units, and what it was made for.
    shown: Option<(Option<(VecPic, P)>, Opts)>,
    drawing: Option<(Receiver<Option<(VecPic, P)>>, Opts)>,
}

/// What became of a drawing, when something is to be told.
#[derive(Clone, Debug, Default)]
pub(crate) struct Told {
    lines: Vec<String>,
}

/// The window for writing CAD files.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CadOut {
    dwg: bool,
    all: bool,
}

/// This module's part of the window.
#[derive(Default)]
pub(crate) struct CadIo {
    pub(crate) open: Option<CadIn>,
    pub(crate) told: Option<Told>,
    out: Option<CadOut>,
}

fn same(a: &Opts, b: &Opts) -> bool {
    a.space == b.space && a.layers == b.layers && a.black == b.black && (a.k - b.k).abs() <= 1e-9 * a.k.abs()
}

impl Ready {
    fn new(src: Source) -> Ready {
        let spaces = src.spaces();
        // A file with everything in a layout opens on that.
        let space = if spaces.first().is_some_and(|s| s.objects == 0) { spaces.iter().position(|s| s.objects > 0).unwrap_or(0) } else { 0 };
        let mut r = Ready {
            src,
            spaces,
            space,
            layers: Vec::new(),
            unit: 1.0,
            unit_known: false,
            size: Size::Page,
            picture: false,
            chosen: false,
            group: false,
            black: false,
            shown: None,
            drawing: None,
        };
        r.take_space();
        r
    }

    /// Another space: its layers, its unit.
    pub(crate) fn take_space(&mut self) {
        let Some(s) = self.spaces.get(self.space) else { return };
        self.layers = self.src.layers(&s.space).into_iter().map(|l| (l.clone(), l.visible)).collect();
        let u = self.src.unit(&s.space);
        self.unit_known = u.is_some();
        self.unit = u.unwrap_or(1.0);
        if !self.chosen {
            self.picture = s.objects > MANY;
        }
    }

    fn objects(&self) -> usize {
        self.spaces.get(self.space).map_or(0, |s| s.objects)
    }

    fn paper(&self) -> bool {
        self.spaces.get(self.space).is_some_and(|s| s.space.is_paper())
    }

    /// Size in drawing units, as far as known from the preview.
    fn extent(&self) -> Option<(f64, f64)> {
        let (Some((p, _)), o) = self.shown.as_ref().map(|s| (&s.0, &s.1))? else { return None };
        Some((p.w / o.k, p.h / o.k))
    }

    /// Paper mm per real mm.
    fn ratio(&self, page: f64, paper: (f64, f64)) -> f64 {
        match self.size {
            Size::Page if self.paper() => 1.0,
            Size::Page => page,
            Size::Fit => {
                self.extent().map_or(page, |(w, h)| ((paper.0 - 10.0).max(5.0) / (w * self.unit)).min((paper.1 - 10.0).max(5.0) / (h * self.unit)))
            }
            Size::Own(n) => 1.0 / n.max(1e-9),
        }
    }
}

impl ShapeApp {
    /// Einfügen › CAD-Zeichnung…
    pub(crate) fn insert_cad_dialog(&mut self) {
        let ask = FileAsk {
            save: false,
            title: self.t("insert.cad"),
            dir: self.files.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)),
            name: String::new(),
            filters: vec![(self.t("cad.filter"), shapepilot_cad::EXTS.iter().map(|e| (*e).to_string()).collect())],
        };
        if let Some(p) = self.ask_file(&ask) {
            self.insert_cad_file(&p, None);
        }
    }

    /// Read a CAD file in the background and open the window for it.
    pub(crate) fn insert_cad_file(&mut self, p: &Path, at: Option<P>) {
        if std::fs::metadata(p).map_or(true, |m| !m.is_file() || m.len() > MAX_FILE) {
            self.files.error = Some(format!("{}\n{}", self.t("cad.unreadable"), p.display()));
            return;
        }
        let (tx, rx) = channel();
        let (path, ctx) = (p.to_path_buf(), self.last_ctx.clone());
        let started = std::thread::Builder::new().name("shapepilot-cad".into()).spawn(move || {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let r = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| read::open(&b, &name));
            // The window may be closed again.
            let _ = tx.send(r);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        match started {
            Ok(_) => self.cadio.open = Some(CadIn { path: p.to_path_buf(), at, reading: Some(rx), ready: None }),
            Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", self.t("cad.unreadable"), p.display())),
        }
    }

    /// How the drawing in the window is taken over as chosen now.
    fn cad_opts(&self, r: &Ready, at: Option<P>) -> Opts {
        let (w, h) = self.page.size_mm();
        let env = self.dim_env();
        let ratio = r.ratio(env.ratio, (f64::from(w), f64::from(h)));
        Opts {
            space: r.spaces.get(r.space).map(|s| s.space.clone()).unwrap_or_default(),
            layers: r.layers.iter().filter(|l| l.1).map(|l| l.0.name.clone()).collect(),
            k: ratio * r.unit,
            black: r.black,
            at: at.unwrap_or((f64::from(w) / 2.0, f64::from(h) / 2.0)),
            // At another scale than the page's a dimension would show another number.
            dims: ((ratio - env.ratio).abs() <= 1e-6 * env.ratio).then_some(env),
            unit: r.unit,
        }
    }

    /// Bring what is chosen in the window onto the page.
    pub(crate) fn insert_cad(&mut self) {
        let Some(c) = self.cadio.open.take() else { return };
        let Some(r) = c.ready else { return };
        let o = self.cad_opts(&r, c.at);
        let pic = match r.shown {
            Some((Some(p), s)) if same(&s, &o) => Some(p),
            _ => r.src.picture(&o),
        };
        let Some((pic, middle)) = pic else {
            self.set_status(self.t("cad.empty"));
            return;
        };
        let stem = c.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut lines: Vec<String> = Vec::new();
        if r.picture {
            let px = pic.px();
            let Some(id) = media::put(pic.write()) else {
                self.files.error = Some(format!("{}\n{}", self.t("cad.too_large"), c.path.display()));
                return;
            };
            let mut s = Shape::from_drag(0, Kind::Rect, (o.at.0 - pic.w / 2.0, o.at.1 - pic.h / 2.0), (o.at.0 + pic.w / 2.0, o.at.1 + pic.h / 2.0));
            s.image = Some(media::Picture::new(&id, px));
            s.style = crate::style::Style { fill: None, line: None, gradient: None, pattern: None, ..self.default_style.clone() };
            s.name = Some(stem);
            let mut v = vec![s];
            self.remember();
            self.name_new(&mut v);
            let id = self.new_id();
            if let Some(mut s) = v.pop() {
                s.id = id;
                s.sanitize();
                self.shapes.push(s);
            }
            self.sel = vec![id];
            self.set_status(self.t("cad.done_picture"));
        } else {
            let made = r.src.shapes(&o, middle);
            let n = made.shapes.len();
            if n == 0 && made.clines.is_empty() {
                self.set_status(self.t("cad.empty"));
                return;
            }
            lines = self.cad_lines(&made);
            self.add_made(made, r.group.then_some(stem));
            self.set_status(self.t("cad.done").replace("{n}", &n.to_string()));
        }
        lines.extend(r.src.notes.iter().take(50).cloned());
        if !lines.is_empty() {
            self.cadio.told = Some(Told { lines });
        }
    }

    /// Shapes from a CAD drawing on this page: their layers, ids and names.
    fn add_made(&mut self, made: Made, group: Option<String>) {
        self.remember();
        let mut ids = Vec::new();
        for (name, print) in &made.layers {
            let there = self.page.layers.list.iter().find(|l| l.name.trim().eq_ignore_ascii_case(name.trim())).map(|l| l.id);
            ids.push(there.unwrap_or_else(|| {
                let id = self.page.layers.next_id();
                self.page.layers.list.push(Layer { id, name: name.clone(), print: *print, ..Layer::default() });
                id
            }));
        }
        fn on(v: &mut [Shape], ids: &[u32]) {
            for s in v {
                s.layers = s.layers.iter().filter_map(|i| ids.get(*i as usize).copied()).collect();
                on(&mut s.children, ids);
            }
        }
        let mut shapes = made.shapes;
        on(&mut shapes, &ids);
        if let Some(name) = group
            && shapes.len() > 1
        {
            let mut g = Shape::group(0, shapes);
            g.name = Some(name);
            shapes = vec![g];
        }
        self.name_new(&mut shapes);
        let mut next = self.next_id + 1;
        crate::dim::renumber_all(&mut shapes, &mut next, false);
        self.next_id = next - 1;
        self.sel = shapes.iter().map(|s| s.id).collect();
        for s in &mut shapes {
            s.sanitize();
        }
        self.shapes.extend(shapes);
        for (p, angle) in made.clines {
            self.page.clines.push(CLine::new((p.0 as f32, p.1 as f32), angle as f32));
        }
        self.dim_frame();
    }

    /// Names that are taken get a number.
    fn name_new(&self, v: &mut [Shape]) {
        let mut taken: std::collections::HashSet<String> = self.names_in_drawing(None).into_iter().map(|n| n.0.to_lowercase()).collect();
        let mut last: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
        fn walk(v: &mut [Shape], taken: &mut std::collections::HashSet<String>, last: &mut std::collections::HashMap<String, u32>) {
            for s in v {
                if let Some(n) = s.name.clone() {
                    let mut name = n.clone();
                    let k = last.entry(n.to_lowercase()).or_insert(1);
                    while taken.contains(&name.to_lowercase()) {
                        *k += 1;
                        name = format!("{n} ({k})");
                    }
                    taken.insert(name.to_lowercase());
                    s.name = Some(name);
                }
                walk(&mut s.children, taken, last);
            }
        }
        walk(v, &mut taken, &mut last);
    }

    /// What there is to tell about a drawing taken over.
    fn cad_lines(&self, m: &Made) -> Vec<String> {
        let mut v = Vec::new();
        if m.plain_dims > 0 {
            v.push(self.t("cad.plain_dims").replace("{n}", &m.plain_dims.to_string()));
        }
        if !m.clines.is_empty() {
            v.push(self.t("cad.clines").replace("{n}", &m.clines.len().to_string()));
        }
        for (k, n) in &m.skipped {
            let kind = match k.as_str() {
                "IMAGE" => self.t("cad.k_image"),
                "3DSOLID" | "BODY" | "SURFACE" | "MESH" => self.t("cad.k_solid"),
                "OLE2FRAME" => self.t("cad.k_ole"),
                "XREF" => self.t("cad.k_xref"),
                "…" => self.t("cad.k_many"),
                k => k.to_string(),
            };
            v.push(self.t("cad.skipped").replace("{n}", &n.to_string()).replace("{k}", &kind));
        }
        v
    }

    /// The windows of this module.
    pub(crate) fn cad_frame(&mut self, ctx: &egui::Context) {
        self.cad_in_window(ctx);
        self.cad_told_window(ctx);
        self.cad_out_window(ctx);
    }

    /// Take what the threads have finished; ask for a preview when something else was chosen.
    pub(crate) fn cad_poll(&mut self) {
        let Some(mut c) = self.cadio.open.take() else { return };
        if let Some(rx) = &c.reading {
            match rx.try_recv() {
                Ok(Ok(src)) => {
                    c.reading = None;
                    c.ready = Some(Ready::new(src));
                }
                Ok(Err(e)) => {
                    self.files.error = Some(format!("{}\n{}\n{e}", self.t("cad.unreadable"), c.path.display()));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.files.error = Some(format!("{}\n{}", self.t("cad.unreadable"), c.path.display()));
                    return;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(r) = &mut c.ready {
            if let Some((rx, o)) = &r.drawing {
                match rx.try_recv() {
                    Ok(p) => {
                        r.shown = Some((p, o.clone()));
                        r.drawing = None;
                    }
                    Err(TryRecvError::Disconnected) => {
                        r.shown = Some((None, o.clone()));
                        r.drawing = None;
                    }
                    Err(TryRecvError::Empty) => {}
                }
            }
            let want = self.cad_opts(r, c.at);
            if r.drawing.is_none() && r.shown.as_ref().is_none_or(|s| !same(&s.1, &want)) {
                let (tx, rx) = channel();
                let (src, o, ctx) = (r.src.clone(), want.clone(), self.last_ctx.clone());
                let started = std::thread::Builder::new().name("shapepilot-cad-preview".into()).spawn(move || {
                    let _ = tx.send(src.picture(&o));
                    if let Some(c) = ctx {
                        c.request_repaint();
                    }
                });
                if started.is_ok() {
                    r.drawing = Some((rx, want));
                }
            }
        }
        self.cadio.open = Some(c);
    }

    fn cad_in_window(&mut self, ctx: &egui::Context) {
        if self.cadio.open.is_none() {
            return;
        }
        self.cad_poll();
        let Some(mut c) = self.cadio.open.take() else { return };
        let lang = self.lang;
        let (pw, ph) = self.page.size_mm();
        let paper = (f64::from(pw), f64::from(ph));
        let scale = self.page.scale_text();
        let page = self.dim_env().ratio;
        let (mut open, mut ok, mut cancel) = (true, false, false);
        let title = format!(
            "{} – {}",
            tr(lang, "insert.cad").trim_end_matches('…'),
            c.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        );
        egui::Window::new(title)
            .id(egui::Id::new("sp_cad_in"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                let Some(r) = &mut c.ready else {
                    ui.set_min_width(360.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr(lang, "cad.reading"));
                    });
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                    return;
                };
                // The line between the two sides would else make the window as high as the screen.
                ui.allocate_ui_with_layout(vec2(800.0, 400.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.vertical(|ui| {
                        preview(ui, r, page, paper);
                        let k = r.ratio(page, paper) * r.unit;
                        let size = r.extent().map(|(w, h)| (w * k, h * k));
                        let n = |v: f64| {
                            let t = format!("{v:.*}", usize::from(v < 100.0));
                            if lang == Lang::De { t.replace('.', ",") } else { t }
                        };
                        ui.label(match size {
                            Some((w, h)) => tr(lang, "cad.size").replace("{w}", &n(w)).replace("{h}", &n(h)),
                            None if r.drawing.is_some() || r.shown.is_none() => tr(lang, "cad.drawing").to_string(),
                            None => tr(lang, "cad.empty").to_string(),
                        });
                        if size.is_some_and(|(w, h)| w > paper.0 + 0.01 || h > paper.1 + 0.01) {
                            warn(ui, tr(lang, "cad.over"));
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(330.0);
                        choices(ui, lang, r, &scale, page, paper);
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let ready = r.layers.iter().any(|l| l.1) && (r.drawing.is_some() || r.extent().is_some());
                    ok = ui.add_enabled(ready, egui::Button::new(tr(lang, "cad.insert"))).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
        if open && !cancel {
            self.cadio.open = Some(c);
        }
        if ok {
            self.insert_cad();
        }
    }

    fn cad_told_window(&mut self, ctx: &egui::Context) {
        let Some(t) = self.cadio.told.clone() else { return };
        let lang = self.lang;
        let (mut open, mut ok) = (true, false);
        egui::Window::new(tr(lang, "cad.told"))
            .id(egui::Id::new("sp_cad_told"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for l in &t.lines {
                        ui.label(format!("• {l}"));
                    }
                });
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
            });
        if ok || !open {
            self.cadio.told = None;
        }
    }

    /// Datei › Exportieren › DXF/DWG: first what, then where to.
    pub(crate) fn export_cad_window(&mut self) {
        self.cadio.out = Some(CadOut { dwg: false, all: false });
    }

    fn cad_out_window(&mut self, ctx: &egui::Context) {
        let Some(mut o) = self.cadio.out else { return };
        let lang = self.lang;
        let many = self.pages.iter().filter(|p| p.settings.bg_sheet == 0).count() > 1;
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new(tr(lang, "file.export_cad").trim_end_matches('…'))
            .id(egui::Id::new("sp_cad_out"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(400.0);
                ui.radio_value(&mut o.dwg, false, tr(lang, "cad.out_dxf"));
                ui.radio_value(&mut o.dwg, true, tr(lang, "cad.out_dwg"));
                if o.dwg {
                    warn(ui, tr(lang, "cad.out_dwg_note"));
                }
                ui.separator();
                ui.add_enabled_ui(many, |ui| {
                    ui.radio_value(&mut o.all, false, tr(lang, "cad.out_page"));
                    ui.radio_value(&mut o.all, true, tr(lang, "cad.out_all"));
                });
                ui.separator();
                ui.label(RichText::new(tr(lang, "cad.out_note")).weak());
                ui.horizontal(|ui| {
                    ok = ui.button(tr(lang, "cad.out_go")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
        self.cadio.out = (open && !cancel && !ok).then_some(o);
        if ok {
            self.export_cad(o.dwg, o.all && many);
        }
    }

    /// Write the active page or all pages.
    pub(crate) fn export_cad(&mut self, dwg: bool, all: bool) {
        let ext = if dwg { "dwg" } else { "dxf" };
        let from = self.files.path.as_ref().or(self.files.imported.as_ref());
        let stem = from.and_then(|p| p.file_stem()).map_or_else(|| self.t("file.untitled"), |s| s.to_string_lossy().to_string());
        let ask = FileAsk {
            save: true,
            title: self.t("file.export_cad"),
            dir: from.and_then(|p| p.parent().map(Path::to_path_buf)),
            name: format!("{stem}.{ext}"),
            filters: vec![(ext.to_uppercase(), vec![ext.into()])],
        };
        let Some(path) = self.ask_file(&ask) else { return };
        let path = if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
            path
        } else {
            crate::doc::with_suffix(&path, &format!(".{ext}"))
        };
        let d = self.drawing();
        let active = d.pages.get(self.current).map(|p| p.name.clone()).unwrap_or_default();
        let pages = self.flat_pages(&d);
        let (mut files, mut sum) = (0usize, write::Report::default());
        for p in pages.iter().filter(|p| all || p.name == active) {
            let page = Page { shapes: &p.shapes, layers: &p.settings.layers, env: self.dim_env_for(&p.settings) };
            // Each page its own file; none is written over.
            let to = if all { free_name(&path, &p.name, ext) } else { path.clone() };
            let r = write::write(&page, &format!("x.{ext}")).and_then(|(b, r)| std::fs::write(&to, b).map(|()| r).map_err(|e| e.to_string()));
            match r {
                Ok(r) => {
                    files += 1;
                    sum.shapes += r.shapes;
                    sum.dims += r.dims;
                    sum.pictures += r.pictures;
                    sum.left_out += r.left_out;
                }
                Err(e) => {
                    self.files.error = Some(format!("{}\n{}\n{e}", self.t("cad.out_failed"), to.display()));
                    return;
                }
            }
        }
        let mut msg =
            self.t("cad.out_done").replace("{f}", &files.to_string()).replace("{s}", &sum.shapes.to_string()).replace("{d}", &sum.dims.to_string());
        for (n, id) in [(sum.pictures, "cad.out_pictures"), (sum.left_out, "cad.out_left")] {
            if n > 0 {
                msg.push_str(" · ");
                msg.push_str(&self.t(id).replace("{n}", &n.to_string()));
            }
        }
        self.set_status(msg);
    }
}

/// "Plan_Seite-2.dxf" beside "Plan.dxf", with a number when that is there already.
fn free_name(path: &Path, page: &str, ext: &str) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let page: String = page.chars().map(|c| if c.is_control() || "<>/\\\":;?*|".contains(c) { '_' } else { c }).collect();
    let name = |n: u32| if n < 2 { format!("{stem}_{page}.{ext}") } else { format!("{stem}_{page} ({n}).{ext}") };
    (1..10_000).map(|n| path.with_file_name(name(n))).find(|p| !p.exists()).unwrap_or_else(|| path.with_file_name(name(10_000)))
}

fn warn(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(Color32::from_rgb(170, 90, 0)));
}

/// What can be chosen for the drawing.
fn choices(ui: &mut Ui, lang: Lang, r: &mut Ready, scale: &str, page: f64, paper: (f64, f64)) {
    if r.spaces.len() > 1 {
        let name = |s: &SpaceInfo| {
            if s.name.is_empty() { tr(lang, "cad.model").to_string() } else { format!("{} „{}“", tr(lang, "cad.layout"), s.name) }
        };
        let was = r.space;
        ui.horizontal(|ui| {
            ui.label(tr(lang, "cad.space"));
            egui::ComboBox::from_id_salt("sp_cad_space").selected_text(r.spaces.get(r.space).map(&name).unwrap_or_default()).show_ui(ui, |ui| {
                for (i, s) in r.spaces.iter().enumerate() {
                    ui.selectable_value(&mut r.space, i, name(s));
                }
            });
        });
        if was != r.space {
            r.take_space();
        }
    }
    ui.label(RichText::new(tr(lang, "cad.as")).strong());
    let was = r.picture;
    ui.radio_value(&mut r.picture, false, tr(lang, "cad.as_shapes"));
    ui.indent("sp_cad_group", |ui| ui.add_enabled(!r.picture, egui::Checkbox::new(&mut r.group, tr(lang, "cad.group"))));
    ui.radio_value(&mut r.picture, true, tr(lang, "cad.as_picture"));
    r.chosen |= was != r.picture;
    if r.objects() > MANY {
        warn(ui, &tr(lang, "cad.many").replace("{n}", &r.objects().to_string()));
    }
    ui.add_space(4.0);
    ui.label(RichText::new(tr(lang, "cad.scale")).strong());
    if !r.paper() {
        ui.horizontal(|ui| {
            ui.label(tr(lang, "cad.unit"));
            let near = |a: f64, b: f64| (a - b).abs() < 1e-6 * b;
            let now = UNITS.iter().find(|u| near(r.unit, u.1)).map_or_else(|| format!("{} mm", r.unit), |u| tr(lang, u.0).to_string());
            egui::ComboBox::from_id_salt("sp_cad_unit").selected_text(now).show_ui(ui, |ui| {
                for (id, mm) in UNITS {
                    if ui.selectable_label(near(r.unit, mm), tr(lang, id)).clicked() {
                        r.unit = mm;
                    }
                }
            });
        });
        if !r.unit_known {
            warn(ui, tr(lang, "cad.no_unit"));
        }
    }
    let by_page = if r.paper() { tr(lang, "cad.s_paper").to_string() } else { tr(lang, "cad.s_page").replace("{s}", scale) };
    if ui.radio(r.size == Size::Page, by_page).clicked() {
        r.size = Size::Page;
    }
    if ui.radio(r.size == Size::Fit, tr(lang, "cad.s_fit")).clicked() {
        r.size = Size::Fit;
    }
    ui.horizontal(|ui| {
        let own = matches!(r.size, Size::Own(_));
        let mut n = match r.size {
            Size::Own(n) => n,
            _ => 1.0 / r.ratio(page, paper).max(1e-9),
        };
        if ui.radio(own, tr(lang, "cad.s_own")).clicked() {
            // A round number to start with.
            let ten = 10f64.powf(n.log10().floor());
            r.size = Size::Own((n / ten * 10.0).ceil() / 10.0 * ten);
        }
        if ui.add_enabled(own, egui::DragValue::new(&mut n).range(0.001..=10_000_000.0).speed(1.0).max_decimals(3)).changed() && own {
            r.size = Size::Own(n);
        }
    });
    if !r.picture && (r.ratio(page, paper) - page).abs() > 1e-6 * page {
        ui.label(RichText::new(tr(lang, "cad.dims_plain")).weak());
    }
    ui.add_space(4.0);
    ui.checkbox(&mut r.black, tr(lang, "cad.black"));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(lang, "cad.layers")).strong());
        if ui.small_button(tr(lang, "cad.all")).clicked() {
            r.layers.iter_mut().for_each(|l| l.1 = true);
        }
        if ui.small_button(tr(lang, "cad.none")).clicked() {
            r.layers.iter_mut().for_each(|l| l.1 = false);
        }
    });
    egui::ScrollArea::vertical().id_salt("sp_cad_layers").max_height(150.0).auto_shrink([false, true]).show(ui, |ui| {
        for (l, on) in &mut r.layers {
            let mut text = format!("{} ({})", l.name, l.objects);
            if !l.visible {
                text.push_str(&format!(" – {}", tr(lang, "cad.hidden")));
            }
            ui.checkbox(on, text);
        }
    });
}

/// The drawing on the sheet, as it will lie there.
fn preview(ui: &mut Ui, r: &Ready, page: f64, paper: (f64, f64)) {
    let (rect, _) = ui.allocate_exact_size(vec2(430.0, 340.0), egui::Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 2.0, Color32::from_gray(150));
    let k = r.ratio(page, paper) * r.unit;
    let shown = r.shown.as_ref().and_then(|s| s.0.as_ref().map(|p| (&p.0, &s.1)));
    let (w, h) = shown.map_or((0.0, 0.0), |(p, o)| (p.w / o.k * k, p.h / o.k * k));
    // The sheet and the drawing, whichever is larger, with some room.
    let zoom = (f64::from(rect.width() - 16.0) / paper.0.max(w)).min(f64::from(rect.height() - 16.0) / paper.1.max(h)) as f32;
    let c = rect.center();
    let around = |w: f64, h: f64| Rect::from_center_size(c, vec2(w as f32, h as f32) * zoom);
    let sheet = around(paper.0, paper.1);
    p.rect(sheet, 0.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(60)), egui::StrokeKind::Outside);
    if let Some((v, o)) = shown {
        let q = around(w, h);
        let grown = (k / o.k) as f32;
        // One mm of the picture on the screen.
        let mm = zoom * grown;
        crate::format::paint_vec(&p, &v.pieces, pos2(q.left(), q.bottom()), [vec2(mm, 0.0), vec2(0.0, -mm)], mm, 1.0, false);
    }
    if r.drawing.is_some() {
        ui.put(Rect::from_center_size(rect.right_top() + vec2(-16.0, 16.0), vec2(20.0, 20.0)), egui::Spinner::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(a: &mut ShapeApp) {
        for _ in 0..2000 {
            a.cad_poll();
            let done = a.cadio.open.as_ref().is_none_or(|c| c.ready.as_ref().is_some_and(|r| r.drawing.is_none() && r.shown.is_some()));
            if done {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("not ready");
    }

    /// A page 1:10 written as DXF: a box, a circle in a group, a dimension.
    fn file(name: &str) -> PathBuf {
        let mut a = ShapeApp::new("x", Lang::De);
        a.doc.english = false;
        a.page.scale = (1.0, 10.0);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (60.0, 40.0)), false);
        let mut g =
            Shape::group(0, vec![Shape::from_drag(0, Kind::Ellipse, (80.0, 20.0), (90.0, 30.0)), Shape::line(0, (90.0, 25.0), (100.0, 25.0))]);
        g.name = Some("Kamera".into());
        a.add_shape(g, false);
        a.run("dim.linear");
        for p in [(20.0, 20.0), (60.0, 20.0), (40.0, 10.0)] {
            a.dim_point(p);
        }
        a.dim_frame();
        let path = std::env::temp_dir().join(format!("sp-cad-{}-{name}", std::process::id()));
        let to = path.clone();
        a.file_dialog = Some(Box::new(move |_| Some(to.clone())));
        a.export_cad(false, false);
        assert!(a.files.error.is_none() && path.is_file(), "{:?}", a.files.error);
        path
    }

    #[test]
    fn a_drawing_comes_onto_the_page() {
        let f = file("in.dxf");
        let mut a = ShapeApp::new("y", Lang::De);
        a.doc.english = false;
        a.page.scale = (1.0, 10.0);
        a.add_shape(Shape { name: Some("Kamera".into()), ..Shape::line(0, (0.0, 0.0), (5.0, 0.0)) }, false);
        a.insert_cad_file(&f, None);
        wait(&mut a);
        let r = a.cadio.open.as_ref().and_then(|c| c.ready.as_ref()).expect("ready");
        assert_eq!((r.unit, r.unit_known, r.picture, r.spaces.len()), (1.0, true, false, 1));
        let layers = a.page.layers.list.len();
        a.insert_cad();
        assert!(a.cadio.open.is_none() && a.cadio.told.is_none(), "{:?}", a.cadio.told);
        // Box, group, dimension; selected; the box as large as it was.
        assert_eq!((a.shapes.len(), a.sel.len()), (4, 3));
        let b = a.shapes.iter().find(|s| s.kind == Kind::Rect).expect("box");
        assert!((b.w - 40.0).abs() < 1e-3 && (b.h - 20.0).abs() < 1e-3);
        assert!(a.shapes.iter().any(|s| s.name.as_deref() == Some("Kamera (2)")));
        let d = a.shapes.iter().find(|s| s.dim.is_some()).expect("dimension");
        assert_eq!(d.children.last().map(|t| t.text.as_str()), Some("400"));
        assert_eq!(d.dim.as_deref().and_then(|d| d.pts[0].to.as_ref()).map(|o| o.shape), Some(b.id));
        assert!(a.page.layers.list.len() > layers && a.page.layers.list.iter().any(|l| l.name == "Bemaßung"));
        a.undo();
        assert_eq!(a.shapes.len(), 1);
        // As a picture, at another scale.
        a.insert_cad_file(&f, Some((50.0, 60.0)));
        wait(&mut a);
        if let Some(r) = a.cadio.open.as_mut().and_then(|c| c.ready.as_mut()) {
            r.picture = true;
            r.size = Size::Own(20.0);
        }
        wait(&mut a);
        a.insert_cad();
        let p = a.shapes.last().expect("picture");
        assert!(p.image.as_ref().is_some_and(|i| i.id.ends_with(".spv")) && p.pin == (50.0, 60.0) && p.w > 35.0 && p.w < 45.0, "{p:?}");
        // Its lines are there on the screen's way to paper (page view, print on Windows) and in the PDF.
        a.shapes = a.shapes.split_off(a.shapes.len() - 1);
        for exact in [false, true] {
            let ctx = egui::Context::default();
            let mut n = 0;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let out = a.capture_page_at(ui.ctx(), 0, crate::output::ColorMode::Color, 1, 4.0, exact).1;
                n = out.iter().filter(|s| matches!(&s.shape, egui::Shape::Path(p) if p.stroke.width > 0.0)).count();
                n += out.iter().filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. })).count();
            });
            out.textures_delta.clear();
            assert!(n >= 8, "exact {exact}: {n}");
        }
        // It is saved with the drawing.
        let bytes = crate::doc::write(&a.drawing()).expect("written");
        assert!(crate::doc::read(&bytes).is_ok());
        let _ = std::fs::remove_file(f);
    }

    #[test]
    fn a_fitting_scale_and_what_cannot_be_read() {
        let f = file("fit.dxf");
        let mut a = ShapeApp::new("y", Lang::De);
        a.insert_cad_file(&f, None);
        wait(&mut a);
        // 1:1 it is a metre wide: far too much for the page.
        if let Some(r) = a.cadio.open.as_mut().and_then(|c| c.ready.as_mut()) {
            assert!(r.extent().is_some_and(|e| e.0 > 700.0));
            r.size = Size::Fit;
            r.group = true;
        }
        wait(&mut a);
        a.insert_cad();
        let (w, h) = a.page.size_mm();
        let s = a.shapes.last().cloned().expect("group");
        assert_eq!((a.shapes.len(), s.kind), (1, Kind::Group));
        assert!(s.w <= f64::from(w) && s.h <= f64::from(h) && s.w > f64::from(w) * 0.8);
        // The scale is not the page's: the dimension is lines and text, and that is said.
        assert!(!crate::dim::any(&a.shapes) && a.cadio.told.is_some());
        let _ = std::fs::write(&f, b"AC1032 no drawing");
        let g = f.with_extension("dwg");
        let _ = std::fs::rename(&f, &g);
        a.insert_cad_file(&g, None);
        for _ in 0..500 {
            a.cad_poll();
            if a.files.error.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(a.files.error.is_some() && a.cadio.open.is_none());
        let _ = std::fs::remove_file(g);
    }

    #[test]
    fn all_pages_beside_each_other() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.add_shape(Shape::line(0, (0.0, 0.0), (50.0, 0.0)), false);
        a.run("insert.page");
        a.add_shape(Shape::line(0, (0.0, 0.0), (70.0, 0.0)), false);
        let dir = std::env::temp_dir().join(format!("sp-cad-all-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let to = dir.join("Plan.dxf");
        a.file_dialog = Some(Box::new(move |_| Some(to.clone())));
        a.export_cad(false, true);
        a.export_cad(false, true);
        let mut names: Vec<String> =
            std::fs::read_dir(&dir).expect("folder").flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, ["Plan_Seite-1 (2).dxf", "Plan_Seite-1.dxf", "Plan_Seite-2 (2).dxf", "Plan_Seite-2.dxf"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
