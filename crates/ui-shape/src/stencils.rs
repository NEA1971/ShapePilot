//! The Shapes window: open stencils as collapsible bars (built-in ones, stencil files, the
//! drawing's document stencil), a search field, three views; masters go onto the page by drag and
//! drop or double click.

use std::path::{Path, PathBuf};

use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::shapes::Shape;
use crate::stencil::{self, Master, Stencil};
use crate::{ShapeApp, tr};

/// What is dragged from the Shapes window.
#[derive(Clone, Debug)]
pub struct MasterDrop(pub Master);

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
    /// Built-in stencil number.
    Builtin(usize),
    File(PathBuf),
}

/// An open stencil.
#[derive(Clone, Debug)]
pub struct Open {
    pub source: Source,
    pub stencil: Stencil,
}

/// State of the Shapes window.
#[derive(Clone, Debug)]
pub struct Stencils {
    pub open: Vec<Open>,
    pub search: String,
    pub view: View,
    /// Show the document stencil.
    pub show_doc: bool,
    /// Language the built-in stencils were named in.
    english: bool,
}

impl Default for Stencils {
    fn default() -> Self {
        let b = stencil::builtin(false);
        Stencils { open: b.into_iter().enumerate().map(|(i, s)| Open { source: Source::Builtin(i), stencil: s }).collect(), search: String::new(), view: View::IconsNames, show_doc: false, english: false }
    }
}

/// What is kept between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StencilPrefs {
    pub open: Vec<Source>,
    pub view: View,
    pub show_doc: bool,
}

impl Default for StencilPrefs {
    fn default() -> Self {
        StencilPrefs { open: vec![Source::Builtin(0), Source::Builtin(1)], view: View::IconsNames, show_doc: false }
    }
}

/// What a click in the window asks for.
enum Act {
    Place(Master),
    Close(usize),
    Open(Source),
    Browse,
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

impl ShapeApp {
    /// The stencil folder in use.
    pub(crate) fn stencil_dir(&self) -> Option<PathBuf> {
        let t = self.files.opts.stencil_dir.clone();
        if t.trim().is_empty() { crate::docfile::default_template_dir().and_then(|d| d.parent().map(|p| p.join("Schablonen"))) } else { Some(PathBuf::from(t.trim())) }
    }

    /// The settings of the Shapes window to keep.
    pub(crate) fn stencil_prefs(&self) -> StencilPrefs {
        StencilPrefs { open: self.stencils.open.iter().map(|o| o.source.clone()).collect(), view: self.stencils.view, show_doc: self.stencils.show_doc }
    }

    /// Use kept settings: open the stencils again.
    pub(crate) fn apply_stencil_prefs(&mut self, p: StencilPrefs) {
        self.stencils.view = p.view;
        self.stencils.show_doc = p.show_doc;
        self.stencils.open.clear();
        for s in p.open.into_iter().take(50) {
            let _ = self.open_stencil(s);
        }
    }

    /// Open a stencil (again); an error text if a file cannot be read.
    pub(crate) fn open_stencil(&mut self, source: Source) -> Result<(), String> {
        if self.stencils.open.iter().any(|o| o.source == source) {
            return Ok(());
        }
        let stencil = match &source {
            Source::Builtin(i) => stencil::builtin(self.lang == crate::Lang::En).into_iter().nth(*i).ok_or("?")?,
            Source::File(p) => {
                let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
                let mut s = stencil::read(&bytes)?;
                if s.name.trim().is_empty() {
                    s.name = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                }
                s
            }
        };
        self.stencils.open.push(Open { source, stencil });
        Ok(())
    }

    /// Built-in stencils follow the interface language.
    fn rename_builtin(&mut self) {
        let english = self.lang == crate::Lang::En;
        if self.stencils.english == english {
            return;
        }
        self.stencils.english = english;
        let fresh = stencil::builtin(english);
        for o in &mut self.stencils.open {
            if let Source::Builtin(i) = o.source
                && let Some(s) = fresh.get(i)
            {
                o.stencil = s.clone();
            }
        }
    }

    /// Put a copy of master `m` on the page at `at`; the master goes into the document stencil.
    pub(crate) fn place_master(&mut self, m: &Master, at: crate::shapes::P) {
        self.finish_text_edit();
        self.remember();
        let mut s = m.instance(at);
        let mut next = self.next_id + 1;
        s.renumber(&mut next);
        self.next_id = next - 1;
        let id = s.id;
        self.shapes.push(s);
        self.sel = vec![id];
        if !self.doc_masters.iter().any(|d| d.id == m.id) {
            self.doc_masters.push(m.clone());
        }
    }

    /// Drop from the Shapes window onto the canvas, and the outline while hovering.
    pub(crate) fn master_drop_input(&mut self, resp: &egui::Response) {
        self.drop_hover = resp.dnd_hover_payload::<MasterDrop>().map(|p| p.0.clone());
        if let Some(p) = resp.dnd_release_payload::<MasterDrop>()
            && let Some(c) = self.canvas.cursor
        {
            self.place_master(&p.0, (f64::from(c.0), f64::from(c.1)));
            self.drop_hover = None;
        }
    }

    /// The name of the dragged master next to the pointer, wherever it is.
    pub(crate) fn drag_label(&self, ctx: &egui::Context) {
        let Some(p) = egui::DragAndDrop::payload::<MasterDrop>(ctx) else { return };
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else { return };
        egui::Area::new(egui::Id::new("sp_master_drag")).order(egui::Order::Tooltip).fixed_pos(at + vec2(14.0, 10.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(&p.0.name).small());
            });
        });
    }

    /// The Shapes window.
    pub(crate) fn stencils_ui(&mut self, ui: &mut Ui) {
        self.rename_builtin();
        let lang = self.lang;
        let mut act: Option<Act> = None;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.stencils.search).hint_text(tr(lang, "st.search")).desired_width(ui.available_width() - 34.0));
            let more = ui.add(egui::Button::new("▾").small()).on_hover_text(tr(lang, "st.more"));
            let dir = self.stencil_dir();
            let open: Vec<Source> = self.stencils.open.iter().map(|o| o.source.clone()).collect();
            let builtin = stencil::builtin(lang == crate::Lang::En);
            let view = &mut self.stencils.view;
            let show_doc = &mut self.stencils.show_doc;
            egui::Popup::menu(&more).show(|ui| {
                ui.set_min_width(220.0);
                ui.label(RichText::new(tr(lang, "st.builtin")).small().weak());
                for (i, s) in builtin.iter().enumerate() {
                    let on = open.contains(&Source::Builtin(i));
                    if ui.selectable_label(on, &s.name).clicked() && !on {
                        act = Some(Act::Open(Source::Builtin(i)));
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(RichText::new(tr(lang, "st.folder")).small().weak());
                let files = dir.as_deref().map(stencil_files).unwrap_or_default();
                if files.is_empty() {
                    ui.label(RichText::new(tr(lang, "st.folder_empty")).small().weak());
                }
                for f in files {
                    let on = open.contains(&Source::File(f.clone()));
                    let name = f.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.selectable_label(on, name).on_hover_text(f.display().to_string()).clicked() && !on {
                        act = Some(Act::Open(Source::File(f)));
                        ui.close();
                    }
                }
                if ui.button(tr(lang, "st.browse")).clicked() {
                    act = Some(Act::Browse);
                    ui.close();
                }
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
        let view = self.stencils.view;
        let fonts = self.fonts.clone();
        egui::ScrollArea::vertical().id_salt("sp_stencils_scroll").auto_shrink([false, true]).show(ui, |ui| {
            if !search.is_empty() {
                let hits: Vec<Master> = self.stencils.open.iter().flat_map(|o| o.stencil.masters.iter()).chain(self.doc_masters.iter()).filter(|m| m.name.to_lowercase().contains(&search)).cloned().collect();
                ui.label(RichText::new(tr(lang, "st.results").replace("{}", &hits.len().to_string())).small().weak());
                if let Some(a) = masters_ui(ui, "sp_st_search", &hits, view, &fonts) {
                    act = Some(a);
                }
                return;
            }
            if self.stencils.show_doc {
                let docm = self.doc_masters.clone();
                let r = egui::CollapsingHeader::new(RichText::new(tr(lang, "st.doc_name")).strong()).id_salt("sp_st_doc").default_open(true).show(ui, |ui| {
                    if docm.is_empty() {
                        ui.label(RichText::new(tr(lang, "st.doc_empty")).small().weak());
                    }
                    masters_ui(ui, "sp_st_docm", &docm, view, &fonts)
                });
                if let Some(Some(a)) = r.body_returned {
                    act = Some(a);
                }
            }
            for (i, o) in self.stencils.open.iter().enumerate() {
                let r = egui::CollapsingHeader::new(RichText::new(&o.stencil.name).strong()).id_salt(("sp_st", i, &o.stencil.name)).default_open(true).show(ui, |ui| masters_ui(ui, ("sp_st_m", i), &o.stencil.masters, view, &fonts));
                r.header_response.context_menu(|ui| {
                    if ui.button(tr(lang, "st.close")).clicked() {
                        act = Some(Act::Close(i));
                        ui.close();
                    }
                });
                if let Some(Some(a)) = r.body_returned {
                    act = Some(a);
                }
            }
        });
        match act {
            Some(Act::Place(m)) => {
                let c = self.canvas.view.center;
                self.place_master(&m, (f64::from(c.0), f64::from(c.1)));
            }
            Some(Act::Close(i)) => {
                if i < self.stencils.open.len() {
                    self.stencils.open.remove(i);
                }
            }
            Some(Act::Open(s)) => {
                if let Err(e) = self.open_stencil(s) {
                    self.files.error = Some(format!("{}\n{e}", tr(lang, "st.open_failed")));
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
            None => {}
        }
    }
}

/// The masters of one stencil in the chosen view; drag starts a drop, double click places.
fn masters_ui(ui: &mut Ui, salt: impl std::hash::Hash, masters: &[Master], view: View, fonts: &crate::fonts::FontStore) -> Option<Act> {
    let mut act = None;
    let _ = egui::Id::new(salt);
    let cell = match view {
        View::IconsNames => vec2(72.0, 64.0),
        View::Icons => vec2(44.0, 44.0),
        View::Names => vec2(ui.available_width(), 22.0),
    };
    let mut item = |ui: &mut Ui, m: &Master| {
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
        let resp = resp.on_hover_text(&m.name);
        resp.dnd_set_drag_payload(MasterDrop(m.clone()));
        if resp.double_clicked() {
            act = Some(Act::Place(m.clone()));
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    };
    if view == View::Names {
        for m in masters {
            item(ui, m);
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for m in masters {
                item(ui, m);
            }
        });
    }
    let _ = Stroke::NONE;
    act
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(a.stencils.open.len(), 2, "built-in ones open at first");
        let dir = std::env::temp_dir().join(format!("sp-stencil-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("Meine.spss");
        let st = Stencil { name: String::new(), masters: stencil::builtin(false)[1].masters.clone() };
        let _ = std::fs::write(&f, stencil::write(&st).unwrap_or_default());
        assert_eq!(stencil_files(&dir), vec![f.clone()]);
        assert!(a.open_stencil(Source::File(f.clone())).is_ok());
        assert_eq!(a.stencils.open.last().map(|o| o.stencil.name.as_str()), Some("Meine"), "named after the file");
        let prefs = a.stencil_prefs();
        let mut b = ShapeApp::new("t", crate::Lang::De);
        b.apply_stencil_prefs(prefs);
        assert_eq!(b.stencils.open.len(), 3);
        assert!(b.open_stencil(Source::File(dir.join("missing.spss"))).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
