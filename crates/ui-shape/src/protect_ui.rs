//! Protection (1.19): Datei › Schützen… (the passwords to open and to protect, the role check),
//! the personal signing key (Extras › Einstellungen › Unterschrift) and the password prompt the
//! protected actions ask through. The cryptography is [`crate::secure`].

use std::path::{Path, PathBuf};

use egui::{Color32, RichText};

use crate::ShapeApp;
use crate::docfile::FileAsk;
use crate::i18n::tr;
use crate::secure::{self, KeyFile, Signer};
use crate::versions_ui::{Act, VersionsWin};

/// Name of the personal key in the settings folder.
const KEY_FILE: &str = "signing-key.json";
/// What was signed with last ("key", or the SHA-256 of a card's certificate), in the settings folder.
const CHOICE_FILE: &str = "signing-choice.txt";
/// Extension of exported keys.
pub(crate) const KEY_EXT: &str = "spkey";

/// What a password is asked for.
#[derive(Clone, Debug)]
pub(crate) enum PwFor {
    /// Open an encrypted drawing (path, as template).
    Open(PathBuf, bool),
    /// Switch the drawing protection off.
    Unprotect,
    /// Apply the shape protection settings of the Protection window.
    ShapeLocks(crate::sheetui::ProtectDlg),
    /// Sign a version action with the personal key.
    Sign(Act, VersionsWin),
    /// Take over an encrypted recovery file.
    Recover(crate::docfile::Recovery),
    /// Export or save as template although the drawing is encrypted (no password, a question).
    ExportPlain(String),
}

/// What a version is signed with (1.19.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SignWith {
    /// The personal key (asks its password).
    Key,
    /// A company ID card: the certificate (DER); the card's software asks the PIN.
    Card(Vec<u8>),
}

impl SignWith {
    /// How the choice is remembered.
    fn id(&self) -> String {
        match self {
            SignWith::Key => "key".into(),
            SignWith::Card(c) => secure::sha256_hex(c),
        }
    }
}

/// The open password prompt.
#[derive(Clone, Debug)]
pub(crate) struct PwAsk {
    pub what: PwFor,
    pub input: String,
    pub wrong: bool,
    focus: bool,
    /// Signing: what can be signed with (text shown), and which is chosen.
    pub choices: Vec<(SignWith, String)>,
    pub pick: usize,
}

impl PwAsk {
    pub(crate) fn new(what: PwFor) -> Self {
        PwAsk { what, input: String::new(), wrong: false, focus: true, choices: Vec::new(), pick: 0 }
    }

    fn picked(&self) -> SignWith {
        self.choices.get(self.pick).map_or(SignWith::Key, |c| c.0.clone())
    }
}

/// The company ID card certificates that can sign now (Windows; empty elsewhere): valid today,
/// allowed to sign and with a key ShapePilot supports. With the text to show.
pub(crate) fn card_choices(lang: crate::i18n::Lang, now: &str) -> Vec<(SignWith, String)> {
    let mut out: Vec<(SignWith, String)> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for der in shapepilot_winsign::certificates() {
        let Some(i) = crate::certs::cert_info(&der) else { continue };
        if !i.may_sign || i.alg.is_empty() || !i.valid_at(now) || !seen.insert(i.fingerprint.clone()) {
            continue;
        }
        let until = i.not_after.split(' ').next().unwrap_or_default().to_string();
        let text = tr(lang, "sign.card_item").replace("{name}", &i.display_name()).replace("{issuer}", &i.issuer_name).replace("{until}", &until);
        out.push((SignWith::Card(der), text));
    }
    out
}

/// The text of a card's refusal.
fn card_error(lang: crate::i18n::Lang, e: shapepilot_winsign::SignError) -> String {
    use shapepilot_winsign::SignError as E;
    match e {
        E::NotThere => tr(lang, "card.not_there").to_string(),
        E::Cancelled => tr(lang, "card.cancelled").to_string(),
        E::NotFound => tr(lang, "card.not_found").to_string(),
        E::NoKey(code) => format!("{} ({code})", tr(lang, "card.no_key")),
        E::Unsupported => tr(lang, "card.unsupported").to_string(),
        E::Failed(code) => format!("{} ({code})", tr(lang, "card.failed")),
    }
}

/// A signer for the card certificate `der`.
pub(crate) fn card_signer(lang: crate::i18n::Lang, der: Vec<u8>) -> Option<Signer> {
    let alg = crate::certs::cert_info(&der)?.alg;
    let cert = der.clone();
    Signer::card(der, Box::new(move |hash: &[u8]| shapepilot_winsign::sign(&cert, hash, &alg).map_err(|e| card_error(lang, e))))
}

/// The open Datei › Schützen… window.
#[derive(Clone, Debug, Default)]
pub(crate) struct ProtectWin {
    open_new: String,
    open_rep: String,
    guard_now: String,
    guard_new: String,
    guard_rep: String,
    msg: Option<(bool, String)>,
}

/// The open key window.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeyWin {
    name: String,
    pw: String,
    rep: String,
    old: String,
    msg: Option<(bool, String)>,
    ask_replace: Option<KeyFile>,
}

fn pw_field(ui: &mut egui::Ui, text: &mut String, label: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([190.0, 18.0], egui::Label::new(label));
        ui.add(egui::TextEdit::singleline(text).password(true).desired_width(200.0));
    });
}

fn note(ui: &mut egui::Ui, msg: &Option<(bool, String)>) {
    if let Some((ok, m)) = msg {
        ui.label(RichText::new(m).color(if *ok { Color32::from_rgb(30, 120, 50) } else { Color32::from_rgb(180, 50, 40) }));
    }
}

impl ShapeApp {
    /// The personal key, if there is one.
    pub(crate) fn key_file(&self) -> Option<KeyFile> {
        let p = self.key_path()?;
        KeyFile::parse(&std::fs::read_to_string(p).ok()?)
    }

    fn key_path(&self) -> Option<PathBuf> {
        self.files.data_dir.as_ref().map(|d| d.join(KEY_FILE))
    }

    fn write_key(&self, k: &KeyFile) -> Result<(), String> {
        let p = self.key_path().ok_or_else(|| tr(self.lang, "key.no_folder").to_string())?;
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        crate::doc::save_file(&p, k.to_text().as_bytes(), &crate::doc::Backup::None).map(|_| ())
    }

    /// Whether `pw` is the password that guards the protection (true when there is none).
    pub(crate) fn guard_ok(&self, pw: &str) -> bool {
        self.guard.is_empty() || secure::check(&self.guard, pw)
    }

    /// Ask for a password before `what`.
    pub(crate) fn ask_pw(&mut self, what: PwFor) {
        self.pw_ask = Some(PwAsk::new(what));
    }

    /// The prompt, and what happens with its answer.
    pub(crate) fn pw_window(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.pw_ask.take() else { return };
        let lang = self.lang;
        let (title, text) = match &a.what {
            PwFor::Open(p, _) => (tr(lang, "pw.open_title"), tr(lang, "pw.open").replace("{}", &crate::docfile::file_name(p))),
            PwFor::Recover(r) => (
                tr(lang, "pw.open_title"),
                tr(lang, "pw.recover").replace("{}", &r.original.as_deref().map(crate::docfile::file_name).unwrap_or_default()),
            ),
            PwFor::Unprotect => (tr(lang, "pw.guard_title"), tr(lang, "pw.unprotect").to_string()),
            PwFor::ShapeLocks(_) => (tr(lang, "pw.guard_title"), tr(lang, "pw.locks").to_string()),
            PwFor::Sign(..) if a.choices.len() > 1 || a.picked() != SignWith::Key => (tr(lang, "pw.sign_title"), tr(lang, "sign.with").to_string()),
            PwFor::Sign(..) => (tr(lang, "pw.sign_title"), tr(lang, "pw.sign").replace("{}", &self.key_file().map(|k| k.name).unwrap_or_default())),
            PwFor::ExportPlain(_) => (tr(lang, "pw.export_title"), tr(lang, "pw.export").to_string()),
        };
        let signing = matches!(a.what, PwFor::Sign(..));
        let needs_pw = !matches!(a.what, PwFor::ExportPlain(_)) && !(signing && a.picked() != SignWith::Key);
        let may_skip = matches!(&a.what, PwFor::Sign(Act::Create, _));
        let (mut ok, mut cancel, mut skip) = (false, false, false);
        egui::Window::new(title).id(egui::Id::new("sp_pw")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                ui.label(text);
                if signing && (a.choices.len() > 1 || a.picked() != SignWith::Key) {
                    for (k, (_, t)) in a.choices.iter().enumerate() {
                        ui.radio_value(&mut a.pick, k, t.as_str());
                    }
                    if a.picked() == SignWith::Key {
                        ui.label(tr(lang, "sign.key_pw"));
                    } else {
                        ui.label(RichText::new(tr(lang, "sign.card_pin")).small().weak());
                    }
                }
                if needs_pw {
                    let r = ui.add(egui::TextEdit::singleline(&mut a.input).password(true).desired_width(260.0));
                    if a.focus {
                        r.request_focus();
                        a.focus = false;
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        ok = true;
                    }
                    if a.wrong {
                        ui.label(RichText::new(tr(lang, "pw.wrong")).color(Color32::from_rgb(180, 50, 40)));
                    }
                }
                ui.horizontal(|ui| {
                    ok |= ui.button(tr(lang, if needs_pw { "dlg.ok" } else { "pw.go_on" })).clicked();
                    if may_skip {
                        skip = ui.button(tr(lang, "pw.no_signature")).clicked();
                    }
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            },
        );
        if cancel || (!ok && !skip) {
            if !cancel {
                self.pw_ask = Some(a);
            }
            return;
        }
        let pw = std::mem::take(&mut a.input);
        match a.what.clone() {
            PwFor::Open(p, template) => {
                if !self.open_path_pw(&p, template, Some(pw)) {
                    self.pw_ask = Some(PwAsk { wrong: true, focus: true, ..a });
                }
            }
            PwFor::Recover(r) => {
                if !self.recover_with(&r, Some(pw)) {
                    self.pw_ask = Some(PwAsk { wrong: true, focus: true, ..a });
                }
            }
            PwFor::Unprotect => {
                if self.guard_ok(&pw) {
                    self.protect = false;
                    self.files.dirty = true;
                } else {
                    self.pw_ask = Some(PwAsk { wrong: true, focus: true, ..a });
                }
            }
            PwFor::ShapeLocks(d) => {
                if self.guard_ok(&pw) {
                    self.apply_locks(&d);
                } else {
                    self.pw_ask = Some(PwAsk { wrong: true, focus: true, ..a });
                }
            }
            PwFor::Sign(act, mut w) => {
                let with = a.picked();
                let signer: Option<Signer> = if skip {
                    None
                } else if let SignWith::Card(der) = &with {
                    match card_signer(lang, der.clone()) {
                        Some(s) => Some(s),
                        None => {
                            self.set_status(tr(lang, "card.unsupported").to_string());
                            return;
                        }
                    }
                } else {
                    match self.key_file().map(|k| k.unlock(&pw)) {
                        Some(Ok(s)) => Some(s),
                        _ => {
                            self.pw_ask = Some(PwAsk { wrong: true, focus: true, ..a });
                            return;
                        }
                    }
                };
                if !skip {
                    self.remember_choice(&with);
                }
                let user = self.version_user(&w);
                self.version_act(act, &mut w, &user, signer.as_ref());
                if let Some(win) = &mut self.versions_win {
                    win.name = w.name;
                    win.comment = w.comment;
                    win.sel = w.sel;
                }
            }
            PwFor::ExportPlain(id) => {
                self.export_plain_ok = true;
                self.run(&id);
            }
        }
    }

    /// Datei › Schützen…
    pub(crate) fn protect_file_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.protect_win.take() else { return };
        let lang = self.lang;
        let mut open = true;
        let has_open = self.open_pw.is_some();
        let has_guard = !self.guard.is_empty();
        let mut roles_on = !self.versions.roles_free;
        let roles_before = roles_on;
        // What the window asked for: 0 none, 1 set open, 2 remove open, 3 set guard, 4 remove guard.
        let mut act = 0;
        egui::Window::new(tr(lang, "file.protect").trim_end_matches('…'))
            .id(egui::Id::new("sp_protect_file"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(RichText::new(tr(lang, "prot.open_head")).strong());
                ui.label(RichText::new(tr(lang, if has_open { "prot.open_on" } else { "prot.open_off" })).small());
                pw_field(ui, &mut w.open_new, tr(lang, "prot.new"));
                pw_field(ui, &mut w.open_rep, tr(lang, "prot.repeat"));
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, if has_open { "prot.change" } else { "prot.set" })).clicked() {
                        act = 1;
                    }
                    if ui.add_enabled(has_open, egui::Button::new(tr(lang, "prot.remove"))).clicked() {
                        act = 2;
                    }
                });
                ui.separator();
                ui.label(RichText::new(tr(lang, "prot.guard_head")).strong());
                ui.label(RichText::new(tr(lang, if has_guard { "prot.guard_on" } else { "prot.guard_off" })).small());
                if has_guard {
                    pw_field(ui, &mut w.guard_now, tr(lang, "prot.current"));
                }
                pw_field(ui, &mut w.guard_new, tr(lang, "prot.new"));
                pw_field(ui, &mut w.guard_rep, tr(lang, "prot.repeat"));
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, if has_guard { "prot.change" } else { "prot.set" })).clicked() {
                        act = 3;
                    }
                    if ui.add_enabled(has_guard, egui::Button::new(tr(lang, "prot.remove"))).clicked() {
                        act = 4;
                    }
                });
                ui.separator();
                ui.label(RichText::new(tr(lang, "prot.roles_head")).strong());
                ui.checkbox(&mut roles_on, tr(lang, "prot.roles"));
                if has_guard {
                    ui.label(RichText::new(tr(lang, "prot.roles_needs")).small().weak());
                }
                ui.separator();
                note(ui, &w.msg);
                ui.label(RichText::new(tr(lang, "prot.limits")).small().weak());
            });
        let mut changed = false;
        let fail = |w: &mut ProtectWin, id: &str| w.msg = Some((false, tr(lang, id).to_string()));
        match act {
            1 => {
                if w.open_new.is_empty() || w.open_new != w.open_rep {
                    fail(&mut w, "prot.mismatch");
                } else {
                    self.open_pw = Some(std::mem::take(&mut w.open_new));
                    w.open_rep.clear();
                    w.msg = Some((true, tr(lang, "prot.open_done").to_string()));
                    changed = true;
                }
            }
            2 => {
                self.open_pw = None;
                w.msg = Some((true, tr(lang, "prot.open_removed").to_string()));
                changed = true;
            }
            3 | 4 => {
                if !self.guard_ok(&w.guard_now) {
                    fail(&mut w, "pw.wrong");
                } else if act == 4 {
                    self.guard.clear();
                    w.msg = Some((true, tr(lang, "prot.guard_removed").to_string()));
                    changed = true;
                } else if w.guard_new.is_empty() || w.guard_new != w.guard_rep {
                    fail(&mut w, "prot.mismatch");
                } else {
                    match secure::verifier(&w.guard_new) {
                        Ok(v) => {
                            self.guard = v;
                            w.msg = Some((true, tr(lang, "prot.guard_done").to_string()));
                            changed = true;
                        }
                        Err(_) => fail(&mut w, "prot.failed"),
                    }
                }
                w.guard_new.clear();
                w.guard_rep.clear();
                w.guard_now.clear();
            }
            _ => {}
        }
        if roles_on != roles_before {
            // Switching the check off needs the protection password, when there is one.
            if !roles_on && !self.guard_ok(&w.guard_now) {
                fail(&mut w, "prot.roles_pw");
            } else {
                let user = self.me();
                self.versions.set_roles_free(!roles_on, &user, &crate::frames::today_now(crate::frames::DateFmt::Iso).1, None);
                w.msg = Some((true, tr(lang, if roles_on { "prot.roles_on" } else { "prot.roles_off" }).to_string()));
                w.guard_now.clear();
                changed = true;
            }
        }
        if changed && self.files.path.is_some() {
            self.save();
        }
        if open {
            self.protect_win = Some(w);
        }
    }

    /// The personal key window.
    pub(crate) fn key_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.key_win.take() else { return };
        let lang = self.lang;
        let key = self.key_file();
        let mut open = true;
        // 1 create, 2 export, 3 import, 4 new password, 5 replace confirmed.
        let mut act = 0;
        egui::Window::new(tr(lang, "key.title")).id(egui::Id::new("sp_key")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            match &key {
                None => {
                    ui.label(tr(lang, "key.none"));
                    ui.horizontal(|ui| {
                        ui.add_sized([190.0, 18.0], egui::Label::new(tr(lang, "key.name")));
                        ui.add(egui::TextEdit::singleline(&mut w.name).desired_width(200.0));
                    });
                    pw_field(ui, &mut w.pw, tr(lang, "prot.new"));
                    pw_field(ui, &mut w.rep, tr(lang, "prot.repeat"));
                    ui.label(RichText::new(tr(lang, "key.name_fixed")).small().weak());
                    if ui.button(tr(lang, "key.create")).clicked() {
                        act = 1;
                    }
                }
                Some(k) => {
                    egui::Grid::new("sp_key_g").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        ui.label(tr(lang, "key.name"));
                        ui.label(RichText::new(&k.name).strong());
                        ui.end_row();
                        ui.label(tr(lang, "key.fingerprint"));
                        ui.label(RichText::new(secure::fingerprint(&k.public)).monospace());
                        ui.end_row();
                        ui.label(tr(lang, "key.created"));
                        ui.label(&k.created);
                        ui.end_row();
                    });
                    ui.separator();
                    pw_field(ui, &mut w.old, tr(lang, "prot.current"));
                    pw_field(ui, &mut w.pw, tr(lang, "prot.new"));
                    pw_field(ui, &mut w.rep, tr(lang, "prot.repeat"));
                    if ui.button(tr(lang, "key.repassword")).clicked() {
                        act = 4;
                    }
                    ui.separator();
                    if ui.button(tr(lang, "key.export")).on_hover_text(tr(lang, "key.export_tip")).clicked() {
                        act = 2;
                    }
                }
            }
            if ui.button(tr(lang, "key.import")).clicked() {
                act = 3;
            }
            if let Some(name) = w.ask_replace.as_ref().map(|k| k.name.clone()) {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(tr(lang, "key.ask_replace").replace("{}", &name));
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "ver.yes")).clicked() {
                            act = 5;
                        }
                        if ui.button(tr(lang, "ver.no")).clicked() {
                            w.ask_replace = None;
                        }
                    });
                });
            }
            note(ui, &w.msg);
            ui.label(RichText::new(tr(lang, "key.hint")).small().weak());
        });
        let ok = |w: &mut KeyWin, m: String| w.msg = Some((true, m));
        let bad = |w: &mut KeyWin, m: String| w.msg = Some((false, m));
        match act {
            1 => {
                if w.name.trim().is_empty() {
                    bad(&mut w, tr(lang, "key.need_name").to_string());
                } else if w.pw.is_empty() || w.pw != w.rep {
                    bad(&mut w, tr(lang, "prot.mismatch").to_string());
                } else {
                    let today = crate::frames::today_now(crate::frames::DateFmt::Iso).0;
                    match KeyFile::create(&w.name, &today, &w.pw).map_err(|e| format!("{e:?}")).and_then(|k| self.write_key(&k)) {
                        Ok(()) => ok(&mut w, tr(lang, "key.created_ok").to_string()),
                        Err(e) => bad(&mut w, format!("{}: {e}", tr(lang, "prot.failed"))),
                    }
                }
                w.pw.clear();
                w.rep.clear();
            }
            2 => {
                if let Some(k) = &key {
                    let ask = FileAsk {
                        save: true,
                        title: tr(lang, "key.export").trim_end_matches('…').to_string(),
                        dir: None,
                        name: format!("{}.{KEY_EXT}", k.name.replace(['/', '\\', ':'], "_")),
                        filters: vec![(tr(lang, "key.filter").to_string(), vec![KEY_EXT.into()])],
                    };
                    if let Some(p) = self.ask_file(&ask) {
                        match std::fs::write(&p, k.to_text()) {
                            Ok(()) => ok(&mut w, tr(lang, "key.exported").replace("{}", &p.display().to_string())),
                            Err(e) => bad(&mut w, e.to_string()),
                        }
                    }
                }
            }
            3 => {
                let ask = FileAsk {
                    save: false,
                    title: tr(lang, "key.import").trim_end_matches('…').to_string(),
                    dir: None,
                    name: String::new(),
                    filters: vec![(tr(lang, "key.filter").to_string(), vec![KEY_EXT.into(), "json".into()])],
                };
                if let Some(p) = self.ask_file(&ask) {
                    match read_key(&p) {
                        Some(k) if key.is_some() => w.ask_replace = Some(k),
                        Some(k) => match self.write_key(&k) {
                            Ok(()) => ok(&mut w, tr(lang, "key.imported").replace("{}", &k.name)),
                            Err(e) => bad(&mut w, e),
                        },
                        None => bad(&mut w, tr(lang, "key.not_a_key").to_string()),
                    }
                }
            }
            4 => {
                if w.pw.is_empty() || w.pw != w.rep {
                    bad(&mut w, tr(lang, "prot.mismatch").to_string());
                } else if let Some(k) = &key {
                    match k.repassword(&w.old, &w.pw) {
                        Ok(k2) => match self.write_key(&k2) {
                            Ok(()) => ok(&mut w, tr(lang, "key.repassword_ok").to_string()),
                            Err(e) => bad(&mut w, e),
                        },
                        Err(_) => bad(&mut w, tr(lang, "pw.wrong").to_string()),
                    }
                }
                w.old.clear();
                w.pw.clear();
                w.rep.clear();
            }
            5 => {
                if let Some(k) = w.ask_replace.take() {
                    match self.write_key(&k) {
                        Ok(()) => ok(&mut w, tr(lang, "key.imported").replace("{}", &k.name)),
                        Err(e) => bad(&mut w, e),
                    }
                }
            }
            _ => {}
        }
        if open {
            self.key_win = Some(w);
        }
    }

    pub(crate) fn open_key_window(&mut self) {
        if self.key_win.is_none() {
            self.key_win = Some(KeyWin { name: self.me().name, ..KeyWin::default() });
        }
    }

    /// A version action that signs: asks for the key's password first. Without a key, a new
    /// version is made unsigned; checking and releasing need a key.
    pub(crate) fn begin_signed(&mut self, act: Act, w: &VersionsWin) {
        // Rejecting needs a reason before any password or PIN is asked.
        if matches!(act, Act::Reject) && w.comment.trim().is_empty() {
            self.set_status(tr(self.lang, "ver.needs_comment").to_string());
            return;
        }
        let mut choices = Vec::new();
        if let Some(k) = self.key_file() {
            choices.push((SignWith::Key, tr(self.lang, "sign.key_item").replace("{}", &format!("{} ({})", k.name, secure::fingerprint(&k.public)))));
        }
        choices.extend(card_choices(self.lang, &crate::frames::today_now(crate::frames::DateFmt::Iso).1));
        if !choices.is_empty() {
            let last = self.last_choice();
            let pick = choices.iter().position(|(c, _)| c.id() == last).unwrap_or(0);
            self.pw_ask = Some(PwAsk { choices, pick, ..PwAsk::new(PwFor::Sign(act, w.clone())) });
        } else if matches!(act, Act::Create) {
            let user = self.version_user(w);
            let mut w2 = w.clone();
            self.version_act(act, &mut w2, &user, None);
            if let Some(win) = &mut self.versions_win {
                win.name = w2.name;
                win.comment = w2.comment;
                win.sel = w2.sel;
            }
        } else {
            self.set_status(tr(self.lang, "ver.needs_key").to_string());
        }
    }

    fn last_choice(&self) -> String {
        let Some(p) = self.files.data_dir.as_ref().map(|d| d.join(CHOICE_FILE)) else { return String::new() };
        std::fs::read_to_string(p).map(|t| t.trim().chars().take(100).collect()).unwrap_or_default()
    }

    fn remember_choice(&self, with: &SignWith) {
        if let Some(d) = self.files.data_dir.as_ref() {
            let _ = std::fs::create_dir_all(d);
            let _ = std::fs::write(d.join(CHOICE_FILE), with.id());
        }
    }
}

fn read_key(p: &Path) -> Option<KeyFile> {
    let meta = std::fs::metadata(p).ok()?;
    if meta.len() > 64 * 1024 {
        return None;
    }
    KeyFile::parse(&std::fs::read_to_string(p).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::shapes::{Kind, Shape};
    use crate::versions::Refused;

    fn signer(name: &str) -> Signer {
        KeyFile::create(name, "2026-12-21", "pw").and_then(|k| k.unlock("pw")).expect("key")
    }

    #[test]
    fn encrypted_drawing_and_signed_release() {
        let dir = std::env::temp_dir().join(format!("sp-protect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("geheim.spdx");
        let mut a = ShapeApp::new("t", Lang::De);
        a.files.path = Some(file.clone());
        a.files.data_dir = Some(dir.join("data"));
        a.add_shape(Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (40.0, 30.0)), false);
        a.open_pw = Some("auf".into());
        a.guard = secure::verifier("schutz").unwrap_or_default();
        let (ka, kb, kc) = (signer("Anna"), signer("Bert"), signer("Carl"));
        let u = crate::versions_ui::os_user();
        let mut w = VersionsWin::new();
        a.version_act(Act::Create, &mut w, &u, Some(&ka));
        a.version_act(Act::Check, &mut w, &u, Some(&ka));
        assert_eq!(a.status.as_deref(), Some(crate::tr(Lang::De, Refused::SamePerson.text_id())), "the author cannot check");
        a.version_act(Act::Check, &mut w, &u, Some(&kb));
        a.version_act(Act::Release, &mut w, &u, Some(&kc));
        assert_eq!(a.doc.revision, "1.0");
        assert_eq!(a.doc.approved, "Carl");
        assert!(crate::doc::is_encrypted_file(&file));
        assert!(crate::doc::load_file(&file).is_err());
        // Opening asks for the password; a wrong one is refused, the right one opens.
        let mut b = ShapeApp::new("t", Lang::De);
        b.open_path(&file, false);
        assert!(matches!(b.pw_ask.as_ref().map(|p| &p.what), Some(PwFor::Open(..))));
        assert!(!b.open_path_pw(&file, false, Some("zu".into())));
        assert!(b.open_path_pw(&file, false, Some("auf".into())));
        assert_eq!(b.versions.versions.len(), 2);
        assert_eq!(b.versions.verify(1), crate::versions::SigState::Valid);
        assert!(b.files.error.is_none(), "{:?}", b.files.error);
        assert!(secure::check(&b.guard, "schutz"));
        assert_eq!(b.open_pw.as_deref(), Some("auf"), "saving keeps it encrypted");
        // A file changed by hand: the signature check warns when it opens.
        let (mut d, _) = crate::doc::load_file_with(&file, Some("auf")).expect("read");
        if let Some(r) = d.history.versions[1].released.as_mut() {
            r.name = "Jemand".into();
        }
        let bytes = crate::doc::write_with(&d, None).unwrap_or_default();
        let forged = dir.join("forged.spdx");
        let _ = std::fs::write(&forged, bytes);
        let mut c = ShapeApp::new("t", Lang::De);
        c.open_path(&forged, false);
        assert!(c.files.error.as_deref().is_some_and(|e| e.contains("1.0")), "{:?}", c.files.error);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn protection_needs_the_password() {
        let mut a = ShapeApp::new("t", Lang::De);
        a.guard = secure::verifier("schutz").unwrap_or_default();
        assert!(!a.guard_ok("falsch") && a.guard_ok("schutz"));
        a.guard.clear();
        assert!(a.guard_ok(""), "no password: nothing to ask");
    }

    #[test]
    fn keys_are_kept_in_the_settings_folder() {
        let dir = std::env::temp_dir().join(format!("sp-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = ShapeApp::new("t", Lang::De);
        assert!(a.key_file().is_none());
        a.files.data_dir = Some(dir.clone());
        let k = KeyFile::create("Anna", "2026-12-21", "pw").expect("key");
        assert!(a.write_key(&k).is_ok());
        assert_eq!(a.key_file(), Some(k));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
