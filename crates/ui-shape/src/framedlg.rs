//! The frame manager (Seite > Rahmen): a library of frame templates kept in the program, edited
//! here and used on one page or all pages of the drawing; and the drawing properties that fill
//! the title block.

use egui::{Color32, DragValue, RichText, Ui};

use crate::frames::{self, DateFmt, FoldKind, FrameTemplate, NoticePos};
use crate::pages::frame_preview;
use crate::{Lang, ShapeApp, tr};

/// State of the open frame window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameMgr {
    /// The frame offered for a page without one (of [`frames::frame_templates`]).
    pub preset: usize,
    /// Whether this opening already went into the undo history.
    pub changed: bool,
}

fn mm(ui: &mut Ui, v: &mut f32, lo: f32, hi: f32) {
    ui.add(DragValue::new(v).range(lo..=hi).speed(0.5).max_decimals(2).suffix(" mm"));
}

/// The settings of one template.
pub(crate) fn template_ui(ui: &mut Ui, lang: Lang, t: &mut FrameTemplate) {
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
        ui.horizontal(|ui| {
            let mut on = t.fold != FoldKind::None;
            if ui.checkbox(&mut on, tx("frame.fold_on")).changed() {
                t.fold = if on { FoldKind::FormB } else { FoldKind::None };
            }
            let shown = if on { t.fold } else { FoldKind::FormB };
            ui.add_enabled_ui(on, |ui| {
                egui::ComboBox::from_id_salt("sp_frame_fold").selected_text(tx(shown.text_id())).show_ui(ui, |ui| {
                    for k in [FoldKind::FormA, FoldKind::FormB] {
                        ui.selectable_value(&mut t.fold, k, tx(k.text_id()));
                    }
                });
            });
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
        ui.label(tx("frame.text"));
        mm(ui, &mut t.text_mm, 1.0, 20.0);
        ui.end_row();
    });
}

impl ShapeApp {
    /// Open page setup (`page`) or the frame window of the active page.
    pub(crate) fn open_setup(&mut self, page: bool) {
        // The page is set up in the Settings window.
        if page {
            self.open_dialog("file.page_setup");
            return;
        }
        self.frame_mgr = Some(FrameMgr::default());
    }

    /// The frame template of the active page (its frame shape), if any.
    pub(crate) fn active_frame(&self) -> Option<&FrameTemplate> {
        self.shapes.iter().find_map(|s| s.frame.as_deref())
    }

    /// Put frame `t` on the active page; a frame there goes.
    pub(crate) fn use_frame(&mut self, t: &FrameTemplate) {
        self.remember();
        self.shapes.retain(|s| s.frame.is_none());
        let mut f = frames::frame_shape(t.clone(), self.page.size_mm());
        f.id = self.new_id();
        self.shapes.insert(0, f);
        frames::fit_layout(&mut self.shapes, self.page.size_mm());
    }

    /// Take the frame off the active page.
    pub(crate) fn clear_frame(&mut self) {
        if self.active_frame().is_none() {
            return;
        }
        self.remember();
        self.shapes.retain(|s| s.frame.is_none());
        frames::fit_layout(&mut self.shapes, self.page.size_mm());
    }

    /// The frame templates kept in the program's settings (from before 1.10; no longer shown,
    /// kept so nothing stored is lost) as JSON.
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

    /// Rahmen bearbeiten: the frame of the active page, or one to put on it.
    pub(crate) fn frame_manager(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.frame_mgr.take() else { return };
        if self.editing_master() {
            return;
        }
        let lang = self.lang;
        let doc_lang = self.doc_lang();
        let mut open = true;
        let size = self.page.size_mm();
        let info = self.page_info();
        let current = self.active_frame().cloned();
        let mut edit = current.clone();
        let presets = frames::frame_templates(doc_lang == Lang::En);
        let (mut insert, mut remove, mut props) = (false, false, false);
        let max_h = (ctx.content_rect().height() - 180.0).max(200.0);
        egui::Window::new(tr(lang, "frame.window")).id(egui::Id::new("sp_frame_window")).open(&mut open).collapsible(false).resizable(true).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("sp_frame_window_scroll").max_height(max_h).show(ui, |ui| match &mut edit {
                Some(t) => {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width(440.0);
                            template_ui(ui, lang, t);
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(270.0);
                            ui.strong(tr(lang, "frame.preview"));
                            frame_preview(ui, t, size, &self.doc, &info, doc_lang);
                        });
                    });
                }
                None => {
                    ui.label(tr(lang, "frame.none_yet"));
                    ui.horizontal(|ui| {
                        let name = presets.get(m.preset).map(|p| p.name.clone()).unwrap_or_default();
                        egui::ComboBox::from_id_salt("sp_frame_preset").selected_text(name).show_ui(ui, |ui| {
                            for (i, p) in presets.iter().enumerate() {
                                ui.selectable_value(&mut m.preset, i, p.name.clone());
                            }
                        });
                        insert = ui.button(tr(lang, "frame.insert")).clicked();
                    });
                    ui.label(RichText::new(tr(lang, "frame.stencil_hint")).small().weak());
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if current.is_some() {
                    remove = ui.button(tr(lang, "frame.remove")).clicked();
                }
                props = ui.button(tr(lang, "file.properties")).clicked();
            });
        });
        if let (Some(t), Some(old)) = (&edit, &current)
            && t != old
        {
            let mut t = t.clone();
            t.sanitize();
            if !m.changed {
                self.remember();
                m.changed = true;
            }
            if let Some(f) = self.shapes.iter_mut().find(|s| s.frame.is_some()) {
                f.frame = Some(Box::new(t));
            }
        }
        if insert && let Some(t) = presets.get(m.preset) {
            self.use_frame(t);
        }
        if remove {
            self.clear_frame();
        }
        if props {
            self.props_dlg = Some(self.doc.clone());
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
        let protected = self.protect;
        let mut upload = false;
        let mut versions = false;
        let classes = self.files.opts.all_classes();
        let mut edit_classes = false;
        let fmt_was = p.date_fmt;
        // The fields scroll when the screen is too low for all of them.
        let room = (ctx.content_rect().height() - 300.0).max(160.0);
        egui::Window::new(tr(lang, "file.properties").trim_end_matches('…')).id(egui::Id::new("sp_props")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            if protected {
                ui.label(RichText::new(format!("🔒 {}", tr(lang, "set.protected_props"))).color(Color32::from_rgb(180, 60, 40)));
                ui.separator();
            }
            egui::ScrollArea::vertical().id_salt("sp_props_scroll").max_height(room).show(ui, |ui| {
            ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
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
                // The dates and the class go with the format and the language of the drawing.
                if p.date_fmt != fmt_was {
                    p.tidy_dates();
                }
                if let Some(c) = crate::docfile::class_in(&classes, &p.classification, p.english) {
                    p.classification = c;
                }
                for (key, label) in frames::PROP_FIELDS {
                    // The days stand beside the names.
                    if key.ends_with("_date") {
                        continue;
                    }
                    ui.label(tr(lang, label));
                    let day = format!("{key}_date");
                    if *key == "classification" {
                        egui::ComboBox::from_id_salt("sp_props_class").width(260.0).selected_text(p.classification.as_str()).show_ui(ui, |ui| {
                            ui.selectable_value(&mut p.classification, String::new(), tr(lang, "class.none"));
                            for c in classes.iter().map(|c| c.text(p.english)).filter(|c| !c.is_empty()) {
                                ui.selectable_value(&mut p.classification, c.to_string(), c);
                            }
                            ui.separator();
                            edit_classes = ui.selectable_label(false, tr(lang, "class.edit")).clicked();
                        })
                        .response
                        .on_hover_text(tr(lang, "class.tip"));
                    } else if matches!(*key, "author" | "checker" | "approved") {
                        ui.horizontal(|ui| {
                            if let Some(v) = p.field_mut(key) {
                                ui.add(egui::TextEdit::singleline(v).desired_width(146.0));
                            }
                            ui.label(tr(lang, "prop.on"));
                            date_edit(ui, lang, &mut p, &day, 82.0);
                        });
                    } else if *key == "date" {
                        date_edit(ui, lang, &mut p, key, 260.0);
                    } else if let Some(v) = p.field_mut(key) {
                        ui.add(egui::TextEdit::singleline(v).desired_width(260.0));
                    }
                    ui.end_row();
                }
            });
            });
            ui.separator();
            ui.vertical(|ui| {
            egui::Grid::new("sp_props_grid2").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "prop.notice"));
                ui.add(egui::TextEdit::multiline(&mut p.notice).desired_width(260.0).desired_rows(3));
                ui.end_row();
                // The logo shown by logo placeholders (in title blocks).
                ui.label(tr(lang, "prop.logo"));
                ui.horizontal(|ui| {
                    if p.logo.is_empty() {
                        ui.label(tr(lang, "logo.none"));
                    } else {
                        let h = 32.0;
                        let w = (h * p.logo_px.0 as f32 / p.logo_px.1.max(1) as f32).clamp(8.0, 160.0);
                        let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                        match crate::pictures::texture(ui.ctx(), &p.logo) {
                            Some(t) => {
                                ui.painter().image(t, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                            }
                            None => {
                                ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Inside);
                            }
                        }
                    }
                    upload = ui.button(tr(lang, "logo.upload")).clicked();
                    if !p.logo.is_empty() && ui.button(tr(lang, "logo.remove")).clicked() {
                        p.logo.clear();
                        p.logo_px = (0, 0);
                    }
                });
                ui.end_row();
            });
            // Properties of one's own.
            ui.separator();
            ui.strong(tr(lang, "prop.own"));
            let mut gone = None;
            egui::Grid::new("sp_props_own").num_columns(3).spacing([6.0, 4.0]).show(ui, |ui| {
                for (i, o) in p.own.iter_mut().enumerate() {
                    ui.add_sized([130.0, 20.0], egui::TextEdit::singleline(&mut o.name).hint_text(tr(lang, "prop.own_name")));
                    ui.add_sized([210.0, 20.0], egui::TextEdit::singleline(&mut o.value).hint_text(tr(lang, "prop.own_value")));
                    if ui.small_button("×").on_hover_text(tr(lang, "prop.own_remove")).clicked() {
                        gone = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = gone {
                p.own.remove(i);
            }
            if ui.button(tr(lang, "prop.own_add")).on_hover_text(tr(lang, "prop.own_tip")).clicked() && p.own.len() < 100 {
                p.own.push(frames::OwnProp::default());
            }
            });
            });
            });
            // The revision list is a part of the versions (1.22.12).
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr(lang, "rev.in_versions"));
                versions = ui.button(tr(lang, "file.versions")).clicked();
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
        if upload {
            self.upload_logo(&mut p);
        }
        if versions {
            self.open_versions();
        }
        if edit_classes {
            self.open_settings(crate::dialogs::Tab::Drawing, Some("classes"));
        }
        if apply {
            for (key, _) in frames::PROP_FIELDS {
                if let Some(v) = p.field_mut(key) {
                    *v = v.chars().take(200).collect();
                }
            }
            // A date just typed, when OK is clicked right away; one not touched stays as it is.
            for key in frames::DATE_FIELDS {
                if p.field(key) != self.doc.field(key) {
                    p.tidy_date(key);
                }
            }
            p.notice = p.notice.chars().take(2000).collect();
            p.tidy_own();
            // What versions fill in may have gone on while the window was open.
            p.revisions.clone_from(&self.doc.revisions);
            p.earlier.clone_from(&self.doc.earlier);
            p.oldest_top = self.doc.oldest_top;
            if p.date_fmt != self.doc.date_fmt {
                p.tidy_dates();
            }
            self.doc = p.clone();
        }
        if open && !close {
            self.props_dlg = Some(p);
        }
    }
}

/// The input for date `key`: the format in grey while it is empty; a date typed in the other format
/// is turned round when the input is left.
fn date_edit(ui: &mut egui::Ui, lang: crate::Lang, p: &mut frames::DocProps, key: &str, width: f32) {
    let hint = tr(lang, p.date_fmt.text_id());
    let Some(v) = p.field_mut(key) else { return };
    let r = ui.add(egui::TextEdit::singleline(v).desired_width(width).hint_text(hint)).on_hover_text(tr(lang, "date.tip"));
    if r.lost_focus() {
        p.tidy_date(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_frame_per_page() {
        let mut a = ShapeApp::new("x", Lang::De);
        let [iso, print] = frames::frame_templates(false);
        a.use_frame(&iso);
        assert_eq!(a.active_frame().map(|f| f.name.clone()), Some(iso.name.clone()));
        a.use_frame(&print);
        assert_eq!(a.shapes.len(), 1, "a second frame replaces the first");
        assert_eq!(a.active_frame().map(|f| f.name.clone()), Some(print.name.clone()));
        a.clear_frame();
        assert!(a.active_frame().is_none());
        a.undo();
        assert!(a.active_frame().is_some());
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
    }

    #[test]
    fn classes_in_the_language_of_the_drawing() {
        use crate::docfile::{Class, SaveOpts, class_in};
        // Lists of 1.22.11 and 1.22.12 had one text for each class.
        let o: SaveOpts = serde_json::from_str(r#"{"classes":["Intern","Nur Projekt"]}"#).unwrap();
        let c = o.all_classes();
        assert_eq!(c, vec![Class { de: "Intern".into(), en: "Internal".into() }, Class { de: "Nur Projekt".into(), en: String::new() }]);
        let back: SaveOpts = serde_json::from_str(&serde_json::to_string(&o).unwrap()).unwrap();
        assert_eq!(back.all_classes(), c);
        assert_eq!(class_in(&c, "Intern", true).as_deref(), Some("Internal"));
        assert_eq!(class_in(&c, "Internal", false).as_deref(), Some("Intern"));
        assert_eq!(class_in(&c, "Internal", true), None);
        assert_eq!(class_in(&c, "Nur Projekt", true), None);
        assert_eq!(class_in(&c, "Eigene", true), None);
        assert_eq!(c[1].text(true), "Nur Projekt");
    }
}
