//! ShapePilot and the system: the question about file types at the first start, the update check
//! with its windows, and the command reference (Hilfe › Befehlsreferenz).

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;

use egui::{Color32, RichText};

use crate::filetypes::{self, Install};
use crate::i18n::{Lang, tr};
use crate::updates::{self, Download, Msg, OldFile, Release};
use crate::{ShapeApp, commands};

/// Whether the file types were registered from ShapePilot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Assoc {
    /// Not asked yet.
    #[default]
    Unasked,
    Yes,
    No,
}

impl Assoc {
    fn code(self) -> &'static str {
        match self {
            Assoc::Unasked => "",
            Assoc::Yes => "yes",
            Assoc::No => "no",
        }
    }
    fn from_code(s: &str) -> Assoc {
        match s {
            "yes" => Assoc::Yes,
            "no" => Assoc::No,
            _ => Assoc::Unasked,
        }
    }
}

/// What ShapePilot keeps about the system and shows in its windows.
#[derive(Default)]
pub struct Sys {
    pub assoc: Assoc,
    pub assoc_visio: bool,
    /// The question about file types is shown.
    pub assoc_ask: bool,
    pub upd_mode: updates::Mode,
    pub upd_old: OldFile,
    /// Day of the last automatic check (days since 1970).
    pub upd_last: u64,
    /// A version not to offer by itself any more.
    pub upd_skip: String,
    /// Check by itself once the window has been there a few seconds.
    upd_pending: bool,
    /// Hilfe › Nach Updates suchen… was chosen.
    pub upd_request: bool,
    /// A running check, and whether it was asked for.
    check: Option<(Receiver<Msg>, bool)>,
    /// A newer release to offer.
    offer: Option<Release>,
    download: Option<Download>,
    /// A message window (title id, text).
    note: Option<(&'static str, String)>,
    /// The old AppImage, when asking what to do with it.
    old_ask: Option<PathBuf>,
    /// The new program or setup, when asking whether to start it now.
    launch_ask: Option<PathBuf>,
    /// Start this program when the window closes (set when the user agreed).
    pub launch: Option<PathBuf>,
    pub cmdref: bool,
    /// The help window is open and was asked for again.
    pub help_show: bool,
    pub cmdref_q: String,
    /// Tab of the help window: 0 = Befehle, 1 = Formeln.
    pub help_tab: u8,
    /// The command or formula entry to scroll to once.
    pub help_focus: String,
    /// The key of the help (F1) was pressed: help for what is under the pointer.
    pub f1: bool,
    /// The chapter shown in the manual tab.
    pub book_chapter: usize,
    /// Saving or printing the manual covers only the chapter shown (else all of it).
    pub book_one: bool,
}

impl Sys {
    /// The parts to store with the settings.
    pub fn settings(&self) -> String {
        format!(
            "assoc={};assocvisio={};upd={};updold={};updlast={};updskip={}",
            self.assoc.code(),
            u8::from(self.assoc_visio),
            self.upd_mode.code(),
            self.upd_old.code(),
            self.upd_last,
            self.upd_skip.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect::<String>()
        )
    }

    /// Take over one stored part; false when it is not one of these.
    pub fn apply(&mut self, k: &str, v: &str) -> bool {
        match k {
            "assoc" => self.assoc = Assoc::from_code(v),
            "assocvisio" => self.assoc_visio = v == "1",
            "upd" => self.upd_mode = updates::Mode::from_code(v),
            "updold" => self.upd_old = OldFile::from_code(v),
            "updlast" => self.upd_last = v.parse().unwrap_or(0),
            "updskip" => self.upd_skip = v.to_string(),
            _ => return false,
        }
        true
    }
}

impl ShapeApp {
    /// At the start of the program (the host calls it; tests don't): ask about the file types once,
    /// follow a moved or updated AppImage, and plan the update check.
    pub fn start_system(&mut self) {
        let german = self.lang == Lang::De;
        match self.sys.assoc {
            Assoc::Unasked => self.sys.assoc_ask = filetypes::ask_at_start(),
            Assoc::Yes => {
                filetypes::follow_program(self.sys.assoc_visio, german);
            }
            Assoc::No => {}
        }
        self.sys.upd_pending = match self.sys.upd_mode {
            updates::Mode::Off => false,
            updates::Mode::Start => true,
            updates::Mode::Daily => self.sys.upd_last != updates::today(),
        };
    }

    /// Hilfe › Nach Updates suchen…
    pub(crate) fn check_updates_now(&mut self, ctx: &egui::Context) {
        if self.sys.check.is_none() && self.sys.download.is_none() {
            self.sys.check = Some((updates::start_check(ctx), true));
            self.set_status(self.t("upd.checking"));
        }
    }

    /// Register the file types now (question or settings); the result in the status bar.
    pub(crate) fn register_types(&mut self) {
        match filetypes::register(self.sys.assoc_visio, self.lang == Lang::De) {
            Ok(()) => {
                self.sys.assoc = Assoc::Yes;
                self.set_status(self.t("assoc.done"));
            }
            Err(e) => self.sys.note = Some(("assoc.title", format!("{}\n{e}", self.t("assoc.failed")))),
        }
    }

    pub(crate) fn unregister_types(&mut self) {
        match filetypes::unregister() {
            Ok(()) => {
                self.sys.assoc = Assoc::No;
                self.set_status(self.t("assoc.removed"));
            }
            Err(e) => self.sys.note = Some(("assoc.title", format!("{}\n{e}", self.t("assoc.failed")))),
        }
    }

    /// The settings section "Dateitypen".
    pub(crate) fn assoc_settings_ui(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        if !filetypes::can_register() {
            ui.label(tr(lang, if filetypes::install() == Install::WinSetup { "assoc.by_setup" } else { "assoc.not_here" }));
            return;
        }
        let state = match (self.sys.assoc, filetypes::registered_program()) {
            (_, Some(p)) => format!("{} {}", tr(lang, "assoc.state_yes"), p.display()),
            (Assoc::Yes, None) => tr(lang, "assoc.state_yes").trim_end_matches(':').to_string(),
            _ => tr(lang, "assoc.state_no").to_string(),
        };
        ui.label(RichText::new(state).weak());
        ui.horizontal(|ui| {
            if ui.button(tr(lang, "assoc.register")).clicked() {
                self.register_types();
            }
            if ui.button(tr(lang, "assoc.unregister")).clicked() {
                self.unregister_types();
            }
        });
        if cfg!(target_os = "linux") {
            if ui.checkbox(&mut self.sys.assoc_visio, tr(lang, "assoc.visio")).changed() && self.sys.assoc == Assoc::Yes {
                filetypes::set_visio_default(self.sys.assoc_visio);
            }
        }
        ui.label(RichText::new(tr(lang, "assoc.hint")).weak().small());
    }

    /// Every frame: the background jobs and the windows of this module.
    pub(crate) fn system_frame(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let t = |id: &str| tr(lang, id).to_string();
        if std::mem::take(&mut self.sys.upd_request) {
            self.check_updates_now(ctx);
        }
        // The automatic check, a few seconds after the start.
        if self.sys.upd_pending && ctx.input(|i| i.time) > 5.0 {
            self.sys.upd_pending = false;
            if self.sys.check.is_none() {
                self.sys.check = Some((updates::start_check(ctx), false));
            }
        }
        if let Some((rx, manual)) = &self.sys.check
            && let Ok(Msg::Checked(r)) = rx.try_recv()
        {
            let manual = *manual;
            self.sys.check = None;
            if !manual {
                self.sys.upd_last = updates::today();
            }
            match r {
                Ok(Some(rel)) if updates::is_newer(&rel.version, updates::VERSION) && (manual || rel.version != self.sys.upd_skip) => {
                    self.status = None;
                    self.sys.offer = Some(rel);
                }
                Ok(_) => {
                    if manual {
                        self.status = None;
                        self.sys.note = Some(("upd.title", t("upd.current").replace("{v}", updates::VERSION)));
                    }
                }
                Err(e) => {
                    if manual {
                        self.status = None;
                        self.sys.note = Some(("upd.title", format!("{}\n{e}", t("upd.failed"))));
                    }
                }
            }
        }
        if let Some(d) = &self.sys.download
            && let Ok(Msg::Downloaded(r)) = d.rx.try_recv()
        {
            self.sys.download = None;
            match r {
                Ok(path) => self.downloaded(path),
                Err(e) if e == "cancelled" => self.set_status(t("upd.cancelled")),
                Err(e) => self.sys.note = Some(("upd.title", format!("{}\n{e}", t("upd.download_failed")))),
            }
        }
        self.assoc_window(ctx);
        self.offer_window(ctx);
        self.download_window(ctx);
        self.old_file_window(ctx);
        self.launch_window(ctx);
        self.note_window(ctx);
        self.cmdref_window(ctx);
    }

    fn assoc_window(&mut self, ctx: &egui::Context) {
        if !self.sys.assoc_ask {
            return;
        }
        let lang = self.lang;
        let (mut yes, mut no) = (false, false);
        egui::Window::new(tr(lang, "assoc.title")).id(egui::Id::new("sp_assoc")).order(egui::Order::Foreground).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(tr(lang, "assoc.question"));
            ui.add_space(4.0);
            ui.label(RichText::new(tr(lang, "assoc.later")).weak().small());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                yes = ui.button(tr(lang, "dlg.yes")).clicked();
                no = ui.button(tr(lang, "dlg.no")).clicked();
            });
        });
        if yes {
            self.sys.assoc_ask = false;
            self.register_types();
        } else if no {
            self.sys.assoc_ask = false;
            self.sys.assoc = Assoc::No;
        }
    }

    fn offer_window(&mut self, ctx: &egui::Context) {
        let Some(rel) = self.sys.offer.clone() else { return };
        let lang = self.lang;
        let install = filetypes::install();
        let asset = updates::suffix_for(&install).and_then(|s| rel.assets.iter().find(|a| a.name.ends_with(s))).filter(|a| a.sha256.len() == 64);
        let dest = asset.and_then(|a| updates::target(&install, a));
        let (mut get, mut later, mut skip) = (false, false, false);
        egui::Window::new(tr(lang, "upd.title")).id(egui::Id::new("sp_upd_offer")).order(egui::Order::Foreground).collapsible(false).default_width(520.0).show(ctx, |ui| {
            ui.label(RichText::new(tr(lang, "upd.available").replace("{v}", &rel.version).replace("{c}", updates::VERSION)).strong());
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                ui.label(updates::notes_in(&rel.notes, lang == Lang::De));
            });
            ui.add_space(6.0);
            let hint = match (&install, &dest) {
                (Install::AppImage(_), Some(_)) => "upd.hint_appimage",
                (Install::WinSetup, Some(_)) => "upd.hint_setup",
                _ => "upd.hint_page",
            };
            ui.label(RichText::new(tr(lang, hint)).weak().small());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                get = ui.button(tr(lang, if dest.is_some() { "upd.download" } else { "upd.open_page" })).clicked();
                later = ui.button(tr(lang, "upd.later")).clicked();
                skip = ui.button(tr(lang, "upd.skip")).clicked();
            });
        });
        if get {
            self.sys.offer = None;
            match (asset, dest) {
                (Some(a), Some(d)) => self.sys.download = Some(updates::start_download(ctx, a, d)),
                _ => ctx.open_url(egui::OpenUrl::new_tab(&rel.page)),
            }
        } else if later {
            self.sys.offer = None;
        } else if skip {
            self.sys.upd_skip = rel.version.clone();
            self.sys.offer = None;
        }
    }

    fn download_window(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.sys.download else { return };
        let lang = self.lang;
        let done = d.done.load(Ordering::Relaxed);
        let frac = if d.total > 0 { done as f32 / d.total as f32 } else { 0.0 };
        let name = d.name.clone();
        let stop = std::sync::Arc::clone(&d.stop);
        egui::Window::new(tr(lang, "upd.title")).id(egui::Id::new("sp_upd_dl")).order(egui::Order::Foreground).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(tr(lang, "upd.downloading").replace("{}", &name));
            ui.add(egui::ProgressBar::new(frac.clamp(0.0, 1.0)).show_percentage().desired_width(360.0));
            if ui.button(tr(lang, "dlg.cancel")).clicked() {
                stop.cancel();
            }
        });
    }

    /// A download is there: the old AppImage, then starting the new version.
    fn downloaded(&mut self, path: PathBuf) {
        if let Install::AppImage(old) = filetypes::install()
            && old != path
        {
            match self.sys.upd_old {
                OldFile::Ask => self.sys.old_ask = Some(old),
                OldFile::Trash => self.trash_old(&old),
                OldFile::Keep => {}
            }
        }
        self.sys.launch_ask = Some(path);
    }

    fn trash_old(&mut self, old: &std::path::Path) {
        if !updates::to_trash(old) {
            self.sys.note = Some(("upd.title", self.t("upd.trash_failed").replace("{}", &old.display().to_string())));
        }
    }

    fn old_file_window(&mut self, ctx: &egui::Context) {
        let Some(old) = self.sys.old_ask.clone() else { return };
        let lang = self.lang;
        let (mut yes, mut no) = (false, false);
        egui::Window::new(tr(lang, "upd.title")).id(egui::Id::new("sp_upd_old")).order(egui::Order::Foreground).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(tr(lang, "upd.old_question").replace("{}", &old.display().to_string()));
            ui.horizontal(|ui| {
                yes = ui.button(tr(lang, "upd.old_trash")).clicked();
                no = ui.button(tr(lang, "upd.old_keep")).clicked();
            });
        });
        if yes {
            self.sys.old_ask = None;
            self.trash_old(&old);
        } else if no {
            self.sys.old_ask = None;
        }
    }

    fn launch_window(&mut self, ctx: &egui::Context) {
        if self.sys.old_ask.is_some() {
            return;
        }
        let Some(p) = self.sys.launch_ask.clone() else { return };
        let lang = self.lang;
        let setup = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        let (mut now, mut later) = (false, false);
        egui::Window::new(tr(lang, "upd.title")).id(egui::Id::new("sp_upd_launch")).order(egui::Order::Foreground).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(tr(lang, if setup { "upd.setup_ready" } else { "upd.appimage_ready" }).replace("{}", &p.display().to_string()));
            ui.horizontal(|ui| {
                now = ui.button(tr(lang, if setup { "upd.start_setup" } else { "upd.restart" })).clicked();
                later = ui.button(tr(lang, "upd.later")).clicked();
            });
        });
        if now {
            self.sys.launch_ask = None;
            self.sys.launch = Some(p);
            self.guard(crate::docfile::After::Quit);
        } else if later {
            self.sys.launch_ask = None;
        }
    }

    fn note_window(&mut self, ctx: &egui::Context) {
        let Some((title, text)) = self.sys.note.clone() else { return };
        let lang = self.lang;
        let mut ok = false;
        egui::Window::new(tr(lang, title)).id(egui::Id::new("sp_sys_note")).order(egui::Order::Foreground).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(text);
            ok = ui.button("OK").clicked();
        });
        if ok {
            self.sys.note = None;
        }
    }

    /// Hilfe › Befehlsreferenz and Formelreferenz: one window with two tabs; F1 opens it.
    fn cmdref_window(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.sys.f1) || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            let (tab, focus) = crate::fxhelp::f1_request(ctx);
            crate::fxhelp::open_help(ctx, tab, &focus);
        }
        if let Some((tab, focus)) = crate::fxhelp::take_help_request(ctx) {
            self.sys.help_show = self.sys.cmdref;
            self.sys.cmdref = true;
            self.sys.help_tab = tab;
            if !focus.is_empty() {
                self.sys.cmdref_q.clear();
            }
            self.sys.help_focus = focus;
        }
        // Asked for again while it is open: bring it to the front.
        let show = std::mem::take(&mut self.sys.help_show);
        if !self.sys.cmdref {
            return;
        }
        let lang = self.lang;
        let mut open = true;
        let mut q = std::mem::take(&mut self.sys.cmdref_q);
        let mut tab = self.sys.help_tab;
        let mut focus = std::mem::take(&mut self.sys.help_focus);
        let mut chapter = self.sys.book_chapter;
        let mut whole = !self.sys.book_one;
        // An output asked for: what, and whether to open it (for printing) instead of saving.
        let mut out: Option<(crate::handbook::Part, bool)> = None;
        // A window of the system's own, with its buttons (1.22.9).
        let id = egui::ViewportId::from_hash_of("sp_help");
        let mut builder = egui::ViewportBuilder::default().with_title(format!("{} – ShapePilot", tr(lang, "help.title"))).with_inner_size([980.0, 700.0]).with_min_inner_size([460.0, 320.0]);
        if let Some(i) = &self.window_icon {
            builder = builder.with_icon(i.clone());
        }
        if let Some(a) = &self.app_id {
            builder = builder.with_app_id(a.clone());
        }
        if show {
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
        }
        let mut content = |ui: &mut egui::Ui| {
            let needle = q.trim().to_lowercase();
            let n_cmd: usize = reference_groups().iter().map(|(_, ids)| ids.iter().filter(|id| matches_query(lang, id, &needle)).count()).sum();
            let n_fx = crate::fxhelp::FX.iter().filter(|f| crate::fxhelp::matches(f, lang, &needle)).count();
            let hits = crate::handbook::search(&needle);
            ui.horizontal_wrapped(|ui| {
                for (i, id, n) in [(0u8, "help.tab_commands", n_cmd), (1, "help.tab_formulas", n_fx), (2, "help.tab_book", hits.len())] {
                    let label = if needle.is_empty() { tr(lang, id).to_string() } else { format!("{} ({n})", tr(lang, id)) };
                    if ui.selectable_label(tab == i, RichText::new(label).strong()).clicked() {
                        tab = i;
                    }
                }
                ui.add_space(20.0);
                ui.label(tr(lang, "cmdref.search"));
                ui.add(egui::TextEdit::singleline(&mut q).desired_width(220.0).hint_text(tr(lang, "help.search_hint")));
            });
            // Saving and printing what the tab shows.
            ui.horizontal_wrapped(|ui| {
                let part = match tab {
                    0 => crate::handbook::Part::Commands,
                    1 => crate::handbook::Part::Formulas,
                    _ if whole => crate::handbook::Part::Whole,
                    _ => crate::handbook::Part::Chapter(chapter),
                };
                if tab == 2 {
                    ui.radio_value(&mut whole, true, tr(lang, "help.scope_all"));
                    ui.radio_value(&mut whole, false, tr(lang, "help.scope_chapter"));
                    ui.add_space(8.0);
                }
                if ui.button(tr(lang, "help.save_pdf")).on_hover_text(tr(lang, "help.save_pdf_tip")).clicked() {
                    out = Some((part, false));
                }
                if ui.button(tr(lang, "help.open_print")).on_hover_text(tr(lang, "help.open_print_tip")).clicked() {
                    out = Some((part, true));
                }
                if lang != Lang::De && tab == 2 {
                    ui.label(RichText::new(tr(lang, "help.book_de_only")).small().weak());
                }
            });
            ui.separator();
            // Long texts wrap at the width of the window, also in rows.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            if tab == 2 {
                let h = ui.available_height();
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2((ui.available_width() * 0.3).clamp(120.0, 260.0), h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        egui::ScrollArea::vertical().id_salt("sp_book_toc").auto_shrink([false, false]).show(ui, |ui| {
                            if needle.is_empty() {
                                for (ci, ch) in crate::handbook::book().iter().enumerate() {
                                    if ui.selectable_label(ci == chapter, RichText::new(ch.label()).strong()).clicked() {
                                        chapter = ci;
                                        focus = ch.anchor.clone();
                                    }
                                    if ci == chapter {
                                        for sec in crate::handbook::sections().iter().filter(|s| s.chapter == ci && s.level == 2) {
                                            ui.horizontal(|ui| {
                                                ui.add_space(12.0);
                                                if ui.selectable_label(false, RichText::new(&sec.label).small()).clicked() {
                                                    focus = sec.anchor.clone();
                                                }
                                            });
                                        }
                                    }
                                }
                            } else if hits.is_empty() {
                                ui.label(tr(lang, "fxref.none"));
                            } else {
                                for sec in &hits {
                                    let chap = crate::handbook::book().get(sec.chapter).map(|c| c.label()).unwrap_or_default();
                                    let text = if sec.level == 1 { sec.label.clone() } else { format!("{}\n{chap}", sec.label) };
                                    if ui.selectable_label(false, RichText::new(text).small()).clicked() {
                                        chapter = sec.chapter;
                                        focus = sec.anchor.clone();
                                    }
                                }
                            }
                        });
                    });
                    ui.separator();
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        egui::ScrollArea::vertical().id_salt(("sp_book_text", chapter)).auto_shrink([false, false]).show(ui, |ui| {
                            if let Some(crate::handbook::Nav::Tab(t)) = crate::handbook::chapter_ui(ui, lang, chapter, &mut focus) {
                                tab = t;
                            }
                        });
                    });
                });
                return;
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let mut shown = 0;
                if tab == 0 {
                    for (title, ids) in reference_groups() {
                        let rows: Vec<&str> = ids.into_iter().filter(|id| needle.is_empty() || matches_query(lang, id, &needle)).collect();
                        if rows.is_empty() {
                            continue;
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(tr(lang, title)).strong().size(15.0));
                        for id in rows {
                            shown += 1;
                            let top = ui.cursor().min.y;
                            match reference_row(ui, lang, id) {
                                Some(RefLink::Formulas) => {
                                    tab = 1;
                                    focus = String::new();
                                }
                                Some(RefLink::Book(c, a)) => {
                                    tab = 2;
                                    chapter = c;
                                    focus = a;
                                }
                                None => {}
                            }
                            if focus == id {
                                let r = egui::Rect::from_min_max(egui::pos2(ui.min_rect().left(), top), ui.cursor().min);
                                ui.scroll_to_rect(r, Some(egui::Align::TOP));
                                focus.clear();
                            }
                        }
                    }
                    if shown == 0 {
                        ui.label(tr(lang, "cmdref.none"));
                    }
                } else {
                    let can_insert = crate::fxhelp::target(ctx).is_some();
                    for (g, title) in crate::fxhelp::GROUPS.iter().enumerate() {
                        let rows: Vec<&crate::fxhelp::Fx> = crate::fxhelp::FX.iter().filter(|f| f.group == g && crate::fxhelp::matches(f, lang, &needle)).collect();
                        if rows.is_empty() {
                            continue;
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(tr(lang, title)).strong().size(15.0));
                        for f in rows {
                            shown += 1;
                            let top = ui.cursor().min.y;
                            if crate::fxhelp::entry_ui(ui, lang, f, can_insert) {
                                crate::fxhelp::insert(ctx, f.insert);
                            }
                            if focus == f.name {
                                let r = egui::Rect::from_min_max(egui::pos2(ui.min_rect().left(), top), ui.cursor().min);
                                ui.scroll_to_rect(r, Some(egui::Align::TOP));
                                focus.clear();
                            }
                        }
                    }
                    if shown == 0 {
                        ui.label(tr(lang, "fxref.none"));
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr(lang, "fxref.foot")).small().weak());
                }
            });
        };
        ctx.show_viewport_immediate(id, builder, |ui, class| {
            if ui.input(|i| i.viewport().close_requested()) {
                open = false;
            }
            if class == egui::ViewportClass::EmbeddedWindow {
                content(ui);
            } else {
                egui::CentralPanel::default().show(ui, |ui| content(ui));
            }
        });
        self.sys.cmdref_q = q;
        self.sys.book_chapter = chapter;
        self.sys.book_one = !whole;
        if let Some((part, open_it)) = out {
            self.book_output(part, open_it);
        }
        self.sys.help_tab = tab;
        self.sys.help_focus = focus;
        self.sys.cmdref = open;
    }
}

/// The commands grouped as in the ribbon; what is not in it goes under "Datei" (the File page)
/// or "Weitere Befehle".
pub fn reference_groups() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut seen: Vec<&'static str> = Vec::new();
    let mut out: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
    let file: Vec<&'static str> = commands::BACKSTAGE.iter().flatten().copied().collect();
    seen.extend(&file);
    out.push(("tab.file", file));
    for tab in commands::TABS {
        let mut ids = Vec::new();
        for g in tab.groups {
            for item in g.items {
                item.ids(false, &mut ids);
            }
            for id in ids.clone() {
                if let Some(sub) = commands::submenu(id) {
                    commands::menu_ids(sub, &mut ids);
                }
            }
        }
        let ids: Vec<&'static str> = ids.into_iter().filter(|id| commands::find(id).is_some()).collect();
        let mut fresh = Vec::new();
        for id in ids {
            if !seen.contains(&id) {
                seen.push(id);
                fresh.push(id);
            }
        }
        out.push((tab.title, fresh));
    }
    let rest: Vec<&'static str> = commands::COMMANDS.iter().map(|c| c.id).filter(|id| !seen.contains(id)).collect();
    out.push(("cmdref.more", rest));
    out
}

fn matches_query(lang: Lang, id: &str, needle: &str) -> bool {
    tr(lang, id).to_lowercase().contains(needle)
        || crate::cmdhelp::describe(lang, id).to_lowercase().contains(needle)
        || crate::cmdhelp::long(lang, id).is_some_and(|t| t.to_lowercase().contains(needle))
        || crate::keys::shown(lang, id).is_some_and(|k| k.to_lowercase().contains(needle))
        || id.contains(needle)
}

/// Where command `id` is found: in the ribbon, on the File page, in the classic menu.
pub fn places(lang: Lang, id: &str) -> Vec<String> {
    let mut v = Vec::new();
    for tab in commands::TABS {
        for g in tab.groups {
            let mut ids = Vec::new();
            for item in g.items {
                item.ids(false, &mut ids);
            }
            let direct = ids.contains(&id);
            let via = ids.iter().find(|b| commands::submenu(b).is_some_and(|s| menu_has(s, id)));
            if direct {
                v.push(format!("{}: {} › {}", tr(lang, "cmdref.ribbon"), tr(lang, tab.title), tr(lang, g.title)));
            } else if let Some(b) = via {
                v.push(format!("{}: {} › {} › {}", tr(lang, "cmdref.ribbon"), tr(lang, tab.title), tr(lang, g.title), tr(lang, b).trim_end_matches('…')));
            }
            if !v.is_empty() {
                break;
            }
        }
        if !v.is_empty() {
            break;
        }
    }
    if commands::OF_SHAPES.contains(&id) {
        let c = tr(lang, "cmdref.context");
        v.push(if id == "shape.card" { c.to_string() } else { format!("{c} › {}", tr(lang, "ctx.props_menu")) });
    }
    if commands::BACKSTAGE.iter().flatten().any(|b| *b == id) {
        v.push(tr(lang, "cmdref.filepage").to_string());
    }
    if matches!(id, "help.commands" | "help.formulas" | "help.manual" | "help.about" | "help.updates") {
        v.push(tr(lang, "cmdref.helpbtn").to_string());
    }
    for (title, entries) in commands::MENUS {
        if let Some(path) = menu_path(lang, entries, id) {
            v.push(format!("{}: {} › {path}", tr(lang, "cmdref.menu"), tr(lang, title).replace('&', "")));
            break;
        }
    }
    if v.is_empty() && commands::STATUS_TOGGLES.iter().any(|s| *s == id || commands::toggle_options(s).contains(&id)) {
        v.push(tr(lang, "cmdref.status").to_string());
    }
    // Parts of the settings window.
    let tab = match id {
        "tools.snap" => "set.tab_tools",
        "tools.ruler_grid" => "set.tab_drawing",
        "tools.language" => "set.tab_general",
        _ => return v,
    };
    v.push(format!("{} › {} › {}", tr(lang, "tab.file"), tr(lang, "tools.options"), tr(lang, tab)));
    v
}

fn menu_has(entries: &[commands::MenuEntry], id: &str) -> bool {
    let mut ids = Vec::new();
    commands::menu_ids(entries, &mut ids);
    ids.contains(&id)
}

fn menu_path(lang: Lang, entries: &[commands::MenuEntry], id: &str) -> Option<String> {
    for e in entries {
        match e {
            commands::MenuEntry::Cmd(c) if *c == id => return Some(tr(lang, c).trim_end_matches('…').to_string()),
            commands::MenuEntry::Sub(t, sub) => {
                if let Some(p) = menu_path(lang, sub, id) {
                    return Some(format!("{} › {p}", tr(lang, t)));
                }
            }
            _ => {}
        }
    }
    None
}

/// One command in the reference: icon, name, key; below what it does and where it is.
/// A link clicked in a command's entry.
enum RefLink {
    Formulas,
    /// Chapter and anchor in the manual.
    Book(usize, String),
}

fn reference_row(ui: &mut egui::Ui, lang: Lang, id: &str) -> Option<RefLink> {
    let mut link = None;
    let active = commands::is_active(id);
    let fg = if active { ui.visuals().text_color() } else { Color32::from_gray(150) };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
        crate::icons::paint(ui.painter(), commands::icon(id), rect, if active { Color32::from_rgb(40, 80, 140) } else { Color32::from_gray(170) });
        let mut name = tr(lang, id).to_string();
        if !active {
            name = format!("{name}  ({})", tr(lang, "cmdref.later"));
        }
        ui.label(RichText::new(name).strong().color(fg));
        if let Some(k) = crate::keys::shown(lang, id) {
            ui.label(RichText::new(k).monospace().color(fg));
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(crate::cmdhelp::describe(lang, id)).color(fg));
            if let Some(more) = crate::cmdhelp::long(lang, id) {
                ui.label(RichText::new(more).color(fg).small());
            }
            ui.horizontal(|ui| {
                if crate::cmdhelp::uses_formulas(id) && ui.link(RichText::new(tr(lang, "help.to_formulas")).small()).clicked() {
                    link = Some(RefLink::Formulas);
                }
                if let Some(sec) = crate::handbook::section_for(id)
                    && ui.link(RichText::new(tr(lang, "help.to_book").replace("{}", &sec.label)).small()).clicked()
                {
                    link = Some(RefLink::Book(sec.chapter, sec.anchor.clone()));
                }
            });
            let p = places(lang, id);
            if !p.is_empty() {
                ui.label(RichText::new(p.join(" · ")).weak().small());
            }
        });
    });
    ui.add_space(3.0);
    link
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_in_the_reference_once() {
        let groups = reference_groups();
        for c in commands::COMMANDS {
            let n = groups.iter().map(|(_, ids)| ids.iter().filter(|i| **i == c.id).count()).sum::<usize>();
            assert_eq!(n, 1, "{}", c.id);
        }
        // Every command can be found somewhere.
        for c in commands::COMMANDS {
            if !matches!(c.id, "edit.undo" | "edit.redo" | "view.ribbon_collapse" | "edit.text" | "edit.paste_here" | "edit.delete" | "edit.select_all" | "page.prev" | "page.next") {
                assert!(!places(Lang::De, c.id).is_empty(), "{} has no place", c.id);
            }
        }
        assert!(places(Lang::De, "file.export_visio").iter().any(|p| p.contains("Datei")));
    }

    #[test]
    fn settings_round_trip() {
        let s = Sys { assoc: Assoc::Yes, assoc_visio: true, upd_mode: updates::Mode::Daily, upd_old: OldFile::Trash, upd_last: 20_000, upd_skip: "1.0.0".into(), ..Default::default() };
        let mut t = Sys::default();
        for part in s.settings().split(';') {
            if let Some((k, v)) = part.split_once('=') {
                assert!(t.apply(k, v), "{k}");
            }
        }
        assert_eq!((t.assoc, t.assoc_visio, t.upd_mode, t.upd_old, t.upd_last, t.upd_skip.as_str()), (Assoc::Yes, true, updates::Mode::Daily, OldFile::Trash, 20_000, "1.0.0"));
    }
}
