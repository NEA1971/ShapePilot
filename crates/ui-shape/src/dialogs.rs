//! Dialogs: Page Setup, Ruler & Grid, Options. Each edits a copy and applies it with OK or Apply.

use egui::{Color32, DragValue, RichText, Ui};

use crate::canvas::Wheel;
use crate::page::{self, Density, GridStyle, PageSettings, PaperFormat, Unit};
use crate::{Lang, ShapeApp, tr};

/// The open dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    PageSetup(PageSettings),
    RulerGrid(PageSettings),
    Options(Wheel),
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
fn page_setup_ui(ui: &mut Ui, lang: Lang, p: &mut PageSettings) {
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

fn ruler_grid_ui(ui: &mut Ui, lang: Lang, p: &mut PageSettings) {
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
        ui.label(format!("{}: {}", t("dlg.guide_count"), p.guides.len()));
        if ui.add_enabled(!p.guides.is_empty(), egui::Button::new(t("dlg.guides_clear"))).clicked() {
            p.guides.clear();
        }
    });
    ui.label(RichText::new(t("dlg.guides_hint")).weak().small());
}

impl ShapeApp {
    /// Open the dialog that belongs to command `id`.
    pub(crate) fn open_dialog(&mut self, id: &str) {
        self.dialog = Some(match id {
            "tools.ruler_grid" => Dialog::RulerGrid(self.page.clone()),
            "tools.options" => Dialog::Options(self.wheel),
            _ => Dialog::PageSetup(self.page.clone()),
        });
    }

    /// Take over page settings from a dialog.
    fn apply_page(&mut self, mut p: PageSettings) {
        p.sanitize();
        self.page = p;
    }

    /// Show the open dialog, if any.
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let (title, id) = match &dialog {
            Dialog::PageSetup(_) => ("file.page_setup", "sp_dlg_page"),
            Dialog::RulerGrid(_) => ("tools.ruler_grid", "sp_dlg_ruler"),
            Dialog::Options(_) => ("tools.options", "sp_dlg_options"),
        };
        let mut dialog = dialog;
        let mut b = Buttons::default();
        egui::Window::new(tr(lang, title).trim_end_matches('…'))
            .id(egui::Id::new(id))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| match &mut dialog {
                Dialog::PageSetup(p) => {
                    page_setup_ui(ui, lang, p);
                    b = buttons(ui, lang, true);
                }
                Dialog::RulerGrid(p) => {
                    ruler_grid_ui(ui, lang, p);
                    b = buttons(ui, lang, true);
                }
                Dialog::Options(w) => {
                    ui.strong(tr(lang, "dlg.wheel"));
                    ui.radio_value(w, Wheel::Cad, tr(lang, "dlg.wheel_cad"));
                    ui.radio_value(w, Wheel::Visio, tr(lang, "dlg.wheel_visio"));
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr(lang, "dlg.wheel_hint")).weak().small().color(Color32::from_gray(90)));
                    b = buttons(ui, lang, false);
                }
            });
        if b.reset {
            match &mut dialog {
                Dialog::PageSetup(p) | Dialog::RulerGrid(p) => *p = self.default_page.clone(),
                Dialog::Options(_) => {}
            }
        }
        if b.apply || b.default {
            match &dialog {
                Dialog::PageSetup(p) | Dialog::RulerGrid(p) => self.apply_page(p.clone()),
                Dialog::Options(w) => self.wheel = *w,
            }
        }
        if b.default {
            let mut d = self.page.clone();
            // Guides belong to a drawing, not to the default.
            d.guides.clear();
            self.default_page = d;
            self.set_status(tr(lang, "dlg.default_saved"));
        }
        if open && !b.close {
            self.dialog = Some(dialog);
        }
    }
}
