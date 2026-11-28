//! The frame manager (Seite > Rahmen): a library of frame templates kept in the program, edited
//! here and used on one page or all pages of the drawing; and the drawing properties that fill
//! the title block.

use egui::{DragValue, RichText, Ui};

use crate::frames::{self, DateFmt, DocProps, FoldKind, FrameTemplate, NoticePos, TitleKind};
use crate::pages::frame_preview;
use crate::{Lang, ShapeApp, tr};

/// State of the open frame manager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameMgr {
    /// Selected template in the library.
    pub sel: usize,
    /// Which part to mark briefly when opened: the page part (true) or the frames; and until when.
    pub mark_page: bool,
    pub mark_until: Option<u64>,
}

/// A button in the frame manager, acted on after drawing.
#[derive(Clone, Debug, PartialEq)]
enum MgrAct {
    New,
    Duplicate,
    Delete,
    UseHere,
    UseAll,
    NoneHere,
    Props,
    SaveDefault,
    LoadDefault,
}

fn mm(ui: &mut Ui, v: &mut f32, lo: f32, hi: f32) {
    ui.add(DragValue::new(v).range(lo..=hi).speed(0.5).max_decimals(2).suffix(" mm"));
}

/// The settings of one template.
fn template_ui(ui: &mut Ui, lang: Lang, t: &mut FrameTemplate) {
    let tx = |id: &str| tr(lang, id).to_string();
    egui::Grid::new("sp_frame_tpl").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tx("frame.name"));
        ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(200.0));
        ui.end_row();
        ui.label(tx("frame.margin"));
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(tx("frame.left"));
                mm(ui, &mut t.margin[0], 0.0, 200.0);
                ui.label(tx("frame.top"));
                mm(ui, &mut t.margin[1], 0.0, 200.0);
            });
            ui.horizontal(|ui| {
                ui.label(tx("frame.right"));
                mm(ui, &mut t.margin[2], 0.0, 200.0);
                ui.label(tx("frame.bottom"));
                mm(ui, &mut t.margin[3], 0.0, 200.0);
            });
        });
        ui.end_row();
        ui.label(tx("frame.band"));
        ui.horizontal(|ui| {
            mm(ui, &mut t.band_mm, 0.0, 50.0);
            ui.label(RichText::new(tx("frame.band_hint")).small().weak());
        });
        ui.end_row();
        ui.label(tx("frame.line"));
        mm(ui, &mut t.line_mm, 0.05, 5.0);
        ui.end_row();
        ui.label(tx("frame.zones"));
        ui.vertical(|ui| {
            ui.checkbox(&mut t.zones, tx("frame.zones_on"));
            ui.add_enabled_ui(t.zones, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tx("frame.zone_size"));
                    mm(ui, &mut t.zone_mm, 10.0, 500.0);
                });
            });
            ui.label(RichText::new(tx("frame.zones_hint")).small().weak());
        });
        ui.end_row();
        ui.label(tx("frame.marks"));
        ui.checkbox(&mut t.center_marks, tx("frame.marks_on"));
        ui.end_row();
        ui.label(tx("frame.fold"));
        egui::ComboBox::from_id_salt("sp_frame_fold").selected_text(tx(t.fold.text_id())).show_ui(ui, |ui| {
            for k in FoldKind::ALL {
                ui.selectable_value(&mut t.fold, k, tx(k.text_id()));
            }
        });
        ui.end_row();
        let simple = !t.zones;
        ui.label(tx("frame.header"));
        ui.add_enabled(simple, egui::TextEdit::singleline(&mut t.header).desired_width(240.0));
        ui.end_row();
        ui.label(tx("frame.footer"));
        ui.add_enabled(simple, egui::TextEdit::singleline(&mut t.footer).desired_width(240.0));
        ui.end_row();
        ui.label("");
        ui.label(RichText::new(tx(if simple { "frame.fields_hint" } else { "frame.header_off" })).small().weak());
        ui.end_row();
        ui.label(tx("frame.notice"));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("sp_frame_notice").selected_text(tx(t.notice.text_id())).show_ui(ui, |ui| {
                for k in NoticePos::ALL {
                    ui.selectable_value(&mut t.notice, k, tx(k.text_id()));
                }
            });
            ui.label(tx("frame.notice_size"));
            mm(ui, &mut t.notice_mm, 0.8, 10.0);
        });
        ui.end_row();
        ui.label(tx("frame.title_block"));
        egui::ComboBox::from_id_salt("sp_frame_title").selected_text(tx(t.title.text_id())).show_ui(ui, |ui| {
            for k in TitleKind::ALL {
                ui.selectable_value(&mut t.title, k, tx(k.text_id()));
            }
        });
        ui.end_row();
        ui.label(tx("frame.title_size"));
        ui.add_enabled_ui(t.title != TitleKind::None, |ui| {
            ui.horizontal(|ui| {
                ui.label(tx("frame.width"));
                mm(ui, &mut t.title_w, 40.0, 1000.0);
                ui.label(tx("frame.row"));
                mm(ui, &mut t.row_mm, 4.0, 50.0);
            });
        });
        ui.end_row();
        ui.label(tx("frame.text"));
        mm(ui, &mut t.text_mm, 1.0, 20.0);
        ui.end_row();
    });
}

impl ShapeApp {
    /// Open page setup (page format and frames) on the frame of the active page; the page part
    /// (`page`) or the frame templates are marked for a moment.
    pub(crate) fn open_setup(&mut self, page: bool) {
        let active = self.pages.get(self.current).and_then(|p| p.frame.clone());
        let sel = active.and_then(|n| self.library.iter().position(|t| t.name == n)).unwrap_or(0);
        self.frame_mgr = Some(FrameMgr { sel, mark_page: page, mark_until: None });
    }

    /// Use template `t` on the active page (or all pages): its copy goes into the drawing.
    pub(crate) fn use_frame(&mut self, t: &FrameTemplate, all: bool) {
        match self.frames.iter_mut().find(|f| f.name == t.name) {
            Some(f) => *f = t.clone(),
            None => self.frames.push(t.clone()),
        }
        if all {
            for p in &mut self.pages {
                p.frame = Some(t.name.clone());
            }
        } else if let Some(p) = self.pages.get_mut(self.current) {
            p.frame = Some(t.name.clone());
        }
    }

    /// No frame on the active page (or on all pages).
    pub(crate) fn clear_frame(&mut self, all: bool) {
        if all {
            for p in &mut self.pages {
                p.frame = None;
            }
        } else if let Some(p) = self.pages.get_mut(self.current) {
            p.frame = None;
        }
    }

    /// A template name not used in the library yet.
    fn unique_frame_name(&self, base: &str) -> String {
        if !self.library.iter().any(|t| t.name == base) {
            return base.to_string();
        }
        (2..).map(|n| format!("{base} ({n})")).find(|n| !self.library.iter().any(|t| &t.name == n)).unwrap_or_else(|| base.to_string())
    }

    /// A library template changed: keep names unique, follow a rename in the drawing, and update
    /// the drawing's copy so pages using it show the change.
    fn library_changed(&mut self, sel: usize, old_name: &str) {
        let Some(mut t) = self.library.get(sel).cloned() else { return };
        t.sanitize();
        let taken = self.library.iter().enumerate().any(|(i, x)| i != sel && x.name == t.name);
        if t.name.trim().is_empty() || taken {
            t.name = old_name.to_string();
        }
        if let Some(x) = self.library.get_mut(sel) {
            *x = t.clone();
        }
        if t.name != old_name {
            for f in &mut self.frames {
                if f.name == old_name {
                    f.name = t.name.clone();
                }
            }
            for p in &mut self.pages {
                if p.frame.as_deref() == Some(old_name) {
                    p.frame = Some(t.name.clone());
                }
            }
        }
        if let Some(f) = self.frames.iter_mut().find(|f| f.name == t.name) {
            *f = t;
        }
    }

    /// The library as JSON for the program's settings.
    pub fn library_json(&self) -> String {
        serde_json::to_string(&self.library).unwrap_or_default()
    }

    /// The library from stored JSON; unreadable text keeps the presets.
    pub fn apply_library(&mut self, json: &str) {
        if let Ok(mut lib) = serde_json::from_str::<Vec<FrameTemplate>>(json) {
            for t in &mut lib {
                t.sanitize();
            }
            lib.truncate(200);
            self.library = lib;
        }
    }

    /// The frame manager window.
    pub(crate) fn frame_manager(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.frame_mgr.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let mut acts: Vec<MgrAct> = Vec::new();
        let mut changed: Option<(usize, String)> = None;
        if m.sel >= self.library.len() {
            m.sel = self.library.len().saturating_sub(1);
        }
        let size = self.page.size_mm();
        let info = self.page_info();
        let active = self.pages.get(self.current).and_then(|p| p.frame.clone());
        // Time in tenths of a second, for the brief mark.
        let now = (ctx.input(|i| i.time) * 10.0) as u64;
        let until = *m.mark_until.get_or_insert(now + 15);
        let marking = now < until;
        if marking {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let mark = |on: bool| {
            let stroke = if on && marking { egui::Stroke::new(2.0, crate::widgets::accent()) } else { egui::Stroke::new(1.0, egui::Color32::from_gray(215)) };
            egui::Frame::group(&ctx.global_style()).stroke(stroke)
        };
        let mut page_edit = self.page.clone();
        egui::Window::new(tr(lang, "setup.title"))
            .id(egui::Id::new("sp_frame_mgr"))
            .open(&mut open)
            .resizable(true)
            .default_size([880.0, 560.0])
            .min_size([480.0, 280.0])
            .show(ctx, |ui| {
            // The content scrolls, so the window can be made smaller than it; the buttons stay below.
            let list_h = (ui.available_height() - 64.0).max(120.0);
            egui::ScrollArea::both().id_salt("sp_frame_mgr_scroll").auto_shrink([false, false]).max_height(list_h).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    mark(m.mark_page).show(ui, |ui| {
                        ui.strong(tr(lang, "setup.page"));
                        crate::dialogs::page_setup_ui(ui, lang, &mut page_edit);
                        ui.horizontal(|ui| {
                            if ui.button(tr(lang, "dlg.save_default")).on_hover_text(tr(lang, "dlg.save_default_hint")).clicked() {
                                acts.push(MgrAct::SaveDefault);
                            }
                            if ui.button(tr(lang, "dlg.load_default")).clicked() {
                                acts.push(MgrAct::LoadDefault);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    mark(!m.mark_page).show(ui, |ui| {
                    ui.strong(tr(lang, "frame.library"));
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for (i, t) in self.library.iter().enumerate() {
                            let text = if active.as_deref() == Some(t.name.as_str()) {
                                RichText::new(format!("{} ({})", t.name, tr(lang, "frame.active"))).strong()
                            } else {
                                RichText::new(t.name.as_str())
                            };
                            if ui.selectable_label(m.sel == i, text).clicked() {
                                m.sel = i;
                            }
                        }
                        if self.library.is_empty() {
                            ui.label(RichText::new(tr(lang, "frame.empty")).small().weak());
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "frame.new")).clicked() {
                            acts.push(MgrAct::New);
                        }
                        if ui.add_enabled(!self.library.is_empty(), egui::Button::new(tr(lang, "frame.duplicate"))).clicked() {
                            acts.push(MgrAct::Duplicate);
                        }
                        if ui.add_enabled(!self.library.is_empty(), egui::Button::new(tr(lang, "frame.delete"))).clicked() {
                            acts.push(MgrAct::Delete);
                        }
                    });
                    ui.label(RichText::new(tr(lang, "frame.library_hint")).small().weak());
                    });
                });
                ui.separator();
                if let Some(t) = self.library.get_mut(m.sel) {
                    let before = t.clone();
                    ui.vertical(|ui| {
                        ui.set_max_width(440.0);
                        template_ui(ui, lang, t);
                    });
                    if *t != before {
                        changed = Some((m.sel, before.name));
                    }
                    ui.separator();
                    let t = t.clone();
                    ui.vertical(|ui| {
                        ui.set_width(270.0);
                        ui.strong(tr(lang, "frame.preview"));
                        frame_preview(ui, &t, size, &self.doc, &info, self.doc_lang());
                    });
                }
            });
            });
            ui.separator();
            ui.horizontal(|ui| {
                let has = !self.library.is_empty();
                if ui.add_enabled(has, egui::Button::new(tr(lang, "frame.use_here"))).clicked() {
                    acts.push(MgrAct::UseHere);
                }
                if ui.add_enabled(has, egui::Button::new(tr(lang, "frame.use_all"))).clicked() {
                    acts.push(MgrAct::UseAll);
                }
                if ui.button(tr(lang, "frame.none_here")).clicked() {
                    acts.push(MgrAct::NoneHere);
                }
                ui.separator();
                if ui.button(tr(lang, "file.properties")).clicked() {
                    acts.push(MgrAct::Props);
                }
            });
            let now = active.clone().unwrap_or_else(|| tr(lang, "frame.no_frame").to_string());
            ui.label(RichText::new(format!("{} {}: {now}", tr(lang, "frame.this_page"), info.page)).small().weak());
        });
        // Page settings take effect at once (guides and lines stay as they are).
        if page_edit != self.page {
            page_edit.guides = self.page.guides.clone();
            page_edit.crosses = self.page.crosses.clone();
            page_edit.clines = self.page.clines.clone();
            page_edit.sanitize();
            self.page = page_edit;
        }
        if let Some((sel, old)) = changed {
            self.library_changed(sel, &old);
        }
        for a in acts {
            match a {
                MgrAct::New => {
                    let name = self.unique_frame_name(tr(lang, "frame.default_name"));
                    self.library.push(FrameTemplate { name, ..FrameTemplate::default() });
                    m.sel = self.library.len() - 1;
                }
                MgrAct::Duplicate => {
                    if let Some(t) = self.library.get(m.sel).cloned() {
                        let name = self.unique_frame_name(&format!("{} {}", t.name, tr(lang, "frame.copy")));
                        self.library.push(FrameTemplate { name, ..t });
                        m.sel = self.library.len() - 1;
                    }
                }
                MgrAct::Delete => {
                    if m.sel < self.library.len() {
                        self.library.remove(m.sel);
                        m.sel = m.sel.saturating_sub(1);
                    }
                }
                MgrAct::UseHere | MgrAct::UseAll => {
                    if let Some(t) = self.library.get(m.sel).cloned() {
                        self.use_frame(&t, a == MgrAct::UseAll);
                    }
                }
                MgrAct::NoneHere => self.clear_frame(false),
                MgrAct::Props => self.props_dlg = Some(self.doc.clone()),
                MgrAct::SaveDefault => {
                    let mut d = self.page.clone();
                    d.guides.clear();
                    d.crosses.clear();
                    d.clines.clear();
                    self.default_page = d;
                    self.set_status(tr(lang, "dlg.default_saved"));
                }
                MgrAct::LoadDefault => {
                    let mut d = self.default_page.clone();
                    d.guides = self.page.guides.clone();
                    d.crosses = self.page.crosses.clone();
                    d.clines = self.page.clines.clone();
                    self.page = d;
                }
            }
        }
        if open {
            self.frame_mgr = Some(m);
        }
    }

    /// The drawing properties window: the values for title block, header and footer.
    pub(crate) fn props_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.props_dlg.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let mut apply = false;
        let mut close = false;
        egui::Window::new(tr(lang, "file.properties").trim_end_matches('…')).id(egui::Id::new("sp_props")).open(&mut open).resizable(false).show(ctx, |ui| {
            egui::Grid::new("sp_props_grid").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "prop.lang"));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut p.english, false, tr(lang, "lang.de"));
                    ui.radio_value(&mut p.english, true, tr(lang, "lang.en"));
                });
                ui.end_row();
                ui.label(tr(lang, "prop.date_fmt"));
                ui.horizontal(|ui| {
                    for f in [DateFmt::De, DateFmt::Iso] {
                        ui.radio_value(&mut p.date_fmt, f, tr(lang, f.text_id()));
                    }
                });
                ui.end_row();
                for (key, label) in frames::PROP_FIELDS {
                    ui.label(tr(lang, label));
                    if let Some(v) = p.field_mut(key) {
                        ui.add(egui::TextEdit::singleline(v).desired_width(260.0));
                    }
                    ui.end_row();
                }
                ui.label(tr(lang, "prop.notice"));
                ui.add(egui::TextEdit::multiline(&mut p.notice).desired_width(260.0).desired_rows(3));
                ui.end_row();
            });
            ui.label(RichText::new(tr(lang, "prop.hint")).small().weak());
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "dlg.ok")).clicked() {
                    apply = true;
                    close = true;
                }
                if ui.button(tr(lang, "dlg.apply")).clicked() {
                    apply = true;
                }
                if ui.button(tr(lang, "dlg.cancel")).clicked() {
                    close = true;
                }
            });
        });
        if apply {
            for (key, _) in frames::PROP_FIELDS {
                if let Some(v) = p.field_mut(key) {
                    v.truncate(200);
                }
            }
            p.notice.truncate(2000);
            self.doc = p.clone();
        }
        if open && !close {
            self.props_dlg = Some(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_follows_into_the_drawing() {
        let mut a = ShapeApp::new("x", Lang::De);
        let t = a.library[0].clone();
        a.use_frame(&t, true);
        let old = t.name.clone();
        a.library[0].name = "Projekt A3".into();
        a.library[0].line_mm = 1.0;
        a.library_changed(0, &old);
        assert_eq!(a.pages[0].frame.as_deref(), Some("Projekt A3"));
        assert_eq!(a.active_frame().map(|f| f.line_mm), Some(1.0));
        // A name that is taken is refused.
        let other = a.library[1].name.clone();
        a.library[0].name = other;
        a.library_changed(0, "Projekt A3");
        assert_eq!(a.library[0].name, "Projekt A3");
    }

    #[test]
    fn library_round_trip() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.library.push(FrameTemplate { name: "Eigen".into(), ..FrameTemplate::default() });
        let json = a.library_json();
        let mut b = ShapeApp::new("x", Lang::De);
        b.apply_library(&json);
        assert_eq!(b.library, a.library);
        b.apply_library("kaputt");
        assert_eq!(b.library, a.library);
        assert_eq!(b.unique_frame_name("Eigen"), "Eigen (2)");
    }
}
