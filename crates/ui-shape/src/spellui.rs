//! Spell check (1.20): wavy lines under misspelled words on the sheet and while typing, better
//! words in the context menu, the window "Rechtschreibung" that goes through the whole drawing,
//! the user's own words and those of the project.
//!
//! Checking runs in the background ([`run_job`]); the interface only looks results up. The
//! built-in dictionaries check offline. With a LanguageTool server set, only the server checks;
//! while it cannot be reached, the dictionaries do. The free public service is only asked on
//! request (its rules forbid requests by themselves).

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use egui::{Color32, Pos2, RichText, Stroke, Ui};
use shapepilot_data::vault;
use shapepilot_spell::{Issue, Language, lt, words};

use crate::docfile::FileAsk;
use crate::rich::Rich;
use crate::shapes::{self, Shape};
use crate::textui::{Hit, Where, props_mut};
use crate::{ShapeApp, i18n::Lang, tr};

/// The title block fields that hold sentences and names of things; the others hold names of
/// people, numbers and dates: title, subtitle, document type, legal notice.
const PROPS: [usize; 4] = [0, 1, 8, 15];
/// How often the page is looked through for new texts, and how long a pause in typing is.
const LOOK_EVERY: f64 = 0.4;
/// After a failed request the server is left alone this long.
const RETRY: Duration = Duration::from_secs(60);
/// Results kept at most.
const KEEP: usize = 20_000;
/// The file with the user's own words, in the settings folder.
const OWN_FILE: &str = "Woerterbuch.txt";
pub(crate) const SITE: &str = "https://languagetool.org";

/// The settings of the spell check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opts {
    pub on: bool,
    /// Wavy lines on the sheet and while typing.
    pub waves: bool,
    /// English is American rather than British.
    pub american: bool,
    pub skip_caps: bool,
    pub skip_digits: bool,
    pub server: lt::Server,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { on: true, waves: true, american: false, skip_caps: true, skip_digits: true, server: lt::Server::default() }
    }
}

impl Opts {
    /// To store, as parts `key=value` with `;` between.
    pub fn settings(&self) -> String {
        let f = u8::from;
        let e = |t: &str| t.trim().replace('%', "%25").replace(';', "%3B");
        format!(
            "spon={};spwave={};spus={};spcaps={};spdig={};splt={};spltuser={}",
            f(self.on),
            f(self.waves),
            f(self.american),
            f(self.skip_caps),
            f(self.skip_digits),
            e(&self.server.address),
            e(&self.server.user)
        )
    }

    /// Take over one stored part; false when it is not one of these.
    pub fn apply(&mut self, k: &str, v: &str) -> bool {
        let on = v.trim() == "1";
        let d = |t: &str| t.trim().replace("%3B", ";").replace("%25", "%");
        match k {
            "spon" => self.on = on,
            "spwave" => self.waves = on,
            "spus" => self.american = on,
            "spcaps" => self.skip_caps = on,
            "spdig" => self.skip_digits = on,
            "splt" => self.server.address = d(v),
            "spltuser" => self.server.user = d(v),
            // Until 1.20 the key was kept as it is; read once, then kept encrypted.
            "spltkey" => self.server.key = d(v),
            _ => return false,
        }
        true
    }

    fn english(&self) -> Language {
        if self.american { Language::American } else { Language::British }
    }
}

/// What is known about a text.
struct Known {
    issues: Vec<Issue>,
    /// Checked by the dictionary because the server could not be reached.
    stopgap: bool,
}

/// What a background check gives back.
struct Done {
    found: Vec<(Language, String, Vec<Issue>)>,
    /// Why the server did not answer; the dictionaries checked then.
    failed: Option<String>,
}

/// A misspelled word the context menu is for.
#[derive(Clone)]
struct Menu {
    hit: Hit,
    lang: Language,
    word: String,
    issue: Issue,
    better: Vec<String>,
}

/// The window "Rechtschreibung".
#[derive(Default)]
struct Win {
    at: Option<Menu>,
    /// The whole text around the word.
    text: String,
    with: String,
    changed: usize,
    /// Mistakes in texts protected against changes.
    locked: usize,
    done: bool,
}

/// State of the spell check.
#[derive(Default)]
pub struct Spell {
    pub opts: Opts,
    key: KeptKey,
    own: BTreeSet<String>,
    /// "Alle ignorieren", until the program ends.
    skip: HashSet<String>,
    /// "Ignorieren": this word at this place.
    once: HashSet<(Where, usize, String)>,
    known: HashMap<Language, HashMap<String, Known>>,
    job: Option<Receiver<Done>>,
    /// The server failed: not asked again before this.
    down: Option<Instant>,
    looked: f64,
    /// The text being typed and since when it is unchanged.
    typed: (String, f64),
    menu: Option<Menu>,
    /// The menu over the text editor.
    edit_menu: Option<Menu>,
    win: Option<Win>,
    test: Option<Receiver<Result<String, String>>>,
    tested: Option<Result<String, String>>,
    new_word: String,
    note: Option<String>,
}

fn part(text: &str, a: usize, b: usize) -> String {
    text.chars().skip(a).take(b.saturating_sub(a)).collect()
}

/// Stands for each character of a field's value; sent as "0".
const FIELD: char = '\u{ff10}';

/// `text` without the values of its fields: they are not checked and never sent anywhere.
fn masked<'a>(text: &'a str, rich: &Rich) -> Cow<'a, str> {
    if !rich.has_fields() {
        return Cow::Borrowed(text);
    }
    let fields = rich.fields(text.chars().count());
    Cow::Owned(text.chars().enumerate().map(|(i, c)| if fields.iter().any(|(a, b, _)| *a <= i && i < *b) { FIELD } else { c }).collect())
}

/// Lower case letters only where the word starts a sentence do not matter: an own word written
/// small is right with a capital too.
fn listed(list: &BTreeSet<String>, w: &str) -> bool {
    list.contains(w) || list.contains(&w.to_lowercase())
}

/// The words of a word list file: one a line, `#` starts a remark; Hunspell lists work as well
/// ("Wort/AB", the number of words in the first line).
fn read_words(text: &str) -> Vec<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(|l| l.split(['#', '/', '\t']).next().unwrap_or("").trim())
        .filter(|w| {
            !w.is_empty()
                && w.chars().any(char::is_alphabetic)
                && !w.contains(char::is_whitespace)
                && w.chars().count() <= shapepilot_spell::dict::MAX_WORD
        })
        .map(String::from)
        .collect()
}

fn words_text(words: impl Iterator<Item = String>) -> String {
    let mut t = String::from("# ShapePilot\n");
    for w in words {
        t.push_str(&w);
        t.push('\n');
    }
    t
}

/// The way to a server: a form sent with POST. The system's proxy is used, but not inside the own
/// network. Between requests to the public service it waits as that asks for.
fn post_to(server: &lt::Server) -> impl Fn(&str, &[(String, String)]) -> Result<String, String> + use<> {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(if server.is_near() { None } else { craft_update::proxy::pick() })
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(40)))
        .http_status_as_error(false)
        .user_agent(concat!("ShapePilot/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    let slow = server.is_public();
    let next: Cell<Option<Instant>> = Cell::new(None);
    move |url, form| {
        if let Some(t) = next.get() {
            std::thread::sleep(t.saturating_duration_since(Instant::now()));
        }
        if slow {
            // 20 requests and 75 KB a minute.
            let size: usize = form.iter().map(|(_, v)| v.len()).sum();
            next.set(Some(Instant::now() + Duration::from_millis((size as u64).max(3500))));
        }
        let mut r = agent.post(url).send_form(form.iter().map(|(k, v)| (k.as_str(), v.as_str()))).map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        r.body_mut().with_config().limit(20_000_000).read_to_string().map_err(|e| e.to_string())
    }
}

/// Check `todo` (in the background): with the server if there is one, else with the dictionaries.
fn run_job(todo: &[(Language, Vec<String>)], server: Option<&lt::Server>, skip_digits: bool) -> Done {
    let mut done = Done { found: Vec::new(), failed: None };
    let post = server.map(post_to);
    for (lang, texts) in todo {
        let mut found = None;
        if let (Some(s), Some(p), None) = (server, &post, &done.failed) {
            let sent: Vec<String> = texts.iter().map(|t| t.replace(FIELD, "0")).collect();
            match lt::check(s, &sent, *lang, p) {
                Ok(v) => found = Some(v),
                Err(e) => done.failed = Some(e),
            }
        }
        let found = found.unwrap_or_else(|| {
            // Capitals and own words are looked at when the results are shown.
            let rules = words::Rules { skip_caps: false, skip_digits, own: &|_| false };
            texts.iter().map(|t| words::check(t, *lang, &rules)).collect()
        });
        done.found.extend(texts.iter().cloned().zip(found).map(|(t, i)| (*lang, t, i)));
    }
    done
}

/// The API key as the settings keep it: encrypted ([`vault`]).
#[derive(Default)]
struct KeptKey {
    sealed: String,
    /// The key `sealed` stands for; `None`: not opened yet.
    plain: Option<String>,
    job: Option<Receiver<KeyDone>>,
    /// The key store did not work: not tried again for this key.
    gave_up: Option<String>,
}

enum KeyDone {
    Opened(Result<String, String>),
    Sealed(String, Result<String, String>),
}

impl Spell {
    /// The settings to store, the API key encrypted.
    pub fn settings(&self) -> String {
        format!("{};spltkeyx={}", self.opts.settings(), self.key.sealed)
    }

    /// Take over one stored part; false when it is not one of these.
    pub fn apply(&mut self, k: &str, v: &str) -> bool {
        if k == "spltkeyx" {
            v.trim().clone_into(&mut self.key.sealed);
            self.key.plain = None;
            return true;
        }
        self.opts.apply(k, v)
    }

    /// Open the kept API key, or encrypt a new one, in the background; a message if the key
    /// store does not work.
    fn key_tick(&mut self, ctx: Option<&egui::Context>) -> Option<&'static str> {
        let mut say = None;
        if let Some(r) = self.key.job.as_ref().map(|j| j.try_recv()) {
            match r {
                Ok(KeyDone::Opened(Ok(k))) => {
                    self.key.job = None;
                    if self.opts.server.key.is_empty() {
                        self.opts.server.key.clone_from(&k);
                        self.forget();
                    }
                    self.key.plain = Some(k);
                }
                Ok(KeyDone::Opened(Err(_))) => {
                    // Kept as it is: the key store may be locked just now.
                    self.key.job = None;
                    self.key.plain = Some(String::new());
                    self.key.gave_up = Some(String::new());
                    say = Some("spell.key_locked");
                }
                Ok(KeyDone::Sealed(k, Ok(s))) => {
                    self.key.job = None;
                    self.key.sealed = s;
                    self.key.plain = Some(k);
                }
                Ok(KeyDone::Sealed(k, Err(_))) => {
                    self.key.job = None;
                    self.key.sealed.clear();
                    self.key.gave_up = Some(k);
                    say = Some("spell.key_session");
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.key.job = None,
            }
        }
        let now = self.opts.server.key.clone();
        let (tx, rx) = channel();
        let ctx = ctx.cloned();
        let done = move |d: KeyDone| {
            let _ = tx.send(d);
            if let Some(c) = ctx {
                c.request_repaint();
            }
        };
        if self.key.gave_up.as_ref() == Some(&now) {
            return say;
        }
        if self.key.plain.is_none() && !self.key.sealed.is_empty() && now.is_empty() {
            let s = self.key.sealed.clone();
            std::thread::spawn(move || done(KeyDone::Opened(vault::open(&s))));
            self.key.job = Some(rx);
        } else if now.is_empty() {
            self.key.sealed.clear();
            self.key.plain = Some(String::new());
        } else if self.key.plain.as_ref() != Some(&now) {
            std::thread::spawn(move || {
                let s = vault::seal(&now);
                done(KeyDone::Sealed(now, s));
            });
            self.key.job = Some(rx);
        }
        say
    }

    /// Whether texts are checked without being asked for.
    fn by_itself(&self) -> bool {
        self.opts.on && !(self.opts.server.is_set() && self.opts.server.is_public())
    }

    fn server(&self) -> Option<&lt::Server> {
        (self.opts.server.is_set() && self.down.is_none_or(|t| Instant::now() >= t)).then_some(&self.opts.server)
    }

    /// Whether the menu over the text editor is open.
    pub(crate) fn edit_menu(&self) -> bool {
        self.edit_menu.is_some()
    }

    fn forget(&mut self) {
        self.known.clear();
        self.job = None;
        self.down = None;
        self.menu = None;
    }

    fn is_known(&self, lang: Language, text: &str) -> bool {
        self.known.get(&lang).is_some_and(|m| m.get(text).is_some_and(|k| !k.stopgap || self.server().is_none()))
    }

    /// The mistakes in `text` at `at`, without what is ignored or in an own list.
    fn issues(&self, lang: Language, text: &str, at: Option<&Where>, project: &BTreeSet<String>) -> Vec<Issue> {
        let Some(k) = self.known.get(&lang).and_then(|m| m.get(text)) else { return Vec::new() };
        if k.issues.is_empty() {
            return Vec::new();
        }
        k.issues
            .iter()
            .filter(|i| {
                let w = part(text, i.a, i.b);
                if at.is_some_and(|p| self.once.contains(&(p.clone(), i.a, w.clone()))) || self.skip.contains(&w) {
                    return false;
                }
                // What reaches into a field cannot be put right in the text.
                if w.contains(FIELD) {
                    return false;
                }
                if i.grammar {
                    return true;
                }
                let caps = w.chars().any(char::is_uppercase) && !w.chars().any(char::is_lowercase);
                !(self.opts.skip_caps && caps
                    || self.opts.skip_digits && w.chars().any(char::is_numeric)
                    || listed(&self.own, &w)
                    || listed(project, &w))
            })
            .cloned()
            .collect()
    }

    /// Start checking what is not known yet; false if there is nothing to do.
    fn start(&mut self, ctx: Option<&egui::Context>, texts: impl Iterator<Item = (Language, String)>) -> bool {
        let mut todo: HashMap<Language, BTreeSet<String>> = HashMap::new();
        for (l, t) in texts {
            if !t.trim().is_empty() && !self.is_known(l, &t) {
                todo.entry(l).or_default().insert(t);
            }
        }
        if todo.is_empty() {
            return false;
        }
        let todo: Vec<(Language, Vec<String>)> = todo.into_iter().map(|(l, t)| (l, t.into_iter().collect())).collect();
        let (tx, rx) = channel();
        let server = self.server().cloned();
        let digits = self.opts.skip_digits;
        let ctx = ctx.cloned();
        std::thread::spawn(move || {
            let _ = tx.send(run_job(&todo, server.as_ref(), digits));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
        self.job = Some(rx);
        true
    }

    /// Take over a finished check; the error if the server could not be reached just now.
    fn take(&mut self) -> Option<String> {
        let done = match self.job.as_ref()?.try_recv() {
            Ok(d) => d,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                return None;
            }
        };
        self.job = None;
        if self.known.values().map(HashMap::len).sum::<usize>() > KEEP {
            self.known.clear();
        }
        let stopgap = self.opts.server.is_set() && (done.failed.is_some() || self.server().is_none());
        for (l, t, issues) in done.found {
            self.known.entry(l).or_default().insert(t, Known { issues, stopgap });
        }
        if done.failed.is_some() {
            self.down = Some(Instant::now() + RETRY);
        }
        done.failed
    }

    /// Better words for a mistake: LanguageTool's, else the dictionary's.
    fn better(lang: Language, word: &str, i: &Issue) -> Vec<String> {
        if i.better.is_empty() && !i.grammar { words::suggest(word, lang, 6) } else { i.better.iter().take(6).cloned().collect() }
    }

    fn menu_for(hit: Hit, lang: Language, text: &str, issue: Issue) -> Menu {
        let word = part(text, issue.a, issue.b);
        let better = Self::better(lang, &word, &issue);
        Menu { hit, lang, word, issue, better }
    }
}

/// What was chosen in a context menu.
enum Pick {
    With(String),
    Once,
    All,
    Own,
    Project,
}

fn menu_ui(ui: &mut Ui, lang: Lang, m: &Menu) -> Option<Pick> {
    let mut pick = None;
    if !m.issue.message.is_empty() {
        ui.set_max_width(320.0);
        ui.label(RichText::new(m.issue.message.as_str()).small().weak());
    }
    for b in &m.better {
        let shown = if b.is_empty() { tr(lang, "spell.delete").to_string() } else { b.clone() };
        if ui.button(RichText::new(shown).strong()).clicked() {
            pick = Some(Pick::With(b.clone()));
        }
    }
    if m.better.is_empty() {
        ui.label(RichText::new(tr(lang, "spell.no_better")).small().weak());
    }
    ui.separator();
    for (id, p) in [("spell.ignore", Pick::Once), ("spell.ignore_all", Pick::All), ("spell.add_own", Pick::Own), ("spell.add_project", Pick::Project)]
    {
        if m.issue.grammar && matches!(p, Pick::Own | Pick::Project) {
            continue;
        }
        if ui.button(tr(lang, id)).clicked() {
            pick = Some(p);
        }
    }
    if pick.is_some() {
        ui.close();
    }
    pick
}

/// A wavy line along the bottom of a box of characters.
fn wave(painter: &egui::Painter, q: &[Pos2; 4], grammar: bool) {
    let clip = painter.clip_rect();
    if !egui::Rect::from_points(q).expand(3.0).intersects(clip) {
        return;
    }
    let (from, to, up) = (q[3], q[2], (q[0] - q[3]).normalized());
    let d = to - from;
    let len = d.length();
    if !(len.is_finite() && len > 1.0) {
        return;
    }
    let step = (len / 3000.0).max(2.0);
    let n = (len / step).ceil() as usize;
    let pts: Vec<Pos2> = (0..=n).map(|k| from + d * ((k as f32 * step / len).min(1.0)) + up * if k % 2 == 0 { 0.2 } else { 2.0 }).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(1.1, color(grammar))));
}

fn color(grammar: bool) -> Color32 {
    if grammar { Color32::from_rgb(40, 90, 210) } else { Color32::from_rgb(215, 30, 30) }
}

/// The language a shape's texts are checked in; `None` not at all.
fn language_of(own: &str, above: Option<Language>) -> Option<Language> {
    match own {
        "" => above,
        "off" => None,
        c => Language::from_code(c).or(above),
    }
}

/// Visit the texts of `s` and its members (as stored): path, the shape, its language.
fn visit<'a>(s: &'a Shape, above: Option<Language>, path: &mut Vec<usize>, f: &mut dyn FnMut(&[usize], &'a Shape, Language)) {
    if s.hidden || s.frame.is_some() || path.len() > 32 {
        return;
    }
    let lang = language_of(&s.spell, above);
    if let Some(l) = lang
        && !s.text.trim().is_empty()
    {
        f(path, s, l);
    }
    for (k, c) in s.children.iter().enumerate() {
        path.push(k);
        visit(c, lang, path, f);
        path.pop();
    }
}

/// The member at `path` as it lies on the page.
fn on_page(s: &Shape, path: &[usize]) -> Option<Shape> {
    match path.split_first() {
        None => Some(s.clone()),
        Some((k, rest)) => s.members().get(*k).and_then(|m| on_page(m, rest)),
    }
}

/// A text to check: where it is, its language, the text with fields masked, whether it may be
/// changed.
struct Place {
    at: Where,
    lang: Language,
    text: String,
    free: bool,
}

impl ShapeApp {
    /// The language texts without one of their own are checked in.
    fn spell_language(&self) -> Language {
        if self.doc.english { self.spell.opts.english() } else { Language::German }
    }

    fn project_words(&self) -> BTreeSet<String> {
        self.doc.words.iter().cloned().collect()
    }

    fn page_places(&self, page: usize, v: &mut Vec<Place>) {
        let (shapes, layers) = if page == self.current {
            (&self.shapes, &self.page.layers)
        } else {
            let Some(e) = self.pages.get(page) else { return };
            (&e.shapes, &e.settings.layers)
        };
        let lang = Some(self.spell_language());
        for s in shapes {
            // The printed names in a title block belong to its template, not to the drawing.
            if s.dock.is_some() || !layers.visible(&s.layers) {
                continue;
            }
            let free = !s.lock.text;
            visit(s, lang, &mut Vec::new(), &mut |path, m, l| {
                v.push(Place {
                    at: Where::Shape(page, s.id, path.to_vec()),
                    lang: l,
                    text: masked(&m.text, &m.rich).into_owned(),
                    free: free && !m.lock.text,
                });
            });
        }
    }

    /// Every text of the drawing that is checked, from the current page on.
    fn all_places(&self) -> Vec<Place> {
        let mut v = Vec::new();
        let n = self.pages.len().max(1);
        for k in 0..n {
            self.page_places((self.current + k) % n, &mut v);
        }
        let lang = self.spell_language();
        let mut d = self.doc.clone();
        let mut fields = props_mut(&mut d);
        for k in PROPS {
            if let Some(f) = fields.get_mut(k) {
                v.push(Place { at: Where::Prop(k), lang, text: std::mem::take(*f), free: true });
            }
        }
        // Texts of signed releases stay as they are.
        let rows = self.versions.rows(&self.doc);
        v.extend(rows.iter().filter(|r| r.shown).enumerate().filter(|(_, r)| !r.locked).map(|(k, r)| Place { at: Where::Rev(k), lang, text: r.revision.description.clone(), free: true }));
        v
    }

    /// Once a frame: take over results, look for new texts, the window.
    pub(crate) fn spell_frame(&mut self, ctx: &egui::Context) {
        let was = self.spell.job.is_some();
        if self.spell.take().is_some() {
            self.set_status(self.t("spell.down"));
        }
        if was && self.spell.job.is_none() {
            ctx.request_repaint();
        }
        if let Some(t) = self.spell.key_tick(Some(ctx)) {
            self.set_status(self.t(t));
        }
        let now = ctx.input(|i| i.time);
        if self.spell.by_itself() && self.spell.opts.waves && self.spell.job.is_none() {
            // Looking comes at most every LOOK_EVERY; what changed in between is looked at soon
            // after, and then nothing keeps the window busy.
            let mut again = true;
            if now - self.spell.looked >= LOOK_EVERY {
                self.spell.looked = now;
                let mut v = Vec::new();
                self.page_places(self.current, &mut v);
                let typed = self.typed_text(now);
                again = self.text_edit.is_some() && typed.is_none();
                self.spell.start(Some(ctx), v.into_iter().map(|p| (p.lang, p.text)).chain(typed));
            }
            if again {
                ctx.request_repaint_after(Duration::from_secs_f64(LOOK_EVERY));
            }
        }
        self.spell_window(ctx);
    }

    /// The text being typed, after a short pause.
    fn typed_text(&mut self, now: f64) -> Option<(Language, String)> {
        let (id, text, _) = self.text_edit.as_ref()?;
        let s = self.shapes.iter().find(|s| s.id == *id)?;
        let lang = language_of(&s.spell, Some(self.spell_language()))?;
        let t = masked(text, &self.tui.rich).into_owned();
        if self.spell.typed.0 != t {
            self.spell.typed = (t, now);
            return None;
        }
        (now - self.spell.typed.1 >= LOOK_EVERY).then_some((lang, t))
    }

    /// The marked words on the current page: each with its corners on screen, topmost shape last.
    fn marked(&self, painter: &egui::Painter, center: (f32, f32)) -> Vec<([Pos2; 4], Hit, Language, Issue)> {
        let mut out = Vec::new();
        if !(self.spell.opts.on && self.spell.opts.waves) || self.viewing() {
            return out;
        }
        let v = self.canvas.view;
        let to = |p: shapes::P| {
            let s = v.to_screen(center, (p.0 as f32, p.1 as f32));
            egui::pos2(s.0, s.1)
        };
        let clip = painter.clip_rect().expand(20.0);
        let lang = Some(self.spell_language());
        let project = self.project_words();
        let editing = self.text_edit.as_ref().map(|t| t.0);
        for s in &self.shapes {
            if s.dock.is_some() || !self.page.layers.visible(&s.layers) {
                continue;
            }
            visit(s, lang, &mut Vec::new(), &mut |path, m, l| {
                if path.is_empty() && editing == Some(s.id) || (m.style.text.size_mm() as f32) * v.zoom < 4.0 {
                    return;
                }
                let at = Where::Shape(self.current, s.id, path.to_vec());
                let issues = self.spell.issues(l, &masked(&m.text, &m.rich), Some(&at), &project);
                if issues.is_empty() {
                    return;
                }
                let Some(shown) = on_page(s, path) else { return };
                let ranges: Vec<(usize, usize)> = issues.iter().map(|i| (i.a, i.b)).collect();
                for (n, q) in crate::richtext::range_quads(painter, &shown, &to, v.zoom, &self.fonts, &ranges) {
                    if let Some(i) = issues.get(n)
                        && egui::Rect::from_points(&q).intersects(clip)
                    {
                        out.push((q, Hit { at: at.clone(), a: i.a, b: i.b }, l, i.clone()));
                    }
                }
            });
        }
        out
    }

    /// The wavy lines on the sheet (only in the drawing area: never printed or exported).
    pub(crate) fn paint_spelling(&self, painter: &egui::Painter, center: (f32, f32)) {
        for (q, _, _, i) in self.marked(painter, center) {
            wave(painter, &q, i.grammar);
        }
    }

    /// A right click at `p`: the misspelled word there, if any, for the menu.
    pub(crate) fn spell_at(&mut self, ui: &Ui, center: (f32, f32), p: Option<Pos2>) {
        self.spell.menu = p.and_then(|p| self.marked(ui.painter(), center).into_iter().rfind(|(q, ..)| crate::richtext::inside_quad(q, p))).and_then(
            |(_, hit, lang, issue)| {
                let text = self.place_text(&hit.at)?;
                Some(Spell::menu_for(hit, lang, &text, issue))
            },
        );
    }

    /// The text at a place now.
    fn place_text(&self, at: &Where) -> Option<String> {
        match at {
            Where::Shape(p, id, path) => {
                let shapes = if *p == self.current { &self.shapes } else { &self.pages.get(*p)?.shapes };
                let mut s = shapes.iter().find(|s| s.id == *id)?;
                for k in path {
                    s = s.children.get(*k)?;
                }
                Some(s.text.clone())
            }
            Where::Prop(k) => props_mut(&mut self.doc.clone()).get_mut(*k).map(|f| std::mem::take(*f)),
            Where::Rev(k) => self.doc.revisions.get(*k).map(|r| r.description.clone()),
        }
    }

    /// One undo step before a change at `at`.
    fn spell_remember(&mut self, at: &Where) {
        match at {
            Where::Shape(p, ..) if *p == self.current => self.remember(),
            Where::Shape(p, ..) => {
                if let Some(e) = self.pages.get_mut(*p) {
                    e.history.push(e.shapes.clone());
                }
            }
            _ => {}
        }
    }

    /// Better words at the top of the context menu.
    pub(crate) fn spell_menu(&mut self, ui: &mut Ui) {
        let Some(m) = self.spell.menu.clone() else { return };
        if let Some(p) = menu_ui(ui, self.lang, &m) {
            self.spell.menu = None;
            self.spell_pick(&m, p);
        }
        ui.separator();
    }

    fn spell_pick(&mut self, m: &Menu, p: Pick) {
        match p {
            Pick::With(w) => {
                if self.place_text(&m.hit.at).is_some_and(|t| part(&t, m.hit.a, m.hit.b) == m.word) {
                    self.spell_remember(&m.hit.at);
                    self.replace_at(&m.hit.at, m.hit.a, m.hit.b, &w);
                }
            }
            Pick::Once => {
                self.spell.once.insert((m.hit.at.clone(), m.hit.a, m.word.clone()));
            }
            Pick::All => {
                self.spell.skip.insert(m.word.clone());
            }
            Pick::Own => self.add_own_word(&m.word),
            Pick::Project => self.add_project_word(&m.word),
        }
    }

    /// Marks and the menu in the text editor; a word to put in place of characters `a..b`.
    pub(crate) fn spell_in_editor(
        &mut self,
        ui: &Ui,
        s: &Shape,
        text: &str,
        rich: &Rich,
        out: &egui::text_edit::TextEditOutput,
    ) -> Option<(usize, usize, String)> {
        if !(self.spell.opts.on && self.spell.opts.waves) {
            return None;
        }
        let lang = language_of(&s.spell, Some(self.spell_language()))?;
        let at = Where::Shape(self.current, s.id, Vec::new());
        let issues = self.spell.issues(lang, &masked(text, rich), Some(&at), &self.project_words());
        // The word being typed is not marked yet.
        let caret = out.cursor_range.map(|c| c.primary.index.0);
        for i in &issues {
            if caret == Some(i.b) && self.spell.menu.is_none() && self.spell.edit_menu.is_none() && ui.input(|x| x.time) - self.spell.typed.1 < 1.5 {
                continue;
            }
            for r in crate::richtext::char_boxes(&out.galley, i.a, i.b) {
                let r = r.translate(out.galley_pos.to_vec2());
                wave(&ui.painter().with_clip_rect(r.expand(4.0)), &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], i.grammar);
            }
        }
        let resp = &out.response.response;
        if resp.secondary_clicked() {
            let c = resp.interact_pointer_pos().map(|p| out.galley.cursor_from_pos(p - out.galley_pos).index.0);
            self.spell.edit_menu = c
                .and_then(|c| issues.iter().find(|i| i.a <= c && c <= i.b))
                .map(|i| Spell::menu_for(Hit { at, a: i.a, b: i.b }, lang, text, i.clone()));
        }
        let m = self.spell.edit_menu.clone()?;
        let mut pick = None;
        let shown = resp.context_menu(|ui| pick = menu_ui(ui, self.lang, &m));
        if shown.is_none() {
            self.spell.edit_menu = None;
            self.tui.refocus = true;
        }
        let p = pick?;
        self.spell.edit_menu = None;
        self.tui.refocus = true;
        match p {
            Pick::With(w) => (part(text, m.hit.a, m.hit.b) == m.word).then_some((m.hit.a, m.hit.b, w)),
            other => {
                self.spell_pick(&m, other);
                None
            }
        }
    }

    /// Objekteigenschaften › Rechtschreibung: the language of the selected shapes.
    pub(crate) fn spell_language_menu(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let now: Vec<&str> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).map(|s| s.spell.as_str()).collect();
        let same = now.first().copied().filter(|f| now.iter().all(|x| x == f)).map(String::from);
        let mut set: Option<&'static str> = None;
        ui.menu_button(tr(lang, "spell.title"), |ui| {
            for (code, id) in [("", "spell.as_drawing"), ("de-DE", "spell.de"), ("en-GB", "spell.gb"), ("en-US", "spell.us"), ("off", "spell.off")] {
                if ui.radio(same.as_deref() == Some(code), tr(lang, id)).clicked() {
                    set = Some(code);
                    ui.close();
                }
            }
        });
        if let Some(code) = set {
            self.remember();
            let sel = self.sel.clone();
            for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
                s.spell = code.to_string();
                // The choice goes for a whole group.
                clear_members(s, 0);
            }
        }
    }

    // ---- The window -------------------------------------------------------------------------

    /// Extras › Rechtschreibung….
    pub(crate) fn open_spelling(&mut self) {
        self.finish_text_edit();
        self.spell.win = Some(Win::default());
        // Asked for by hand: the server gets another chance.
        self.spell.down = None;
    }

    /// The next mistake of the drawing for the window.
    fn spell_next(&mut self, ctx: Option<&egui::Context>, w: &mut Win) {
        if self.spell.job.is_some() {
            return;
        }
        let places = self.all_places();
        if self.spell.start(ctx, places.iter().map(|p| (p.lang, p.text.clone()))) {
            return;
        }
        let project = self.project_words();
        w.locked = 0;
        for p in places {
            let issues = self.spell.issues(p.lang, &p.text, Some(&p.at), &project);
            if !p.free {
                w.locked += issues.len();
                continue;
            }
            if let Some(i) = issues.into_iter().next() {
                let hit = Hit { at: p.at.clone(), a: i.a, b: i.b };
                self.show_hit(&hit);
                let m = Spell::menu_for(hit, p.lang, &p.text, i);
                w.with = m.better.first().cloned().unwrap_or_else(|| m.word.clone());
                w.text = self.place_text(&m.hit.at).unwrap_or(p.text);
                w.at = Some(m);
                w.done = false;
                return;
            }
        }
        w.done = true;
    }

    /// Put `with` in place of `word` everywhere it is a mistake.
    fn spell_everywhere(&mut self, word: &str, with: &str) -> usize {
        let project = self.project_words();
        let mut n = 0;
        let mut pages: Vec<usize> = Vec::new();
        for p in self.all_places().into_iter().filter(|p| p.free) {
            let hits: Vec<Issue> =
                self.spell.issues(p.lang, &p.text, Some(&p.at), &project).into_iter().filter(|i| part(&p.text, i.a, i.b) == word).collect();
            if hits.is_empty() {
                continue;
            }
            if let Where::Shape(k, ..) = &p.at
                && !pages.contains(k)
            {
                pages.push(*k);
                self.spell_remember(&p.at);
            }
            for i in hits.iter().rev() {
                self.replace_at(&p.at, i.a, i.b, with);
                n += 1;
            }
        }
        n
    }

    fn spell_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.spell.win.take() else { return };
        let lang = self.lang;
        // Changed meanwhile by hand, undone, on another page: look again.
        if let Some(m) = &w.at
            && self.place_text(&m.hit.at).is_none_or(|t| part(&t, m.hit.a, m.hit.b) != m.word)
        {
            w.at = None;
        }
        if w.at.is_none() {
            self.spell_next(Some(ctx), &mut w);
        }
        let mut open = true;
        let mut close = false;
        let mut all = false;
        let mut pick: Option<Pick> = None;
        egui::Window::new(tr(lang, "spell.title")).id(egui::Id::new("sp_spelling")).collapsible(false).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.set_width(510.0);
                if let Some(m) = &w.at {
                    ui.label(RichText::new(self.place_name(&m.hit.at, m.lang)).small().weak());
                    ui.add_space(4.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(around(ui, &w.text, m)).wrap());
                    });
                    ui.label(if m.issue.message.is_empty() { tr(lang, "spell.unknown").to_string() } else { m.issue.message.clone() });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(270.0);
                            ui.label(tr(lang, "spell.change_to"));
                            let r = ui.add(egui::TextEdit::singleline(&mut w.with).desired_width(262.0));
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                pick = Some(Pick::With(w.with.clone()));
                            }
                            ui.label(tr(lang, "spell.better"));
                            egui::ScrollArea::vertical().max_height(130.0).min_scrolled_height(130.0).auto_shrink([false, false]).show(ui, |ui| {
                                for b in &m.better {
                                    let shown = if b.is_empty() { tr(lang, "spell.delete") } else { b.as_str() };
                                    let r = ui.selectable_label(w.with == *b, shown);
                                    if r.clicked() {
                                        w.with.clone_from(b);
                                    }
                                    if r.double_clicked() {
                                        pick = Some(Pick::With(b.clone()));
                                    }
                                }
                                if m.better.is_empty() {
                                    ui.label(RichText::new(tr(lang, "spell.no_better")).small().weak());
                                }
                            });
                        });
                        ui.vertical(|ui| {
                            let b = |ui: &mut Ui, id: &str, on: bool| {
                                ui.add_enabled(on, egui::Button::new(tr(lang, id)).min_size(egui::vec2(215.0, 0.0))).clicked()
                            };
                            if b(ui, "spell.change", w.with != m.word) {
                                pick = Some(Pick::With(w.with.clone()));
                            }
                            if b(ui, "spell.change_all", w.with != m.word && !m.issue.grammar) {
                                all = true;
                            }
                            ui.add_space(6.0);
                            for (id, p) in [("spell.ignore", Pick::Once), ("spell.ignore_all", Pick::All)] {
                                if b(ui, id, true) {
                                    pick = Some(p);
                                }
                            }
                            ui.add_space(6.0);
                            for (id, p) in [("spell.add_own", Pick::Own), ("spell.add_project", Pick::Project)] {
                                if b(ui, id, !m.issue.grammar) {
                                    pick = Some(p);
                                }
                            }
                        });
                    });
                } else if w.done {
                    ui.label(RichText::new(tr(lang, "spell.done")).strong());
                    ui.label(tr(lang, "spell.changed").replace("{}", &w.changed.to_string()));
                    if w.locked > 0 {
                        ui.label(tr(lang, "spell.locked").replace("{}", &w.locked.to_string()));
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr(lang, "spell.running"));
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if !self.spell.opts.server.is_set() {
                        ui.label(RichText::new(tr(lang, "spell.by_dict")).small().weak());
                    } else if self.spell.server().is_some() {
                        ui.label(RichText::new(tr(lang, "spell.by_lt")).small().weak());
                        ui.hyperlink_to(RichText::new("languagetool.org").small(), SITE);
                    } else {
                        ui.label(RichText::new(tr(lang, "spell.down")).small().color(Color32::from_rgb(170, 90, 0)));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button(tr(lang, "pv.close")).clicked();
                        if ui.button(tr(lang, "spell.settings")).clicked() {
                            self.open_settings(crate::dialogs::Tab::Spelling, None);
                        }
                    });
                });
            },
        );
        if let Some(m) = w.at.clone() {
            if all {
                w.changed += self.spell_everywhere(&m.word, &w.with.clone());
                w.at = None;
            } else if let Some(p) = pick {
                w.changed += usize::from(matches!(p, Pick::With(_)));
                self.spell_pick(&m, p);
                w.at = None;
            }
            if w.at.is_none() {
                ctx.request_repaint();
            }
        }
        if open && !close {
            self.spell.win = Some(w);
        }
    }

    /// Where a mistake is, for the window.
    fn place_name(&self, at: &Where, lang: Language) -> String {
        let place = match at {
            Where::Shape(p, ..) => self.pages.get(*p).map(|e| e.name.clone()).unwrap_or_default(),
            Where::Prop(k) => {
                format!("{}: {}", self.t("spell.in_head"), crate::textui::PROP_NAMES.get(*k).map(|t| self.t(t)).unwrap_or_default())
            }
            Where::Rev(_) => self.t("spell.in_revisions"),
        };
        let l = match lang {
            Language::German => "spell.de",
            Language::British => "spell.gb",
            Language::American => "spell.us",
        };
        format!("{place} · {}", self.t(l))
    }

    // ---- Own words --------------------------------------------------------------------------

    fn own_file(&self) -> Option<std::path::PathBuf> {
        self.files.data_dir.as_ref().map(|d| d.join(OWN_FILE))
    }

    /// Read the own words (another window may have added some).
    pub(crate) fn load_own_words(&mut self) {
        if let Some(t) = self.own_file().and_then(|f| std::fs::read_to_string(f).ok()) {
            self.spell.own = read_words(&t).into_iter().collect();
        }
    }

    fn save_own_words(&mut self) {
        let Some(f) = self.own_file() else { return };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = f.with_extension("tmp");
        let r = std::fs::write(&tmp, words_text(self.spell.own.iter().cloned())).and_then(|()| std::fs::rename(&tmp, &f));
        if let Err(e) = r {
            self.set_status(format!("{}: {e}", self.t("spell.not_saved")));
        }
    }

    fn add_own_word(&mut self, w: &str) {
        self.load_own_words();
        if self.spell.own.insert(w.to_string()) {
            self.save_own_words();
        }
    }

    fn add_project_word(&mut self, w: &str) {
        if !self.doc.words.iter().any(|x| x == w) {
            self.doc.words.push(w.to_string());
            self.doc.words.sort();
            self.files.dirty = true;
        }
    }

    // ---- Settings ---------------------------------------------------------------------------

    /// Take over changed settings.
    pub(crate) fn set_spelling(&mut self, o: &Opts) {
        let mut o = o.clone();
        o.server.address = o.server.address.trim().to_string();
        if self.spell.opts != o {
            self.spell.opts = o;
            self.spell.forget();
        }
    }

    /// The tab "Rechtschreibung" of the settings.
    pub(crate) fn spell_settings_ui(&mut self, ui: &mut Ui, o: &mut Opts, head: &mut dyn FnMut(&mut Ui, &'static str)) {
        let lang = self.lang;
        let small = |ui: &mut Ui, id: &str| {
            ui.label(RichText::new(tr(lang, id)).weak().small());
        };
        head(ui, "spell");
        ui.checkbox(&mut o.on, tr(lang, "spell.set_on"));
        ui.add_enabled_ui(o.on, |ui| {
            ui.checkbox(&mut o.waves, tr(lang, "spell.set_waves"));
            ui.checkbox(&mut o.skip_caps, tr(lang, "spell.set_caps"));
            ui.checkbox(&mut o.skip_digits, tr(lang, "spell.set_digits"));
            ui.horizontal(|ui| {
                ui.label(tr(lang, "spell.set_english"));
                ui.radio_value(&mut o.american, false, tr(lang, "spell.gb_short"));
                ui.radio_value(&mut o.american, true, tr(lang, "spell.us_short"));
            });
        });
        small(ui, "spell.set_lang_hint");
        head(ui, "spell_lt");
        small(ui, "spell.lt_intro");
        egui::Grid::new("sp_set_lt").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label(tr(lang, "spell.lt_address"));
            let r = ui.add(egui::TextEdit::singleline(&mut o.server.address).desired_width(300.0).hint_text(tr(lang, "spell.lt_hint")));
            let mut changed = r.changed();
            ui.end_row();
            ui.label(tr(lang, "spell.lt_user"));
            changed |= ui.add(egui::TextEdit::singleline(&mut o.server.user).desired_width(300.0).hint_text(tr(lang, "spell.lt_optional"))).changed();
            ui.end_row();
            ui.label(tr(lang, "spell.lt_key"));
            changed |= ui
                .add(egui::TextEdit::singleline(&mut o.server.key).password(true).desired_width(300.0).hint_text(tr(lang, "spell.lt_optional")))
                .changed();
            ui.end_row();
            if changed {
                self.spell.tested = None;
                self.spell.test = None;
            }
        });
        ui.label(RichText::new(tr(lang, "spell.lt_privacy")).color(Color32::from_rgb(170, 90, 0)));
        if o.server.is_set() && o.server.is_public() {
            small(ui, "spell.lt_public");
        } else if !o.server.address.trim().is_empty() && !o.server.is_set() {
            ui.label(RichText::new(tr(lang, "spell.lt_bad")).small().color(Color32::from_rgb(170, 30, 30)));
        }
        if let Some(r) = self.spell.test.as_ref().and_then(|t| t.try_recv().ok()) {
            self.spell.tested = Some(r);
            self.spell.test = None;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(o.server.is_set() && self.spell.test.is_none(), egui::Button::new(tr(lang, "spell.lt_test"))).clicked() {
                let (tx, rx) = channel();
                let (s, ctx) = (o.server.clone(), ui.ctx().clone());
                std::thread::spawn(move || {
                    let _ = tx.send(lt::test(&s, &post_to(&s)));
                    ctx.request_repaint();
                });
                self.spell.tested = None;
                self.spell.test = Some(rx);
            }
            if self.spell.test.is_some() {
                ui.spinner();
            }
            match &self.spell.tested {
                Some(Ok(v)) => ui.label(RichText::new(format!("{} ({v})", tr(lang, "spell.lt_ok"))).color(Color32::from_rgb(20, 120, 40))),
                Some(Err(e)) => ui.label(RichText::new(format!("{}: {e}", tr(lang, "spell.lt_fail"))).color(Color32::from_rgb(170, 30, 30))),
                None => ui.label(""),
            };
        });
        ui.hyperlink_to("languagetool.org", SITE);
        head(ui, "spell_own");
        self.word_lists_ui(ui);
    }

    /// The own words and those of the drawing, with adding, removing, import and export.
    fn word_lists_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.spell.new_word).desired_width(180.0).hint_text(tr(lang, "spell.new_word")));
            let word = read_words(&self.spell.new_word).into_iter().next();
            let ok = word.is_some();
            let mine = ui.add_enabled(ok, egui::Button::new(tr(lang, "spell.to_own"))).clicked();
            let project = ui.add_enabled(ok, egui::Button::new(tr(lang, "spell.to_project"))).clicked();
            if let Some(w) = word
                && (mine || project)
            {
                if mine {
                    self.add_own_word(&w);
                } else {
                    self.add_project_word(&w);
                }
                self.spell.new_word.clear();
            }
        });
        let mut gone: Option<(bool, String)> = None;
        ui.columns(2, |c| {
            let own: Vec<String> = self.spell.own.iter().cloned().collect();
            for (ui, (mine, title, list)) in c.iter_mut().zip([(true, "spell.own_list", &own), (false, "spell.project_list", &self.doc.words)]) {
                ui.label(format!("{} ({})", tr(lang, title), list.len()));
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt(title).max_height(130.0).min_scrolled_height(130.0).auto_shrink([false, false]).show_rows(
                        ui,
                        20.0,
                        list.len(),
                        |ui, rows| {
                            for w in list.get(rows).unwrap_or(&[]) {
                                ui.horizontal(|ui| {
                                    if ui.small_button("×").on_hover_text(tr(lang, "spell.remove")).clicked() {
                                        gone = Some((mine, w.clone()));
                                    }
                                    ui.label(w);
                                });
                            }
                        },
                    );
                });
            }
        });
        match gone {
            Some((true, w)) => {
                self.load_own_words();
                self.spell.own.remove(&w);
                self.save_own_words();
            }
            Some((false, w)) => {
                self.doc.words.retain(|x| *x != w);
                self.files.dirty = true;
            }
            None => {}
        }
        let (mut load, mut save) = (false, false);
        ui.horizontal(|ui| {
            load = ui.button(tr(lang, "spell.import")).clicked();
            save = ui.add_enabled(!self.spell.own.is_empty(), egui::Button::new(tr(lang, "spell.export"))).clicked();
        });
        if load || save {
            let ask = FileAsk {
                save,
                title: tr(lang, if save { "spell.export" } else { "spell.import" }).trim_end_matches('…').to_string(),
                dir: None,
                name: if save { OWN_FILE.to_string() } else { String::new() },
                filters: vec![(tr(lang, "spell.filter").to_string(), if save { vec!["txt".into()] } else { vec!["txt".into(), "dic".into()] })],
            };
            if let Some(p) = self.ask_file(&ask) {
                self.spell.note = Some(if save { self.export_words(&p) } else { self.import_words(&p) });
            }
        }
        if let Some(n) = &self.spell.note {
            ui.label(RichText::new(n.as_str()).small());
        }
        ui.label(RichText::new(tr(lang, "spell.lists_hint")).weak().small());
    }

    fn export_words(&self, p: &std::path::Path) -> String {
        match std::fs::write(p, words_text(self.spell.own.iter().cloned())) {
            Ok(()) => self.t("spell.exported").replace("{}", &self.spell.own.len().to_string()),
            Err(e) => format!("{}: {e}", self.t("spell.not_saved")),
        }
    }

    fn import_words(&mut self, p: &std::path::Path) -> String {
        // Lists from Windows programs are not always UTF-8.
        let text = match std::fs::read(p) {
            Ok(b) => String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()),
            Err(e) => return e.to_string(),
        };
        self.load_own_words();
        let before = self.spell.own.len();
        self.spell.own.extend(read_words(&text));
        self.save_own_words();
        self.t("spell.imported").replace("{}", &(self.spell.own.len() - before).to_string())
    }
}

fn clear_members(s: &mut Shape, depth: usize) {
    if depth < 32 {
        for c in &mut s.children {
            c.spell.clear();
            clear_members(c, depth + 1);
        }
    }
}

#[cfg(test)]
impl ShapeApp {
    /// Marked words on the page, the first word the menu offers, the word in the window.
    pub(crate) fn spell_marks(&self, ctx: &egui::Context) -> usize {
        let p = egui::Painter::new(ctx.clone(), egui::LayerId::background(), egui::Rect::EVERYTHING);
        self.marked(&p, self.canvas.center).len()
    }

    pub(crate) fn spell_offer(&self) -> Option<String> {
        self.spell.edit_menu.as_ref().or(self.spell.menu.as_ref()).and_then(|m| m.better.first().cloned())
    }

    pub(crate) fn spell_window_word(&self) -> Option<String> {
        self.spell.win.as_ref().and_then(|w| w.at.as_ref()).map(|m| m.word.clone())
    }
}

/// The text around a mistake (about a line on each side) with the mistake in colour.
fn around(ui: &Ui, text: &str, m: &Menu) -> egui::text::LayoutJob {
    let n = text.chars().count();
    let (from, to) = (m.hit.a.saturating_sub(120), (m.hit.b + 120).min(n));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let plain = egui::TextFormat::simple(font.clone(), ui.visuals().text_color());
    let mut hot = egui::TextFormat::simple(font, color(m.issue.grammar));
    hot.underline = Stroke::new(1.0, color(m.issue.grammar));
    let mut job = egui::text::LayoutJob::default();
    let lead = format!("{}{}", if from > 0 { "…" } else { "" }, part(text, from, m.hit.a));
    let tail = format!("{}{}", part(text, m.hit.b, to), if to < n { "…" } else { "" });
    job.append(&lead, 0.0, plain.clone());
    job.append(&m.word, 0.0, hot);
    job.append(&tail, 0.0, plain);
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Kind;
    use std::io::{Read, Write};

    fn app(text: &str) -> ShapeApp {
        let mut a = ShapeApp::new("t", Lang::De);
        a.doc.english = false;
        let mut s = Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (80.0, 60.0));
        s.text = text.into();
        a.add_shape(s, false);
        a
    }

    /// Run the window until it shows a mistake or is through.
    fn next(a: &mut ShapeApp) -> Option<String> {
        let mut w = a.spell.win.take().unwrap_or_default();
        w.at = None;
        w.done = false;
        for _ in 0..2000 {
            a.spell.take();
            a.spell_next(None, &mut w);
            if w.at.is_some() || w.done {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(w.at.is_some() || w.done, "the check ends");
        let word = w.at.as_ref().map(|m| m.word.clone());
        a.spell.win = Some(w);
        word
    }

    fn pick(a: &mut ShapeApp, p: Pick) {
        let m = a.spell.win.as_ref().and_then(|w| w.at.clone());
        if let Some(m) = m {
            a.spell_pick(&m, p);
        }
    }

    #[test]
    fn settings_come_back() {
        let o = Opts {
            american: true,
            waves: false,
            server: lt::Server { address: "http://nas:8010".into(), user: "a;b".into(), key: "x=1%".into() },
            ..Opts::default()
        };
        let mut a = ShapeApp::new("t", Lang::De);
        assert!(a.spell.opts.on && a.spell.opts.waves, "on after installation");
        // The key is never written as it is; another start reads it back.
        vault::use_key([7; 32]);
        a.spell.opts = o.clone();
        key_done(&mut a);
        let kept = a.settings();
        assert!(!kept.contains("x=1%"), "{kept}");
        let mut c = ShapeApp::new("t", Lang::De);
        c.apply_settings(&kept);
        assert!(c.spell.opts.server.key.is_empty());
        key_done(&mut c);
        assert_eq!(c.spell.opts, o);
        assert_eq!(c.settings(), kept, "not encrypted again for nothing");
        // A key kept by 1.20 is taken over and encrypted.
        let mut d = ShapeApp::new("t", Lang::De);
        d.apply_settings("splt=http://nas;spltkey=alt");
        assert_eq!(d.spell.opts.server.key, "alt");
        key_done(&mut d);
        assert!(!d.settings().contains("spltkey=") && !d.settings().contains("alt"));
        d.spell.opts.server.key.clear();
        key_done(&mut d);
        assert!(d.settings().ends_with("spltkeyx=") || d.settings().contains("spltkeyx=;"));
    }

    fn key_done(a: &mut ShapeApp) {
        for _ in 0..500 {
            a.spell.key_tick(None);
            if a.spell.key.job.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    #[test]
    fn goes_through_the_whole_drawing() {
        let mut a = app("Der Schaltschrnak hier");
        a.doc.title = "Übersichtspaln".into();
        a.doc.author = "Xyzzqy".into();
        a.add_page();
        let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.text = "SCADA S7-1500 Fehlre, Zugzielnzeiger".into();
        a.add_shape(s, false);
        assert_eq!(next(&mut a).as_deref(), Some("Fehlre"));
        pick(&mut a, Pick::With("Fehler".into()));
        assert_eq!(a.shapes[0].text, "SCADA S7-1500 Fehler, Zugzielnzeiger");
        assert_eq!(next(&mut a).as_deref(), Some("Zugzielnzeiger"));
        pick(&mut a, Pick::Once);
        // The other page is shown when its turn comes.
        assert_eq!(next(&mut a).as_deref(), Some("Schaltschrnak"));
        assert_eq!(a.current, 0);
        assert_eq!(a.spell.win.as_ref().map(|w| w.with.as_str()), Some("Schaltschrank"));
        pick(&mut a, Pick::With("Schaltschrank".into()));
        a.undo();
        assert_eq!(a.shapes[0].text, "Der Schaltschrnak hier", "one undo step");
        assert_eq!(next(&mut a).as_deref(), Some("Schaltschrnak"));
        pick(&mut a, Pick::Project);
        assert_eq!(a.doc.words, ["Schaltschrnak"]);
        assert_eq!(next(&mut a).as_deref(), Some("Übersichtspaln"));
        pick(&mut a, Pick::With("Übersichtsplan".into()));
        assert_eq!(a.doc.title, "Übersichtsplan");
        assert_eq!(next(&mut a), None, "names of people are not checked");
    }

    #[test]
    fn change_all_protected_texts_and_languages() {
        let mut a = app("Fehlre und Fehlre");
        let mut s = a.shapes[0].clone();
        s.lock.text = true;
        a.add_shape(s, false);
        let mut en = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        en.text = "control centre".into();
        en.spell = "en-GB".into();
        a.add_shape(en.clone(), false);
        en.text = "qqxz".into();
        en.spell = "off".into();
        a.add_shape(en, false);
        assert_eq!(next(&mut a).as_deref(), Some("Fehlre"));
        assert_eq!(a.spell_everywhere("Fehlre", "Fehler"), 2);
        assert_eq!((a.shapes[0].text.as_str(), a.shapes[1].text.as_str()), ("Fehler und Fehler", "Fehlre und Fehlre"));
        assert_eq!(next(&mut a), None);
        assert_eq!(a.spell.win.as_ref().map(|w| w.locked), Some(2));
    }

    #[test]
    fn field_values_are_left_out() {
        let mut r = Rich::default();
        let mut t = "Ort: ".to_string();
        r.insert_field(&mut t, 5, "geheim", crate::rich::TextField { id: 1, formula: "Prop.Ort".into(), format: String::new() });
        let m = masked(&t, &r).into_owned();
        assert_eq!(m, "Ort: \u{ff10}\u{ff10}\u{ff10}\u{ff10}\u{ff10}\u{ff10}");
        let d = run_job(&[(Language::German, vec![m])], None, true);
        assert!(d.found[0].2.is_empty());
    }

    #[test]
    fn own_words_in_a_file() {
        let dir = std::env::temp_dir().join(format!("sp_words_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = app("Leitstellix");
        a.set_data_dir(Some(dir.clone()));
        a.add_own_word("Leitstellix");
        let mut b = app("Leitstellix");
        b.set_data_dir(Some(dir.clone()));
        assert_eq!(next(&mut b), None, "the next window knows the word");
        let list = dir.join("liste.dic");
        std::fs::write(&list, "3\nAlpha/S\n# x\nLeitstellix\nzwei Worte\nBeta\n").expect("written");
        assert!(b.import_words(&list).starts_with('2'));
        assert_eq!(b.spell.own.iter().map(String::as_str).collect::<Vec<_>>(), ["Alpha", "Beta", "Leitstellix"]);
        b.export_words(&list);
        assert_eq!(read_words(&std::fs::read_to_string(&list).unwrap_or_default()).len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A LanguageTool server for `n` requests: marks "Haus Haus" as grammar; what was asked.
    fn server(n: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let addr = format!("http://{}", l.local_addr().expect("address"));
        let h = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for _ in 0..n {
                let Ok((mut c, _)) = l.accept() else { break };
                let mut b = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let k = c.read(&mut buf).unwrap_or(0);
                    b.extend_from_slice(&buf[..k]);
                    let t = String::from_utf8_lossy(&b).to_string();
                    let done = t.split_once("\r\n\r\n").is_some_and(|(h, body)| {
                        let len =
                            h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok()));
                        len.map_or(body.ends_with("0\r\n\r\n"), |n| body.len() >= n)
                    });
                    if done || k == 0 {
                        asked.push(t);
                        break;
                    }
                }
                let body = r#"{"software":{"name":"LanguageTool","version":"6.6"},"matches":[{"message":"Doppelt","offset":4,"length":9,"replacements":[{"value":"Haus"}],"rule":{"issueType":"duplication"}}]}"#;
                let _ = write!(
                    c,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
            asked
        });
        (addr, h)
    }

    #[test]
    fn a_server_checks_alone_and_the_dictionary_when_it_is_gone() {
        let (addr, h) = server(2);
        let mut a = app("Ein Haus Haus steht");
        a.spell.opts.server.address = addr;
        assert_eq!(lt::test(&a.spell.opts.server, &post_to(&a.spell.opts.server)).as_deref(), Ok("LanguageTool 6.6"));
        assert_eq!(next(&mut a).as_deref(), Some("Haus Haus"));
        assert!(a.spell.win.as_ref().and_then(|w| w.at.as_ref()).is_some_and(|m| m.issue.grammar && m.better == ["Haus"]));
        let asked = h.join().unwrap_or_default();
        assert!(asked[1].starts_with("POST /v2/check"), "{}", asked[1]);
        assert!(asked[1].contains("language=de-DE") && asked[1].contains("Ein+Haus+Haus+steht") || asked[1].contains("Ein%20Haus"), "{}", asked[1]);
        // The server is gone now.
        pick(&mut a, Pick::With("Haus".into()));
        a.shapes[0].text = "Ein Fehlre".into();
        assert_eq!(next(&mut a).as_deref(), Some("Fehlre"));
        assert!(a.spell.down.is_some(), "not asked again for a while");
        assert!(a.spell.server().is_none());
    }

    #[test]
    fn the_public_service_only_on_request() {
        let mut s = Spell::default();
        assert!(s.by_itself());
        s.opts.server.address = "https://api.languagetool.org".into();
        assert!(!s.by_itself());
        s.opts.server.address = "http://192.168.1.5:8010".into();
        assert!(s.by_itself());
    }
}
