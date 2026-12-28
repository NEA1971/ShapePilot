//! Datei › Versionen (1.18): the drawing's versions, checking and release in one window.
//! The model is [`crate::versions`]; who did something is the operating system's user.

use egui::{Color32, RichText};

use crate::ShapeApp;
use crate::i18n::{Lang, tr};
use crate::secure::Signer;
use crate::versions::{self, Refused, Row, SigState, User};

/// What the window asks before doing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Confirm {
    Delete(usize),
    Restore(usize),
}

/// The open Versions window.
#[derive(Clone, Debug, Default)]
pub(crate) struct VersionsWin {
    /// The selected version (index into the list).
    pub sel: Option<usize>,
    pub comment: String,
    /// The name for the next version, when it is changed for this once.
    pub name: Option<String>,
    pub confirm: Option<Confirm>,
    /// Whether the drawing still is the newest version, and when that was last worked out.
    pub(crate) unchanged: bool,
    checked_at: f64,
    /// The state of the signatures, per version (worked out with `unchanged`).
    sigs: Vec<SigState>,
    /// 1.19.1: the version whose signature details are open.
    pub details: Option<usize>,
    /// Whether Windows trusts a certificate's issuer, by certificate and time (asked once).
    trust: std::collections::BTreeMap<(String, String), Option<bool>>,
}

impl VersionsWin {
    pub(crate) fn new() -> Self {
        VersionsWin::default()
    }
}

/// A button the window pressed.
#[derive(Clone, Debug)]
pub(crate) enum Act {
    Create,
    Check,
    Release,
    /// 1.19.3: send the newest version back with a reason.
    Reject,
    View(usize),
    Restore(usize),
    Delete(usize),
    /// The tick of a line: shown in the title block or not.
    Show(Row, bool),
    /// The text of a line in the revision table.
    Text(Row, String),
    /// The name of who created a version.
    Name(usize, String),
    /// Revision tables show the oldest at the top.
    OldestTop(bool),
}

/// The user of the operating system: the login and, where the system knows it, the full name.
pub(crate) fn os_user() -> User {
    let var = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let login = if cfg!(windows) { var("USERNAME") } else { var("USER").or_else(|| var("LOGNAME")) }.unwrap_or_default();
    let mut name = String::new();
    // The full name from the password file (the first part of the comment field).
    if !cfg!(windows)
        && !login.is_empty()
        && let Ok(text) = std::fs::read_to_string("/etc/passwd")
    {
        for line in text.lines() {
            let f: Vec<&str> = line.split(':').collect();
            if f.first() == Some(&login.as_str()) {
                name = f.get(4).and_then(|g| g.split(',').next()).unwrap_or_default().trim().to_string();
                break;
            }
        }
    }
    if name.is_empty() {
        name = login.clone();
    }
    User { login, name }
}

/// Local date and time as kept with a version ("2026-12-21 14:05").
pub(crate) fn now() -> String {
    crate::frames::today_now(crate::frames::DateFmt::Iso).1
}

/// Name and time; without a signature the login stands beside another name.
fn stamp_text(s: &versions::Stamp) -> String {
    let who = s.who();
    if s.sig.is_empty() && !s.login.is_empty() && !who.eq_ignore_ascii_case(&s.login) {
        return format!("{who} ({})\n{}", s.login, s.at);
    }
    format!("{who}\n{}", s.at)
}

/// Who created a version: a name that can still be changed, or as text.
fn created_ui(ui: &mut egui::Ui, lang: Lang, i: usize, s: &versions::Stamp, open: bool, act: &mut Option<Act>) {
    if !open {
        ui.label(RichText::new(stamp_text(s)).small());
        return;
    }
    ui.vertical(|ui| {
        let mut t = s.name.clone();
        let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(120.0).hint_text(&s.login).char_limit(versions::MAX_NAME));
        if r.on_hover_text(tr(lang, "ver.name_tip")).changed() {
            *act = Some(Act::Name(i, t));
        }
        let login = if s.login.is_empty() { String::new() } else { format!("({}) ", s.login) };
        ui.label(RichText::new(format!("{login}{}", s.at)).small());
    });
}

fn note_text(lang: Lang, n: &str) -> String {
    match n {
        versions::NOTE_CHECKED_BY_AUTHOR => tr(lang, "ver.note_checked_by_author").to_string(),
        versions::NOTE_RELEASED_BY_CHECKER => tr(lang, "ver.note_released_by_checker").to_string(),
        versions::NOTE_REJECTED_BY_AUTHOR => tr(lang, "ver.note_rejected_by_author").to_string(),
        versions::NOTE_REJECTED_BY_CHECKER => tr(lang, "ver.note_rejected_by_checker").to_string(),
        other => other.to_string(),
    }
}

/// The tick of a line; with all places taken only ticks that are there can be taken away.
fn tick_ui(ui: &mut egui::Ui, lang: Lang, x: &versions::RowInfo, full: bool, limited: bool, act: &mut Option<Act>) {
    let mut on = x.shown;
    if ui
        .add_enabled(!limited && (x.shown || !full), egui::Checkbox::without_text(&mut on))
        .on_hover_text(tr(lang, "ver.col_head_tip"))
        .on_disabled_hover_text(tr(lang, if limited { "ver.col_head_tip" } else { "ver.places_full" }))
        .changed()
    {
        *act = Some(Act::Show(x.row, on));
    }
}

/// The text of a line, to be changed unless a signed release has fixed it.
fn text_ui(ui: &mut egui::Ui, lang: Lang, x: &versions::RowInfo, limited: bool, act: &mut Option<Act>) {
    if limited || x.locked {
        let r = ui.label(&x.revision.description);
        if x.locked && !limited {
            r.on_hover_text(tr(lang, "ver.text_locked"));
        }
        return;
    }
    let mut t = x.revision.description.clone();
    if ui.add_sized([230.0, 20.0], egui::TextEdit::singleline(&mut t).char_limit(versions::MAX_TEXT)).changed() {
        *act = Some(Act::Text(x.row, t));
    }
}

impl ShapeApp {
    /// The user with the name from the settings.
    pub(crate) fn me(&self) -> User {
        let mut u = os_user();
        let name = self.files.opts.my_name.trim();
        if !name.is_empty() {
            u.name = name.to_string();
        }
        u
    }

    /// The user with the name in the window for the next version.
    pub(crate) fn version_user(&self, w: &VersionsWin) -> User {
        let mut u = self.me();
        if let Some(n) = w.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            u.name = n.to_string();
        }
        u
    }

    /// How many rows the revision tables of the drawing's title blocks have (the longest; 0: none).
    pub(crate) fn revision_places(&self) -> usize {
        let others = self.pages.iter().enumerate().filter(|(i, _)| *i != self.current).flat_map(|(_, p)| p.shapes.iter());
        self.shapes.iter().chain(others).map(crate::head::revision_places).max().unwrap_or(0)
    }

    pub(crate) fn open_versions(&mut self) {
        if self.versions_win.is_none() {
            self.versions_win = Some(VersionsWin::new());
        }
    }

    /// Whether the drawing still is the newest version, and the signatures (once a second).
    fn versions_refresh(&mut self, ctx: &egui::Context, w: &mut VersionsWin) {
        let t = ctx.input(|i| i.time);
        if t - w.checked_at > 1.0 || w.checked_at == 0.0 {
            self.sync_page();
            w.unchanged = self.versions.unchanged(&self.drawing());
            w.checked_at = t.max(0.001);
            w.sigs = (0..self.versions.versions.len()).map(|i| self.versions.verify(i)).collect();
            // The Viewer's band shows who did what for the newest version.
            if self.standalone && self.files.view_label.is_none() {
                self.files.view_sigs = self.versions.versions.len().checked_sub(1).map(|i| self.versions.signatures(i)).unwrap_or_default();
            }
        }
    }

    pub(crate) fn versions_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.versions_win.take() else { return };
        let lang = self.lang;
        let viewing = self.files.view_label.is_some();
        self.versions_refresh(ctx, &mut w);
        let mut open = true;
        let mut act: Option<Act> = None;
        egui::Window::new(tr(lang, "file.versions").trim_end_matches('…'))
            .id(egui::Id::new("sp_versions"))
            .open(&mut open)
            .collapsible(false)
            .default_size([1000.0, 480.0])
            .resizable(true)
            .show(ctx, |ui| {
                if viewing {
                    ui.label(tr(lang, "ver.viewing_note"));
                    return;
                }
                self.versions_body(ui, &mut w, &mut act, false, 220.0);
            });
        self.versions_finish(ctx, w, act, open);
    }

    /// 1.19.3, the ShapePilot Viewer: the versions as a panel on the left, only to view, check,
    /// reject and release.
    pub(crate) fn versions_panel(&mut self, ui: &mut egui::Ui) {
        let mut w = self.versions_win.take().unwrap_or_else(VersionsWin::new);
        let ctx = ui.ctx().clone();
        self.versions_refresh(&ctx, &mut w);
        let mut act: Option<Act> = None;
        let lang = self.lang;
        egui::Panel::left("sp_viewer_versions").default_size(480.0).resizable(true).show(ui, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(tr(lang, "file.versions").trim_end_matches('…')).strong());
            ui.separator();
            if self.files.path.is_none() {
                ui.label(RichText::new(tr(lang, "viewer.no_file")).weak());
                return;
            }
            egui::ScrollArea::vertical().id_salt("sp_viewer_versions_scroll").show(ui, |ui| {
                self.versions_body(ui, &mut w, &mut act, true, 320.0);
            });
        });
        self.versions_finish(&ctx, w, act, true);
    }

    /// After the window or panel: the details, and what was clicked.
    fn versions_finish(&mut self, ctx: &egui::Context, mut w: VersionsWin, act: Option<Act>, open: bool) {
        let user = self.version_user(&w);
        self.sig_details_window(ctx, &mut w);
        if let Some(a) = act {
            match a {
                Act::Create | Act::Check | Act::Release | Act::Reject => {
                    // What is done at once changes the window (the comment goes): take it back.
                    self.versions_win = Some(w.clone());
                    self.begin_signed(a, &w);
                    w = self.versions_win.take().unwrap_or(w);
                    w.checked_at = 0.0;
                }
                // Only what the title block shows: no change of a version.
                Act::Show(row, on) => self.versions.show_row(&mut self.doc, row, on),
                Act::Text(row, t) => {
                    self.versions.set_row_text(&mut self.doc, row, &t);
                }
                Act::Name(i, t) => {
                    if self.versions.set_name(i, &mut self.doc, &t).is_ok() {
                        self.files.dirty = true;
                    }
                }
                Act::OldestTop(on) => self.doc.oldest_top = on,
                other => {
                    self.version_act(other, &mut w, &user, None);
                    w.checked_at = 0.0;
                }
            }
        }
        if open {
            self.versions_win = Some(w);
        }
    }

    /// The list of versions and the buttons; `limited` (the Viewer): no creating, restoring or
    /// deleting, and signing only when the drawing is the newest version.
    fn versions_body(&self, ui: &mut egui::Ui, w: &mut VersionsWin, act: &mut Option<Act>, limited: bool, grid_h: f32) {
        let lang = self.lang;
        let english = self.doc.english;
        let user = self.version_user(w);
        let unchanged = w.unchanged;
        let h = &self.versions;
        let sigs = &w.sigs;
        let rows = h.rows(&self.doc);
        let shown = rows.iter().filter(|x| x.shown).count();
        let places = self.revision_places();
        let full = places > 0 && shown >= places;
        // What the drawing is now.
        let state = match h.newest() {
            None => tr(lang, "ver.none").to_string(),
            Some(v) => {
                let base = tr(lang, "ver.current").replace("{}", &v.label(english));
                if unchanged { base } else { format!("{base} – {}", tr(lang, "ver.changed_since")) }
            }
        };
        ui.label(RichText::new(state).strong());
        ui.add_space(4.0);
        egui::ScrollArea::both().max_height(grid_h).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("sp_versions_grid").striped(true).num_columns(9).spacing([12.0, 4.0]).show(ui, |ui| {
                for id in [
                    "ver.col_head",
                    "ver.col_version",
                    "ver.col_text",
                    "ver.col_created",
                    "ver.col_checked",
                    "ver.col_released",
                    "ver.col_sig",
                    "ver.col_comment",
                    "ver.col_notes",
                ] {
                    let l = ui.label(RichText::new(tr(lang, id)).strong());
                    match id {
                        "ver.col_head" => {
                            l.on_hover_text(tr(lang, "ver.col_head_tip"));
                        }
                        "ver.col_text" => {
                            l.on_hover_text(tr(lang, "ver.col_text_tip"));
                        }
                        _ => {}
                    }
                }
                ui.end_row();
                // Newest at the top.
                for (i, v) in h.versions.iter().enumerate().rev() {
                    let info = rows.iter().find(|x| x.row == Row::Version(i));
                    if let Some(x) = info {
                        tick_ui(ui, lang, x, full, limited, act);
                    } else {
                        ui.label("");
                    }
                    let mut label = RichText::new(v.label(english));
                    if v.released.is_some() {
                        label = label.strong();
                    }
                    if ui.selectable_label(w.sel == Some(i), label).clicked() {
                        w.sel = Some(i);
                    }
                    if let Some(x) = info {
                        text_ui(ui, lang, x, limited, act);
                    } else {
                        ui.label("");
                    }
                    created_ui(ui, lang, i, &v.created, !limited && h.deletable(i).is_ok(), act);
                    let comment = [Some(&v.created), v.checked.as_ref(), v.released.as_ref(), v.rejected.as_ref()]
                        .into_iter()
                        .flatten()
                        .map(|s| s.comment.as_str())
                        .filter(|c| !c.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n");
                    // A rejection shows in red where the step would have been: before the check in
                    // Geprüft, after it in Freigegeben (1.19.3).
                    let red = Color32::from_rgb(180, 50, 40);
                    let rejected = v.rejected.as_ref().map(|r| tr(lang, "ver.rejected_by").replace("{}", &stamp_text(r)));
                    match (&v.checked, &rejected) {
                        (None, Some(r)) => ui.label(RichText::new(r).small().color(red)),
                        (c, _) => ui.label(RichText::new(c.as_ref().map(stamp_text).unwrap_or_default()).small()),
                    };
                    match (&v.checked, &rejected) {
                        (Some(_), Some(r)) => ui.label(RichText::new(r).small().color(red)),
                        _ => ui.label(RichText::new(v.released.as_ref().map(stamp_text).unwrap_or_default()).small()),
                    };
                    let (sig, color) = match sigs.get(i).copied().unwrap_or(SigState::None) {
                        SigState::Valid => (tr(lang, "ver.sig_valid"), Color32::from_rgb(30, 120, 50)),
                        SigState::Invalid => (tr(lang, "ver.sig_invalid"), Color32::from_rgb(180, 50, 40)),
                        SigState::None => (tr(lang, "ver.sig_none"), Color32::from_gray(140)),
                    };
                    let state = sigs.get(i).copied().unwrap_or(SigState::None);
                    let sig = if state != SigState::None && h.by_card(i) { format!("{sig} {}", tr(lang, "ver.sig_card")) } else { sig.to_string() };
                    let r = ui.add(egui::Label::new(RichText::new(sig).small().color(color)).sense(egui::Sense::click()));
                    if state != SigState::None {
                        let r = r.on_hover_text(tr(lang, "ver.details_tip"));
                        if r.double_clicked() || r.clicked() {
                            w.sel = Some(i);
                            if r.double_clicked() {
                                w.details = Some(i);
                            }
                        }
                    }
                    ui.label(RichText::new(comment).small());
                    let notes: Vec<String> = v.notes.iter().map(|n| note_text(lang, n)).collect();
                    ui.label(RichText::new(notes.join("\n")).small().color(Color32::from_rgb(190, 110, 20)));
                    ui.end_row();
                }
                // Revisions written by hand in older drawings.
                for x in rows.iter().rev().filter(|x| matches!(x.row, Row::Earlier(_))) {
                    tick_ui(ui, lang, x, full, limited, act);
                    ui.label(&x.revision.version);
                    text_ui(ui, lang, x, limited, act);
                    ui.label(RichText::new(format!("{}\n{}", x.revision.name, x.revision.date)).small());
                    for _ in 0..4 {
                        ui.label("");
                    }
                    ui.label(RichText::new(tr(lang, "ver.earlier")).small().weak());
                    ui.end_row();
                }
            });
        });
        if !rows.is_empty() {
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                let t = if places == 0 {
                    RichText::new(tr(lang, "ver.places_none").replace("{n}", &shown.to_string())).weak()
                } else {
                    let t = RichText::new(tr(lang, if shown > places { "ver.places_over" } else { "ver.places" }).replace("{n}", &shown.to_string()).replace("{m}", &places.to_string()));
                    if shown > places { t.color(Color32::from_rgb(190, 110, 20)) } else { t }
                };
                ui.label(t).on_hover_text(tr(lang, "ver.places_tip"));
                if !limited {
                    ui.separator();
                    ui.label(tr(lang, "rev.order"));
                    for (on, id) in [(false, "rev.newest_top"), (true, "rev.oldest_top")] {
                        if ui.radio(self.doc.oldest_top == on, tr(lang, id)).clicked() {
                            *act = Some(Act::OldestTop(on));
                        }
                    }
                }
            });
        }
        ui.separator();
        ui.label(tr(lang, "ver.comment"));
        ui.add(egui::TextEdit::multiline(&mut w.comment).desired_rows(2).desired_width(f32::INFINITY));
        if !limited {
            ui.horizontal(|ui| {
                let l = ui.label(tr(lang, "ver.name"));
                let mut t = w.name.clone().unwrap_or_else(|| self.me().name);
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(240.0).hint_text(&user.login).char_limit(versions::MAX_NAME)).labelled_by(l.id);
                if r.on_hover_text(tr(lang, "ver.name_new_tip")).changed() {
                    w.name = Some(t);
                }
            });
        }
        let newest = h.newest();
        // In the viewer only what is shown can be signed: the drawing must be the newest version.
        let seen = !limited || unchanged;
        let open_v = newest.is_some_and(|v| v.released.is_none() && v.rejected.is_none());
        let can_check = open_v && newest.is_some_and(|v| v.checked.is_none()) && seen;
        let can_release = open_v && newest.is_some_and(|v| v.checked.is_some()) && unchanged;
        let can_reject = open_v && seen;
        let why_release = match newest {
            None => Refused::NoVersion,
            Some(v) if v.released.is_some() => Refused::IsRelease,
            Some(v) if v.rejected.is_some() => Refused::Rejected,
            Some(v) if v.checked.is_none() => Refused::NotChecked,
            _ => Refused::Changed,
        };
        ui.horizontal(|ui| {
            if !limited {
                if ui.button(tr(lang, "ver.create")).on_hover_text(tr(lang, "ver.create_tip")).clicked() {
                    *act = Some(Act::Create);
                }
                ui.separator();
            }
            let why_check = match newest {
                None => Refused::NoVersion,
                Some(v) if v.released.is_some() => Refused::IsRelease,
                Some(v) if v.rejected.is_some() => Refused::Rejected,
                Some(v) if v.checked.is_none() && !seen => Refused::Changed,
                _ => Refused::AlreadyChecked,
            };
            if ui
                .add_enabled(can_check, egui::Button::new(tr(lang, "ver.check")))
                .on_hover_text(tr(lang, "ver.check_tip"))
                .on_disabled_hover_text(tr(lang, why_check.text_id()))
                .clicked()
            {
                *act = Some(Act::Check);
            }
            let why_reject = match newest {
                None => Refused::NoVersion,
                Some(v) if v.released.is_some() => Refused::IsRelease,
                Some(v) if v.rejected.is_some() => Refused::Rejected,
                _ => Refused::Changed,
            };
            if ui
                .add_enabled(can_reject, egui::Button::new(tr(lang, "ver.reject")))
                .on_hover_text(tr(lang, "ver.reject_tip"))
                .on_disabled_hover_text(tr(lang, why_reject.text_id()))
                .clicked()
            {
                *act = Some(Act::Reject);
            }
            ui.separator();
            if ui
                .add_enabled(can_release, egui::Button::new(tr(lang, "ver.release")))
                .on_hover_text(tr(lang, "ver.release_tip"))
                .on_disabled_hover_text(tr(lang, why_release.text_id()))
                .clicked()
            {
                *act = Some(Act::Release);
            }
        });
        let sel = w.sel.filter(|i| *i < h.versions.len());
        ui.horizontal(|ui| {
            let some = sel.is_some();
            if ui.add_enabled(some, egui::Button::new(tr(lang, "ver.view"))).on_hover_text(tr(lang, "ver.view_tip")).clicked() {
                *act = sel.map(Act::View);
            }
            if !limited {
                if ui.add_enabled(some, egui::Button::new(tr(lang, "ver.restore"))).on_hover_text(tr(lang, "ver.restore_tip")).clicked() {
                    w.confirm = sel.map(Confirm::Restore);
                }
                let can = sel.map_or(Err(None), |i| h.deletable(i).map_err(Some));
                if ui
                    .add_enabled(can.is_ok(), egui::Button::new(tr(lang, "ver.delete")))
                    .on_hover_text(tr(lang, "ver.delete_tip"))
                    .on_disabled_hover_text(tr(lang, can.err().flatten().map_or("ver.select", Refused::text_id)))
                    .clicked()
                {
                    w.confirm = sel.map(Confirm::Delete);
                }
            }
            let signed = sel.is_some_and(|i| sigs.get(i).copied().unwrap_or(SigState::None) != SigState::None);
            if ui.add_enabled(signed, egui::Button::new(tr(lang, "ver.details"))).on_hover_text(tr(lang, "ver.details_tip")).clicked() {
                w.details = sel;
            }
        });
        if let Some(c) = w.confirm {
            let label = |i: usize| h.versions.get(i).map(|v| v.label(english)).unwrap_or_default();
            let q = match c {
                Confirm::Delete(i) => tr(lang, "ver.ask_delete").replace("{}", &label(i)),
                Confirm::Restore(i) => tr(lang, "ver.ask_restore").replace("{}", &label(i)),
            };
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.label(q);
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "ver.yes")).clicked() {
                        *act = Some(match c {
                            Confirm::Delete(i) => Act::Delete(i),
                            Confirm::Restore(i) => Act::Restore(i),
                        });
                        w.confirm = None;
                    }
                    if ui.button(tr(lang, "ver.no")).clicked() {
                        w.confirm = None;
                    }
                });
            });
        }
        ui.add_space(4.0);
        let who = if user.login.is_empty() { tr(lang, "ver.no_user").to_string() } else { format!("{} ({})", user.name, user.login) };
        let key = match self.key_file() {
            Some(k) => tr(lang, "ver.key").replace("{}", &format!("{} ({})", k.name, crate::secure::fingerprint(&k.public))),
            None => tr(lang, "ver.no_key").to_string(),
        };
        ui.label(RichText::new(tr(lang, "ver.user").replace("{}", &who)).small().weak());
        ui.label(RichText::new(key).small().weak());
        ui.label(RichText::new(tr(lang, if self.versions.roles_free { "ver.roles_free" } else { "ver.roles_on" })).small().weak());
        for e in self.versions.events.iter().rev().take(3) {
            let what = tr(lang, if e.what == "roles_off" { "prot.roles_off" } else { "prot.roles_on" });
            ui.label(RichText::new(format!("{} – {} ({})", e.at, what, e.name)).small().weak());
        }
    }

    /// The details of the signatures of a version (1.19.1): who, when, whether it fits, and the
    /// certificate of a company ID card or the fingerprint of a personal key.
    fn sig_details_window(&mut self, ctx: &egui::Context, w: &mut VersionsWin) {
        let Some(i) = w.details else { return };
        let lang = self.lang;
        let Some(v) = self.versions.versions.get(i) else {
            w.details = None;
            return;
        };
        let label = v.label(self.doc.english);
        let sigs = self.versions.signatures(i);
        let today = now();
        // Ask Windows once per certificate and time.
        for (_, s, _) in &sigs {
            if s.by_card() {
                let k = (s.key.clone(), s.at.clone());
                if !w.trust.contains_key(&k) {
                    let t = crate::secure::unhex(&s.cert)
                        .and_then(|c| shapepilot_winsign::unix_time(&s.at).and_then(|t| shapepilot_winsign::trusted(&c, t)));
                    w.trust.insert(k, t);
                }
            }
        }
        let mut open = true;
        egui::Window::new(tr(lang, "sigd.title").replace("{}", &label))
            .id(egui::Id::new("sp_sig_details"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                    for (role, s, ok) in &sigs {
                        let role_id = match *role {
                            versions::ROLE_CHECKED => "sigd.role_checked",
                            versions::ROLE_RELEASED => "sigd.role_released",
                            versions::ROLE_REJECTED => "sigd.role_rejected",
                            _ => "sigd.role_created",
                        };
                        ui.label(RichText::new(format!("{} – {}", tr(lang, role_id), s.who())).strong());
                        let (text, color) = if s.sig.is_empty() {
                            (tr(lang, "sigd.unsigned"), Color32::from_gray(130))
                        } else if *ok {
                            (tr(lang, "sigd.valid"), Color32::from_rgb(30, 120, 50))
                        } else {
                            (tr(lang, "sigd.invalid"), Color32::from_rgb(180, 50, 40))
                        };
                        egui::Grid::new(("sp_sigd", *role)).num_columns(2).spacing([12.0, 2.0]).show(ui, |ui| {
                            let mut row = |k: &str, val: RichText| {
                                ui.label(RichText::new(tr(lang, k)).small());
                                ui.label(val);
                                ui.end_row();
                            };
                            row("sigd.state", RichText::new(text).color(color));
                            row("sigd.at", RichText::new(&s.at).small());
                            if !s.login.is_empty() {
                                row("sigd.login", RichText::new(&s.login).small());
                            }
                            if s.sig.is_empty() {
                                // Nothing more to show for an unsigned stamp.
                            } else if let Some(c) = s.by_card().then(|| s.cert_info()).flatten() {
                                row("sigd.kind", RichText::new(tr(lang, "sigd.card")).small());
                                row("sigd.subject", RichText::new(&c.subject).small());
                                row("sigd.issuer", RichText::new(&c.issuer).small());
                                row("sigd.serial", RichText::new(&c.serial).small());
                                row("sigd.validity", RichText::new(format!("{} – {} (UTC)", c.not_before, c.not_after)).small());
                                let then = if c.valid_at(&s.at) { tr(lang, "sigd.valid_then") } else { tr(lang, "sigd.not_valid_then") };
                                row("sigd.then", RichText::new(then).small());
                                if today.as_str() > c.not_after.as_str() {
                                    row("sigd.now", RichText::new(tr(lang, "sigd.expired_now")).small().color(Color32::from_rgb(190, 110, 20)));
                                }
                                let trust = match w.trust.get(&(s.key.clone(), s.at.clone())).copied().flatten() {
                                    Some(true) => RichText::new(tr(lang, "sigd.trusted")).small().color(Color32::from_rgb(30, 120, 50)),
                                    Some(false) => RichText::new(tr(lang, "sigd.untrusted")).small().color(Color32::from_rgb(190, 110, 20)),
                                    None => RichText::new(tr(lang, "sigd.trust_unknown")).small().weak(),
                                };
                                row("sigd.trust", trust);
                                row("sigd.fingerprint", RichText::new(&c.fingerprint).small().monospace());
                            } else if s.by_card() {
                                row("sigd.kind", RichText::new(tr(lang, "sigd.card")).small());
                                row("sigd.subject", RichText::new(tr(lang, "sigd.cert_broken")).small().color(Color32::from_rgb(180, 50, 40)));
                            } else {
                                row("sigd.kind", RichText::new(tr(lang, "sigd.key")).small());
                                row("sigd.fingerprint", RichText::new(crate::secure::fingerprint(&s.key)).small().monospace());
                            }
                        });
                        ui.add_space(6.0);
                    }
                    if sigs.is_empty() {
                        ui.label(tr(lang, "ver.sig_none"));
                    }
                    ui.label(RichText::new(tr(lang, "sigd.note")).small().weak());
                });
            });
        if !open {
            w.details = None;
        }
    }

    /// The drawing needs a file before versions go into it.
    fn version_file(&mut self) -> bool {
        self.files.path.is_some() || self.save_as()
    }

    pub(crate) fn version_act(&mut self, act: Act, w: &mut VersionsWin, user: &User, signer: Option<&Signer>) {
        let lang = self.lang;
        let at = now();
        let comment = w.comment.clone();
        let refused = |app: &mut ShapeApp, r: Refused| {
            let mut t = tr(lang, r.text_id()).to_string();
            let why = signer.map(|s| s.error()).unwrap_or_default();
            if r == Refused::SignFailed && !why.is_empty() {
                t = format!("{t} {why}");
            }
            app.set_status(t);
        };
        match act {
            Act::Create | Act::Check | Act::Release => {
                if !self.version_file() {
                    return;
                }
                self.sync_page();
                let mut d = self.drawing();
                // A name the user has chosen goes into the title block, too.
                if matches!(act, Act::Create) && signer.is_none() && !user.name.eq_ignore_ascii_case(&user.login) {
                    d.meta.props.author.clear();
                }
                let result = match act {
                    Act::Create => self.versions.create(&mut d, user, &at, &comment, true, signer).map(Some),
                    Act::Check if signer.is_none() => Err(Refused::NeedsKey),
                    Act::Check => self.versions.check(&mut d, user, &at, &comment, signer).map(|()| None),
                    _ if signer.is_none() => Err(Refused::NeedsKey),
                    _ => self.versions.release(&mut d, user, &at, &comment, true, signer).map(Some),
                };
                match result {
                    Ok(made) => {
                        // The fields of the drawing (title block) show the new values, and the
                        // version keeps what they show.
                        self.doc = d.meta.props;
                        if made.is_some() {
                            let places = self.revision_places();
                            self.versions.move_ticks(&mut self.doc, places);
                        }
                        self.refresh_fields();
                        if let Some(i) = made {
                            self.sync_page();
                            let d = self.drawing();
                            self.versions.retake(i, &d);
                            w.sel = Some(i);
                        }
                        w.comment.clear();
                        // The first name typed here is the one from now on; later it is for once.
                        if let Some(n) = w.name.take().filter(|n| matches!(act, Act::Create) && signer.is_none() && !n.trim().is_empty())
                            && self.files.opts.my_name.trim().is_empty()
                        {
                            self.files.opts.my_name = n.trim().to_string();
                        }
                        let label = self.versions.newest().map(|v| v.label(self.doc.english)).unwrap_or_default();
                        let id = match act {
                            Act::Create => "ver.created",
                            Act::Check => "ver.checked",
                            _ => "ver.released",
                        };
                        if self.save() {
                            self.set_status(tr(lang, id).replace("{}", &label));
                        }
                    }
                    Err(r) => refused(self, r),
                }
            }
            Act::Reject => {
                if !self.version_file() {
                    return;
                }
                self.sync_page();
                let d = self.drawing();
                let result = if signer.is_none() { Err(Refused::NeedsKey) } else { self.versions.reject(&d, user, &at, &comment, signer) };
                match result {
                    Ok(()) => {
                        w.comment.clear();
                        let label = self.versions.newest().map(|v| v.label(self.doc.english)).unwrap_or_default();
                        if self.save() {
                            self.set_status(tr(lang, "ver.rejected").replace("{}", &label));
                        }
                    }
                    Err(r) => refused(self, r),
                }
            }
            Act::View(i) => self.view_version(i),
            Act::Restore(i) => {
                if !self.version_file() {
                    return;
                }
                self.sync_page();
                let now_d = self.drawing();
                let label = self.versions.versions.get(i).map(|v| v.label(self.doc.english)).unwrap_or_default();
                let before = tr(lang, "ver.before_restore").replace("{}", &label);
                let after = tr(lang, "ver.restored_from").replace("{}", &label);
                let mut history = self.versions.clone();
                match history.restore(&now_d, i, user, &at, &before, &after, signer) {
                    Ok(mut back) => {
                        back.history = history;
                        // The protection of now stays.
                        back.meta.guard = self.guard.clone();
                        let path = self.files.path.clone();
                        let pw = self.open_pw.take();
                        self.load_drawing(back, path);
                        self.open_pw = pw;
                        self.refresh_fields();
                        self.sync_page();
                        let d = self.drawing();
                        let newest = self.versions.versions.len().saturating_sub(1);
                        self.versions.retake(newest, &d);
                        self.versions_win = None;
                        w.sel = Some(newest);
                        if self.save() {
                            self.set_status(tr(lang, "ver.restored").replace("{}", &label));
                        }
                    }
                    Err(r) => refused(self, r),
                }
            }
            Act::Delete(i) => match self.versions.delete(i, &mut self.doc) {
                Ok(()) => {
                    w.sel = None;
                    self.refresh_fields();
                    if self.save() {
                        self.set_status(tr(lang, "ver.deleted").to_string());
                    }
                }
                Err(r) => refused(self, r),
            },
            // Done where the window ends.
            Act::Show(..) | Act::Text(..) | Act::Name(..) | Act::OldestTop(_) => {}
        }
    }

    /// Ansehen: the version in a window of its own, as a copy without a file.
    fn view_version(&mut self, i: usize) {
        let lang = self.lang;
        let Some(mut d) = self.versions.drawing(i) else {
            self.set_status(tr(lang, "ver.missing").to_string());
            return;
        };
        let label = self.versions.versions.get(i).map(|v| v.label(self.doc.english)).unwrap_or_default();
        d.meta.view_only = format!("{} – {} {label}", self.doc_name(), tr(lang, "ver.version"));
        d.meta.view_version = self.versions.versions.get(i).map(|v| Box::new(v.clone()));
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("shapepilot-version-{}-{n}.{}", std::process::id(), crate::doc::EXT));
        match crate::doc::write(&d).map_err(|e| e.to_string()).and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
            Ok(()) => self.requests.spawn.push(Some(path)),
            Err(e) => self.files.error = Some(format!("{}\n{e}", tr(lang, "ver.view_failed"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{Kind, Shape};

    fn user(l: &str) -> User {
        User { login: l.into(), name: l.to_uppercase() }
    }

    #[test]
    fn the_name_for_versions_without_a_signature() {
        let dir = std::env::temp_dir().join(format!("sp-vername-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let mut a = ShapeApp::new("t", Lang::De);
        a.files.path = Some(dir.join("plan.spdx"));
        a.doc.author = "alt".into();
        let mut w = VersionsWin::new();
        // The first name typed in the window is kept in the settings.
        w.name = Some("D. Muster".into());
        let u = a.version_user(&w);
        a.version_act(Act::Create, &mut w, &u, None);
        assert_eq!((a.doc.author.as_str(), a.files.opts.my_name.as_str()), ("D. Muster", "D. Muster"));
        assert!(w.name.is_none());
        // Another one is for once.
        w.name = Some("Vertretung".into());
        let u = a.version_user(&w);
        a.version_act(Act::Create, &mut w, &u, None);
        assert_eq!((a.doc.author.as_str(), a.files.opts.my_name.as_str()), ("Vertretung", "D. Muster"));
        assert_eq!(a.version_user(&w).name, "D. Muster");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn create_check_release_restore_and_view() {
        let dir = std::env::temp_dir().join(format!("sp-versions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("plan.spdx");
        let mut a = ShapeApp::new("t", Lang::De);
        a.files.path = Some(file.clone());
        a.doc.english = false;
        a.add_shape(Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (40.0, 30.0)), false);
        let mut w = VersionsWin::new();
        a.version_act(Act::Create, &mut w, &user("anna"), None);
        assert_eq!(a.versions.versions.len(), 1);
        assert_eq!(a.doc.revision, "0.1 Entwurf");
        assert_eq!(a.doc.author, "ANNA");
        // Saved with the version.
        let (d, _) = crate::doc::load_file(&file).expect("saved");
        assert_eq!(d.history.versions.len(), 1);
        assert!(d.history.unchanged(&d));
        let kb = crate::secure::KeyFile::create("BERT", "t", "b").and_then(|k| k.unlock("b")).expect("key");
        a.version_act(Act::Check, &mut w, &user("bert"), Some(&kb));
        assert_eq!(a.doc.checker, "BERT");
        let kc = crate::secure::KeyFile::create("CARL", "t", "c").and_then(|k| k.unlock("c")).expect("key");
        a.version_act(Act::Release, &mut w, &user("carl"), Some(&kc));
        assert_eq!(a.versions.versions.len(), 2);
        assert_eq!(a.doc.revision, "1.0");
        assert_eq!(a.doc.approved, "CARL");
        assert_eq!(a.doc.revisions.last().map(|r| r.version.as_str()), Some("1.0"));
        // A change after the release: a new draft is needed before the next release.
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (50.0, 10.0), (70.0, 30.0)), false);
        a.version_act(Act::Create, &mut w, &user("anna"), None);
        assert_eq!(a.doc.revision, "1.1");
        let shapes_now = a.shapes.len();
        // Back to 0.1: the drawing shows one shape again, 0.1 comes back as 1.2.
        a.version_act(Act::Restore(0), &mut w, &user("anna"), None);
        assert_eq!(a.shapes.len(), shapes_now - 1);
        assert_eq!(a.versions.newest().map(|v| v.label(false)), Some("1.2".to_string()));
        assert!(a.files.path.as_deref() == Some(file.as_path()));
        // Ansehen: a copy in a new window, without file and without versions.
        a.view_version(0);
        let Some(Some(p)) = a.requests.spawn.last().cloned() else { panic!("no window asked for") };
        let mut b = ShapeApp::new("t", Lang::De);
        b.open_path(&p, false);
        assert!(b.files.path.is_none() && b.versions.is_empty());
        assert!(b.files.view_label.as_deref().is_some_and(|l| l.contains("0.1 Entwurf")), "{:?}", b.files.view_label);
        assert!(!p.exists(), "the copy is gone once read");
        // 1.19.2: the copy is a viewer: it knows who did what, and it only looks.
        assert!(b.viewing());
        assert_eq!(b.files.view_sigs.iter().map(|(r, s, _)| (*r, s.name.clone())).collect::<Vec<_>>(), vec![(versions::ROLE_CREATED, "ANNA".to_string()), (versions::ROLE_CHECKED, "BERT".to_string())]);
        assert!(b.files.view_sigs[1].2, "the checker's signature fits the version shown");
        let n = b.shapes.len();
        b.run("edit.select_all");
        b.run("edit.delete");
        assert_eq!(b.shapes.len(), n, "nothing changes in the viewer");
        assert_eq!(b.status.as_deref(), Some(tr(Lang::De, "viewer.not_here")));
        assert!(crate::viewer::allowed("file.print") && crate::viewer::allowed("file.save_as") && !crate::viewer::allowed("file.save"));
        let ctx = egui::Context::default();
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| b.ui(ui)).textures_delta.clear();
        }
        // Speichern unter keeps the viewer.
        let copy = dir.join("kopie.spdx");
        b.save_to(&copy, false);
        assert!(copy.exists() && b.viewing());
        b.run("viewer.close");
        assert!(b.requests.quit);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_title_block_shows_the_ticked_versions() {
        let mut a = ShapeApp::new("t", Lang::De);
        a.doc.english = false;
        let file = std::env::temp_dir().join(format!("sp-ticks-{}.spdx", std::process::id()));
        a.files.path = Some(file.clone());
        let mut h = crate::head::title_block_a3();
        h.id = a.new_id();
        a.shapes.push(h);
        assert_eq!(a.revision_places(), 3);
        let mut w = VersionsWin::new();
        for k in 1..=4 {
            w.comment = format!("Stand {k}");
            a.version_act(Act::Create, &mut w, &user("anna"), None);
        }
        let shown = |a: &ShapeApp| a.doc.revisions.iter().map(|r| r.description.clone()).collect::<Vec<_>>();
        assert_eq!(shown(&a), ["Stand 1", "Stand 3", "Stand 4"]);
        a.versions.set_row_text(&mut a.doc, Row::Version(2), "Kameras");
        a.save();
        // Read again: the same, nothing to save.
        let mut b = ShapeApp::new("t", Lang::De);
        a.release_lock();
        b.open_path(&file, false);
        assert_eq!(shown(&b), ["Stand 1", "Kameras", "Stand 4"]);
        assert!(b.doc.earlier.is_empty());
        b.check_dirty(1e9);
        assert!(!b.files.dirty);
        // Deleting the newest: asked in the window, then its number is free.
        b.version_act(Act::Delete(3), &mut w, &user("anna"), None);
        assert_eq!(b.doc.revision, "0.3 Entwurf");
        assert_eq!(shown(&b), ["Stand 1", "Stand 2", "Kameras"]);
        b.version_act(Act::Create, &mut w, &user("anna"), None);
        assert_eq!(b.doc.revision, "0.4 Entwurf");
        // Through the window: the comment goes with the version, and nothing is left to save.
        let ctx = egui::Context::default();
        let mut w = VersionsWin { comment: "Stand 5".into(), ..VersionsWin::new() };
        b.versions_finish(&ctx, w.clone(), Some(Act::Create), true);
        assert_eq!(b.versions_win.as_ref().map(|w| w.comment.as_str()), Some(""));
        assert_eq!(shown(&b), ["Stand 1", "", "Stand 5"]);
        b.version_act(Act::Delete(4), &mut w, &user("anna"), None);
        b.refresh_fields();
        b.check_dirty(2e9);
        assert!(!b.files.dirty);
        // The window draws with all of it.
        b.doc.earlier.push(crate::frames::Earlier { revision: crate::frames::Revision { version: "A".into(), ..Default::default() }, shown: false });
        b.versions_win = Some(VersionsWin { confirm: Some(Confirm::Delete(3)), sel: Some(3), ..VersionsWin::new() });
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| b.versions_window(ui.ctx())).textures_delta.clear();
        }
        b.release_lock();
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_title_block_follows_the_frame() {
        let mut a = ShapeApp::new("t", Lang::De);
        let [iso, _] = crate::frames::frame_templates(false);
        a.use_frame(&iso);
        let mut h = crate::head::title_block_a3();
        h.id = a.new_id();
        let id = h.id;
        a.shapes.push(h);
        let ctx = egui::Context::default();
        let mut frame = |a: &mut ShapeApp| {
            for _ in 0..3 {
                ctx.run_ui(egui::RawInput::default(), |ui| a.ui(ui)).textures_delta.clear();
            }
        };
        frame(&mut a);
        let right = |a: &ShapeApp| a.shapes.iter().find(|s| s.id == id).map(|s| s.bounds().2).expect("head");
        let was = right(&a);
        if let Some(f) = a.shapes.iter_mut().find_map(|s| s.frame.as_mut()) {
            f.margin = [10.0; 4];
        }
        frame(&mut a);
        assert!((right(&a) - (was - 10.0)).abs() < 1e-6, "{} {}", was, right(&a));
        assert_ne!(a.status.as_deref(), Some(tr(Lang::De, "lock.held")));
    }

    #[test]
    fn signature_details_show_keys_and_cards() {
        let mut a = ShapeApp::new("t", Lang::De);
        a.doc.english = false;
        a.files.path = Some(std::env::temp_dir().join(format!("sp-sigd-{}.spdx", std::process::id())));
        let ka = crate::secure::KeyFile::create("Muster Anna", "t", "a").and_then(|k| k.unlock("a")).expect("key");
        let mut w = VersionsWin::new();
        a.version_act(Act::Create, &mut w, &user("anna"), Some(&ka));
        // A checked stamp that claims a card certificate (not signed by it, so it shows invalid).
        let cert = include_bytes!("../../shapes/src/testdata/test_rsa.der");
        if let Some(v) = a.versions.versions.get_mut(0) {
            let mut s = v.created.clone();
            s.cert = crate::secure::hex(cert);
            s.key = crate::secure::sha256_hex(cert);
            s.alg = crate::certs::ALG_RSA.into();
            v.checked = Some(s);
        }
        let sigs = a.versions.signatures(0);
        assert_eq!(sigs.len(), 2);
        assert!(sigs[0].2, "the personal key's signature fits");
        assert!(!sigs[1].2 && sigs[1].1.by_card(), "the forged card stamp does not");
        assert!(a.versions.by_card(0));
        assert_eq!(sigs[1].1.cert_info().map(|c| c.name), Some("Muster Anna".to_string()));
        w.details = Some(0);
        a.versions_win = Some(w);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| a.versions_window(ui.ctx())).textures_delta.clear();
        }
        assert!(a.versions_win.as_ref().is_some_and(|w| w.details == Some(0)));
        let _ = a.files.path.take().map(std::fs::remove_file);
    }

    #[test]
    fn reject_and_the_shapepilot_viewer() {
        let dir = std::env::temp_dir().join(format!("sp-viewer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("plan.spdx");
        let mut a = ShapeApp::new("t", Lang::De);
        a.files.path = Some(file.clone());
        a.doc.english = false;
        a.add_shape(Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (40.0, 30.0)), false);
        let mut w = VersionsWin::new();
        a.version_act(Act::Create, &mut w, &user("anna"), None);
        a.release_lock();
        // The Viewer opens the drawing, shows its versions and changes nothing in it.
        let mut v = ShapeApp::new("t", Lang::De);
        v.standalone = true;
        v.open_file(&file);
        assert!(v.viewing() && v.viewer_main());
        assert_eq!(v.versions.versions.len(), 1);
        let n = v.shapes.len();
        v.run("edit.select_all");
        v.run("edit.delete");
        assert_eq!(v.shapes.len(), n);
        let ctx = egui::Context::default();
        for _ in 0..3 {
            ctx.run_ui(egui::RawInput::default(), |ui| v.ui(ui)).textures_delta.clear();
        }
        assert!(v.versions_win.as_ref().is_some_and(|w| w.unchanged), "the drawing is its newest version");
        assert_eq!(v.files.view_sigs.first().map(|(_, s, _)| s.name.clone()), Some("ANNA".to_string()), "the band knows the author");
        // Rejecting needs a reason, then it is signed and saved.
        let kb = crate::secure::KeyFile::create("BERT", "t", "b").and_then(|k| k.unlock("b")).expect("key");
        let mut vw = v.versions_win.clone().unwrap_or_else(VersionsWin::new);
        v.version_act(Act::Reject, &mut vw, &user("bert"), Some(&kb));
        assert_eq!(v.status.as_deref(), Some(tr(Lang::De, "ver.needs_comment")));
        vw.comment = "Bemaßung fehlt".into();
        v.version_act(Act::Reject, &mut vw, &user("bert"), Some(&kb));
        assert_eq!(v.versions.versions[0].rejected.as_ref().map(|s| s.name.as_str()), Some("BERT"));
        let (d, _) = crate::doc::load_file(&file).expect("saved");
        assert!(d.history.versions[0].rejected.is_some(), "the Viewer saved the rejection");
        assert_eq!(d.history.verify(0), versions::SigState::Valid);
        v.version_act(Act::Check, &mut vw, &user("bert"), Some(&kb));
        assert_eq!(v.status.as_deref(), Some(tr(Lang::De, "ver.is_rejected")));
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| v.ui(ui)).textures_delta.clear();
        }
        // Only drawings open in the Viewer.
        let other = dir.join("vorlage.sptx");
        let _ = std::fs::write(&other, "x");
        let mut v2 = ShapeApp::new("t", Lang::De);
        v2.standalone = true;
        v2.open_file(&other);
        assert!(v2.files.error.as_deref().is_some_and(|e| e.starts_with(tr(Lang::De, "viewer.only_drawings"))));
        v.release_lock();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
