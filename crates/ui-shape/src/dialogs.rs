//! Dialogs: the Settings window (tabs General, Drawing tools, Drawing, Saving), construction
//! lines and guide crosses. Each edits a copy and applies it with OK or Apply.

use egui::{Color32, DragValue, RichText, Ui};

use crate::canvas::Wheel;
use crate::page::{self, CLine, Density, GridStyle, GuideCross, PageSettings, PaperFormat, Unit};
use crate::{Lang, ShapeApp, tr};

/// The open dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// The Settings window with its edited copy.
    Settings(Box<Settings>),
    /// A construction line (index, edited copy).
    CLine(usize, CLine),
    /// A guide cross (index, edited copy).
    Cross(usize, GuideCross),
}

/// The tabs of the Settings window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    General,
    Tools,
    Drawing,
    Spelling,
    Saving,
    Keys,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::General, Tab::Tools, Tab::Drawing, Tab::Spelling, Tab::Saving, Tab::Keys];

    fn text_id(self) -> &'static str {
        match self {
            Tab::General => "set.tab_general",
            Tab::Tools => "set.tab_tools",
            Tab::Drawing => "set.tab_drawing",
            Tab::Spelling => "spell.title",
            Tab::Saving => "set.tab_saving",
            Tab::Keys => "set.tab_keys",
        }
    }
}

/// What the Settings window edits: program settings and those of the open drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub tab: Tab,
    /// A section to scroll to once ("page", "grid", "snap").
    pub jump: Option<&'static str>,
    /// The section in view, marked in the list on the left.
    pub active: Option<&'static str>,
    /// Widths measured while laying out (for the tests).
    pub measured: Vec<(&'static str, f32)>,
    pub lang: Lang,
    pub mode: crate::Mode,
    pub wheel: Wheel,
    pub keep_tool: bool,
    /// Step for turning with Shift, degrees.
    pub rot_step: f32,
    /// The open drawing: page, rulers and grid, language, date format.
    pub page: PageSettings,
    pub english: bool,
    /// Styles and layers of the drawing protected.
    pub protect: bool,
    pub date: crate::frames::DateFmt,
    pub save: crate::docfile::SaveOpts,
    pub spell: crate::spellui::Opts,
    /// The own keyboard shortcuts (command → key, "" for none).
    pub keys: std::collections::BTreeMap<String, String>,
    /// The command waiting for a new key.
    pub recording: Option<&'static str>,
    /// A key already used: for the command, the key, and the command that has it.
    pub conflict: Option<(&'static str, crate::keys::Combo, &'static str)>,
    /// A note under the list of keys.
    pub key_note: Option<String>,
    pub key_filter: String,
    pub only_bound: bool,
    /// How often to look for updates, and what happens to the old AppImage.
    pub upd_mode: crate::updates::Mode,
    pub upd_old: crate::updates::OldFile,
    /// The logo file new drawings get (empty: none).
    pub default_logo: String,
    /// Revision tables of new drawings show the oldest at the top.
    pub default_oldest_top: bool,
    /// Größe & Position: lines by their ends; scaling to the base size.
    pub sp_ends: bool,
    pub sp_to_base: bool,
    /// The switches of Snap & Glue that are on, as edited and as they were when the window opened
    /// (or were applied last): only what was changed here is taken over.
    pub snap: std::collections::BTreeSet<&'static str>,
    pub snap_was: std::collections::BTreeSet<&'static str>,
    pub snap_px: f32,
    /// The angles of the isometric extension lines.
    pub iso: Vec<f32>,
    /// "Auswählen…" for that logo was clicked (the file dialog opens after the window).
    pub pick_logo: bool,
}

impl Tab {
    /// The sections of the tab, in order, as shown in the list on the left.
    pub fn sections(self) -> &'static [&'static str] {
        match self {
            Tab::General => &["ui", "mouse", "files", "updates", "sign"],
            Tab::Tools => &["turn", "sizepos", "snap", "glue", "ext"],
            Tab::Drawing => &["page", "grid", "rulers", "guides", "clines", "routing", "protect", "lang", "classes"],
            Tab::Spelling => &["spell", "spell_lt", "spell_own"],
            Tab::Saving => &["save", "folders"],
            Tab::Keys => &["k_file", "k_edit", "k_tools", "k_shape", "k_text", "k_view", "k_other"],
        }
    }
}

/// Width of a text in the list of classes.
const CLASS_W: f32 = 170.0;

/// The classes to choose from for the classification: as many and named as wanted.
fn classes_ui(ui: &mut Ui, lang: Lang, classes: &mut Option<Vec<crate::docfile::Class>>) {
    let shipped = crate::docfile::default_classes();
    let mut list = classes.clone().unwrap_or_else(|| shipped.clone());
    ui.label(RichText::new(tr(lang, "class.hint")).small().weak());
    let n = list.len();
    let (mut gone, mut swap) = (None, None);
    // The captions stand over the two columns.
    ui.horizontal(|ui| {
        for t in ["lang.de", "lang.en"] {
            ui.add_sized([CLASS_W, 16.0], egui::Label::new(RichText::new(tr(lang, t)).strong()).halign(egui::Align::Min));
        }
    });
    for (i, c) in list.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let (de, en) = (c.de.clone(), c.en.clone());
            ui.add_sized([CLASS_W, 20.0], egui::TextEdit::singleline(&mut c.de).hint_text(en).char_limit(100));
            ui.add_sized([CLASS_W, 20.0], egui::TextEdit::singleline(&mut c.en).hint_text(de).char_limit(100));
            if crate::widgets::icon_button(ui, "chevron-up", i > 0).on_hover_text(tr(lang, "class.up")).clicked() && i > 0 {
                swap = Some((i - 1, i));
            }
            if crate::widgets::icon_button(ui, "chevron-down", i + 1 < n).on_hover_text(tr(lang, "class.down")).clicked() && i + 1 < n {
                swap = Some((i, i + 1));
            }
            if crate::widgets::icon_button(ui, "x", true).on_hover_text(tr(lang, "class.remove")).clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some((a, b)) = swap {
        list.swap(a, b);
    }
    if let Some(i) = gone {
        list.remove(i);
    }
    ui.horizontal(|ui| {
        if ui.button(tr(lang, "class.add")).clicked() && list.len() < 50 {
            list.push(crate::docfile::Class::default());
        }
        if ui.add_enabled(classes.is_some(), egui::Button::new(tr(lang, "class.reset"))).clicked() {
            list.clone_from(&shipped);
        }
    });
    *classes = (list != shipped).then_some(list);
}

/// The title of a section.
fn section_title(lang: Lang, id: &str) -> String {
    let key = match id {
        "ui" => "set.sec_ui",
        "mouse" => "set.sec_mouse",
        "files" => "set.sec_files",
        "updates" => "set.sec_updates",
        "sign" => "set.sec_sign",
        "turn" => "set.sec_turn",
        "sizepos" => "set.sec_sizepos",
        "snap" => "sg.snap",
        "glue" => "sg.glue",
        "ext" => "sg.ext",
        "page" => "setup.page",
        "grid" => "dlg.grid",
        "rulers" => "dlg.rulers",
        "guides" => "dlg.guides",
        "clines" => "dlg.clines",
        "lang" => "set.sec_lang",
        "classes" => "set.sec_classes",
        "routing" => "set.sec_routing",
        "protect" => "set.sec_protect",
        "spell" => "spell.sec_check",
        "spell_lt" => "spell.sec_lt",
        "spell_own" => "spell.sec_words",
        "save" => "opt.save",
        "k_file" => "keys.g_file",
        "k_edit" => "keys.g_edit",
        "k_tools" => "keys.g_tools",
        "k_shape" => "keys.g_shape",
        "k_text" => "keys.g_text",
        "k_view" => "keys.g_view",
        "k_other" => "keys.g_other",
        _ => "set.sec_folders",
    };
    tr(lang, key).to_string()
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

/// Layout und Linienführung of the page: connectors around shapes, crossings.
pub(crate) fn routing_ui(ui: &mut Ui, lang: Lang, r: &mut crate::route::Routing) {
    use crate::route::JumpStyle;
    let t = |id: &str| tr(lang, id).to_string();
    ui.checkbox(&mut r.around, t("rt.around"));
    ui.add_enabled_ui(r.around, |ui| {
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            ui.label(t("rt.gap"));
            ui.add(DragValue::new(&mut r.gap).range(0.0..=100.0).speed(0.5).max_decimals(1).suffix(" mm"));
        });
    });
    ui.label(RichText::new(t("rt.around_hint")).weak().small());
    ui.add_space(6.0);
    egui::Grid::new("sp_routing").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(t("rt.jump"));
        ui.horizontal(|ui| {
            for (s, k) in [(JumpStyle::None, "rt.jump_none"), (JumpStyle::Arc, "rt.jump_arc"), (JumpStyle::Gap, "rt.jump_gap")] {
                ui.radio_value(&mut r.jump, s, t(k));
            }
        });
        ui.end_row();
        let on = r.jump != JumpStyle::None;
        ui.label(t("rt.jump_dir"));
        ui.add_enabled_ui(on, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut r.jump_horizontal, true, t("rt.jump_h"));
                ui.radio_value(&mut r.jump_horizontal, false, t("rt.jump_v"));
            });
        });
        ui.end_row();
        ui.label(t("rt.jump_size"));
        ui.add_enabled(on, DragValue::new(&mut r.jump_size).range(0.2..=50.0).speed(0.1).max_decimals(1).suffix(" mm"));
        ui.end_row();
    });
    ui.label(RichText::new(t("rt.jump_hint")).weak().small());
}

/// Returns whether "delete all" was pressed for guides and for construction lines.
fn ruler_grid_ui(ui: &mut Ui, lang: Lang, p: &mut PageSettings, guides: usize, clines: usize, head: &mut dyn FnMut(&mut Ui, &'static str), recent: &[[u8; 3]], ask: &mut crate::format::ColorAsk) -> (bool, bool) {
    use crate::format::{Target, page_color};
    let mut clear = (false, false);
    let t = |id: &str| tr(lang, id).to_string();
    let unit = p.unit;
    head(ui, "grid");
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
        ui.horizontal(|ui| page_color(ui, lang, Target::Grid, &mut g.color, recent, ask));
        ui.end_row();
        ui.label(t("dlg.major_every"));
        ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut g.major_every).range(0..=100));
            ui.label(RichText::new(t("dlg.major_none")).weak().small());
        });
        ui.end_row();
        ui.label(t("dlg.major_color"));
        ui.horizontal(|ui| page_color(ui, lang, Target::GridMajor, &mut g.major_color, recent, ask));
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
    head(ui, "rulers");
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
    head(ui, "guides");
    ui.horizontal(|ui| {
        ui.label(format!("{}: {}", t("dlg.guide_count"), guides));
        if ui.add_enabled(guides > 0, egui::Button::new(t("dlg.guides_clear"))).clicked() {
            clear.0 = true;
        }
    });
    ui.label(RichText::new(t("dlg.guides_hint")).weak().small());
    head(ui, "clines");
    ui.horizontal(|ui| {
        ui.label(t("dlg.color"));
        page_color(ui, lang, Target::CLines, &mut p.cline_color, recent, ask);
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
    /// Snap & Glue: the switches for snapping, gluing and extension lines, and the strength; one
    /// section each, the switches in two columns. They count from OK or Übernehmen on.
    fn snap_glue_ui(ui: &mut Ui, lang: Lang, st: &mut Settings, head: &mut dyn FnMut(&mut Ui, &'static str)) {
        let mut flip: Option<&'static str> = None;
        let grid = |ui: &mut Ui, salt: &str, ids: &[&'static str], flip: &mut Option<&'static str>, toggles: &std::collections::BTreeSet<&'static str>| {
            egui::Grid::new(salt).num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                for pair in ids.chunks(2) {
                    for id in pair {
                        let mut on = toggles.contains(*id);
                        if ui.checkbox(&mut on, tr(lang, id)).changed() {
                            *flip = Some(*id);
                        }
                    }
                    ui.end_row();
                }
            });
        };
        head(ui, "snap");
        grid(ui, "sp_set_snap0", &["snap.enabled"], &mut flip, &st.snap);
        ui.add_space(4.0);
        grid(
            ui,
            "sp_set_snap",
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
            &st.snap,
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(tr(lang, "sg.strength"));
            ui.add(egui::Slider::new(&mut st.snap_px, 2.0..=50.0).suffix(" px"));
        });
        head(ui, "glue");
        grid(ui, "sp_set_glue0", &["glue.enabled"], &mut flip, &st.snap);
        ui.add_space(4.0);
        grid(ui, "sp_set_glue", &["glue.to_geometry", "glue.to_guides", "glue.to_handles", "glue.to_vertices", "glue.to_connection_points"], &mut flip, &st.snap);
        head(ui, "ext");
        grid(
            ui,
            "sp_set_ext",
            &["ext.endpoint", "ext.midpoint", "ext.linear", "ext.tangent", "ext.alignment_box", "ext.center_axes", "ext.horz_endpoint", "ext.vert_endpoint", "ext.ellipse_center", "ext.isometric"],
            &mut flip,
            &st.snap,
        );
        ui.label(RichText::new(tr(lang, "sg.ext_hint")).small().weak());
        ui.horizontal_wrapped(|ui| {
            ui.label(tr(lang, "sg.iso"));
            let mut drop = None;
            let mut done = false;
            for (i, a) in st.iso.iter_mut().enumerate() {
                let r = ui.add(egui::DragValue::new(a).range(0.0..=180.0).speed(1.0).max_decimals(1).suffix("°"));
                done |= r.lost_focus() || r.drag_stopped();
                if crate::widgets::icon_button(ui, "x", true).on_hover_text(tr(lang, "sg.iso_drop")).clicked() {
                    drop = Some(i);
                }
                ui.add_space(4.0);
            }
            if let Some(i) = drop {
                st.iso.remove(i);
            }
            if done {
                st.iso = crate::snapext::tidy_angles(std::mem::take(&mut st.iso));
            }
            if st.iso.len() < crate::snapext::ISO_MAX && ui.button(tr(lang, "sg.iso_add")).clicked() {
                // The first free one in steps of 15°.
                let free = (0..180).step_by(15).map(|a| a as f32).find(|a| !st.iso.iter().any(|b| (a - b).abs() < 0.01));
                st.iso.push(free.unwrap_or(1.0));
            }
        });
        if let Some(id) = flip
            && !st.snap.remove(id)
        {
            st.snap.insert(id);
        }
    }

    /// The switches of Snap & Glue that are on.
    fn snap_switches(&self) -> std::collections::BTreeSet<&'static str> {
        crate::commands::COMMANDS.iter().map(|c| c.id).filter(|id| ["snap.", "glue.", "ext."].iter().any(|g| id.starts_with(g)) && self.toggles.contains(*id)).collect()
    }

    /// Open the Settings window on `tab`, scrolled to section `jump`.
    pub(crate) fn open_settings(&mut self, tab: Tab, jump: Option<&'static str>) {
        self.dialog = Some(Dialog::Settings(Box::new(Settings {
            tab,
            jump,
            active: jump,
            measured: Vec::new(),
            lang: self.lang,
            mode: self.mode,
            wheel: self.wheel,
            keep_tool: self.keep_tool,
            rot_step: self.rot_step,
            page: self.page.clone(),
            english: self.doc.english,
            protect: self.protect,
            date: self.doc.date_fmt,
            save: self.files.opts.clone(),
            spell: self.spell.opts.clone(),
            keys: crate::keys::overrides(),
            recording: None,
            conflict: None,
            key_note: None,
            key_filter: String::new(),
            only_bound: false,
            upd_mode: self.sys.upd_mode,
            upd_old: self.sys.upd_old,
            default_logo: self.default_logo.clone(),
            default_oldest_top: self.default_oldest_top,
            sp_ends: self.sp_ends,
            sp_to_base: self.sp_to_base,
            snap: self.snap_switches(),
            snap_was: self.snap_switches(),
            snap_px: self.snap_px,
            iso: self.iso_angles.clone(),
            pick_logo: false,
        })));
    }

    /// Open the dialog that belongs to command `id`.
    pub(crate) fn open_dialog(&mut self, id: &str) {
        match id {
            "tools.options" => self.open_settings(Tab::General, None),
            "tools.snap" => self.open_settings(Tab::Tools, Some("snap")),
            "file.page_setup" => self.open_settings(Tab::Drawing, Some("page")),
            _ => self.open_settings(Tab::Drawing, Some("grid")),
        }
    }

    /// The content of the Settings window: tabs on top; on the left the sections of the tab, on the
    /// right all of them one after another, scrolled with the mouse wheel (like Firefox).
    fn settings_ui(&mut self, ui: &mut Ui, st: &mut Settings, guides: usize, clines: usize) -> (bool, bool) {
        let lang = self.lang;
        let mut clear = (false, false);
        st.measured.clear();
        st.measured.push(("start", ui.available_width()));
        let tabs_r = ui.horizontal(|ui| {
            for t in Tab::ALL {
                if ui.selectable_label(st.tab == t, RichText::new(tr(lang, t.text_id())).size(14.0)).clicked() && st.tab != t {
                    st.tab = t;
                    st.jump = None;
                    st.active = None;
                }
            }
        });
        st.measured.push(("tabs", tabs_r.response.rect.width()));
        ui.separator();
        if st.tab == Tab::Keys {
            Self::record_key(ui, lang, st);
            ui.horizontal(|ui| {
                ui.label(tr(lang, "keys.search"));
                ui.add(egui::TextEdit::singleline(&mut st.key_filter).desired_width(200.0));
                ui.checkbox(&mut st.only_bound, tr(lang, "keys.only_bound"));
                if ui.button(tr(lang, "keys.all_default")).clicked() {
                    st.keys.clear();
                    st.conflict = None;
                }
            });
            if let Some((id, c, other)) = st.conflict {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tr(lang, "keys.taken").replace("{k}", &c.display(lang)).replace("{c}", tr(lang, other).trim_end_matches('…'))).color(Color32::from_rgb(170, 90, 0)));
                    if ui.button(tr(lang, "keys.take")).clicked() {
                        crate::keys::assign(&mut st.keys, id, Some(c));
                        st.conflict = None;
                    }
                    if ui.button(tr(lang, "dlg.cancel")).clicked() {
                        st.conflict = None;
                    }
                });
            }
            if let Some(n) = &st.key_note {
                ui.label(RichText::new(n.as_str()).color(Color32::from_rgb(170, 90, 0)).small());
            }
        }
        let body_h = (ui.available_height() - 58.0).max(120.0);
        let jump = st.jump.take();
        let mut current: Option<&'static str> = None;
        let tab = st.tab;
        // A hard limit for the width: the content must never make the window wider than the screen.
        let cap = (ui.ctx().content_rect().width() * 0.95 - 40.0).max(360.0);
        let total_w = ui.available_width().min(cap);
        let right_w = (total_w - 200.0).max(160.0);
        let mut inner_w = 0.0;
        let body_r = ui.allocate_ui_with_layout(egui::vec2(total_w, body_h), egui::Layout::left_to_right(egui::Align::TOP), |ui| {
            ui.set_max_width(total_w);
            ui.vertical(|ui| {
                ui.set_width(180.0);
                ui.set_min_height(body_h);
                let active = st.active.or_else(|| tab.sections().first().copied());
                for id in tab.sections() {
                    if ui.selectable_label(active == Some(*id), section_title(lang, id)).clicked() {
                        st.jump = Some(*id);
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().id_salt(("sp_settings", tab as u8)).auto_shrink([false, false]).max_height(body_h).max_width(right_w).show(ui, |ui| {
                // The scroll area takes over the row layout around it: lay the sections out top-down.
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_max_width(right_w - 16.0);
                let top = ui.clip_rect().top();
                let mut first = true;
                let mut head = |ui: &mut Ui, id: &'static str| {
                    if !first {
                        ui.add_space(14.0);
                    }
                    first = false;
                    let r = ui.label(RichText::new(section_title(lang, id)).strong().size(15.0));
                    ui.separator();
                    if jump == Some(id) {
                        r.scroll_to_me(Some(egui::Align::TOP));
                    }
                    if r.rect.top() <= top + 30.0 || current.is_none() {
                        current = Some(id);
                    }
                };
                match tab {
                    Tab::General => {
                        head(ui, "ui");
                        egui::Grid::new("sp_set_ui").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                            ui.label(tr(lang, "tools.language"));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut st.lang, Lang::De, tr(lang, "lang.de"));
                                ui.radio_value(&mut st.lang, Lang::En, tr(lang, "lang.en"));
                            });
                            ui.end_row();
                            ui.label(tr(lang, "set.commands"));
                            ui.vertical(|ui| {
                                ui.radio_value(&mut st.mode, crate::Mode::RibbonFull, tr(lang, "view.ribbon_full"));
                                ui.radio_value(&mut st.mode, crate::Mode::RibbonSimple, tr(lang, "view.ribbon_simple"));
                                ui.radio_value(&mut st.mode, crate::Mode::ClassicMenu, tr(lang, "view.classic_menu"));
                            });
                            ui.end_row();
                        });
                        head(ui, "mouse");
                        ui.checkbox(&mut st.keep_tool, tr(lang, "dlg.keep_tool"));
                        ui.add_space(6.0);
                        ui.label(tr(lang, "dlg.wheel"));
                        ui.radio_value(&mut st.wheel, Wheel::Cad, tr(lang, "dlg.wheel_cad"));
                        ui.radio_value(&mut st.wheel, Wheel::Visio, tr(lang, "dlg.wheel_visio"));
                        ui.label(RichText::new(tr(lang, "dlg.wheel_hint")).weak().small().color(Color32::from_gray(90)));
                        head(ui, "files");
                        self.assoc_settings_ui(ui);
                        head(ui, "updates");
                        ui.label(tr(lang, "upd.mode"));
                        for m in [crate::updates::Mode::Off, crate::updates::Mode::Daily, crate::updates::Mode::Start] {
                            ui.radio_value(&mut st.upd_mode, m, tr(lang, match m {
                                crate::updates::Mode::Off => "upd.mode_off",
                                crate::updates::Mode::Daily => "upd.mode_daily",
                                crate::updates::Mode::Start => "upd.mode_start",
                            }));
                        }
                        if matches!(crate::filetypes::install(), crate::filetypes::Install::AppImage(_)) {
                            ui.add_space(6.0);
                            ui.label(tr(lang, "upd.old"));
                            for o in [crate::updates::OldFile::Ask, crate::updates::OldFile::Trash, crate::updates::OldFile::Keep] {
                                ui.radio_value(&mut st.upd_old, o, tr(lang, match o {
                                    crate::updates::OldFile::Ask => "upd.old_ask",
                                    crate::updates::OldFile::Trash => "upd.old_trash_opt",
                                    crate::updates::OldFile::Keep => "upd.old_keep_opt",
                                }));
                            }
                        }
                        ui.add_space(6.0);
                        if ui.button(tr(lang, "help.updates")).clicked() {
                            self.sys.upd_request = true;
                        }
                        ui.label(RichText::new(tr(lang, "upd.privacy")).weak().small());
                        head(ui, "sign");
                        ui.horizontal(|ui| {
                            let l = ui.label(tr(lang, "set.my_name"));
                            let hint = crate::versions_ui::os_user().name;
                            ui.add(egui::TextEdit::singleline(&mut st.save.my_name).desired_width(240.0).hint_text(hint).char_limit(crate::versions::MAX_NAME)).labelled_by(l.id);
                        });
                        ui.label(RichText::new(tr(lang, "set.my_name_hint")).weak().small());
                        ui.add_space(6.0);
                        match self.key_file() {
                            Some(k) => ui.label(tr(lang, "key.have").replace("{}", &format!("{} ({})", k.name, crate::secure::fingerprint(&k.public)))),
                            None => ui.label(tr(lang, "key.none")),
                        };
                        if ui.button(tr(lang, "key.manage")).clicked() {
                            self.open_key_window();
                        }
                        ui.label(RichText::new(tr(lang, if shapepilot_winsign::available() { "key.card_note" } else { "key.card_windows" })).weak().small());
                    }
                    Tab::Tools => {
                        head(ui, "turn");
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr(lang, "set.rot_step"));
                            ui.add(DragValue::new(&mut st.rot_step).range(0.5..=180.0).speed(0.5).max_decimals(1).suffix(" °"));
                            for v in [5.0, 15.0, 30.0, 45.0, 90.0] {
                                if ui.selectable_label(st.rot_step == v, format!("{v}°")).clicked() {
                                    st.rot_step = v;
                                }
                            }
                        });
                        ui.label(RichText::new(tr(lang, "set.rot_step_hint")).weak().small());
                        head(ui, "sizepos");
                        ui.checkbox(&mut st.sp_ends, tr(lang, "set.sp_ends"));
                        ui.label(RichText::new(tr(lang, "set.sp_scale")).small());
                        ui.radio_value(&mut st.sp_to_base, false, tr(lang, "set.sp_relative"));
                        ui.radio_value(&mut st.sp_to_base, true, tr(lang, "set.sp_to_base"));
                        Self::snap_glue_ui(ui, lang, st, &mut head);
                    }
                    Tab::Drawing => {
                        ui.label(RichText::new(tr(lang, "set.drawing_hint")).weak().small());
                        head(ui, "page");
                        page_setup_ui(ui, lang, &mut st.page);
                        let recent = self.fmt.recent.clone();
                        let mut ask = crate::format::ColorAsk::default();
                        clear = ruler_grid_ui(ui, lang, &mut st.page, guides, clines, &mut head, &recent, &mut ask);
                        if let Some(c) = ask.picked {
                            self.add_recent(c);
                        }
                        if let Some((target, c)) = ask.custom {
                            self.fmt.color_dlg = Some(crate::format::ColorDlg::new(target, c));
                        }
                        head(ui, "routing");
                        routing_ui(ui, lang, &mut st.page.routing);
                        head(ui, "protect");
                        ui.checkbox(&mut st.protect, tr(lang, "set.protect"));
                        ui.label(RichText::new(tr(lang, "set.protect_hint")).small().weak());
                        head(ui, "lang");
                        egui::Grid::new("sp_set_lang").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                            ui.label(tr(lang, "prop.lang"));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut st.english, false, tr(lang, "lang.de"));
                                ui.radio_value(&mut st.english, true, tr(lang, "lang.en"));
                            });
                            ui.end_row();
                            ui.label(tr(lang, "prop.date_fmt"));
                            ui.horizontal(|ui| {
                                for f in [crate::frames::DateFmt::De, crate::frames::DateFmt::Iso] {
                                    ui.radio_value(&mut st.date, f, tr(lang, f.text_id()));
                                }
                            });
                            ui.end_row();
                            // The logo new drawings get (Zeichnungseigenschaften has the drawing's own).
                            ui.label(tr(lang, "logo.default"));
                            ui.horizontal(|ui| {
                                let name = std::path::Path::new(st.default_logo.trim()).file_name().map(|n| n.to_string_lossy().to_string());
                                ui.label(name.unwrap_or_else(|| tr(lang, "logo.none").to_string())).on_hover_text(st.default_logo.as_str());
                                if ui.button(tr(lang, "logo.choose")).clicked() {
                                    st.pick_logo = true;
                                }
                                if !st.default_logo.is_empty() && ui.button(tr(lang, "logo.remove")).clicked() {
                                    st.default_logo.clear();
                                }
                            });
                            ui.end_row();
                            ui.label(tr(lang, "rev.default_order"));
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut st.default_oldest_top, false, tr(lang, "rev.newest_top"));
                                ui.radio_value(&mut st.default_oldest_top, true, tr(lang, "rev.oldest_top"));
                            });
                            ui.end_row();
                        });
                        head(ui, "classes");
                        classes_ui(ui, lang, &mut st.save.classes);
                    }
                    Tab::Keys => {
                        for g in Tab::Keys.sections() {
                            head(ui, *g);
                            Self::keys_group_ui(ui, lang, st, g);
                        }
                    }
                    Tab::Spelling => self.spell_settings_ui(ui, &mut st.spell, &mut head),
                    Tab::Saving => {
                        let so = &mut st.save;
                        head(ui, "save");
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
                            ui.add_enabled(so.auto, DragValue::new(&mut so.minutes).range(1..=120));
                            ui.label(tr(lang, "opt.minutes"));
                        });
                        head(ui, "folders");
                        egui::Grid::new("sp_set_dirs").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                            ui.label(tr(lang, "opt.template_dir"));
                            ui.add(egui::TextEdit::singleline(&mut so.template_dir).desired_width(300.0).hint_text(tr(lang, "opt.template_dir_hint")));
                            ui.end_row();
                            ui.label(tr(lang, "opt.stencil_dir"));
                            ui.add(egui::TextEdit::singleline(&mut so.stencil_dir).desired_width(300.0).hint_text(tr(lang, "opt.stencil_dir_hint")));
                            ui.end_row();
                        });
                    }
                }
                // Room below the last section, so it can be scrolled up to the top as well.
                ui.add_space((body_h - 120.0).max(0.0));
                inner_w = ui.min_rect().width();
                });
            });
        });
        st.measured.push(("body", body_r.response.rect.width()));
        st.measured.push(("inner", inner_w));
        st.measured.push(("after", ui.min_rect().width()));
        if let Some(c) = current {
            st.active = Some(c);
        }
        if let Some(j) = jump {
            st.active = Some(j);
        }
        clear
    }

    /// Take over the edited settings.
    pub(crate) fn apply_settings_edit(&mut self, st: &Settings) {
        self.lang = st.lang;
        self.mode = st.mode;
        self.wheel = st.wheel;
        self.keep_tool = st.keep_tool;
        self.rot_step = st.rot_step.clamp(0.5, 180.0);
        if st.page != self.page {
            self.apply_page(st.page.clone());
        }
        if self.protect != st.protect {
            // Switching the protection off asks for the protection password (1.19).
            if self.protect && !self.guard.is_empty() {
                self.ask_pw(crate::protect_ui::PwFor::Unprotect);
            } else {
                self.protect = st.protect;
                self.files.dirty = true;
            }
        }
        if self.doc.english != st.english || self.doc.date_fmt != st.date {
            self.doc.english = st.english;
            if self.doc.date_fmt != st.date {
                self.doc.date_fmt = st.date;
                self.doc.tidy_dates();
            }
            if let Some(c) = crate::docfile::class_in(&st.save.all_classes(), &self.doc.classification, st.english) {
                self.doc.classification = c;
            }
            self.files.dirty = true;
        }
        self.files.opts = st.save.clone();
        self.set_spelling(&st.spell);
        crate::keys::set_overrides(&st.keys);
        self.sys.upd_mode = st.upd_mode;
        self.sys.upd_old = st.upd_old;
        self.default_logo = st.default_logo.trim().to_string();
        self.default_oldest_top = st.default_oldest_top;
        self.sp_ends = st.sp_ends;
        self.sp_to_base = st.sp_to_base;
        for id in st.snap.symmetric_difference(&st.snap_was) {
            if self.toggles.contains(*id) != st.snap.contains(id) {
                self.run(id);
            }
        }
        self.snap_px = st.snap_px.clamp(2.0, 50.0);
        self.iso_angles = crate::snapext::tidy_angles(st.iso.clone());
    }

    /// While a command waits for its new key: take the next key press.
    fn record_key(ui: &mut Ui, lang: Lang, st: &mut Settings) {
        let Some(id) = st.recording else { return };
        let press = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                // Windows reports Ctrl, Shift, Alt alone as keys too: wait for the real key.
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } if !crate::keys::is_modifier(*key) && !physical_key.is_some_and(crate::keys::is_modifier) => {
                    Some((*key, *physical_key, *modifiers))
                }
                _ => None,
            })
        });
        // Drop the presses of modifiers alone, so they do not act elsewhere either.
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key, .. } if crate::keys::is_modifier(*key))));
        let Some((key, physical, m)) = press else { return };
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        if key == egui::Key::Escape && !m.any() {
            st.recording = None;
            return;
        }
        let c = crate::keys::Combo::from_press(m, crate::keys::pressed_key(key, physical, m.shift));
        if !c.usable() {
            st.key_note = Some(tr(lang, "keys.unusable").replace("{}", &c.display(lang)));
            return;
        }
        st.recording = None;
        st.key_note = None;
        match crate::keys::holder(&st.keys, c, id) {
            Some(other) => st.conflict = Some((id, c, other)),
            None => crate::keys::assign(&mut st.keys, id, Some(c)),
        }
    }

    /// The list of commands of one group with their keys.
    fn keys_group_ui(ui: &mut Ui, lang: Lang, st: &mut Settings, group: &str) {
        let filter = st.key_filter.trim().to_lowercase();
        let mut rows: Vec<&'static str> = crate::commands::COMMANDS.iter().map(|c| c.id).filter(|id| crate::keys::group(id) == group).collect();
        rows.retain(|id| {
            let k = crate::keys::key_in(&st.keys, id);
            let name = tr(lang, id).to_lowercase();
            (!st.only_bound || k.is_some()) && (filter.is_empty() || name.contains(&filter) || k.is_some_and(|k| k.display(lang).to_lowercase().contains(&filter)))
        });
        if rows.is_empty() {
            ui.label(RichText::new(tr(lang, "keys.none_here")).weak().small());
            return;
        }
        // One line per command: the name on the left, the key block flush right, dots between.
        // The block is laid out from the right edge, the dots take what is left, so a line is
        // never wider than the list.
        let dot_color = ui.visuals().weak_text_color().gamma_multiply(0.7);
        for id in rows {
            let can = crate::keys::assignable(id);
            let k = crate::keys::key_in(&st.keys, id);
            let name = tr(lang, id).trim_end_matches('…').to_string();
            ui.horizontal(|ui| {
                ui.add_enabled(can, egui::Label::new(name)).on_disabled_hover_text(tr(lang, if crate::keys::FIXED.contains(&id) { "keys.fixed" } else { "keys.later" }));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(can && k.is_some(), egui::Button::new("×").small()).on_hover_text(tr(lang, "keys.clear")).clicked() {
                        crate::keys::assign(&mut st.keys, id, None);
                    }
                    let default = crate::keys::default_key(id).and_then(crate::keys::Combo::parse);
                    if ui.add_enabled(can && k != default, egui::Button::new(tr(lang, "keys.default")).small()).clicked() {
                        st.keys.remove(id);
                        if let Some(d) = default
                            && let Some(other) = crate::keys::holder(&st.keys, d, id)
                        {
                            st.keys.insert(other.to_string(), String::new());
                        }
                    }
                    let text = if st.recording == Some(id) {
                        // The modifiers held so far, as "Strg+…".
                        let m = ui.input(|i| i.modifiers);
                        let mut held = String::new();
                        for (on, name) in [(m.command || m.ctrl, if lang == Lang::De { "Strg" } else { "Ctrl" }), (m.shift, if lang == Lang::De { "Umschalt" } else { "Shift" }), (m.alt, "Alt")] {
                            if on {
                                held.push_str(name);
                                held.push('+');
                            }
                        }
                        if held.is_empty() { tr(lang, "keys.press").to_string() } else { format!("{held}…") }
                    } else {
                        k.map_or_else(|| "—".to_string(), |k| k.display(lang))
                    };
                    let b = ui.add_enabled(can, egui::Button::new(text).min_size(egui::vec2(150.0, 0.0)).selected(st.recording == Some(id)));
                    if b.on_hover_text(tr(lang, "keys.click")).clicked() {
                        st.recording = Some(id);
                        st.conflict = None;
                        st.key_note = None;
                    }
                    // The leader: small dots on the base line, in the space that is left.
                    let r = ui.available_rect_before_wrap();
                    let y = r.center().y + 4.0;
                    let color = if can { dot_color } else { dot_color.gamma_multiply(0.5) };
                    let mut x = r.right() - 6.0;
                    while x > r.left() + 6.0 {
                        ui.painter().circle_filled(egui::pos2(x, y), 0.9, color);
                        x -= 5.0;
                    }
                });
            });
        }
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
            Dialog::Settings(..) => ("tools.options", "sp_dlg_settings"),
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
        let settings = matches!(dialog, Dialog::Settings(..));
        let mut w = egui::Window::new(tr(lang, title).trim_end_matches('…')).id(egui::Id::new(id)).open(&mut open).collapsible(false).resizable(false);
        if settings {
            // A fixed size that fits the screen (content that fills the width makes a resizable
            // window grow by itself).
            let screen = ctx.content_rect().size();
            w = w.fixed_size(egui::vec2(860.0_f32.min(screen.x * 0.95 - 20.0).max(400.0), 640.0_f32.min(screen.y * 0.9 - 40.0).max(300.0)));
        }
        w.show(ctx, |ui| match &mut dialog {
                Dialog::Settings(st) => {
                    clear = self.settings_ui(ui, st, guides, clines);
                    b = buttons(ui, lang, st.tab == Tab::Drawing);
                }
                Dialog::CLine(_, l) => {
                    delete = cline_ui(ui, lang, &page, l);
                    b = buttons(ui, lang, false);
                }
                Dialog::Cross(_, c) => {
                    cross_act = cross_ui(ui, lang, &page, c);
                    b = buttons(ui, lang, false);
                }
            });
        if let Dialog::Settings(st) = &mut dialog
            && st.pick_logo
        {
            st.pick_logo = false;
            if let Some(p) = self.ask_logo_file() {
                st.default_logo = p.to_string_lossy().to_string();
            }
        }
        if clear.0 {
            self.page.guides.clear();
        }
        if clear.1 {
            self.page.clines.clear();
            self.canvas.selected = None;
        }
        if b.reset {
            if let Dialog::Settings(st) = &mut dialog {
                st.page = self.default_page.clone();
                st.english = self.default_english;
                st.date = self.default_date;
            }
        }
        if b.apply || b.default {
            match &dialog {
                Dialog::Settings(st) => {
                    let st = st.clone();
                    self.apply_settings_edit(&st);
                    let now = self.snap_switches();
                    if let Dialog::Settings(st) = &mut dialog {
                        st.snap = now.clone();
                        st.snap_was = now;
                        st.iso = self.iso_angles.clone();
                    }
                    if b.default {
                        self.default_english = st.english;
                        self.default_date = st.date;
                    }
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
            d.views.clear();
            self.default_page = d;
            self.set_status(tr(lang, "dlg.default_saved"));
        }
        if open && !b.close {
            self.dialog = Some(dialog);
        }
    }
}
