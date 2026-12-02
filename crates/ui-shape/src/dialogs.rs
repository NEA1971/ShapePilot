//! Dialogs: Page Setup, Ruler & Grid, Options. Each edits a copy and applies it with OK or Apply.

use egui::{Color32, DragValue, RichText, Ui};

use crate::canvas::Wheel;
use crate::page::{self, CLine, Density, GridStyle, GuideCross, PageSettings, PaperFormat, Unit};
use crate::{Lang, ShapeApp, tr};

/// The open dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    RulerGrid(PageSettings),
    /// Mouse wheel, drawing language (English?) and date format for new drawings.
    Options(Wheel, bool, crate::frames::DateFmt, bool, crate::docfile::SaveOpts),
    /// Snap & Glue: switches the toggles directly.
    SnapGlue,
    /// A construction line (index, edited copy).
    CLine(usize, CLine),
    /// A guide cross (index, edited copy).
    Cross(usize, GuideCross),
}

/// What the guide cross dialog asked for besides OK/Apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CrossAct {
    split: bool,
    delete: bool,
}

fn cross_ui(ui: &mut Ui, lang: Lang, page: &PageSettings, c: &mut GuideCross) -> CrossAct {
    let t = |id: &str| tr(lang, id).to_string();
    let unit = page.unit;
    let mut act = CrossAct::default();
    ui.horizontal(|ui| {
        let mut x = page.show_coord(c.x, false);
        let mut y = page.show_coord(c.y, true);
        ui.label("X");
        if ui.add(DragValue::new(&mut x).speed(0.1).max_decimals(4).suffix(format!(" {}", unit.symbol()))).changed() && x.is_finite() {
            c.x = page.from_shown(x, false);
        }
        ui.label("Y");
        if ui.add(DragValue::new(&mut y).speed(0.1).max_decimals(4).suffix(format!(" {}", unit.symbol()))).changed() && y.is_finite() {
            c.y = page.from_shown(y, true);
        }
    });
    ui.horizontal(|ui| {
        if ui.button(t("cross.split")).clicked() {
            act.split = true;
        }
        if ui.button(t("cross.delete")).clicked() {
            act.delete = true;
        }
    });
    act
}

/// What the buttons at the bottom of a dialog asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Buttons {
    apply: bool,
    close: bool,
    default: bool,
    reset: bool,
}

fn buttons(ui: &mut Ui, lang: Lang, with_default: bool) -> Buttons {
    let mut b = Buttons::default();
    ui.add_space(6.0);
    ui.separator();
    if with_default {
        ui.horizontal(|ui| {
            if ui.button(tr(lang, "dlg.save_default")).on_hover_text(tr(lang, "dlg.save_default_hint")).clicked() {
                b.default = true;
            }
            if ui.button(tr(lang, "dlg.load_default")).clicked() {
                b.reset = true;
            }
        });
    }
    ui.horizontal(|ui| {
        if ui.button(tr(lang, "dlg.ok")).clicked() {
            b.apply = true;
            b.close = true;
        }
        if ui.button(tr(lang, "dlg.apply")).clicked() {
            b.apply = true;
        }
        if ui.button(tr(lang, "dlg.cancel")).clicked() {
            b.close = true;
        }
    });
    b
}

/// A length stored in drawing mm, edited in the display unit.
fn unit_value(ui: &mut Ui, mm: &mut f32, unit: Unit, min_mm: f32) {
    let mut v = *mm / unit.mm();
    let r = ui.add(DragValue::new(&mut v).speed(0.1).max_decimals(4).suffix(format!(" {}", unit.symbol())));
    if r.changed() && v.is_finite() {
        *mm = (v * unit.mm()).max(min_mm);
    }
}

fn density_combo(ui: &mut Ui, lang: Lang, salt: &str, d: &mut Density) {
    let name = |d: Density| match d {
        Density::Fine => tr(lang, "dlg.fine"),
        Density::Normal => tr(lang, "dlg.normal"),
        Density::Coarse => tr(lang, "dlg.coarse"),
    };
    egui::ComboBox::from_id_salt(("sp_density", salt)).selected_text(name(*d)).show_ui(ui, |ui| {
        for x in Density::ALL {
            ui.selectable_value(d, x, name(x));
        }
    });
}

fn unit_name(lang: Lang, u: Unit) -> String {
    format!("{} ({})", tr(lang, &format!("unit.{}", u.symbol())), u.symbol())
}

fn format_name(lang: Lang, f: PaperFormat) -> String {
    match f.portrait_mm() {
        Some((w, h)) => format!("{} ({} × {} mm)", f.name(), page::trim_num(w), page::trim_num(h)),
        None => tr(lang, f.name()).to_string(),
    }
}

/// The page setup controls (also used by the tests through [`ShapeApp`]).
pub(crate) fn page_setup_ui(ui: &mut Ui, lang: Lang, p: &mut PageSettings) {
    let t = |id: &str| tr(lang, id).to_string();
    egui::Grid::new("sp_page_setup").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(t("dlg.format"));
        egui::ComboBox::from_id_salt("sp_format").width(220.0).selected_text(format_name(lang, p.format)).show_ui(ui, |ui| {
            for f in PaperFormat::ALL {
                ui.selectable_value(&mut p.format, f, format_name(lang, f));
            }
        });
        ui.end_row();
        if p.format == PaperFormat::Custom {
            ui.label(t("dlg.size"));
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut p.custom_mm.0).range(10.0..=100_000.0).speed(1.0).suffix(" mm"));
                ui.label("×");
                ui.add(DragValue::new(&mut p.custom_mm.1).range(10.0..=100_000.0).speed(1.0).suffix(" mm"));
            });
            ui.end_row();
        }
        ui.label(t("dlg.orientation"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut p.landscape, false, t("dlg.portrait"));
            ui.radio_value(&mut p.landscape, true, t("dlg.landscape"));
        });
        ui.end_row();
        ui.label("");
        let (w, h) = p.size_mm();
        ui.label(RichText::new(format!("{} {} × {} mm", t("dlg.page_is"), page::trim_num(w), page::trim_num(h))).weak());
        ui.end_row();

        ui.label(t("dlg.scale"));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("sp_scale").selected_text(p.scale_text()).show_ui(ui, |ui| {
                for s in page::SCALES {
                    let text = format!("{}:{}", page::trim_num(s.0), page::trim_num(s.1));
                    if ui.selectable_label(p.scale == *s, text).clicked() {
                        p.scale = *s;
                    }
                }
            });
            ui.label(t("dlg.free"));
            ui.add(DragValue::new(&mut p.scale.0).range(0.001..=1_000_000.0).speed(0.1).max_decimals(3));
            ui.label(":");
            ui.add(DragValue::new(&mut p.scale.1).range(0.001..=1_000_000.0).speed(1.0).max_decimals(3));
        });
        ui.end_row();
        ui.label("");
        ui.label(RichText::new(t("dlg.scale_hint")).weak().small());
        ui.end_row();

        ui.label(t("dlg.units"));
        egui::ComboBox::from_id_salt("sp_units").selected_text(unit_name(lang, p.unit)).show_ui(ui, |ui| {
            for u in Unit::ALL {
                ui.selectable_value(&mut p.unit, u, unit_name(lang, u));
            }
        });
        ui.end_row();
    });
}

/// Returns whether "delete all" was pressed for guides and for construction lines.
fn ruler_grid_ui(ui: &mut Ui, lang: Lang, p: &mut PageSettings, guides: usize, clines: usize) -> (bool, bool) {
    let mut clear = (false, false);
    let t = |id: &str| tr(lang, id).to_string();
    let unit = p.unit;
    ui.strong(t("dlg.grid"));
    egui::Grid::new("sp_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        let g = &mut p.grid;
        ui.label(t("dlg.spacing"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut g.variable, true, t("dlg.variable"));
            ui.radio_value(&mut g.variable, false, t("dlg.fixed"));
        });
        ui.end_row();
        if g.variable {
            ui.label(t("dlg.density"));
            density_combo(ui, lang, "grid", &mut g.density);
            ui.end_row();
        } else {
            ui.label(t("dlg.fixed_spacing"));
            ui.horizontal(|ui| {
                ui.label("H");
                unit_value(ui, &mut g.fixed_mm.0, unit, 0.01);
                ui.label("V");
                unit_value(ui, &mut g.fixed_mm.1, unit, 0.01);
            });
            ui.end_row();
        }
        ui.label(t("dlg.snap_grid"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut g.snap_fixed, false, t("dlg.snap_shown"));
            ui.radio_value(&mut g.snap_fixed, true, t("dlg.snap_fixed"));
            if g.snap_fixed {
                ui.add(egui::DragValue::new(&mut g.snap_mm).range(0.0..=100_000.0).speed(0.1).max_decimals(3).suffix(" mm"));
                ui.label(RichText::new(t("dlg.snap_off_hint")).small().weak());
            }
        });
        ui.end_row();
        ui.label(t("dlg.style"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut g.style, GridStyle::Lines, t("dlg.lines"));
            ui.radio_value(&mut g.style, GridStyle::Dots, t("dlg.dots"));
        });
        ui.end_row();
        ui.label(t("dlg.line_width"));
        ui.add(egui::Slider::new(&mut g.width, 0.5..=4.0).step_by(0.25).suffix(" pt"));
        ui.end_row();
        ui.label(t("dlg.color"));
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba_unmultiplied(&mut g.color);
            ui.label(t("dlg.opacity"));
            ui.add(egui::Slider::new(&mut g.color[3], 0..=255));
        });
        ui.end_row();
        ui.label(t("dlg.major_every"));
        ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut g.major_every).range(0..=100));
            ui.label(RichText::new(t("dlg.major_none")).weak().small());
        });
        ui.end_row();
        ui.label(t("dlg.major_color"));
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba_unmultiplied(&mut g.major_color);
            ui.label(t("dlg.opacity"));
            ui.add(egui::Slider::new(&mut g.major_color[3], 0..=255));
        });
        ui.end_row();
        ui.label(t("dlg.grid_origin"));
        ui.horizontal(|ui| {
            ui.label("X");
            unit_value(ui, &mut g.origin_mm.0, unit, -1e9);
            ui.label("Y");
            unit_value(ui, &mut g.origin_mm.1, unit, -1e9);
        });
        ui.end_row();
    });
    ui.add_space(8.0);
    ui.strong(t("dlg.rulers"));
    egui::Grid::new("sp_rulers").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(t("dlg.subdivision"));
        density_combo(ui, lang, "ruler", &mut p.ruler.density);
        ui.end_row();
        ui.label(t("dlg.zero"));
        ui.horizontal(|ui| {
            ui.label("X");
            unit_value(ui, &mut p.ruler.zero_mm.0, unit, -1e9);
            ui.label("Y");
            unit_value(ui, &mut p.ruler.zero_mm.1, unit, -1e9);
        });
        ui.end_row();
        ui.label("");
        ui.label(RichText::new(t("dlg.zero_hint")).weak().small());
        ui.end_row();
    });
    ui.add_space(8.0);
    ui.strong(t("dlg.guides"));
    ui.horizontal(|ui| {
        ui.label(format!("{}: {}", t("dlg.guide_count"), guides));
        if ui.add_enabled(guides > 0, egui::Button::new(t("dlg.guides_clear"))).clicked() {
            clear.0 = true;
        }
    });
    ui.label(RichText::new(t("dlg.guides_hint")).weak().small());
    ui.add_space(8.0);
    ui.strong(t("dlg.clines"));
    ui.horizontal(|ui| {
        ui.label(t("dlg.color"));
        ui.color_edit_button_srgba_unmultiplied(&mut p.cline_color);
        ui.label(t("dlg.opacity"));
        ui.add(egui::Slider::new(&mut p.cline_color[3], 0..=255));
    });
    ui.horizontal(|ui| {
        ui.label(format!("{}: {}", t("dlg.guide_count"), clines));
        if ui.add_enabled(clines > 0, egui::Button::new(t("dlg.guides_clear"))).clicked() {
            clear.1 = true;
        }
    });
    ui.label(RichText::new(t("dlg.clines_hint")).weak().small());
    clear
}

fn cline_ui(ui: &mut Ui, lang: Lang, page: &PageSettings, l: &mut CLine) -> bool {
    let t = |id: &str| tr(lang, id).to_string();
    let unit = page.unit;
    let mut delete = false;
    egui::Grid::new("sp_cline").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(t("cl.through"));
        ui.horizontal(|ui| {
            let mut x = page.show_coord(l.point.0, false);
            let mut y = page.show_coord(l.point.1, true);
            ui.label("X");
            if ui.add(DragValue::new(&mut x).speed(0.1).max_decimals(4).suffix(format!(" {}", unit.symbol()))).changed() && x.is_finite() {
                l.point.0 = page.from_shown(x, false);
            }
            ui.label("Y");
            if ui.add(DragValue::new(&mut y).speed(0.1).max_decimals(4).suffix(format!(" {}", unit.symbol()))).changed() && y.is_finite() {
                l.point.1 = page.from_shown(y, true);
            }
        });
        ui.end_row();
        ui.label(t("cl.angle_label"));
        let mut a = l.angle;
        if ui.add(DragValue::new(&mut a).speed(0.5).max_decimals(4).suffix(" °")).changed() {
            l.angle = page::norm_angle(a);
        }
        ui.end_row();
    });
    ui.label(RichText::new(t("cl.angle_hint")).weak().small());
    if ui.button(t("cl.delete")).clicked() {
        delete = true;
    }
    delete
}

impl ShapeApp {
    /// Snap & Glue: the switches for snapping, gluing and extension lines, and the strength.
    fn snap_glue_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut flip: Option<&'static str> = None;
        let col = |ui: &mut Ui, ids: &[&'static str], flip: &mut Option<&'static str>, toggles: &std::collections::BTreeSet<String>| {
            for id in ids {
                let mut on = toggles.contains(*id);
                if ui.checkbox(&mut on, tr(lang, id)).changed() {
                    *flip = Some(*id);
                }
            }
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.strong(tr(lang, "sg.snap"));
                col(ui, &["snap.enabled"], &mut flip, &self.toggles);
                ui.separator();
                col(
                    ui,
                    &[
                        "snap.to_vertices",
                        "snap.to_geometry",
                        "snap.to_intersections",
                        "snap.to_guides",
                        "snap.to_clines",
                        "snap.to_grid",
                        "snap.to_ruler",
                        "snap.to_alignment_box",
                        "snap.to_handles",
                        "snap.to_connection_points",
                        "snap.to_extensions",
                    ],
                    &mut flip,
                    &self.toggles,
                );
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.strong(tr(lang, "sg.glue"));
                col(ui, &["glue.enabled"], &mut flip, &self.toggles);
                ui.separator();
                col(ui, &["glue.to_geometry", "glue.to_guides", "glue.to_handles", "glue.to_vertices", "glue.to_connection_points"], &mut flip, &self.toggles);
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.strong(tr(lang, "sg.ext"));
                col(
                    ui,
                    &["ext.endpoint", "ext.midpoint", "ext.linear", "ext.tangent", "ext.alignment_box", "ext.center_axes", "ext.horz_endpoint", "ext.vert_endpoint", "ext.ellipse_center", "ext.isometric"],
                    &mut flip,
                    &self.toggles,
                );
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr(lang, "sg.strength"));
            ui.add(egui::Slider::new(&mut self.snap_px, 2.0..=50.0).suffix(" px"));
        });
        ui.label(RichText::new(tr(lang, "sg.hint")).small().weak());
        if let Some(id) = flip {
            self.run(id);
        }
    }

    /// Open the dialog that belongs to command `id`.
    pub(crate) fn open_dialog(&mut self, id: &str) {
        self.dialog = Some(match id {
            "tools.options" => Dialog::Options(self.wheel, self.default_english, self.default_date, self.keep_tool, self.files.opts.clone()),
            _ => Dialog::RulerGrid(self.page.clone()),
        });
    }

    /// Open the properties of construction line `i`.
    pub(crate) fn open_cline_dialog(&mut self, i: usize) {
        if let Some(l) = self.page.clines.get(i) {
            self.dialog = Some(Dialog::CLine(i, *l));
        }
    }

    /// Open the position of guide cross `i`.
    pub(crate) fn open_cross_dialog(&mut self, i: usize) {
        if let Some(c) = self.page.crosses.get(i) {
            self.dialog = Some(Dialog::Cross(i, *c));
        }
    }

    /// Take over page settings from a dialog (guides and construction lines stay as they are now:
    /// they may have changed while the dialog was open).
    fn apply_page(&mut self, mut p: PageSettings) {
        p.guides = self.page.guides.clone();
        p.clines = self.page.clines.clone();
        p.sanitize();
        self.page = p;
    }

    /// Show the open dialog, if any.
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let (title, id) = match &dialog {
            Dialog::RulerGrid(_) => ("tools.ruler_grid", "sp_dlg_ruler"),
            Dialog::Options(..) => ("tools.options", "sp_dlg_options"),
            Dialog::SnapGlue => ("tools.snap", "sp_dlg_snap"),
            Dialog::CLine(..) => ("cl.properties", "sp_dlg_cline"),
            Dialog::Cross(..) => ("cross.title", "sp_dlg_cross"),
        };
        let mut cross_act = CrossAct::default();
        let (guides, clines) = (self.page.guides.len(), self.page.clines.len());
        let mut clear = (false, false);
        let mut delete = false;
        let page = self.page.clone();
        let mut dialog = dialog;
        let mut b = Buttons::default();
        egui::Window::new(tr(lang, title).trim_end_matches('…'))
            .id(egui::Id::new(id))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| match &mut dialog {
                Dialog::RulerGrid(p) => {
                    clear = ruler_grid_ui(ui, lang, p, guides, clines);
                    b = buttons(ui, lang, true);
                }
                Dialog::CLine(_, l) => {
                    delete = cline_ui(ui, lang, &page, l);
                    b = buttons(ui, lang, false);
                }
                Dialog::Cross(_, c) => {
                    cross_act = cross_ui(ui, lang, &page, c);
                    b = buttons(ui, lang, false);
                }
                Dialog::SnapGlue => {
                    self.snap_glue_ui(ui);
                    ui.separator();
                    if ui.button(tr(lang, "dlg.ok")).clicked() {
                        b.close = true;
                    }
                }
                Dialog::Options(w, en, df, keep, so) => {
                    ui.checkbox(keep, tr(lang, "dlg.keep_tool"));
                    ui.add_space(6.0);
                    ui.strong(tr(lang, "dlg.wheel"));
                    ui.radio_value(w, Wheel::Cad, tr(lang, "dlg.wheel_cad"));
                    ui.radio_value(w, Wheel::Visio, tr(lang, "dlg.wheel_visio"));
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr(lang, "dlg.wheel_hint")).weak().small().color(Color32::from_gray(90)));
                    ui.add_space(8.0);
                    ui.strong(tr(lang, "opt.new_drawings"));
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "prop.lang"));
                        ui.radio_value(en, false, tr(lang, "lang.de"));
                        ui.radio_value(en, true, tr(lang, "lang.en"));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "prop.date_fmt"));
                        for f in [crate::frames::DateFmt::De, crate::frames::DateFmt::Iso] {
                            ui.radio_value(df, f, tr(lang, f.text_id()));
                        }
                    });
                    ui.label(RichText::new(tr(lang, "opt.new_drawings_hint")).weak().small());
                    ui.add_space(8.0);
                    ui.strong(tr(lang, "opt.save"));
                    ui.checkbox(&mut so.backup, tr(lang, "opt.backup"));
                    ui.add_enabled_ui(so.backup, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(18.0);
                            ui.radio_value(&mut so.beside, true, tr(lang, "opt.backup_beside"));
                            ui.radio_value(&mut so.beside, false, tr(lang, "opt.backup_dir"));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut so.auto, tr(lang, "opt.auto"));
                        ui.add_enabled(so.auto, egui::DragValue::new(&mut so.minutes).range(1..=120));
                        ui.label(tr(lang, "opt.minutes"));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "opt.template_dir"));
                        ui.add(egui::TextEdit::singleline(&mut so.template_dir).desired_width(260.0).hint_text(tr(lang, "opt.template_dir_hint")));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "opt.stencil_dir"));
                        ui.add(egui::TextEdit::singleline(&mut so.stencil_dir).desired_width(260.0).hint_text(tr(lang, "opt.stencil_dir_hint")));
                    });
                    b = buttons(ui, lang, false);
                }
            });
        if clear.0 {
            self.page.guides.clear();
        }
        if clear.1 {
            self.page.clines.clear();
            self.canvas.selected = None;
        }
        if b.reset {
            match &mut dialog {
                Dialog::RulerGrid(p) => *p = self.default_page.clone(),
                Dialog::Options(..) | Dialog::CLine(..) | Dialog::Cross(..) | Dialog::SnapGlue => {}
            }
        }
        if b.apply || b.default {
            match &dialog {
                Dialog::RulerGrid(p) => self.apply_page(p.clone()),
                Dialog::SnapGlue => {}
                Dialog::Options(w, en, df, keep, so) => {
                    self.files.opts = so.clone();
                    self.keep_tool = *keep;
                    self.wheel = *w;
                    self.default_english = *en;
                    self.default_date = *df;
                }
                Dialog::CLine(i, l) => {
                    if let Some(x) = self.page.clines.get_mut(*i) {
                        *x = CLine::new(l.point, l.angle);
                    }
                }
                Dialog::Cross(i, c) => {
                    if let Some(x) = self.page.crosses.get_mut(*i) {
                        *x = *c;
                    }
                }
            }
        }
        if let Dialog::Cross(i, c) = &dialog {
            let (i, c) = (*i, *c);
            if cross_act.split {
                if let Some(x) = self.page.crosses.get_mut(i) {
                    *x = c;
                }
                self.split_cross(i);
                return;
            }
            if cross_act.delete {
                self.delete_sel(crate::canvas::Sel::Cross(i));
                return;
            }
        }
        if delete {
            if let Dialog::CLine(i, _) = dialog {
                self.delete_sel(crate::canvas::Sel::CLine(i));
            }
            return;
        }
        if b.default {
            let mut d = self.page.clone();
            // Guides and construction lines belong to a drawing, not to the default.
            d.guides.clear();
            d.clines.clear();
            self.default_page = d;
            self.set_status(tr(lang, "dlg.default_saved"));
        }
        if open && !b.close {
            self.dialog = Some(dialog);
        }
    }
}
