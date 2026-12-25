#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
//! The ShapePilot interface: a ribbon (classic or simplified, or the Visio-2000 menu bar instead),
//! Quick Access Toolbar, command search, a Datei (File) page, stencil panel, drawing page, page
//! tabs and status bar.
//!
//! Version 0.4 adds the page and the view: a grey work surface around the page, zoom and pan,
//! a configurable grid over the whole area, rulers with a movable zero point, guides, page setup
//! (format, orientation, scale, units) and the dialogs for them. Commands that do not work yet
//! say so in the status bar. The host (the desktop app) owns the window and reads
//! [`ShapeApp::requests`] after each frame.

mod canvas;
mod clines;
mod connect;
mod ctxmenu;
mod editpts;
mod masteredit;
pub mod commands;
mod dialogs;
mod cadio;
mod cadui;
mod cmdline;
mod cmdwords;
mod dimui;
mod keys;
pub mod docfile;
mod arrange;
mod stencils;
mod fonts;
pub mod output;
mod preview;
mod shapeops;
mod raster;
mod richtext;
mod sheetui;
mod dataui;
mod datax;
mod textui;
mod format;
mod framedlg;
mod headui;
mod viewport;
mod background;
mod opengroup;
mod sizepos;
mod snapext;
mod array;
mod pagemove;
mod pageturn;
mod emfview;
mod fxhelp;
mod handbook;
mod versions_ui;
mod viewer;
mod protect_ui;
mod spellui;
mod dblink;
mod dbplace;
mod dbwrite;
pub use cadcraft_shapes::doc;
pub use cadcraft_shapes::drawio;
pub use cadcraft_shapes::emf;
pub use cadcraft_shapes::formula;
pub use cadcraft_shapes::frames;
pub use cadcraft_shapes::head;
pub use cadcraft_shapes::certs;
pub use cadcraft_shapes::{cad, dim};
pub use cadcraft_shapes::glue;
pub use cadcraft_shapes::link;
pub use cadcraft_shapes::media;
pub use cadcraft_shapes::ops;
mod guides;
mod objects;
pub mod i18n;
mod shipped;
pub mod icons;
pub use cadcraft_shapes::page;
pub use cadcraft_shapes::pattern;
pub use cadcraft_shapes::rich;
pub use cadcraft_shapes::sheet;
pub use cadcraft_shapes::route;
pub use cadcraft_shapes::shapes;
pub use cadcraft_shapes::stencil;
pub use cadcraft_shapes::style;
pub use cadcraft_shapes::table;
pub use cadcraft_shapes::secure;
pub use cadcraft_shapes::versions;
pub use cadcraft_shapes::visio;
mod pages;
mod pictures;
mod sidebar;
mod widgets;
mod cmdhelp;
pub mod filetypes;
mod system;
pub mod updates;
#[cfg(test)]
mod uitest;

pub use canvas::Wheel;

pub use i18n::{Lang, tr};

use egui::{Align, Align2, Color32, FontId, Key, Layout, Modifiers, Sense, vec2};

use commands::{Item, MenuEntry};
use widgets::{Look, accent, cmd_button};

/// Storage key of the interface language.
pub const LANG_KEY: &str = "shapepilot.lang";

/// Storage key of the other interface settings ([`ShapeApp::settings`]).
pub const UI_KEY: &str = "shapepilot.ui";

/// Storage key of the frame template library ([`ShapeApp::library_json`], JSON).
pub const FRAMES_KEY: &str = "shapepilot.frames";

/// Storage key of the default page settings ([`ShapeApp::default_page`], JSON).
pub const PAGE_KEY: &str = "shapepilot.page";

/// Storage key of the recent files and save options (JSON).
pub const FILES_KEY: &str = "shapepilot.files";

/// Storage key of the default format for new shapes and the recent colours (JSON).
pub const STYLE_KEY: &str = "shapepilot.style";

/// What the host should do after a frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Requests {
    /// Close the window (Exit).
    pub quit: bool,
    /// Start the CAD interface and close this window (Open CAD Interface).
    pub open_cad: bool,
    /// Open new ShapePilot windows: with a drawing or template, or blank (`None`).
    pub spawn: Vec<Option<std::path::PathBuf>>,
    /// With `quit`: start this program (a new AppImage, the setup of an update) as the window closes.
    pub launch: Option<std::path::PathBuf>,
}

/// How commands are offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Ribbon with large and small buttons in titled groups (default).
    #[default]
    RibbonFull,
    /// Ribbon with one slim row of buttons.
    RibbonSimple,
    /// The classic Visio-2000 menu bar with a toolbar.
    ClassicMenu,
}

impl Mode {
    fn code(self) -> &'static str {
        match self {
            Mode::RibbonFull => "full",
            Mode::RibbonSimple => "simple",
            Mode::ClassicMenu => "menu",
        }
    }

    fn from_code(code: &str) -> Mode {
        match code {
            "simple" => Mode::RibbonSimple,
            "menu" => Mode::ClassicMenu,
            _ => Mode::RibbonFull,
        }
    }
}

/// State of the ShapePilot interface.
pub struct ShapeApp {
    /// Interface language.
    pub lang: Lang,
    /// 1.19.3: this window is the ShapePilot Viewer (own program): it only looks, checks, rejects
    /// and releases.
    pub standalone: bool,
    /// Icon and window class for further windows of the system (set by the host).
    pub window_icon: Option<std::sync::Arc<egui::IconData>>,
    pub app_id: Option<String>,
    /// Requests for the host; the host clears them after acting.
    pub requests: Requests,
    /// Ribbon, simplified ribbon or classic menu.
    pub mode: Mode,
    /// The ribbon shows only its tabs.
    pub collapsed: bool,
    /// Quick Access Toolbar commands.
    pub qat: Vec<String>,
    /// Switches that are on (Snap & Glue, grid, ortho, polar, stencil window).
    pub toggles: std::collections::BTreeSet<String>,
    /// Angle step of polar snap in degrees.
    pub polar_step: u16,
    /// Angles (degrees) of the helper lines from where a line begins ("Isometrische Hilfslinien").
    pub iso_angles: Vec<f32>,
    /// The side bars and what they show.
    pub bars: sidebar::Sidebars,
    /// The status bar switches that are shown.
    pub status_toggles: Vec<String>,
    /// The status bar shows position, size and angle.
    pub show_measures: bool,
    version: String,
    /// Selected ribbon tab (index into [`commands::TABS`]).
    tab: usize,
    /// The Datei (File) page is open instead of the drawing.
    backstage: bool,
    show_about: bool,
    search: String,
    /// A message for the status bar (replaces "Ready" until the next one).
    status: Option<String>,
    /// Page settings of the open drawing.
    pub page: page::PageSettings,
    /// Program default for new drawings ("Save as default" in the dialogs).
    pub default_page: page::PageSettings,
    /// How the mouse wheel acts on the drawing.
    pub wheel: Wheel,
    /// Drawing language and date format for new drawings (Extras > Optionen).
    pub default_english: bool,
    /// The logo file new drawings get (Optionen; empty: none).
    pub default_logo: String,
    /// Revision tables of new drawings show the oldest at the top (Optionen).
    pub default_oldest_top: bool,
    pub default_date: frames::DateFmt,
    /// View, pointer and drag state of the drawing area.
    canvas: canvas::Canvas,
    dialog: Option<dialogs::Dialog>,
    /// The pages of the drawing; the active one's settings are in `page`.
    pages: Vec<pages::PageEntry>,
    current: usize,
    /// Page tab being renamed, with the text typed so far.
    renaming: Option<(usize, String)>,
    /// Frames used in this drawing (copies of library templates).
    frames: Vec<frames::FrameTemplate>,
    /// The program's frame templates.
    pub library: Vec<frames::FrameTemplate>,
    /// Drawing properties (title block fields).
    doc: frames::DocProps,
    frame_mgr: Option<framedlg::FrameMgr>,
    /// The title block field whose content is being chosen.
    head_pick: Option<headui::HeadPick>,
    /// The views window (Ansicht › Ansichten…).
    views_win: Option<viewport::ViewsWin>,
    /// Bereich aufziehen: the next rectangle drawn on the canvas becomes a view.
    view_pick: bool,
    /// Formulas of the active page as last worked out: (shape, row) → shown value or error.
    formula_results: std::collections::HashMap<(u64, String), Result<String, String>>,
    /// The background window, a PDF whose page is asked for, the align mode, its drag and
    /// the points of Maßstab über zwei Punkte.
    bg_win: Option<background::BgWin>,
    pdf_pick: Option<background::PdfPick>,
    bg_align: bool,
    bg_drag: Option<background::BgDrag>,
    bg_measure: Option<Vec<shapes::P>>,
    props_dlg: Option<frames::DocProps>,
    /// The drawing's versions and the Versions window.
    versions: versions::History,
    versions_win: Option<versions_ui::VersionsWin>,
    /// The password to open the drawing with (it is saved encrypted when set), the check value
    /// of the password that guards protection, and the protection windows (1.19).
    open_pw: Option<String>,
    guard: String,
    /// The spell check (1.20): settings, own words, results.
    pub(crate) spell: spellui::Spell,
    /// Tables outside the drawing its shapes are linked to (1.21), and the windows for them.
    pub(crate) sources: Vec<link::Source>,
    /// What those tables held last, and what was written into them (1.21.2).
    pub(crate) seen: std::collections::BTreeMap<String, link::Seen>,
    pub(crate) table_log: Vec<link::LogLine>,
    pub(crate) db: dblink::Db,
    /// Dimensions (1.22).
    pub(crate) dims: dimui::DimUi,
    pub(crate) cad: cadui::CadUi,
    pub(crate) cadio: cadio::CadIo,
    /// The command line (1.22.3).
    pub(crate) cmd: cmdline::CmdLine,
    protect_win: Option<protect_ui::ProtectWin>,
    key_win: Option<protect_ui::KeyWin>,
    pw_ask: Option<protect_ui::PwAsk>,
    /// Exporting the encrypted drawing unencrypted was confirmed.
    export_plain_ok: bool,
    /// Shapes of the active page, its undo history, the selected shape ids.
    shapes: Vec<shapes::Shape>,
    history: shapes::History,
    sel: Vec<u64>,
    /// Groups taken apart in place (innermost last): a member selected or Gruppe öffnen.
    open_groups: Vec<opengroup::OpenGroup>,
    /// Anordnen › Reihe…: the open dialog, and its settings from last time.
    array: Option<array::ArrayDlg>,
    array_last: Option<array::ArrayDlg>,
    /// Seiten verschieben/kopieren nach …: the dialog, a transfer waiting, its undo step.
    pm: pagemove::PageMove,
    /// Seite drehen: the open window, and whether texts turn along (the last choice).
    turn_dlg: Option<pageturn::TurnDlg>,
    pub turn_texts: bool,
    next_id: u64,
    /// The drawing tool in use (None = pointer).
    draw_tool: Option<shapes::Kind>,
    /// The connection point tool is on, and the picked point (shape id, index).
    conn_tool: bool,
    conn_sel: Option<(u64, usize)>,
    /// The text block tool is on.
    tb_tool: bool,
    /// Form bearbeiten: on, the picked point, the edited member of a selected group, the menu
    /// of a point or edge, the input bar text and whether it takes the keyboard next frame.
    pts_tool: bool,
    pt_sel: Option<usize>,
    pt_member: Option<usize>,
    pt_menu: Option<editpts::PtMenu>,
    pt_input: String,
    pt_focus: bool,
    obj_drag: Option<objects::ObjDrag>,
    /// Shape whose text is being edited, the text so far, and whether the editor is new.
    text_edit: Option<(u64, String, bool)>,
    /// Keep a drawing tool after drawing (Extras > Optionen).
    pub keep_tool: bool,
    /// Snap strength in screen points (Ausrichten und Kleben).
    pub snap_px: f32,
    /// Step for turning with Shift (degrees).
    pub rot_step: f32,
    /// Time of the last edit in Size & Position (one undo step per second of typing).
    sp_last_change: f64,
    /// Format of new shapes ("Als Standard für neue Objekte").
    pub default_style: style::Style,
    /// The look of new connectors, set with "Als Standard" on a connector.
    pub link_style: Option<style::Style>,
    /// Size & Position: the scale to apply, in percent.
    sp_scale: f64,
    /// Größe & Position: lines by their two ends, scaling to the base size (options), keep
    /// the proportions of width and height.
    pub sp_ends: bool,
    pub sp_to_base: bool,
    sp_keep_ratio: bool,
    /// Format window, colour choice, eyedropper, Format Painter.
    fmt: format::FormatState,
    /// Fonts installed on the computer.
    fonts: fonts::FontStore,
    /// The drawing file: name, changes, recent files, save options.
    files: docfile::Files,
    /// The file dialog of the host (Open, Save As); without one those commands do nothing.
    pub file_dialog: Option<docfile::FileDialog>,
    /// PDF export and printing.
    output: output::Output,
    /// Clipboard work asked for by a command.
    clip_ask: Option<arrange::ClipAsk>,
    /// "Hier einfügen": the page point and until when the clipboard may arrive (time).
    paste_at: Option<(shapes::P, f64)>,
    /// Page tabs: scroll offset seen last, whether they overflow, the page last made visible.
    tab_scroll: f32,
    tab_overflow: bool,
    tab_shown: Option<usize>,
    /// Page tabs picked with Ctrl or Shift besides the active page, and pages waiting for the
    /// question before they are deleted.
    tab_sel: Vec<usize>,
    tab_delete: Option<Vec<usize>>,
    /// Buttons with a menu drawn in the last frame (tests).
    #[cfg(test)]
    dropdowns: Vec<(&'static str, egui::Rect)>,
    /// Width of the ribbon's content in the last frame (tests).
    #[cfg(test)]
    ribbon_w: f32,
    #[cfg(test)]
    group_w: Vec<(&'static str, f32)>,
    /// Points clicked so far with the polyline or arc tool.
    click_pts: Vec<shapes::P>,
    /// The document stencil: masters used in the drawing.
    doc_masters: Vec<stencil::Master>,
    /// The Shapes window.
    stencils: stencils::Stencils,
    /// File types, update check and command reference.
    sys: system::Sys,
    /// A master dragged over the canvas.
    drop_hover: Option<stencil::Master>,
    /// Master bearbeiten: the master on its own page, and the question about its copies.
    master_edit: Option<masteredit::MasterEdit>,
    master_ask: Option<masteredit::MasterAsk>,
    /// The connector tool is on.
    link_tool: bool,
    /// The connector tool draws Sprungverbinder.
    link_hop: bool,
    /// Cropping a picture: its id and how it was before (Esc puts it back).
    crop: Option<(u64, shapes::Shape)>,
    /// Where the shapes and the page's lines were after the last frame (to see what moved, for
    /// gluing), and on which page (and whether on a master page).
    glue_seen: glue::Seen,
    lines_seen: glue::Lines,
    glue_page: (usize, bool),
    /// What the connectors around shapes were last run for.
    route_seen: Option<connect::RouteSeen>,
    /// Shape operations, the rotate, freehand, pencil and stamp tools, copying in series.
    opsui: shapeops::OpsUi,
    /// Text work: formats in the editor, hyperlinks, Find and Replace, text along outlines.
    tui: textui::TextUi,
    /// Styles, layers, protection, behaviour: windows and held values.
    tsheet: sheetui::SheetUi,
    /// The drawing's styles.
    styles: Vec<sheet::StyleDef>,
    /// Styles and layers protected.
    protect: bool,
    /// Shape data: the drawing's data sets and the windows.
    data_sets: Vec<shapes::DataSet>,
    reports: Vec<table::ReportDef>,
    tdata: dataui::DataUi,
    tdatax: datax::DataxUi,
    /// The window's context, for work outside a frame (text sizes).
    last_ctx: Option<egui::Context>,
}

/// The colour a colour button sets (its menu shows the palette).
fn color_target(id: &str) -> Option<format::Target> {
    match id {
        "font.color" => Some(format::Target::Text),
        "format.fill_color" => Some(format::Target::Fill),
        "format.line_color" => Some(format::Target::Line),
        _ => None,
    }
}

impl ShapeApp {
    /// A new interface showing `version` in the About window.
    pub fn new(version: impl Into<String>, lang: Lang) -> Self {
        Self {
            lang,
            standalone: false,
            window_icon: None,
            app_id: None,
            requests: Requests::default(),
            mode: Mode::default(),
            collapsed: false,
            qat: commands::QAT_DEFAULT.iter().map(|s| s.to_string()).collect(),
            toggles: commands::TOGGLES_DEFAULT.iter().map(|s| s.to_string()).collect(),
            polar_step: 15,
            iso_angles: vec![30.0, 90.0, 150.0],
            bars: sidebar::Sidebars::default(),
            status_toggles: commands::STATUS_TOGGLES.iter().map(|s| s.to_string()).collect(),
            show_measures: true,
            version: version.into(),
            tab: 0,
            backstage: false,
            show_about: false,
            search: String::new(),
            status: None,
            page: page::PageSettings::default(),
            default_page: page::PageSettings::default(),
            wheel: Wheel::default(),
            default_english: true,
            default_logo: String::new(),
            default_oldest_top: false,
            default_date: frames::DateFmt::Iso,
            canvas: canvas::Canvas::default(),
            dialog: None,
            pages: vec![pages::PageEntry { name: format!("{}-1", tr(lang, "page.prefix")), ..pages::PageEntry::default() }],
            current: 0,
            renaming: None,
            frames: Vec::new(),
            library: frames::FrameTemplate::presets(),
            doc: frames::DocProps { english: true, ..frames::DocProps::default() },
            frame_mgr: None,
            head_pick: None,
            views_win: None,
            view_pick: false,
            formula_results: Default::default(),
            bg_win: None,
            pdf_pick: None,
            bg_align: false,
            bg_drag: None,
            bg_measure: None,
            props_dlg: None,
            versions: versions::History::default(),
            versions_win: None,
            open_pw: None,
            guard: String::new(),
            spell: spellui::Spell::default(),
            sources: Vec::new(),
            seen: Default::default(),
            table_log: Vec::new(),
            db: dblink::Db::default(),
            dims: dimui::DimUi::default(),
            cad: cadui::CadUi::default(),
            cadio: cadio::CadIo::default(),
            cmd: Default::default(),
            protect_win: None,
            key_win: None,
            pw_ask: None,
            export_plain_ok: false,
            shapes: Vec::new(),
            history: shapes::History::default(),
            sel: Vec::new(),
            open_groups: Vec::new(),
            array: None,
            array_last: None,
            pm: pagemove::PageMove::default(),
            turn_dlg: None,
            turn_texts: true,
            next_id: 0,
            draw_tool: None,
            conn_tool: false,
            conn_sel: None,
            tb_tool: false,
            pts_tool: false,
            pt_sel: None,
            pt_member: None,
            pt_menu: None,
            pt_input: String::new(),
            pt_focus: false,
            obj_drag: None,
            text_edit: None,
            keep_tool: false,
            snap_px: 10.0,
            rot_step: 15.0,
            sp_last_change: f64::NEG_INFINITY,
            default_style: style::Style::default(),
            link_style: None,
            sp_scale: 100.0,
            sp_ends: false,
            sp_to_base: false,
            sp_keep_ratio: false,
            fmt: format::FormatState { last_change: f64::NEG_INFINITY, ..format::FormatState::default() },
            fonts: fonts::FontStore::default(),
            files: docfile::Files::default(),
            file_dialog: None,
            output: output::Output::default(),
            clip_ask: None,
            paste_at: None,
            tab_scroll: 0.0,
            tab_overflow: false,
            tab_shown: None,
            tab_sel: Vec::new(),
            tab_delete: None,
            #[cfg(test)]
            dropdowns: Vec::new(),
            #[cfg(test)]
            ribbon_w: 0.0,
            #[cfg(test)]
            group_w: Vec::new(),
            click_pts: Vec::new(),
            doc_masters: Vec::new(),
            stencils: stencils::Stencils::default(),
            sys: system::Sys::default(),
            drop_hover: None,
            master_edit: None,
            master_ask: None,
            link_tool: false,
            link_hop: false,
            crop: None,
            glue_seen: glue::Seen::new(),
            lines_seen: glue::Lines::new(),
            glue_page: (usize::MAX, false),
            route_seen: None,
            opsui: shapeops::OpsUi::default(),
            tui: textui::TextUi::default(),
            tsheet: sheetui::SheetUi::default(),
            styles: sheet::default_styles(lang == Lang::En),
            protect: false,
            data_sets: Vec::new(),
            reports: Vec::new(),
            tdata: dataui::DataUi::default(),
            tdatax: datax::DataxUi::default(),
            last_ctx: None,
        }
    }

    /// Start looking for the fonts installed on the computer (in the background).
    pub fn start_fonts(&self) {
        self.fonts.start();
    }

    /// The default format and recent colours to store under [`STYLE_KEY`].
    pub fn style_json(&self) -> String {
        serde_json::to_string(&format::Stored { default: self.default_style.clone(), recent: self.fmt.recent.clone(), link: self.link_style.clone() }).unwrap_or_default()
    }

    /// Use stored [`Self::style_json`]; unreadable text is ignored.
    pub fn apply_style_json(&mut self, json: &str) {
        if let Ok(mut s) = serde_json::from_str::<format::Stored>(json) {
            s.default.sanitize();
            self.default_style = s.default;
            s.recent.truncate(8);
            self.fmt.recent = s.recent;
            self.link_style = s.link.map(|mut l| {
                l.sanitize();
                l
            });
        }
    }

    /// One-time setup of the egui context: light colours.
    pub fn setup(ctx: &egui::Context) {
        ctx.set_theme(egui::ThemePreference::Light);
    }

    /// Use stored default page settings (JSON from [`PAGE_KEY`]) as the default and for the
    /// open drawing; unreadable text is ignored.
    pub fn apply_default_page(&mut self, json: &str) {
        if let Some(mut p) = page::PageSettings::from_json(json) {
            p.views.clear();
            self.default_page = p.clone();
            self.page = p;
            self.canvas.fit = Some(canvas::Fit::WholePage);
        }
    }

    /// The default page settings to store under [`PAGE_KEY`].
    pub fn default_page_json(&self) -> String {
        self.default_page.to_json()
    }

    /// Show `message` in the status bar instead of "Ready".
    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status = Some(message.into());
    }

    /// The settings to store (mode, collapsed ribbon, Quick Access Toolbar), as one line.
    pub fn settings(&self) -> String {
        let toggles: Vec<&str> = self.toggles.iter().map(String::as_str).collect();
        format!(
            "mode={};collapsed={};qat={};toggles={};seen={};polar={};bars={};sb={};measures={};wheel={};dlang={};dfmt={};keeptool={};snappx={};rotstep={};keys={};tkind={};objsnap=1",
            self.mode.code(),
            u8::from(self.collapsed),
            self.qat.join(","),
            toggles.join(","),
            commands::all_toggles().join(","),
            self.polar_step,
            self.bars.to_code(),
            self.status_toggles.join(","),
            u8::from(self.show_measures),
            if self.wheel == Wheel::Visio { "visio" } else { "cad" },
            if self.default_english { "en" } else { "de" },
            self.default_date.code(),
            u8::from(self.keep_tool),
            self.snap_px.round(),
            self.rot_step,
            keys::to_setting(&keys::overrides()),
            self.tdatax.kind.ext()
        ) + ";drevold="
            + if self.default_oldest_top { "1" } else { "0" }
            + ";spends="
            + if self.sp_ends { "1" } else { "0" }
            + ";iso="
            + &self.iso_angles.iter().map(f32::to_string).collect::<Vec<_>>().join(",")
            + ";cmdlog="
            + if self.cmd.show_log { "1" } else { "0" }
            + ";spbase="
            + if self.sp_to_base { "1" } else { "0" }
            + ";turntext="
            + if self.turn_texts { "1" } else { "0" }
            + ";dlogo="
            + &self.default_logo.replace('%', "%25").replace(';', "%3B")
            + ";"
            + &self.sys.settings()
            + ";"
            + &self.spell.settings()
    }

    /// Apply stored [`Self::settings`]; unknown parts and commands are ignored.
    pub fn apply_settings(&mut self, text: &str) {
        let mut stored: Option<std::collections::BTreeSet<String>> = None;
        let mut seen: Option<Vec<String>> = None;
        for part in text.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k.trim() {
                "mode" => self.mode = Mode::from_code(v.trim()),
                "keys" => keys::set_overrides(&keys::from_setting(v.trim())),
                "collapsed" => self.collapsed = v.trim() == "1",
                "qat" => {
                    self.qat = v.split(',').map(str::trim).filter(|id| commands::find(id).is_some()).take(20).map(String::from).collect();
                }
                "toggles" => {
                    stored = Some(v.split(',').map(str::trim).filter(|id| commands::is_toggle(id)).map(String::from).collect());
                }
                "seen" => seen = Some(v.split(',').map(str::trim).map(String::from).collect()),
                "polar" => {
                    if let Ok(step) = v.trim().parse::<u16>()
                        && [5, 15, 30, 45, 90].contains(&step)
                    {
                        self.polar_step = step;
                    }
                }
                "bars" => self.bars = sidebar::Sidebars::from_code(v.trim()),
                "sb" => {
                    self.status_toggles =
                        v.split(',').map(str::trim).filter(|id| commands::STATUS_TOGGLES.iter().any(|s| s == id)).map(String::from).collect();
                }
                "measures" => self.show_measures = v.trim() != "0",
                "wheel" => self.wheel = if v.trim() == "visio" { Wheel::Visio } else { Wheel::Cad },
                "dlang" => self.default_english = v.trim() != "de",
                "drevold" => self.default_oldest_top = v.trim() == "1",
                "spends" => self.sp_ends = v.trim() == "1",
                "iso" => self.iso_angles = snapext::iso_from_code(v),
                "cmdlog" => self.cmd.show_log = v.trim() == "1",
                "spbase" => self.sp_to_base = v.trim() == "1",
                "turntext" => self.turn_texts = v.trim() != "0",
                "dlogo" => self.default_logo = v.trim().replace("%3B", ";").replace("%25", "%"),
                "dfmt" => self.default_date = frames::DateFmt::from_code(v.trim()),
                "keeptool" => self.keep_tool = v.trim() == "1",
                "tkind" => self.tdatax.kind = table::Kind::from_ext(v.trim()).unwrap_or_default(),
                "rotstep" => {
                    if let Ok(v) = v.trim().parse::<f32>()
                        && v.is_finite()
                    {
                        self.rot_step = v.clamp(0.5, 180.0);
                    }
                }
                "snappx" => {
                    if let Ok(px) = v.trim().parse::<f32>()
                        && px.is_finite()
                    {
                        self.snap_px = px.clamp(2.0, 50.0);
                    }
                }
                other => {
                    if !self.sys.apply(other, v.trim()) {
                        self.spell.apply(other, v);
                    }
                }
            }
        }
        // The drawing open at start is a new one.
        self.doc.english = self.default_english;
        self.doc.date_fmt = self.default_date;
        self.doc.oldest_top = self.default_oldest_top;
        if let Some((id, px)) = pictures::load_logo(std::path::Path::new(self.default_logo.trim())) {
            self.doc.logo = id;
            self.doc.logo_px = px;
        }
        // Switches that are newer than the stored settings start with their default.
        if let Some(mut toggles) = stored {
            // Snapping to shape points (0.5): on once for settings from before.
            if !text.contains("objsnap=1") {
                toggles.insert("snap.to_vertices".to_string());
                toggles.insert("snap.to_geometry".to_string());
            }
            let seen = seen.unwrap_or_else(|| {
                commands::all_toggles().into_iter().filter(|id| !commands::TOGGLES_SINCE_0_4.contains(id)).map(String::from).collect()
            });
            for d in commands::TOGGLES_DEFAULT {
                if !seen.iter().any(|s| s == d) {
                    toggles.insert((*d).to_string());
                }
            }
            self.toggles = toggles;
        }
    }

    fn t(&self, id: &str) -> String {
        tr(self.lang, id).to_string()
    }

    /// Draw the whole window for one frame.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let mut clicked: Option<String> = None;
        self.last_ctx = Some(ui.ctx().clone());
        // The shipped stencils, once (when no kept settings opened them already).
        self.start_stencils();
        #[cfg(test)]
        self.dropdowns.clear();
        #[cfg(test)]
        self.group_w.clear();
        self.files_frame(ui.ctx());
        self.dropped_files(ui.ctx());
        self.crop_frame(ui.ctx());
        if self.output.preview.is_some() {
            // The page view takes the window: no menus, sidebars or drawing area.
            self.preview_screen(ui);
            self.about(ui.ctx());
            self.dialogs(ui.ctx());
            self.ops_frame(ui.ctx());
            self.system_frame(ui.ctx());
            self.file_windows(ui.ctx());
            self.output_windows(ui.ctx());
            return;
        }
        if self.viewing() {
            // A version to look at: the viewer instead of menus, ribbon, side panels and editing.
            self.viewer_screen(ui, &mut clicked);
            self.about(ui.ctx());
            self.system_frame(ui.ctx());
            self.key_window(ui.ctx());
            self.dialogs(ui.ctx());
            self.file_windows(ui.ctx());
            self.output_windows(ui.ctx());
            self.pw_window(ui.ctx());
            if let Some(id) = clicked {
                self.run(&id);
            }
            if !self.editing_master() {
                frames::fit_layout(&mut self.shapes, self.page.size_mm());
            }
            self.revisions_frame();
            self.refresh_formulas();
            self.refresh_fields();
            return;
        }
        self.keys(ui.ctx());
        if self.mode == Mode::ClassicMenu {
            self.classic_menu(ui, &mut clicked);
            self.classic_toolbar(ui, &mut clicked);
        } else {
            self.header(ui, &mut clicked);
            if !self.collapsed && !self.backstage {
                self.ribbon(ui, &mut clicked);
            }
        }
        self.status_bar(ui);
        if !self.backstage {
            self.cmd_panel(ui);
        }
        if self.backstage && self.mode != Mode::ClassicMenu {
            self.backstage_page(ui, &mut clicked);
        } else {
            // While a master is edited, no page tabs: the master page is not a sheet.
            if !self.editing_master() {
                self.page_tabs(ui);
            }
            self.sidebars(ui);
            self.master_bar(ui);
            self.cline_bar(ui);
            self.dim_bar(ui);
            self.cad_bar(ui);
            self.pts_bar(ui);
            self.drawing_area(ui);
        }
        self.about(ui.ctx());
        self.dialogs(ui.ctx());
        self.ops_frame(ui.ctx());
        self.text_windows(ui.ctx());
        self.spell_frame(ui.ctx());
        self.sheet_windows(ui.ctx());
        self.data_windows(ui.ctx());
        self.datax_windows(ui.ctx());
        self.db_frame(ui.ctx());
        self.dim_window(ui.ctx());
        self.cad_frame(ui.ctx());
        self.system_frame(ui.ctx());
        self.frame_manager(ui.ctx());
        self.head_window(ui.ctx());
        self.views_window(ui.ctx());
        self.array_window(ui.ctx());
        self.pagemove_frame(ui.ctx());
        self.turn_window(ui.ctx());
        self.background_windows(ui.ctx());
        self.props_dialog(ui.ctx());
        self.versions_window(ui.ctx());
        self.protect_file_window(ui.ctx());
        self.key_window(ui.ctx());
        self.color_dialog(ui.ctx());
        self.file_windows(ui.ctx());
        self.output_windows(ui.ctx());
        self.stencil_windows(ui.ctx());
        self.master_ask_window(ui.ctx());
        self.clipboard_frame(ui.ctx());
        self.pw_window(ui.ctx());
        self.drag_label(ui.ctx());
        let ctx = ui.ctx().clone();
        self.floating_windows(&ctx);
        self.bar_dnd(ui);
        if let Some(id) = clicked {
            self.run(&id);
        }
        self.glue_frame();
        self.dim_frame();
        self.master_page_grow();
        // Frames cover their page, title blocks sit in their corner.
        if !self.editing_master() {
            frames::fit_layout(&mut self.shapes, self.page.size_mm());
        }
        // Text fields show their current values; protection: what was changed against it goes back.
        self.tidy_open_groups();
        self.revisions_frame();
        self.refresh_formulas();
        self.refresh_fields();
        self.hold_locks();
    }

    fn keys(&mut self, ctx: &egui::Context) {
        // While the settings wait for a new key, the keys are theirs.
        if matches!(&self.dialog, Some(dialogs::Dialog::Settings(s)) if s.recording.is_some()) {
            return;
        }
        // Esc with a menu open only closes the menu (egui does that), nothing else.
        if egui::Popup::is_any_open(ctx) && ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        // The shortcuts (the user's own or the defaults); the file ones work while typing too.
        self.cmd_keys(ctx);
        // The command line lets the function keys through, and all others while it is empty.
        let line = self.cmd.focused;
        let idle = self.cmd_idle_focus();
        let typing = ctx.egui_wants_keyboard_input();
        for (id, c) in keys::bindings() {
            let through = line && !matches!(id, "edit.copy" | "edit.cut" | "edit.paste") && (idle || (!c.ctrl && !c.alt));
            if typing && !through && !matches!(id, "file.save" | "file.save_as" | "file.new" | "file.open" | "file.print" | "tools.spell") {
                continue;
            }
            if commands::is_active(id) && ctx.input_mut(|i| keys::take(i, c)) {
                self.run_key(id);
            }
        }
        if self.backstage && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.backstage = false;
        }
        if self.canvas.tool.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.end_cline_tool();
        }
        self.dim_keys(ctx);
        self.cad_keys(ctx);
        // Esc ends a drawing tool even when a field (stencil search …) still has the keyboard.
        let tool_on = self.draw_tool.is_some() || self.conn_tool || self.tb_tool || self.pts_tool || self.link_tool || self.opsui.tool.is_some();
        if typing && tool_on && self.text_edit.is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.set_draw_tool(None);
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        if typing {
            return;
        }
        self.clipboard_events(ctx);
        if !self.click_pts.is_empty() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                self.finish_click_tool(false);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace)) {
                self.click_pts.pop();
            }
        }
        // Esc while a text is being typed only ends the text (the editor takes it).
        if self.text_edit.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.fmt.pipette.is_some() || self.fmt.painter.is_some() {
                self.fmt.pipette = None;
                self.fmt.painter = None;
            } else if !self.click_pts.is_empty() {
                self.click_pts.clear();
            } else if self.draw_tool.is_some() || self.conn_tool || self.tb_tool || self.pts_tool || self.link_tool || self.opsui.tool.is_some() {
                self.set_draw_tool(None);
            } else if !self.open_groups.is_empty() {
                // Esc closes the open group (its selected members make it selected).
                self.close_group();
            } else {
                self.sel.clear();
                self.canvas.selected = None;
            }
        }
        // Fixed besides the own keys: Ctrl+Shift+Z redoes as well.
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
            self.redo();
        }
        // A picked connection point (red) goes with Del, not the shape.
        let conn_picked = self.conn_sel.is_some_and(|(id, _)| self.sel == [id]);
        if conn_picked && !typing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
            self.delete_conn_point();
        }
        // Form bearbeiten: Del takes the red point away, not the shape.
        if self.pts_tool && self.pt_sel.is_some() && !typing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
            self.delete_edit_point();
        }
        if !self.sel.is_empty() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete)) {
                self.delete_selected_shapes();
            }
            // Arrow keys: a grid step, with Shift a tenth of it.
            let step = f64::from(self.page.grid_step_page(self.canvas.view.zoom.max(page::ZOOM_MIN)).0.max(0.01));
            for (key, d) in [(Key::ArrowLeft, (-1.0, 0.0)), (Key::ArrowRight, (1.0, 0.0)), (Key::ArrowUp, (0.0, 1.0)), (Key::ArrowDown, (0.0, -1.0))] {
                for (m, f) in [(Modifiers::NONE, 1.0), (Modifiers::SHIFT, 0.1)] {
                    if ctx.input_mut(|i| i.consume_key(m, key)) {
                        self.nudge((d.0 * step * f, d.1 * step * f));
                    }
                }
            }
        } else if let Some(sel) = self.canvas.selected
            && ctx.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::Delete))
        {
            self.delete_sel(sel);
        }
    }

    /// Carry out command `id` from its shortcut (New and Open straight away, as before).
    fn run_key(&mut self, id: &str) {
        if self.blocked_by_master_edit(id) {
            return;
        }
        match id {
            "file.new" => self.guard(docfile::After::New),
            "file.open" => self.guard(docfile::After::Open(None)),
            // F1: help for what the pointer is over or the formula being typed.
            "help.commands" => self.sys.f1 = true,
            _ => self.run(id),
        }
    }

    /// Change the text of the selected shapes as one undo step.
    /// The text style of the first selected shape (its first part for a group).
    fn first_text(&self) -> Option<style::TextStyle> {
        if let Some(t) = self.edit_text_style() {
            return Some(t);
        }
        self.shapes.iter().find(|s| self.sel.contains(&s.id)).map(|s| s.leaves().first().map_or_else(|| s.style.text.clone(), |l| l.style.text.clone()))
    }

    fn restyle_selected(&mut self, f: &dyn Fn(&mut style::Style)) {
        // While a text is edited, the change goes to the selected characters.
        if self.edit_restyle(f) {
            return;
        }
        if self.sel.is_empty() {
            return;
        }
        self.remember();
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            s.restyle(f);
        }
    }

    /// Carry out command `id`; one that is not available yet says so in the status bar.
    pub fn run(&mut self, id: &str) {
        self.status = None;
        if self.blocked_by_master_edit(id) {
            return;
        }
        // The viewer only looks (1.19.2).
        if self.viewing() {
            if id == "viewer.close" {
                self.requests.quit = true;
                return;
            }
            let ok = if self.viewer_main() { viewer::allowed_standalone(id) } else { viewer::allowed(id) };
            if !ok {
                self.set_status(self.t("viewer.not_here"));
                return;
            }
        }
        // An encrypted drawing leaves unencrypted: ask once.
        if self.open_pw.is_some() && !self.export_plain_ok && matches!(id, "file.export" | "file.export_visio" | "file.export_drawio" | "file.export_cad" | "file.save_template") {
            self.ask_pw(protect_ui::PwFor::ExportPlain(id.to_string()));
            return;
        }
        if commands::is_toggle(id) {
            if !self.toggles.remove(id) {
                self.toggles.insert(id.to_string());
            }
            if id == "view.cmdline" {
                self.cmd.focus = self.toggles.contains(id);
            }
            if id == "view.cad_tab" {
                // Switched on it opens, switched off the first tab does.
                let cad = commands::TABS.iter().position(|t| t.title == "tab.cad").unwrap_or(0);
                if self.toggles.contains(id) {
                    self.tab = cad;
                } else if self.tab == cad {
                    self.tab = 0;
                }
            }
            return;
        }
        if let Some(step) = id.strip_prefix("polar.").and_then(|v| v.parse::<u16>().ok()) {
            self.polar_step = step;
            self.toggles.insert("draw.polar".to_string());
            return;
        }
        if let Some(tool) = clines::ClTool::from_cmd(id) {
            self.start_cline_tool(tool);
            return;
        }
        if let Some(tool) = dimui::DimTool::from_cmd(id) {
            self.start_dim_tool(tool);
            return;
        }
        if let Some(tool) = cadui::CadTool::from_cmd(id) {
            self.start_cad_tool(tool);
            return;
        }
        if id == "cmdline.focus" {
            self.toggles.insert("view.cmdline".to_string());
            self.cmd.focus = true;
            return;
        }
        if id == "dim.settings" {
            self.dims.open = true;
            return;
        }
        if let Some(side) = sidebar::Side::from_cmd(id) {
            self.bars.toggle_bar(side);
            return;
        }
        if let Some(c) = sidebar::Content::from_cmd(id) {
            self.bars.toggle(c);
            return;
        }
        match id {
            "file.exit" => self.guard(docfile::After::Quit),
            "file.new" => {
                if self.backstage {
                    self.files.page = docfile::FilePage::New;
                } else if self.mode == Mode::ClassicMenu {
                    self.files.window = Some(docfile::FilePage::New);
                } else {
                    self.guard(docfile::After::New);
                }
            }
            "file.open" => self.guard(docfile::After::Open(None)),
            "file.recent" => {
                self.load_recent();
                if self.mode == Mode::ClassicMenu {
                    self.files.window = Some(docfile::FilePage::Open);
                } else {
                    self.backstage = true;
                    self.files.page = docfile::FilePage::Open;
                }
            }
            "file.save" => {
                self.backstage = false;
                self.save();
            }
            "file.save_as" => {
                self.backstage = false;
                self.save_as();
            }
            "file.save_template" => {
                self.backstage = false;
                self.save_template();
            }
            "file.export" => {
                self.backstage = false;
                self.open_pdf_dialog();
            }
            "file.export_visio" => {
                self.backstage = false;
                self.export_visio();
            }
            "file.export_cad" => {
                self.backstage = false;
                self.export_cad_window();
            }
            "file.export_drawio" => {
                self.backstage = false;
                self.export_drawio();
            }
            "file.print" => {
                self.backstage = false;
                self.open_print_dialog();
            }
            "file.close" => {
                self.backstage = false;
                self.guard(docfile::After::Close);
            }
            "help.about" => {
                self.backstage = false;
                self.show_about = true;
            }
            "help.commands" | "help.formulas" | "help.manual" => {
                self.backstage = false;
                self.sys.help_show = self.sys.cmdref;
                self.sys.cmdref = true;
                self.sys.help_tab = match id {
                    "help.formulas" => 1,
                    "help.manual" => 2,
                    _ => 0,
                };
            }
            "help.updates" => {
                self.backstage = false;
                self.sys.upd_request = true;
            }
            "tools.open_cad" => self.requests.open_cad = true,
            "view.ribbon_full" => self.mode = Mode::RibbonFull,
            "view.ribbon_simple" => self.mode = Mode::RibbonSimple,
            "view.classic_menu" => self.mode = Mode::ClassicMenu,
            "view.ribbon_collapse" => {
                if self.mode != Mode::ClassicMenu {
                    self.collapsed = !self.collapsed;
                }
            }
            "window.float_home" => self.bars.home = true,
            "draw.rectangle" => self.set_draw_tool(Some(shapes::Kind::Rect)),
            "draw.ellipse" => self.set_draw_tool(Some(shapes::Kind::Ellipse)),
            "draw.line" => self.set_draw_tool(Some(shapes::Kind::Line)),
            "tool.text" => self.set_draw_tool(Some(shapes::Kind::Text)),
            "tool.pointer" => self.set_draw_tool(None),
            "tool.connection_point" => self.set_conn_tool(true),
            "tool.connector" => self.set_link_tool(true),
            "tool.jump_connector" => {
                self.set_link_tool(true);
                self.link_hop = true;
            }
            "insert.picture" => self.insert_picture_dialog(),
            "insert.logo" => self.insert_logo_placeholder(),
            "page.background" => {
                if self.page.background.is_some() {
                    self.bg_win.get_or_insert_with(background::BgWin::default);
                } else {
                    self.set_status(self.t("bg.choose_hint"));
                }
            }
            "view.views" | "insert.viewport" => {
                self.views_win.get_or_insert_with(viewport::ViewsWin::default);
            }
            "insert.crop" => self.start_crop(),
            "shape.connect" => self.connect_selected(),
            "tool.text_block" => self.set_tb_tool(true),
            "tool.edit_points" => self.set_pts_tool(true),
            "draw.polyline" => self.set_draw_tool(Some(shapes::Kind::Poly)),
            "draw.arc" => self.set_draw_tool(Some(shapes::Kind::Arc)),
            "edit.copy" => self.clip_ask = Some(arrange::ClipAsk::Copy),
            "edit.cut" => self.clip_ask = Some(arrange::ClipAsk::Cut),
            "edit.paste" => self.clip_ask = Some(arrange::ClipAsk::Paste),
            "edit.duplicate" => self.duplicate(),
            "window.doc_stencil" => {
                self.stencils.show_doc = !self.stencils.show_doc;
                if self.stencils.show_doc && !self.bars.shown(sidebar::Content::Stencils) {
                    self.bars.toggle(sidebar::Content::Stencils);
                }
            }
            "shape.group" => self.group_selection(),
            "shape.ungroup" => self.ungroup_selection(),
            "shape.front" => self.reorder(true, true),
            "shape.back" => self.reorder(true, false),
            "shape.forward" => self.reorder(false, true),
            "shape.backward" => self.reorder(false, false),
            // These two are menus; run on their own (command search) they show what they need.
            "shape.align" => self.set_status(self.t("arr.need_two")),
            "shape.distribute" => self.set_status(self.t("arr.need_three")),
            "align.left" => self.align(arrange::Align::Left),
            "align.center" => self.align(arrange::Align::Center),
            "align.right" => self.align(arrange::Align::Right),
            "align.top" => self.align(arrange::Align::Top),
            "align.middle" => self.align(arrange::Align::Middle),
            "align.bottom" => self.align(arrange::Align::Bottom),
            "dist.across" => self.distribute(true),
            "dist.up" => self.distribute(false),
            "edit.text" => {
                if let Some(id) = self.selected_shape().map(|s| s.id) {
                    self.start_text_edit(id);
                }
            }
            "edit.paste_here" => {
                let at = self.canvas.menu_at.unwrap_or(self.canvas.view.center);
                self.paste_at = Some(((f64::from(at.0), f64::from(at.1)), f64::INFINITY));
                self.clip_ask = Some(arrange::ClipAsk::Paste);
            }
            "shape.close" => self.close_selected_shapes(),
            "shape.add_to_group" => self.add_to_group(),
            "shape.open_group" => self.open_selected_group(),
            "shape.close_group" => self.close_group_cmd(),
            "shape.remove_from_group" => self.remove_from_group(),
            "shape.array" => self.open_array(),
            "page.duplicate" => self.duplicate_page(self.current),
            "page.move_copy" => self.open_pagemove(self.selected_pages()),
            "page.rotate_left" => self.turn_dlg = Some(pageturn::TurnDlg { left: true }),
            "page.rotate_right" => self.turn_dlg = Some(pageturn::TurnDlg { left: false }),
            "view.turn_left" => self.turn_view(-1),
            "view.turn_right" => self.turn_view(1),
            "view.turn_reset" => self.turn_view(0),
            // Stops at the first and the last page.
            "page.prev" => self.switch_page(self.current.saturating_sub(1)),
            "page.next" => self.switch_page((self.current + 1).min(self.pages.len().saturating_sub(1))),
            "shape.flip_h" => self.flip_selection(true),
            "shape.flip_v" => self.flip_selection(false),
            "shape.rotate_left" => self.turn_selection(90.0),
            "shape.rotate_right" => self.turn_selection(-90.0),
            "shape.rotate_180" => self.turn_selection(180.0),
            "format.fill" | "format.fill_color" => self.open_format(0),
            "format.line" | "format.corners" | "format.line_color" => self.open_format(1),
            "format.text" | "font.color" => self.open_format(2),
            "format.shadow" => self.open_format(3),
            "font.wrap" => {
                let on = self.first_text().is_none_or(|t| t.wrap);
                self.restyle_selected(&|s: &mut style::Style| s.text.wrap = !on);
            }
            "para.left" => self.restyle_selected(&|s: &mut style::Style| s.text.halign = style::HAlign::Left),
            "para.center" => self.restyle_selected(&|s: &mut style::Style| s.text.halign = style::HAlign::Center),
            "para.right" => self.restyle_selected(&|s: &mut style::Style| s.text.halign = style::HAlign::Right),
            "para.top" => self.restyle_selected(&|s: &mut style::Style| s.text.valign = style::VAlign::Top),
            "para.middle" => self.restyle_selected(&|s: &mut style::Style| s.text.valign = style::VAlign::Middle),
            "para.bottom" => self.restyle_selected(&|s: &mut style::Style| s.text.valign = style::VAlign::Bottom),
            "edit.format_painter" => self.start_painter(false),
            "edit.format_painter_keep" => self.start_painter(true),
            "edit.undo" => self.undo(),
            "font.bold" | "font.italic" | "font.underline" => {
                let first = self.first_text().map(|t| (t.bold, t.italic, t.underline));
                if let Some((b, i, u)) = first {
                    match id {
                        "font.bold" => self.restyle_selected(&|s: &mut style::Style| s.text.bold = !b),
                        "font.italic" => self.restyle_selected(&|s: &mut style::Style| s.text.italic = !i),
                        _ => self.restyle_selected(&|s: &mut style::Style| s.text.underline = !u),
                    }
                }
            }
            "font.grow" | "font.shrink" => {
                const SIZES: [f64; 18] = [5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 48.0, 72.0];
                let up = id == "font.grow";
                self.restyle_selected(&|s: &mut style::Style| {
                    let v = s.text.size_pt;
                    s.text.size_pt = if up {
                        SIZES.iter().copied().find(|x| *x > v + 0.01).unwrap_or((v * 1.25).min(500.0))
                    } else {
                        SIZES.iter().rev().copied().find(|x| *x < v - 0.01).unwrap_or((v / 1.25).max(1.0))
                    };
                });
            }
            "edit.redo" => self.redo(),
            "edit.delete" if self.pts_tool && self.pt_sel.is_some() => self.delete_edit_point(),
            "edit.delete" => self.delete_selected_shapes(),
            // Its menu holds just this, so far.
            "edit.select_all" | "edit.select" => self.select_all_shapes(),
            "tools.snap" => self.open_dialog(id),
            "insert.page" => self.add_page(),
            "insert.drawio" => self.insert_drawio(),
            "insert.cad" => self.insert_cad_dialog(),
            "page.frame" => self.open_setup(false),
            "file.properties" => self.props_dlg = Some(self.doc.clone()),
            "file.versions" => self.open_versions(),
            "file.protect" => {
                self.backstage = false;
                if self.protect_win.is_none() {
                    self.protect_win = Some(Default::default());
                }
            }
            "view.zoom_in" => self.zoom_center(1.25),
            "view.zoom_out" => self.zoom_center(0.8),
            "view.zoom_100" => self.canvas.view.zoom = page::ZOOM_100,
            "view.whole_page" => self.canvas.fit = Some(canvas::Fit::WholePage),
            "view.preview" => self.open_preview(),
            "view.page_width" => self.canvas.fit = Some(canvas::Fit::PageWidth),
            "page.orientation" => self.page.landscape = !self.page.landscape,
            "file.page_setup" | "page.size" | "page.scale" | "page.units" => self.open_dialog("file.page_setup"),
            "tools.ruler_grid" | "tools.options" => self.open_dialog(id),
            // The language is chosen in its menu; the command itself only opens it.
            "tools.language" => {}
            other if self.run_text(other) => {}
            other if self.run_sheet(other) => {}
            other if self.run_data(other) => {}
            other if self.run_datax(other) => {}
            other if self.run_op(other) => {}
            _ => self.status = Some(format!("{}: {}", tr(self.lang, id).trim_end_matches('…'), self.t("status.soon"))),
        }
    }

    /// Whether command `id` shows as switched on.
    fn checked(&self, id: &str) -> bool {
        match id {
            "view.ribbon_full" => self.mode == Mode::RibbonFull,
            "view.ribbon_simple" => self.mode == Mode::RibbonSimple,
            "view.classic_menu" => self.mode == Mode::ClassicMenu,
            "view.ribbon_collapse" => self.collapsed,
            "tool.pointer" => self.dims.tool.is_none() && self.cad.tool.is_none() && self.draw_tool.is_none() && self.canvas.tool.is_none() && !self.conn_tool && !self.tb_tool && !self.pts_tool && !self.link_tool && self.opsui.tool.is_none(),
            "tool.rotate" => self.opsui.tool == Some(shapeops::OpTool::Rotate),
            "draw.freeform" => self.opsui.tool == Some(shapeops::OpTool::Freeform),
            "draw.pencil" => self.opsui.tool == Some(shapeops::OpTool::Pencil),
            "tool.stamp" => self.opsui.tool == Some(shapeops::OpTool::Stamp),
            "tool.connection_point" => self.conn_tool,
            "tool.connector" => self.link_tool && !self.link_hop,
            "tool.jump_connector" => self.link_tool && self.link_hop,
            "tool.text_block" => self.tb_tool,
            "tool.edit_points" => self.pts_tool,
            "draw.rectangle" => self.draw_tool == Some(shapes::Kind::Rect),
            "draw.ellipse" => self.draw_tool == Some(shapes::Kind::Ellipse),
            "draw.line" => self.draw_tool == Some(shapes::Kind::Line),
            "tool.text" => self.draw_tool == Some(shapes::Kind::Text),
            "draw.polyline" => self.draw_tool == Some(shapes::Kind::Poly),
            "window.doc_stencil" => self.stencils.show_doc,
            "draw.arc" => self.draw_tool == Some(shapes::Kind::Arc),
            "edit.format_painter" => self.fmt.painter.is_some(),
            "font.wrap" => self.first_text().is_none_or(|t| t.wrap),
            "font.bold" => self.first_text().is_some_and(|t| t.bold),
            "font.italic" => self.first_text().is_some_and(|t| t.italic),
            "font.underline" => self.first_text().is_some_and(|t| t.underline),
            "para.left" | "para.center" | "para.right" => {
                let want = match id {
                    "para.left" => style::HAlign::Left,
                    "para.center" => style::HAlign::Center,
                    _ => style::HAlign::Right,
                };
                self.first_text().is_some_and(|t| t.halign == want)
            }
            "para.top" | "para.middle" | "para.bottom" => {
                let want = match id {
                    "para.top" => style::VAlign::Top,
                    "para.middle" => style::VAlign::Middle,
                    _ => style::VAlign::Bottom,
                };
                self.first_text().is_some_and(|t| t.valign == want)
            }
            _ if self.text_checked(id).is_some() => self.text_checked(id).unwrap_or(false),
            _ if commands::is_toggle(id) => self.toggles.contains(id),
            _ => {
                if let Some(step) = id.strip_prefix("polar.").and_then(|v| v.parse::<u16>().ok()) {
                    step == self.polar_step
                } else if let Some(side) = sidebar::Side::from_cmd(id) {
                    self.bars.bar(side).open
                } else if let Some(c) = sidebar::Content::from_cmd(id) {
                    self.bars.shown(c)
                } else {
                    false
                }
            }
        }
    }

    /// A command button with its tooltip and context menu (Quick Access Toolbar).
    fn button(&mut self, ui: &mut egui::Ui, id: &'static str, look: Look, clicked: &mut Option<String>) -> egui::Response {
        let resp = cmd_button(ui, self.lang, id, look, commands::is_active(id), self.checked(id));
        if id == "page.background" {
            // Picture, PDF page or background sheet behind the page.
            #[cfg(test)]
            self.dropdowns.push((id, resp.rect));
            egui::Popup::menu(&resp).id(resp.id.with("sp_dropdown")).show(|ui| self.background_menu(ui));
        } else if let Some(target) = color_target(id) {
            // A colour button: its menu holds the palette for the selected shapes.
            #[cfg(test)]
            self.dropdowns.push((id, resp.rect));
            egui::Popup::menu(&resp).id(resp.id.with("sp_dropdown")).show(|ui| self.color_menu(ui, target));
        } else if let Some(entries) = commands::submenu(id) {
            // A button with a menu (Ausrichten, Verteilen).
            // Its own id: the quick-access context menu of the button uses the button's id.
            #[cfg(test)]
            self.dropdowns.push((id, resp.rect));
            egui::Popup::menu(&resp).id(resp.id.with("sp_dropdown")).show(|ui| self.menu_entries(ui, entries, clicked));
        } else if resp.clicked() {
            *clicked = Some(id.to_string());
        }
        // Format Painter stays on with a double click.
        if id == "edit.format_painter" && resp.double_clicked() {
            *clicked = Some("edit.format_painter_keep".to_string());
        }
        let in_qat = self.qat.iter().any(|q| q == id);
        let (add, remove) = (self.t("qat.add"), self.t("qat.remove"));
        resp.context_menu(|ui| {
            if !in_qat && ui.button(add).clicked() {
                self.qat.push(id.to_string());
                ui.close();
            }
            if in_qat && ui.button(remove).clicked() {
                self.qat.retain(|q| q != id);
                ui.close();
            }
        });
        resp
    }

    /// Quick Access Toolbar and tab row with command search and help.
    fn header(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        egui::Panel::top("sp_header").frame(egui::Frame::NONE.fill(Color32::from_rgb(243, 243, 243)).inner_margin(egui::Margin::symmetric(6, 2))).show(
            ui,
            |ui| {
                // Quick Access Toolbar
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let qat: Vec<String> = self.qat.clone();
                    for id in &qat {
                        if let Some(cmd) = commands::find(id) {
                            self.button(ui, cmd.id, Look::Icon, clicked);
                        }
                    }
                    let customize = widgets::icon_button(ui, "settings", true).on_hover_text(self.t("qat.customize"));
                    let lang = self.lang;
                    egui::Popup::menu(&customize).show(|ui| {
                        ui.label(egui::RichText::new(tr(lang, "qat.customize")).strong());
                        for id in commands::QAT_OFFER {
                            let mut on = self.qat.iter().any(|q| q == id);
                            if ui.checkbox(&mut on, tr(lang, id)).changed() {
                                if on {
                                    self.qat.push((*id).to_string());
                                } else {
                                    self.qat.retain(|q| q != id);
                                }
                            }
                        }
                    });
                    ui.add_space(8.0);
                    let name = format!("{}{}", self.doc_name(), if self.files.dirty { "*" } else { "" });
                    ui.label(egui::RichText::new(name).color(Color32::from_gray(90))).on_hover_text(self.files.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                    // The command search in the middle of the bar.
                    let w = 260.0;
                    let mid = ui.max_rect().center().x;
                    let gap = mid - w / 2.0 - ui.cursor().min.x;
                    if gap > 0.0 {
                        ui.add_space(gap);
                    }
                    self.search_box(ui, clicked, w);
                });
                // Tabs
                ui.horizontal(|ui| {
                    let file = egui::Button::new(egui::RichText::new(self.t("tab.file")).color(Color32::WHITE)).fill(accent());
                    if ui.add(file).clicked() {
                        self.backstage = !self.backstage;
                        if self.backstage {
                            self.load_recent();
                        }
                    }
                    for (i, tab) in commands::TABS.iter().enumerate() {
                        if !self.tab_shown(tab) {
                            continue;
                        }
                        let selected = i == self.tab && !self.backstage && !self.collapsed;
                        let r = ui.selectable_label(selected, self.t(tab.title));
                        if r.double_clicked() {
                            self.collapsed = !self.collapsed;
                            self.tab = i;
                            self.backstage = false;
                        } else if r.clicked() {
                            self.tab = i;
                            self.backstage = false;
                            self.collapsed = false;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let help = ui.add(egui::Button::new("?").frame(false)).on_hover_text(self.t("help.button"));
                        let lang = self.lang;
                        egui::Popup::menu(&help).show(|ui| {
                            for id in ["help.manual", "help.commands", "help.formulas", "help.updates", "help.about"] {
                                let r = cmd_button(ui, lang, id, Look::Menu, commands::is_active(id), false);
                                if r.clicked() {
                                    *clicked = Some(id.to_string());
                                    ui.close();
                                }
                            }
                        });
                        let chevron = if self.collapsed { "chevron-down" } else { "chevron-up" };
                        let tip = if self.collapsed { format!("{} (Strg+F1)", self.t("ribbon.expand")) } else { format!("{} (Strg+F1)", self.t("view.ribbon_collapse")) };
                        if widgets::icon_button(ui, chevron, true).on_hover_text(tip).clicked() {
                            self.collapsed = !self.collapsed;
                        }
                    });
                });
            },
        );
    }

    fn search_box(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>, width: f32) {
        let edit = egui::TextEdit::singleline(&mut self.search).hint_text(tr(self.lang, "search.hint").to_string()).desired_width(width);
        let r = ui.add(edit);
        if self.search.trim().is_empty() {
            return;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.search.clear();
            return;
        }
        let hits = search(self.lang, &self.search, 12);
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if enter && let Some(first) = hits.first() {
            *clicked = Some(first.to_string());
            self.search.clear();
            return;
        }
        let lang = self.lang;
        let mut chosen = None;
        egui::Area::new(egui::Id::new("sp_search_hits")).order(egui::Order::Foreground).fixed_pos(r.rect.left_bottom() + vec2(0.0, 2.0)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(240.0);
                if hits.is_empty() {
                    ui.label(egui::RichText::new(tr(lang, "search.none")).weak());
                }
                for id in &hits {
                    if cmd_button(ui, lang, id, Look::Menu, commands::is_active(id), false).clicked() {
                        chosen = Some(id.to_string());
                    }
                }
            });
        });
        if let Some(id) = chosen {
            *clicked = Some(id);
            self.search.clear();
        }
    }

    /// The CAD tab is only there when it is switched on (Ansicht › CAD-Bereich).
    pub(crate) fn tab_shown(&self, tab: &commands::Tab) -> bool {
        tab.title != "tab.cad" || self.toggles.contains("view.cad_tab")
    }

    fn ribbon(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        let Some(tab) = commands::TABS.get(self.tab).or_else(|| commands::TABS.first()) else { return };
        let simple = self.mode == Mode::RibbonSimple;
        egui::Panel::top("sp_ribbon").frame(egui::Frame::NONE.fill(Color32::from_rgb(250, 250, 250)).inner_margin(egui::Margin::symmetric(6, 4))).show(ui, |ui| {
            let _out = egui::ScrollArea::horizontal().id_salt(("sp_ribbon_scroll", self.tab, simple)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (gi, group) in tab.groups.iter().enumerate() {
                        if gi > 0 {
                            ui.separator();
                        }
                        let _r = ui.scope(|ui| {
                            if simple {
                                self.group_simple(ui, group, clicked);
                            } else {
                                self.group_full(ui, group, clicked);
                            }
                        });
                        #[cfg(test)]
                        self.group_w.push((group.title, _r.response.rect.width()));
                    }
                });
            });
            #[cfg(test)]
            {
                self.ribbon_w = _out.content_size.x;
            }
        });
    }

    fn group_full(&mut self, ui: &mut egui::Ui, group: &commands::Group, clicked: &mut Option<String>) {
        ui.vertical(|ui| {
            let top = ui.horizontal_top(|ui| {
                ui.set_min_height(70.0);
                for item in group.items {
                    self.item_full(ui, item, clicked);
                }
            });
            // As wide as the wider of the buttons and the title.
            let title = ui.painter().layout_no_wrap(self.t(group.title), FontId::proportional(10.5), Color32::from_gray(110));
            let w = top.response.rect.width().max(title.size().x + 8.0).max(40.0);
            let (rect, _) = ui.allocate_exact_size(vec2(w, 14.0), Sense::hover());
            ui.painter().galley(rect.center() - title.size() / 2.0, title, Color32::from_gray(110));
        });
    }

    fn item_full(&mut self, ui: &mut egui::Ui, item: &Item, clicked: &mut Option<String>) {
        match item {
            Item::Large(id) => {
                self.button(ui, *id, Look::Large, clicked);
            }
            Item::Small(list) => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for id in *list {
                        self.button(ui, *id, Look::Small, clicked);
                    }
                });
            }
            Item::Icons(list) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    for id in *list {
                        self.button(ui, *id, Look::Icon, clicked);
                    }
                });
            }
            Item::IconRows(rows) => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for row in *rows {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 1.0;
                            for id in *row {
                                self.button(ui, *id, Look::Icon, clicked);
                            }
                        });
                    }
                });
            }
            Item::Combo(id, value, width) => self.combo(ui, id, value, *width),
            Item::Language => {
                let r = self.button(ui, "tools.language", Look::Large, clicked);
                self.language_menu(&r);
            }
            Item::Stack(rows) => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for row in *rows {
                        ui.horizontal(|ui| {
                            for it in *row {
                                self.item_full(ui, it, clicked);
                            }
                        });
                    }
                });
            }
        }
    }

    fn group_simple(&mut self, ui: &mut egui::Ui, group: &commands::Group, clicked: &mut Option<String>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for item in group.items {
                self.item_simple(ui, item, clicked);
            }
        });
    }

    fn item_simple(&mut self, ui: &mut egui::Ui, item: &Item, clicked: &mut Option<String>) {
        match item {
            Item::Large(id) => {
                self.button(ui, *id, Look::Small, clicked);
            }
            Item::Small(list) | Item::Icons(list) => {
                for id in *list {
                    self.button(ui, *id, if matches!(item, Item::Icons(_)) { Look::Icon } else { Look::Small }, clicked);
                }
            }
            Item::IconRows(rows) => {
                for row in *rows {
                    for id in *row {
                        self.button(ui, *id, Look::Icon, clicked);
                    }
                }
            }
            Item::Combo(id, value, width) => self.combo(ui, id, value, width * 0.8),
            Item::Language => {
                let r = self.button(ui, "tools.language", Look::Small, clicked);
                self.language_menu(&r);
            }
            Item::Stack(rows) => {
                for it in rows.iter().flat_map(|r| r.iter()) {
                    self.item_simple(ui, it, clicked);
                }
            }
        }
    }

    /// Font name or font size of the selected shapes; `value` is shown without a selection.
    fn combo(&mut self, ui: &mut egui::Ui, id: &str, value: &str, width: f32) {
        if id.starts_with("style.") {
            self.style_combo(ui, id, width);
            return;
        }
        let t = self.first_text();
        let mut pick: Option<Box<dyn Fn(&mut style::Style)>> = None;
        let lang = self.lang;
        ui.add_enabled_ui(t.is_some(), |ui| {
            let combo = egui::ComboBox::from_id_salt(("sp_combo", id)).width(width);
            if id == "font.name" {
                let shown = match &t {
                    Some(t) if t.font.is_empty() => self.builtin_font(),
                    Some(t) => t.font.clone(),
                    None => value.to_string(),
                };
                let names = self.fonts.names();
                combo.height(320.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(t.as_ref().is_some_and(|t| t.font.is_empty()), self.builtin_font()).clicked() {
                        pick = Some(Box::new(|s: &mut style::Style| s.text.font.clear()));
                    }
                    for n in names {
                        if ui.selectable_label(t.as_ref().is_some_and(|t| t.font == n), &n).clicked() {
                            pick = Some(Box::new(move |s: &mut style::Style| s.text.font = n.clone()));
                        }
                    }
                });
            } else {
                let cur = t.as_ref().map(|t| t.size_pt);
                let shown = cur.map_or_else(|| value.to_string(), |v| format!("{} pt", (v * 10.0).round() / 10.0));
                combo.selected_text(shown).show_ui(ui, |ui| {
                    for z in format::SIZES {
                        if ui.selectable_label(cur.is_some_and(|c| (c - z).abs() < 0.01), format!("{z} pt")).clicked() {
                            pick = Some(Box::new(move |s: &mut style::Style| s.text.size_pt = z));
                        }
                    }
                });
            }
        })
        .response
        .on_hover_text(self.t(id));
        if let Some(f) = pick {
            self.restyle_selected(&*f);
        }
    }

    /// The language menu under the language button.
    fn language_menu(&mut self, button: &egui::Response) {
        let (de, en) = (self.t("lang.de"), self.t("lang.en"));
        egui::Popup::menu(button).show(|ui| {
            if ui.radio_value(&mut self.lang, Lang::De, de).clicked() {
                ui.close();
            }
            if ui.radio_value(&mut self.lang, Lang::En, en).clicked() {
                ui.close();
            }
        });
    }

    fn classic_menu(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        egui::Panel::top("sp_menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                for (title, entries) in commands::MENUS {
                    ui.menu_button(self.t(title), |ui| self.menu_entries(ui, entries, clicked));
                }
            });
        });
    }

    fn menu_entries(&mut self, ui: &mut egui::Ui, entries: &[MenuEntry], clicked: &mut Option<String>) {
        for e in entries {
            match e {
                MenuEntry::Separator => {
                    ui.separator();
                }
                MenuEntry::Cmd(id) => {
                    let r = cmd_button(ui, self.lang, id, Look::Menu, commands::is_active(id), self.checked(id));
                    if r.clicked() {
                        *clicked = Some((*id).to_string());
                        ui.close();
                    }
                }
                MenuEntry::Sub(title, sub) => {
                    ui.menu_button(self.t(title), |ui| self.menu_entries(ui, sub, clicked));
                }
                MenuEntry::Language => {
                    ui.menu_button(self.t("tools.language"), |ui| {
                        let (de, en) = (self.t("lang.de"), self.t("lang.en"));
                        if ui.radio_value(&mut self.lang, Lang::De, de).clicked() {
                            ui.close();
                        }
                        if ui.radio_value(&mut self.lang, Lang::En, en).clicked() {
                            ui.close();
                        }
                    });
                }
            }
        }
    }

    fn classic_toolbar(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        egui::Panel::top("sp_toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for entry in commands::CLASSIC_TOOLBAR {
                    match entry {
                        Some(id) => {
                            self.button(ui, *id, Look::Icon, clicked);
                        }
                        None => {
                            ui.separator();
                        }
                    }
                }
            });
        });
    }

    fn backstage_page(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        egui::Panel::left("sp_backstage").exact_size(290.0).frame(egui::Frame::NONE.fill(accent()).inner_margin(egui::Margin::same(8))).show(ui, |ui| {
            ui.visuals_mut().override_text_color = Some(Color32::WHITE);
            if widgets::icon_button(ui, "arrow-left", true).on_hover_text(self.t("backstage.back")).clicked() {
                self.backstage = false;
            }
            ui.add_space(8.0);
            // On a low screen the last entries would else be out of reach.
            egui::ScrollArea::vertical().id_salt("sp_backstage_list").show(ui, |ui| {
                for entry in commands::BACKSTAGE {
                    match entry {
                        Some(id) => {
                            let r = cmd_button(ui, self.lang, id, Look::Backstage, commands::is_active(id), false);
                            if r.clicked() {
                                *clicked = Some((*id).to_string());
                            }
                        }
                        None => {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        }
                    }
                }
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::WHITE).inner_margin(egui::Margin::same(24))).show(ui, |ui| {
            let page = self.files.page;
            if let Some(a) = self.file_page_ui(ui, page) {
                self.file_act(a);
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let mut clicked: Option<String> = None;
        egui::Panel::bottom("sp_status").exact_size(26.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                // The right side (switches, zoom, gear) is laid out first so it always keeps its
                // room; the left side gets what is left, and a long message is cut off with "…"
                // (the whole text shows as a tooltip).
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    self.status_customize(ui);
                    self.zoom_control(ui, &mut clicked);
                    ui.separator();
                    let shown: Vec<String> = self.status_toggles.iter().rev().cloned().collect();
                    for id in &shown {
                        let Some(cmd) = commands::find(id) else { continue };
                        self.status_toggle(ui, cmd.id, &mut clicked);
                    }
                    ui.separator();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        self.status_left(ui, &mut clicked);
                    });
                });
            });
        });
        if let Some(id) = clicked {
            self.run(&id);
        }
    }

    /// The left part of the status bar: message, sheet, paper and measures.
    fn status_left(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        let msg = self.status.clone().unwrap_or_else(|| self.t("status.ready"));
        // The message gets at most 40 % of the room (at least 120 px) so the values
        // after it stay visible.
        let room = (ui.available_width() * 0.4).max(120.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.add(egui::Label::new(msg).truncate());
        });
        ui.separator();
        let sheet = format!("{} {}", self.t("page.prefix"), self.page_info().sheet);
        if ui.add(egui::Label::new(sheet).sense(egui::Sense::click())).on_hover_text(self.t("page.frame")).clicked() {
            *clicked = Some("page.frame".to_string());
        }
        ui.separator();
        let paper = self.paper_text();
        if ui.add(egui::Label::new(paper).sense(egui::Sense::click())).on_hover_text(self.t("file.page_setup")).clicked() {
            *clicked = Some("file.page_setup".to_string());
        }
        if self.show_measures {
            ui.separator();
            let unit = self.page.unit;
            let (x, y) = match self.canvas.cursor {
                Some((x, y)) => (
                    num_text(self.page.show_coord(x, false), unit.decimals(), self.lang),
                    num_text(self.page.show_coord(y, true), unit.decimals(), self.lang),
                ),
                None => ("–".to_string(), "–".to_string()),
            };
            let sym = unit.symbol();
            // Blue on the sheet, red beside it (1.22.9).
            let (pw, ph) = self.page.size_mm();
            let on_sheet = self.canvas.cursor.map(|(x, y)| (-1e-3..=pw + 1e-3).contains(&x) && (-1e-3..=ph + 1e-3).contains(&y));
            let text = egui::RichText::new(format!("X: {x} {sym}   Y: {y} {sym}")).monospace();
            ui.label(match on_sheet {
                Some(true) => text.color(accent()),
                Some(false) => text.color(Color32::from_rgb(190, 50, 30)),
                None => text,
            })
            .on_hover_text(self.t("sb.pos_hint"));
            // Values of the selected shape.
            let w = |id: &str| tr(self.lang, id).to_string();
            let text = match self.selected_shape() {
                Some(sh) => {
                    let len = |v: f64| num_text(self.page.to_drawing(v as f32) / unit.mm(), unit.decimals(), self.lang);
                    let (x0, y0, x1, y1) = sh.bounds();
                    let cx = |v: f64| num_text(self.page.show_coord(v as f32, false), unit.decimals(), self.lang);
                    let cy = |v: f64| num_text(self.page.show_coord(v as f32, true), unit.decimals(), self.lang);
                    if sh.is_open() || sh.link.is_some() {
                        // Lines: where they begin and end, and how far that is.
                        let (a, b) = sizepos::ends_of(sh);
                        let d = (b.0 - a.0, b.1 - a.1);
                        let mut t = format!("{} {} / {}  {} {} / {}  Δ {} / {}", w("sb.begin"), cx(a.0), cy(a.1), w("sb.end"), cx(b.0), cy(b.1), len(d.0), len(d.1));
                        if sh.kind == shapes::Kind::Line {
                            t.push_str(&format!("  {} {}  {} {}°", w("sb.length"), len(sh.w), w("sb.angle"), num_text(sh.angle as f32, 1, self.lang)));
                        }
                        t
                    } else {
                    format!(
                        "{} {}  {} {}  {} {}°  ·  {} {}  {} {}  {} {}  {} {}",
                        w("sb.width"),
                        len(sh.w),
                        w("sb.height"),
                        len(sh.h),
                        w("sb.angle"),
                        num_text(sh.angle as f32, 1, self.lang),
                        w("sb.left"),
                        cx(x0),
                        w("sb.right"),
                        cx(x1),
                        w("sb.top"),
                        cy(y1),
                        w("sb.bottom"),
                        cy(y0)
                    )
                    }
                }
                None if self.sel.len() > 1 => format!("{} {}", self.sel.len(), w("sb.selected")),
                None => format!("{} –  {} –  {} –", w("sb.width"), w("sb.height"), w("sb.angle")),
            };
            // Cut off with "…" where the switches begin; the tooltip (egui's own) has all of it.
            ui.add(egui::Label::new(egui::RichText::new(text).monospace().weak()).truncate());
        }
    }

    /// One status bar switch: click toggles, right-click offers its options and settings.
    fn status_toggle(&mut self, ui: &mut egui::Ui, id: &'static str, clicked: &mut Option<String>) {
        let on = self.checked(id);
        let resp = cmd_button(ui, self.lang, id, Look::Icon, true, on);
        if resp.clicked() {
            *clicked = Some(id.to_string());
        }
        let lang = self.lang;
        resp.context_menu(|ui| {
            ui.label(egui::RichText::new(tr(lang, id)).strong());
            ui.separator();
            for opt in commands::toggle_options(id) {
                let r = cmd_button(ui, lang, opt, Look::Menu, true, self.checked(opt));
                if r.clicked() {
                    self.run(opt);
                }
            }
            if !commands::toggle_options(id).is_empty() {
                ui.separator();
            }
            let settings = commands::toggle_settings(id);
            if cmd_button(ui, lang, settings, Look::Menu, commands::is_active(settings), false).clicked() {
                *clicked = Some(settings.to_string());
                ui.close();
            }
        });
    }

    /// The gear at the right end of the status bar: which switches and values it shows.
    fn status_customize(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let r = widgets::icon_button(ui, "settings", true).on_hover_text(tr(lang, "sb.customize"));
        egui::Popup::menu(&r).show(|ui| {
            ui.label(egui::RichText::new(tr(lang, "sb.customize")).strong());
            ui.checkbox(&mut self.show_measures, tr(lang, "sb.measures"));
            ui.separator();
            for id in commands::STATUS_TOGGLES {
                let mut on = self.status_toggles.iter().any(|t| t == id);
                if ui.checkbox(&mut on, tr(lang, id)).changed() {
                    if on {
                        // Keep the order of STATUS_TOGGLES.
                        self.status_toggles.push((*id).to_string());
                        self.status_toggles.sort_by_key(|t| commands::STATUS_TOGGLES.iter().position(|s| s == t).unwrap_or(usize::MAX));
                    } else {
                        self.status_toggles.retain(|t| t != id);
                    }
                }
            }
        });
    }

    /// "A4 quer · 1:1 · mm" for the status bar.
    fn paper_text(&self) -> String {
        let p = &self.page;
        let format = if p.format == page::PaperFormat::Custom {
            let (w, h) = p.size_mm();
            format!("{} × {} mm", page::trim_num(w), page::trim_num(h))
        } else {
            format!("{} {}", p.format.name(), self.t(if p.landscape { "dlg.landscape_short" } else { "dlg.portrait_short" }))
        };
        format!("{format} · {} · {}", p.scale_text(), p.unit.symbol())
    }

    /// Zoom slider with percent and the fit buttons, right in the status bar (right to left).
    fn zoom_control(&mut self, ui: &mut egui::Ui, clicked: &mut Option<String>) {
        let lang = self.lang;
        if widgets::icon_button(ui, commands::icon("view.preview"), true).on_hover_text(tr(lang, "view.preview")).clicked() {
            *clicked = Some("view.preview".to_string());
        }
        if widgets::icon_button(ui, commands::icon("view.whole_page"), true).on_hover_text(tr(lang, "view.whole_page")).clicked() {
            *clicked = Some("view.whole_page".to_string());
        }
        if widgets::icon_button(ui, commands::icon("view.zoom_in"), true).on_hover_text(tr(lang, "view.zoom_in")).clicked() {
            *clicked = Some("view.zoom_in".to_string());
        }
        let mut pct = self.canvas.view.percent();
        let slider = egui::Slider::new(&mut pct, 1.0..=10_000.0).logarithmic(true).show_value(false);
        if ui.add_sized([110.0, 18.0], slider).on_hover_text(tr(lang, "sb.zoom")).changed() {
            let target = (pct / 100.0 * page::ZOOM_100).clamp(page::ZOOM_MIN, page::ZOOM_MAX);
            let factor = target / self.canvas.view.zoom.max(page::ZOOM_MIN);
            self.zoom_center(factor);
        }
        if widgets::icon_button(ui, commands::icon("view.zoom_out"), true).on_hover_text(tr(lang, "view.zoom_out")).clicked() {
            *clicked = Some("view.zoom_out".to_string());
        }
        let label = format!("{} %", page::trim_num(self.canvas.view.percent().round()));
        if ui.add(egui::Button::new(label).small().frame(false)).on_hover_text(tr(lang, "view.zoom_100")).clicked() {
            *clicked = Some("view.zoom_100".to_string());
        }
    }

    fn about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let lang = self.lang;
        let t = |id: &str| tr(lang, id).to_string();
        let version = self.version.clone();
        let mut open = true;
        let mut close = false;
        egui::Window::new(t("about.title")).id(egui::Id::new("sp_about")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.heading("ShapePilot");
            ui.label(t("about.tagline"));
            // "1.0.0 (<commit>)": the number, and the build in small letters (not for own builds).
            let (number, build) = match version.split_once(" (") {
                Some((n, b)) => (n.to_string(), b.trim_end_matches(')').chars().take(7).collect::<String>()),
                None => (version.clone(), String::new()),
            };
            ui.label(format!("{} {number}", t("about.version")));
            if !build.is_empty() && build != "dev" {
                ui.label(egui::RichText::new(format!("Build {build}")).small().weak());
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new(t("about.based_on")).small());
            ui.label(egui::RichText::new(t("about.icons")).small());
            ui.label(egui::RichText::new(t("about.license")).small());
            ui.add_space(6.0);
            if ui.button(t("about.close")).clicked() {
                close = true;
            }
        });
        self.show_about = open && !close;
    }
}

/// Commands whose text (in either language) or id contains `query`, ignoring case; the ones that
/// start with it first. At most `max`.
pub fn search(lang: Lang, query: &str, max: usize) -> Vec<&'static str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let text = |id: &str| tr(lang, id).to_lowercase();
    let other = |id: &str| tr(if lang == Lang::De { Lang::En } else { Lang::De }, id).to_lowercase();
    let mut starts = Vec::new();
    let mut contains = Vec::new();
    for c in commands::COMMANDS {
        let (a, b) = (text(c.id), other(c.id));
        if a.starts_with(&q) {
            starts.push(c.id);
        } else if a.contains(&q) || b.contains(&q) {
            contains.push(c.id);
        }
    }
    starts.extend(contains);
    starts.truncate(max);
    starts
}

/// A length in millimetres with one decimal, with a decimal comma in German.
pub fn mm_text(v: f32, lang: Lang) -> String {
    num_text(v, 1, lang)
}

/// A number with `decimals` decimals, with a decimal comma in German.
pub fn num_text(v: f32, decimals: usize, lang: Lang) -> String {
    let v = if v.abs() < 0.5 * 10f32.powi(-(decimals as i32)) { 0.0 } else { v };
    let s = format!("{v:.decimals$}");
    match lang {
        Lang::De => s.replace('.', ","),
        Lang::En => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_comma_in_german() {
        assert_eq!(mm_text(12.34, Lang::De), "12,3");
        assert_eq!(mm_text(12.34, Lang::En), "12.3");
        assert_eq!(num_text(-0.0001, 2, Lang::De), "0,00");
        assert_eq!(num_text(1.23456, 3, Lang::En), "1.235");
    }

    #[test]
    fn settings_round_trip_and_ignore_junk() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.mode = Mode::RibbonSimple;
        a.collapsed = true;
        a.qat = vec!["file.save".into(), "view.zoom_in".into()];
        let mut b = ShapeApp::new("x", Lang::De);
        b.apply_settings(&a.settings());
        assert_eq!((b.mode, b.collapsed, b.qat.clone()), (Mode::RibbonSimple, true, a.qat.clone()));
        b.apply_settings("mode=menu;qat=no.such,file.open;junk;x=y");
        assert_eq!((b.mode, b.qat.clone()), (Mode::ClassicMenu, vec!["file.open".to_string()]));
    }

    #[test]
    fn search_finds_in_both_languages() {
        assert_eq!(search(Lang::De, "rechteck", 5), vec!["draw.rectangle"]);
        assert!(search(Lang::De, "rectangle", 5).contains(&"draw.rectangle"));
        assert!(search(Lang::En, "Speichern", 5).contains(&"file.save"));
        assert!(search(Lang::De, "   ", 5).is_empty());
        assert!(search(Lang::De, "e", 3).len() <= 3);
    }

    #[test]
    fn switches_toggle_and_persist() {
        let mut a = ShapeApp::new("x", Lang::De);
        assert!(a.checked("snap.enabled") && a.checked("view.grid") && !a.checked("draw.ortho"));
        a.run("draw.ortho");
        a.run("snap.enabled");
        a.run("polar.45");
        a.run("dock.right");
        a.run("dock.left");
        a.run("window.pan_zoom");
        assert!(a.checked("draw.ortho") && !a.checked("snap.enabled") && a.checked("polar.45") && a.checked("draw.polar"));
        assert!(a.checked("dock.right") && !a.checked("dock.left"));
        assert!(a.checked("window.pan_zoom") && a.checked("window.size_position") && !a.checked("window.stencils"));
        a.status_toggles.retain(|t| t != "draw.polar");
        a.show_measures = false;
        let mut b = ShapeApp::new("x", Lang::De);
        b.apply_settings(&a.settings());
        assert_eq!(b.toggles, a.toggles);
        assert_eq!((b.polar_step, b.show_measures), (45, false));
        assert_eq!(b.bars.bars, a.bars.bars);
        assert_eq!(b.status_toggles, a.status_toggles);
        b.apply_settings("toggles=snap.enabled,file.save,junk;polar=7;dock=x");
        // Settings from before 0.4 know nothing of the newer switches: those start switched on.
        assert!(b.toggles.contains("snap.enabled") && !b.toggles.contains("file.save"));
        assert!(b.toggles.contains("view.rulers") && b.toggles.contains("view.clines"));
        assert!(!b.toggles.contains("view.grid"));
        b.apply_settings(&format!("toggles=snap.enabled;seen={};objsnap=1", commands::all_toggles().join(",")));
        assert_eq!(b.toggles.len(), 1);
        // Settings from before 0.5 get snapping to shape points switched on once.
        b.apply_settings(&format!("toggles=snap.enabled;seen={}", commands::all_toggles().join(",")));
        assert!(b.toggles.contains("snap.to_vertices") && b.toggles.contains("snap.to_geometry"));
        assert_eq!(b.polar_step, 45);
    }

    #[test]
    fn display_commands_switch_modes() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.run("view.ribbon_collapse");
        assert!(a.collapsed);
        a.run("view.classic_menu");
        assert_eq!(a.mode, Mode::ClassicMenu);
        a.run("view.ribbon_collapse");
        assert!(a.collapsed, "no collapsing in the classic menu");
        a.run("view.ribbon_simple");
        assert_eq!(a.mode, Mode::RibbonSimple);
        a.run("draw.arc");
        assert!(a.status.is_some());
        a.run("draw.rectangle");
        assert!(a.checked("draw.rectangle") && !a.checked("tool.pointer"));
        a.run("file.exit");
        assert!(a.requests.quit);
    }

    #[test]
    fn view_and_page_commands() {
        let mut a = ShapeApp::new("x", Lang::De);
        let z = a.canvas.view.zoom;
        a.run("view.zoom_in");
        assert!(a.canvas.view.zoom > z);
        a.run("view.zoom_100");
        assert_eq!(a.canvas.view.zoom, page::ZOOM_100);
        a.run("page.orientation");
        assert_eq!(a.page.size_mm(), (210.0, 297.0));
        a.run("tools.ruler_grid");
        assert!(matches!(&a.dialog, Some(dialogs::Dialog::Settings(s)) if s.tab == dialogs::Tab::Drawing && s.jump == Some("grid")));
        a.run("tools.options");
        assert!(matches!(&a.dialog, Some(dialogs::Dialog::Settings(s)) if s.tab == dialogs::Tab::General));
        a.run("file.page_setup");
        assert!(matches!(&a.dialog, Some(dialogs::Dialog::Settings(s)) if s.jump == Some("page")));
        a.run("tools.snap");
        assert!(matches!(&a.dialog, Some(dialogs::Dialog::Settings(s)) if s.tab == dialogs::Tab::Tools));
        a.rot_step = 22.5;
        a.wheel = Wheel::Visio;
        let mut b = ShapeApp::new("x", Lang::De);
        b.apply_settings(&a.settings());
        assert_eq!(b.wheel, Wheel::Visio);
        assert_eq!(b.rot_step, 22.5);
        // The Settings window takes over language, step, page and drawing language.
        a.open_settings(dialogs::Tab::General, None);
        if let Some(dialogs::Dialog::Settings(st)) = &a.dialog {
            let mut st = (**st).clone();
            st.lang = Lang::En;
            st.rot_step = 30.0;
            st.page.scale = (1.0, 50.0);
            st.english = !a.doc.english;
            let before = a.doc.english;
            a.apply_settings_edit(&st);
            assert_eq!((a.lang, a.rot_step, a.page.scale), (Lang::En, 30.0, (1.0, 50.0)));
            assert_ne!(a.doc.english, before);
        } else {
            panic!("no settings window");
        }
        a.default_page.scale = (1.0, 100.0);
        let mut c = ShapeApp::new("x", Lang::De);
        c.apply_default_page(&a.default_page_json());
        assert_eq!(c.page.scale, (1.0, 100.0));
        c.apply_default_page("junk");
        assert_eq!(c.default_page.scale, (1.0, 100.0));
    }
}
