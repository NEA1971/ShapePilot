//! Master bearbeiten: a master of an own stencil opens on a page of its own size (the page tabs
//! hidden, the area around tinted) with Speichern and Abbrechen; the drawing waits meanwhile. After saving, copies of the
//! master in the drawing can be updated; what a copy changed itself stays (see
//! [`crate::stencil::update_instance`]). Masters of built-in stencils are copied into an own
//! stencil first.

use egui::{Key, RichText, Ui, vec2};

use crate::page::{PageSettings, View};
use crate::shapes::{History, Shape};
use crate::stencil::{self, Master};
use crate::stencils::Source;
use crate::widgets::accent;
use crate::{ShapeApp, icons, tr};

/// The page a master is edited on: `w` × `h` mm (a size of its own, not a paper format), with
/// the grid of `like`.
fn master_page(w: f64, h: f64, like: &PageSettings) -> PageSettings {
    let (w, h) = (w.max(1.0) as f32, h.max(1.0) as f32);
    PageSettings { format: crate::page::PaperFormat::Custom, landscape: w >= h, custom_mm: (w, h), grid: like.grid.clone(), ruler: like.ruler.clone(), unit: like.unit, layers: like.layers.clone(), ..PageSettings::default() }
}

/// A master being edited, and the drawing put aside meanwhile.
#[derive(Clone, Debug)]
pub struct MasterEdit {
    /// The stencil the master is in, and its id there.
    pub source: Source,
    pub id: String,
    /// The name as typed in the bar.
    pub name: String,
    /// The master when editing began.
    pub old: Master,
    page: PageSettings,
    shapes: Vec<Shape>,
    history: History,
    sel: Vec<u64>,
    view: View,
}

/// The question after saving: update the copies in the drawing?
#[derive(Clone, Debug)]
pub struct MasterAsk {
    pub n: usize,
    /// The master the copies were made from, and the new one.
    pub old: Shape,
    pub new: Master,
}

impl ShapeApp {
    /// A master is being edited.
    pub(crate) fn editing_master(&self) -> bool {
        self.master_edit.is_some()
    }

    /// Commands that would change the drawing behind the master page (files, pages) wait.
    pub(crate) fn blocked_by_master_edit(&mut self, id: &str) -> bool {
        if self.master_edit.is_none() {
            return false;
        }
        if id == "file.save" {
            // Strg+S saves the master.
            self.save_master_edit();
            return true;
        }
        let blocked = id.starts_with("file.") || matches!(id, "insert.page" | "page.duplicate" | "page.frame");
        if blocked {
            self.set_status(self.t("me.busy"));
        }
        blocked
    }

    /// Open master `mi` of stencil `si` on its own page.
    pub(crate) fn start_master_edit(&mut self, si: usize, mi: usize) {
        if self.master_edit.is_some() {
            self.set_status(self.t("me.busy"));
            return;
        }
        let Some(o) = self.stencils.open.get(si) else { return };
        if !o.source.editable() {
            return;
        }
        let Some(m) = o.stencil.masters.get(mi).cloned() else { return };
        let source = o.source.clone();
        self.finish_text_edit();
        self.close_all_groups();
        self.set_draw_tool(None);
        self.tab_sel.clear();
        // A page of the shape's own size (not a drawing sheet), the shape exactly on it.
        let mut s = m.instance((0.0, 0.0));
        let b = s.bounds();
        s.shift((-b.0, -b.1));
        let page = master_page(b.2 - b.0, b.3 - b.1, &self.page);
        s.master = None;
        let mut next = self.next_id + 1;
        s.renumber(&mut next);
        self.next_id = next - 1;
        let id = s.id;
        self.master_edit = Some(MasterEdit {
            source,
            id: m.id.clone(),
            name: m.name.clone(),
            old: m,
            page: self.page.clone(),
            shapes: std::mem::replace(&mut self.shapes, vec![s]),
            history: std::mem::take(&mut self.history),
            sel: std::mem::replace(&mut self.sel, vec![id]),
            view: self.canvas.view,
        });
        self.page = page;
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
        self.canvas.selected = None;
        self.canvas.drag = crate::canvas::Drag::None;
    }

    /// While a master is edited: the page grows when something reaches beyond it (once a step
    /// is done), so page and shape keep matching.
    pub(crate) fn master_page_grow(&mut self) {
        if self.master_edit.is_none() || self.obj_drag.is_some() || !matches!(self.canvas.drag, crate::canvas::Drag::None) || self.shapes.is_empty() {
            return;
        }
        let b = self.shapes.iter().map(|s| s.bounds()).fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
        if !(b.0.is_finite() && b.1.is_finite() && b.2.is_finite() && b.3.is_finite()) {
            return;
        }
        let (w, h) = self.page.size_mm();
        let (w, h) = (f64::from(w), f64::from(h));
        let tol = 0.01;
        if b.0 >= -tol && b.1 >= -tol && b.2 <= w + tol && b.3 <= h + tol {
            return;
        }
        let shift = ((-b.0).max(0.0), (-b.1).max(0.0));
        if shift.0 > 0.0 || shift.1 > 0.0 {
            for s in &mut self.shapes {
                s.shift(shift);
            }
        }
        let nw = (w + shift.0).max(b.2 + shift.0);
        let nh = (h + shift.1).max(b.3 + shift.1);
        self.page = master_page(nw, nh, &self.page);
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
    }

    /// Back to the drawing as it was; the edit is returned.
    fn end_master_edit(&mut self) -> Option<MasterEdit> {
        self.close_all_groups();
        let me = self.master_edit.take()?;
        self.finish_text_edit();
        self.set_draw_tool(None);
        self.page = me.page.clone();
        self.shapes = me.shapes.clone();
        self.history = me.history.clone();
        self.sel = me.sel.clone();
        self.canvas.view = me.view;
        self.canvas.fit = None;
        self.canvas.selected = None;
        self.canvas.drag = crate::canvas::Drag::None;
        self.keep_selection_valid();
        Some(me)
    }

    /// Abbrechen: the master stays as it was.
    pub(crate) fn cancel_master_edit(&mut self) {
        if self.end_master_edit().is_some() {
            self.set_status(self.t("me.cancelled"));
        }
    }

    /// Speichern: the shapes on the master page become the master (several as a group); then the
    /// question about the copies in the drawing.
    pub(crate) fn save_master_edit(&mut self) {
        self.close_all_groups();
        self.finish_text_edit();
        let Some(me) = self.master_edit.as_ref() else { return };
        let prefix = self.t("st.master");
        let Some(mut m) = crate::stencils::master_from(&self.shapes, 0, &prefix) else {
            self.set_status(self.t("me.empty"));
            return;
        };
        m.id = me.id.clone();
        m.name = if me.name.trim().is_empty() { me.old.name.clone() } else { me.name.trim().chars().take(200).collect() };
        let Some(si) = self.stencils.open.iter().position(|o| o.source == me.source) else {
            self.files.error = Some(self.t("me.stencil_gone"));
            return;
        };
        let Some(me) = self.end_master_edit() else { return };
        if let Some(o) = self.stencils.open.get_mut(si) {
            match o.stencil.masters.iter_mut().find(|x| x.id == m.id) {
                Some(x) => *x = m.clone(),
                None => o.stencil.masters.push(m.clone()),
            }
            o.dirty = true;
        }
        // The copies were made from the drawing's copy of the master, if it has one.
        let old = self.doc_masters.iter().find(|d| d.id == m.id).map(|d| d.shape.clone()).unwrap_or(me.old.shape);
        let n = self.count_master_copies(&m.id);
        if n == 0 {
            if let Some(d) = self.doc_masters.iter_mut().find(|d| d.id == m.id) {
                *d = m;
            }
            self.set_status(self.t("me.saved"));
        } else {
            self.master_ask = Some(MasterAsk { n, old, new: m });
        }
    }

    /// Copies of master `id` on all pages.
    pub(crate) fn count_master_copies(&self, id: &str) -> usize {
        self.pages.iter().enumerate().map(|(i, e)| stencil::count_instances(if i == self.current { &self.shapes } else { &e.shapes }, id)).sum()
    }

    /// Update the copies on all pages (one undo step on each page that has some) and the
    /// drawing's copy of the master.
    pub(crate) fn update_master_copies(&mut self, ask: &MasterAsk) {
        let id = ask.new.id.clone();
        let mut next = self.next_id + 1;
        let mut n = 0;
        for i in 0..self.pages.len() {
            if i == self.current {
                if stencil::count_instances(&self.shapes, &id) > 0 {
                    self.remember();
                    n += stencil::update_instances(&mut self.shapes, &id, &ask.old, &ask.new.shape, &mut next);
                }
            } else if let Some(e) = self.pages.get_mut(i)
                && stencil::count_instances(&e.shapes, &id) > 0
            {
                e.history.push(e.shapes.clone());
                n += stencil::update_instances(&mut e.shapes, &id, &ask.old, &ask.new.shape, &mut next);
            }
        }
        self.next_id = next - 1;
        match self.doc_masters.iter_mut().find(|d| d.id == id) {
            Some(d) => *d = ask.new.clone(),
            None => self.doc_masters.push(ask.new.clone()),
        }
        self.keep_selection_valid();
        self.set_status(self.t("me.updated").replace("{n}", &n.to_string()));
    }

    /// A master of a built-in stencil goes as a copy into own stencil `to` (a new stencil if
    /// `None`) and opens there for editing.
    pub(crate) fn copy_master_to_edit(&mut self, m: &Master, to: Option<usize>) {
        if self.master_edit.is_some() {
            self.set_status(self.t("me.busy"));
            return;
        }
        let to = match to {
            Some(i) if self.stencils.open.get(i).is_some_and(|o| o.source.editable()) => i,
            _ => {
                self.new_stencil();
                self.stencils.open.len() - 1
            }
        };
        let mut c = m.clone();
        c.id = crate::stencils::new_master_id();
        self.insert_master(to, None, crate::stencils::MasterDrop { master: c, from: None });
        let last = self.stencils.open.get(to).map(|o| o.stencil.masters.len()).unwrap_or(0);
        if last > 0 {
            self.start_master_edit(to, last - 1);
        }
    }

    /// The bar above the master page: name, Speichern, Abbrechen.
    pub(crate) fn master_bar(&mut self, ui: &mut Ui) {
        let Some(me) = self.master_edit.as_mut() else { return };
        let lang = self.lang;
        let mut name = me.name.clone();
        let (mut save, mut cancel) = (false, false);
        egui::Panel::top("sp_master_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), "pencil", rect, accent());
                ui.label(RichText::new(tr(lang, "st.edit_master")).strong());
                ui.separator();
                ui.label(tr(lang, "me.name"));
                let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(200.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    r.surrender_focus();
                }
                ui.separator();
                if ui.button(tr(lang, "me.save")).clicked() {
                    save = true;
                }
                if ui.button(tr(lang, "dlg.cancel")).clicked() {
                    cancel = true;
                }
                ui.separator();
                ui.label(RichText::new(tr(lang, "me.hint")).small().weak());
            });
        });
        me.name = name;
        if save {
            self.save_master_edit();
        } else if cancel {
            self.cancel_master_edit();
        }
    }

    /// The question about the copies after saving.
    pub(crate) fn master_ask_window(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.master_ask.clone() else { return };
        let lang = self.lang;
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::new("sp_master_ask")).show(ctx, |ui| {
            ui.set_max_width(380.0);
            ui.strong(tr(lang, "me.ask_title"));
            ui.add_space(4.0);
            ui.label(tr(lang, "me.ask").replace("{n}", &ask.n.to_string()).replace("{m}", &ask.new.name));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "me.update")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr(lang, "me.keep")).clicked() {
                    answer = Some(false);
                }
            });
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                self.master_ask = None;
                self.update_master_copies(&ask);
            }
            Some(false) => {
                self.master_ask = None;
                self.set_status(self.t("me.saved"));
            }
            None => {}
        }
    }

    /// The drawing as it was before the master page opened (for saving and the change check).
    pub(crate) fn drawing_aside(&self) -> Option<(&PageSettings, &[Shape], View)> {
        self.master_edit.as_ref().map(|m| (&m.page, m.shapes.as_slice(), m.view))
    }
}

#[cfg(test)]
mod tests {
    use crate::ShapeApp;
    use crate::stencil;
    use crate::stencils::{Open, Source};

    fn app_with_own_stencil() -> ShapeApp {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        // A read-only stencil first (as the built-in ones were), then an own one.
        let ro = stencil::builtin(false).remove(0);
        a.stencils.open.push(Open { source: Source::Builtin(0), stencil: ro, dirty: false });
        let st = stencil::Stencil { name: "Meine".into(), masters: vec![stencil::builtin(false)[0].masters[0].clone()] };
        a.stencils.open.push(Open { source: Source::New(99), stencil: st, dirty: false });
        a
    }

    #[test]
    fn editing_a_master_keeps_the_drawing_and_updates_copies_on_request() {
        let mut a = app_with_own_stencil();
        let si = a.stencils.open.len() - 1;
        let m = a.stencils.open[si].stencil.masters[0].clone();
        a.place_master(&m, (40.0, 40.0));
        a.place_master(&m, (90.0, 40.0));
        a.shapes[1].style.fill = Some([0, 200, 0]);
        let before = a.drawing();
        a.start_master_edit(si, 0);
        assert!(a.editing_master());
        assert_eq!(a.shapes.len(), 1, "the master alone on its page");
        assert_eq!(a.drawing(), before, "the drawing waits unchanged");
        assert!(a.blocked_by_master_edit("file.open"));
        a.shapes[0].style.fill = Some([200, 0, 0]);
        a.shapes[0].text = "Neu".into();
        if let Some(me) = a.master_edit.as_mut() {
            me.name = "Rot".into();
        }
        a.save_master_edit();
        assert!(!a.editing_master());
        assert_eq!(a.shapes.len(), 2, "the drawing is back");
        let saved = &a.stencils.open[si];
        assert!(saved.dirty);
        assert_eq!((saved.stencil.masters[0].name.as_str(), saved.stencil.masters[0].id.as_str()), ("Rot", m.id.as_str()));
        let ask = a.master_ask.clone();
        assert_eq!(ask.as_ref().map(|q| q.n), Some(2));
        if let Some(q) = ask {
            a.update_master_copies(&q);
        }
        assert_eq!(a.shapes[0].style.fill, Some([200, 0, 0]));
        assert_eq!(a.shapes[1].style.fill, Some([0, 200, 0]), "own colour stays");
        assert_eq!(a.shapes[1].text, "Neu");
        assert_eq!(a.doc_masters.iter().find(|d| d.id == m.id).map(|d| d.name.as_str()), Some("Rot"));
        a.undo();
        assert_eq!(a.shapes[0].text, "", "one undo step");
    }

    #[test]
    fn cancelling_leaves_everything_and_built_in_masters_are_copied_first() {
        let mut a = app_with_own_stencil();
        let si = a.stencils.open.len() - 1;
        a.start_master_edit(si, 0);
        a.shapes.clear();
        a.save_master_edit();
        assert!(a.editing_master(), "an empty master is not saved");
        a.cancel_master_edit();
        assert!(!a.editing_master() && !a.stencils.open[si].dirty);
        a.start_master_edit(0, 0);
        assert!(!a.editing_master(), "built-in stencils stay as they are");
        let b = stencil::builtin(false)[0].masters[2].clone();
        let n = a.stencils.open.len();
        a.copy_master_to_edit(&b, None);
        assert_eq!(a.stencils.open.len(), n + 1, "into a new stencil");
        assert!(a.editing_master());
        let copy = &a.stencils.open[n].stencil.masters[0];
        assert_ne!(copy.id, b.id, "the copy is a master of its own");
        a.cancel_master_edit();
    }
}
