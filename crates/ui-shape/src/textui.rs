//! Working with text: the editor over a shape (formats for the selected characters, bullets,
//! raised and lowered text, Ctrl+B/I/U/K), hyperlinks (window, following them, tooltip), Find and
//! Replace, and text along a shape's outline.

use egui::{Key, Modifiers, RichText, Ui, pos2};

use crate::rich::{CharFmt, Hyperlink, PathAlign, PathSide, PathText, Rich, Script};
use crate::shapes::{Kind, Shape};
use crate::style::{Style, TextStyle};
use crate::{ShapeApp, tr};

/// State of text work.
#[derive(Default)]
pub(crate) struct TextUi {
    /// Formats of the text being edited.
    pub rich: Rich,
    /// The selected characters in the editor (from, to).
    pub sel: (usize, usize),
    /// The format the next typed characters get (set with nothing selected).
    pub typing: Option<CharFmt>,
    /// Give the editor the keyboard again (after a button took it).
    pub refocus: bool,
    /// A link under the pointer this frame: where the pointer is and whether Ctrl is held.
    pub link_hover: Option<(egui::Pos2, bool)>,
    /// Put the editor's selection here (characters, from–to; the same twice: a caret) on the next
    /// frame.
    pub caret: Option<(usize, usize)>,
    links: Option<LinkDlg>,
    find: Option<FindDlg>,
    path: Option<PathDlg>,
}

/// The Hyperlinks window.
#[derive(Clone)]
struct LinkDlg {
    /// The shape.
    id: u64,
    /// Characters of the edited text that become the link; `None` for the whole shape.
    words: Option<(usize, usize)>,
    list: Vec<Hyperlink>,
    at: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Page,
    All,
    Selection,
}

/// Where a match is: a shape (page, id, path of member indices in groups), a title block field or
/// the description of a revision (the spell check only).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Where {
    Shape(usize, u64, Vec<usize>),
    Prop(usize),
    Rev(usize),
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Hit {
    pub at: Where,
    pub a: usize,
    pub b: usize,
}

/// The Find and Replace window.
#[derive(Clone)]
struct FindDlg {
    what: String,
    with: String,
    replace: bool,
    scope: Scope,
    case: bool,
    word: bool,
    hit: Option<Hit>,
    focus: bool,
}

/// The "Text along the shape" window.
#[derive(Clone)]
struct PathDlg {
    on: bool,
    pt: PathText,
}

/// The names of the fields of [`props_mut`], in its order.
pub(crate) const PROP_NAMES: [&str; 16] = [
    "prop.title",
    "prop.subtitle",
    "prop.number",
    "prop.project",
    "prop.author",
    "prop.approved",
    "prop.department",
    "prop.techref",
    "prop.doctype",
    "prop.status",
    "prop.revision",
    "prop.date",
    "prop.language",
    "prop.owner",
    "prop.classification",
    "prop.notice",
];

/// The editable title block fields (drawing properties).
pub(crate) fn props_mut(d: &mut crate::frames::DocProps) -> [&mut String; 16] {
    [
        &mut d.title,
        &mut d.subtitle,
        &mut d.number,
        &mut d.project,
        &mut d.author,
        &mut d.approved,
        &mut d.department,
        &mut d.techref,
        &mut d.doctype,
        &mut d.status,
        &mut d.revision,
        &mut d.date,
        &mut d.language,
        &mut d.owner,
        &mut d.classification,
        &mut d.notice,
    ]
}

/// Matches of `what` in `text` as character ranges, from character `from` on.
fn matches(text: &str, what: &str, case: bool, word: bool) -> Vec<(usize, usize)> {
    let fold = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
    let t: Vec<char> = text.chars().collect();
    let w: Vec<char> = fold(what).chars().collect();
    if w.is_empty() || w.len() > t.len() {
        return Vec::new();
    }
    let tf: Vec<char> = t.iter().map(|c| if case { *c } else { c.to_lowercase().next().unwrap_or(*c) }).collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i + w.len() <= tf.len() {
        if tf.get(i..i + w.len()) == Some(w.as_slice()) {
            let edge = |k: Option<&char>| k.is_none_or(|c| !c.is_alphanumeric() && *c != '_');
            if !word || (edge(if i == 0 { None } else { t.get(i - 1) }) && edge(t.get(i + w.len()))) {
                v.push((i, i + w.len()));
                i += w.len();
                continue;
            }
        }
        i += 1;
    }
    v
}

/// The texts of a shape and its members with their member paths.
fn texts(s: &Shape, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, String)>) {
    if !s.text.is_empty() {
        out.push((path.clone(), s.text.clone()));
    }
    for (k, c) in s.children.iter().enumerate() {
        path.push(k);
        texts(c, path, out);
        path.pop();
    }
}

/// The member of `s` at `path`.
fn member_mut<'a>(s: &'a mut Shape, path: &[usize]) -> Option<&'a mut Shape> {
    match path.split_first() {
        None => Some(s),
        Some((k, rest)) => s.children.get_mut(*k).and_then(|c| member_mut(c, rest)),
    }
}

/// Open a hyperlink's address: a web page in the browser, a file with its program.
fn open_address(addr: &str, dir: Option<&std::path::Path>) -> Result<(), String> {
    let a = addr.trim();
    let target = if a.contains("://") || a.starts_with("mailto:") || std::path::Path::new(a).is_absolute() {
        a.to_string()
    } else {
        dir.map_or_else(|| a.to_string(), |d| d.join(a).to_string_lossy().to_string())
    };
    let r = if cfg!(windows) {
        std::process::Command::new("explorer").arg(&target).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(&target).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(&target).spawn()
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}

impl ShapeApp {
    /// Formats of the edited text when editing starts.
    pub(crate) fn text_begin(&mut self, s: &Shape) {
        self.tui.rich = s.rich.clone();
        let n = s.text.chars().count();
        self.tui.sel = (n, n);
        self.tui.typing = None;
        self.tui.caret = None;
        // The editor starts afresh, not where it was the last time.
        if let Some(ctx) = &self.last_ctx {
            ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(egui::Id::new(("sp_text_edit_box", s.id))));
        }
    }

    /// The text format shown for the selection: in the editor that of the first selected
    /// character and its paragraph.
    pub(crate) fn edit_text_style(&self) -> Option<TextStyle> {
        let (id, text, _) = self.text_edit.as_ref()?;
        let s = self.shapes.iter().find(|s| s.id == *id)?;
        let a = self.tui.sel.0;
        let f = self.tui.typing.clone().unwrap_or_else(|| if self.tui.sel.0 == self.tui.sel.1 { self.tui.rich.typing_fmt(a) } else { self.tui.rich.fmt_at(a) });
        let mut t = f.apply(&s.style.text);
        let k = text.chars().take(a).filter(|c| *c == '\n').count();
        if let Some(h) = self.tui.rich.para(k).halign {
            t.halign = h;
        }
        Some(t)
    }

    /// A format change while a text is edited: character properties go to the selected
    /// characters (or the next typed ones), the alignment to the selected paragraphs, the rest to
    /// the shape. False when no text is edited.
    pub(crate) fn edit_restyle(&mut self, f: &dyn Fn(&mut Style)) -> bool {
        let Some((id, text, _)) = self.text_edit.clone() else { return false };
        let Some(s) = self.shapes.iter().find(|s| s.id == id).cloned() else { return false };
        let Some(cur) = self.edit_text_style() else { return false };
        let (a, b) = self.tui.sel;
        let len = text.chars().count();
        let mut st = s.style.clone();
        st.text = cur.clone();
        f(&mut st);
        st.sanitize();
        let after = st.text.clone();
        if crate::rich::chars_changed(&cur, &after) {
            if a < b {
                self.tui.rich.format_like(len, a, b, &s.style.text, &cur, &after);
            } else {
                let mut tf = self.tui.typing.clone().unwrap_or_else(|| self.tui.rich.typing_fmt(a));
                crate::rich::take_change(&mut tf, &cur, &after);
                self.tui.typing = Some(tf);
            }
        }
        if after.halign != cur.halign {
            let h = after.halign;
            self.tui.rich.format_paras(&text, a, b, &|p| p.halign = Some(h));
        }
        // Everything else belongs to the shape.
        let mut whole = s.style.clone();
        f(&mut whole);
        let keep = &s.style.text;
        whole.text = TextStyle { font: keep.font.clone(), size_pt: keep.size_pt, color: keep.color, bold: keep.bold, italic: keep.italic, underline: keep.underline, strike: keep.strike, spacing: keep.spacing, halign: keep.halign, ..whole.text.clone() };
        whole.sanitize();
        if whole != s.style {
            self.remember();
            if let Some(x) = self.shapes.iter_mut().find(|x| x.id == id) {
                x.style = whole;
            }
        }
        self.tui.refocus = true;
        true
    }

    /// Change the character formats of the selected text (editor) or of the whole text of the
    /// selected shapes.
    fn char_format(&mut self, f: &dyn Fn(&mut CharFmt)) {
        if let Some((id, text, _)) = self.text_edit.clone() {
            let (a, b) = self.tui.sel;
            let len = text.chars().count();
            let base = self.shapes.iter().find(|s| s.id == id).map(|s| s.style.text.clone()).unwrap_or_default();
            if a < b {
                self.tui.rich.format(len, a, b, &base, f);
            } else {
                let mut tf = self.tui.typing.clone().unwrap_or_else(|| self.tui.rich.typing_fmt(a));
                f(&mut tf);
                self.tui.typing = Some(tf);
            }
            self.tui.refocus = true;
            return;
        }
        if self.sel.is_empty() {
            return;
        }
        self.remember();
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            let len = s.text.chars().count();
            let base = s.style.text.clone();
            s.rich.format(len, 0, len, &base, f);
        }
    }

    /// The script of the selection (editor) or of the first selected shape's text.
    fn current_script(&self) -> Script {
        if self.text_edit.is_some() {
            let a = self.tui.sel.0;
            return self.tui.typing.clone().unwrap_or_else(|| if self.tui.sel.0 == self.tui.sel.1 { self.tui.rich.typing_fmt(a) } else { self.tui.rich.fmt_at(a) }).script();
        }
        self.shapes.iter().find(|s| self.sel.contains(&s.id)).map(|s| s.rich.fmt_at(0).script()).unwrap_or_default()
    }

    /// Whether the selected paragraphs (editor) or the first selected shape's text have bullets.
    fn current_bullet(&self) -> bool {
        if let Some((_, text, _)) = &self.text_edit {
            let k = text.chars().take(self.tui.sel.0).filter(|c| *c == '\n').count();
            return self.tui.rich.para(k).bullet;
        }
        self.shapes.iter().find(|s| self.sel.contains(&s.id)).is_some_and(|s| s.rich.para(0).bullet)
    }

    /// Whether a command of this module is switched on.
    pub(crate) fn text_checked(&self, id: &str) -> Option<bool> {
        Some(match id {
            "font.superscript" => self.current_script() == Script::Super,
            "font.subscript" => self.current_script() == Script::Sub,
            "para.bullets" => self.current_bullet(),
            "format.text_path" => self.shapes.iter().find(|s| self.sel.contains(&s.id)).is_some_and(|s| s.rich.path.is_some()),
            _ => return None,
        })
    }

    /// Run a command of this module; false if it is not one.
    pub(crate) fn run_text(&mut self, id: &str) -> bool {
        match id {
            "font.superscript" | "font.subscript" => {
                let want = if id == "font.superscript" { Script::Super } else { Script::Sub };
                let to = if self.current_script() == want { Script::Normal } else { want };
                self.char_format(&|c: &mut CharFmt| c.script = Some(to));
            }
            "para.bullets" => {
                let on = !self.current_bullet();
                if let Some((_, text, _)) = self.text_edit.clone() {
                    let (a, b) = self.tui.sel;
                    self.tui.rich.format_paras(&text, a, b, &|p| p.bullet = on);
                    self.tui.refocus = true;
                } else if !self.sel.is_empty() {
                    self.remember();
                    let sel = self.sel.clone();
                    for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
                        let n = s.text.chars().count();
                        let t = s.text.clone();
                        s.rich.format_paras(&t, 0, n, &|p| p.bullet = on);
                    }
                }
            }
            "insert.hyperlink" => self.open_links(),
            "edit.find" | "edit.replace" => {
                let replace = id == "edit.replace";
                let what = match &self.text_edit {
                    Some((_, text, _)) if self.tui.sel.0 < self.tui.sel.1 => crate::rich::chars(text, self.tui.sel.0, self.tui.sel.1),
                    _ => self.tui.find.as_ref().map(|f| f.what.clone()).unwrap_or_default(),
                };
                let old = self.tui.find.take();
                self.tui.find = Some(FindDlg {
                    what,
                    with: old.as_ref().map(|f| f.with.clone()).unwrap_or_default(),
                    replace: replace || old.as_ref().is_some_and(|f| f.replace),
                    scope: old.as_ref().map_or(Scope::All, |f| f.scope),
                    case: old.as_ref().is_some_and(|f| f.case),
                    word: old.as_ref().is_some_and(|f| f.word),
                    hit: None,
                    focus: true,
                });
            }
            "format.text_path" => {
                let Some(s) = self.shapes.iter().find(|s| self.sel.contains(&s.id) && s.kind != Kind::Group) else {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                };
                let pt = s.rich.path.unwrap_or(PathText { offset: 1.0, ..Default::default() });
                self.tui.path = Some(PathDlg { on: true, pt });
            }
            "insert.textbox" => self.run("tool.text"),
            "tools.spell" => self.open_spelling(),
            _ => return false,
        }
        true
    }

    /// The text box over a shape whose text is being edited, with its formats.
    pub(crate) fn text_editor(&mut self, ui: &mut Ui, center: (f32, f32)) {
        let Some((id, mut text, first)) = self.text_edit.clone() else { return };
        let Some(s) = self.shapes.iter().find(|s| s.id == id).cloned() else {
            self.text_edit = None;
            return;
        };
        // Typed characters never become part of a field.
        if let Some(t) = &mut self.tui.typing {
            t.field = None;
        }
        // Ctrl+B/I/U/K before the editor sees the keys.
        let keys = ui.input_mut(|i| [Key::B, Key::I, Key::U, Key::K].map(|k| i.consume_key(Modifiers::COMMAND, k)));
        for (on, cmd) in keys.into_iter().zip(["font.bold", "font.italic", "font.underline", "insert.hyperlink"]) {
            if on {
                self.run(cmd);
            }
        }
        if self.tui.links.is_some() {
            // The link window has the keyboard.
            self.paint_edit_box(ui, &s, &text, center);
            return;
        }
        let zoom = self.canvas.view.zoom;
        let f = s.text_frame();
        let t = s.style.text.clone();
        let base_px = t.size_mm() as f32 * zoom;
        let k = if base_px > 1e-3 { base_px.clamp(9.0, 60.0) / base_px } else { 1.0 };
        let mm = zoom * k;
        let m = t.margin.min(f.w / 2.0);
        let flat = f.h <= 1e-9 && s.tb.is_none();
        let wrap = if t.wrap && !flat { (((f.w - 2.0 * m) as f32) * mm).max(60.0) } else { f32::INFINITY };
        let c = self.canvas.view.to_screen(center, (f.c.0 as f32, f.c.1 as f32));
        let mut prev = text.clone();
        let rich0 = self.tui.rich.clone();
        let typing = self.tui.typing.clone();
        let fonts = self.fonts.clone();
        let laid0 = crate::richtext::lay_out(ui.painter(), &fonts, &t, &text, &rich0, mm, wrap);
        let w = if wrap.is_finite() { wrap } else { (laid0.galley.rect.max.x + 2.0 * laid0.base_px).max(80.0) };
        let h = laid0.galley.size().y.max(laid0.base_px);
        let refocus = first || std::mem::take(&mut self.tui.refocus);
        let mut sel = self.tui.sel;
        let mut done = false;
        let (t2, r2, p2, f2) = (t.clone(), rich0.clone(), prev.clone(), fonts.clone());
        let mut layouter = move |ui: &Ui, buf: &dyn egui::TextBuffer, _w: f32| {
            let now = buf.as_str();
            let mut r = r2.clone();
            r.edited(&p2, now, typing.as_ref());
            crate::richtext::with_fields_shaded(|| crate::richtext::lay_out(ui.painter(), &f2, &t2, now, &r, mm, wrap).galley)
        };
        let te_id = egui::Id::new(("sp_text_edit_box", id));
        if let Some((from, to)) = self.tui.caret.take() {
            let mut st = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(to))));
            st.store(ui.ctx(), te_id);
        }
        egui::Area::new(egui::Id::new(("sp_text_edit", id))).order(egui::Order::Middle).fixed_pos(pos2(c.0 - w / 2.0 - 4.0, c.1 - h / 2.0 - 4.0)).show(ui.ctx(), |ui| {
            let out = egui::TextEdit::multiline(&mut text).id(te_id).desired_width(w).desired_rows(1).layouter(&mut layouter).show(ui);
            if refocus {
                out.response.response.request_focus();
            }
            if let Some(cr) = out.cursor_range {
                let (x, y) = (cr.primary.index.0, cr.secondary.index.0);
                sel = (x.min(y), x.max(y));
            }
            // Bullets beside their paragraphs.
            let r = {
                let mut r = rich0.clone();
                r.edited(&prev, &text, self.tui.typing.as_ref());
                r
            };
            let laid = crate::richtext::lay_out(ui.painter(), &fonts, &t, &text, &r, mm, wrap);
            for (at, b) in &laid.bullets {
                ui.painter().galley(out.galley_pos + *at, b.clone(), egui::Color32::BLACK);
            }
            // Misspelled words underlined; a right click on one offers better ones.
            let menu_open = self.spell.edit_menu();
            let menu = self.spell_in_editor(ui, &s, &text, &r, &out);
            if let Some((a, b, with)) = menu {
                self.tui.rich = r.clone();
                self.tui.rich.replace(&mut text, a, b, &with);
                prev.clone_from(&text);
                let at = a + with.chars().count();
                sel = (at, at);
                self.tui.caret = Some((at, at));
                self.tui.refocus = true;
            }
            // Esc closes an open menu first.
            if !menu_open && ui.input(|i| i.key_pressed(Key::Escape)) {
                done = true;
            }
        });
        if text != prev {
            // A field goes as a whole; typing inside one goes behind it.
            if let Some((fixed, at)) = crate::rich::fix_field_edit(&prev, &text, &rich0) {
                text = fixed;
                sel = (at, at);
                self.tui.caret = Some((at, at));
            }
            let typing = self.tui.typing.clone();
            self.tui.rich.edited(&prev, &text, typing.as_ref());
        } else if sel != self.tui.sel {
            // The caret moved: a format chosen for typing is over.
            self.tui.typing = None;
        }
        self.tui.sel = sel;
        self.text_edit = Some((id, text, false));
        if done {
            self.finish_text_edit();
        }
    }

    /// The editor's text shown (not editable) while a window over it has the keyboard.
    fn paint_edit_box(&self, ui: &mut Ui, s: &Shape, text: &str, center: (f32, f32)) {
        let zoom = self.canvas.view.zoom;
        let f = s.text_frame();
        let c = self.canvas.view.to_screen(center, (f.c.0 as f32, f.c.1 as f32));
        let laid = crate::richtext::lay_out(ui.painter(), &self.fonts, &s.style.text, text, &self.tui.rich, zoom.max(0.1), f32::INFINITY);
        let size = laid.galley.size();
        ui.painter().galley(pos2(c.0 - size.x / 2.0, c.1 - size.y / 2.0), laid.galley, egui::Color32::BLACK);
    }

    /// Take over the edited formats (called when editing ends with the new text in place).
    pub(crate) fn text_end(&mut self, id: u64) {
        let rich = std::mem::take(&mut self.tui.rich);
        self.tui.typing = None;
        let fonts = self.fonts.clone();
        let ctx = self.last_ctx.clone();
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            let mut r = rich;
            r.links = s.rich.links.clone();
            r.path = s.rich.path;
            r.clamp(s.text.chars().count());
            s.rich = r;
            // Formulas typed in braces become fields ({{ and }} plain braces).
            let mut text = s.text.clone();
            if s.rich.braces_to_fields(&mut text, &|f| f.contains('(') && crate::formula::check(f).is_ok()) {
                s.text = text;
            }
            // A text box made by a click grows with its text (its top left corner stays).
            if s.kind == Kind::Text
                && !s.style.text.wrap
                && s.tb.is_none()
                && s.angle.abs() < 1e-9
                && let Some(ctx) = ctx
            {
                let painter = egui::Painter::new(ctx, egui::LayerId::debug(), egui::Rect::NOTHING);
                let z = 10.0;
                let laid = crate::richtext::lay_out(&painter, &fonts, &s.style.text, &s.text, &s.rich, z, f32::INFINITY);
                let m = s.style.text.margin;
                let nw = f64::from(laid.galley.rect.max.x / z) + 2.0 * m + 1.0;
                let nh = f64::from(laid.galley.size().y / z) + 2.0 * m;
                let (left, top) = (s.pin.0 - s.w / 2.0, s.pin.1 + s.h / 2.0);
                s.w = nw.max(5.0);
                s.h = nh.max(s.style.text.size_mm());
                s.pin = (left + s.w / 2.0, top - s.h / 2.0);
            }
        }
    }

    /// Open the Hyperlinks window: for the selected words in the editor, else for the shape.
    fn open_links(&mut self) {
        if let Some((id, text, _)) = self.text_edit.clone() {
            let (a, b) = self.tui.sel;
            if a < b {
                let words = crate::rich::chars(&text, a, b);
                let l = self.tui.rich.fmt_at(a).link.unwrap_or(Hyperlink { text: words, ..Default::default() });
                self.tui.links = Some(LinkDlg { id, words: Some((a, b)), list: vec![l], at: 0 });
                return;
            }
            self.finish_text_edit();
        }
        let Some(s) = self.shapes.iter().find(|s| self.sel.contains(&s.id)) else {
            self.set_status(self.t("ops.need_one"));
            return;
        };
        let mut list = s.rich.links.clone();
        if list.is_empty() {
            list.push(Hyperlink::default());
        }
        self.tui.links = Some(LinkDlg { id: s.id, words: None, list, at: 0 });
    }

    /// Follow a hyperlink: open its address or go to its page.
    pub(crate) fn follow_link(&mut self, l: &Hyperlink) {
        if !l.address.trim().is_empty() {
            let dir = self.files.path.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf));
            if let Err(e) = open_address(&l.address, dir.as_deref()) {
                self.set_status(format!("{}: {e}", self.t("hl.failed")));
            }
            return;
        }
        let page = l.page.trim();
        match self.pages.iter().position(|p| p.name == page) {
            Some(i) if !page.is_empty() => self.switch_page(i),
            _ => self.set_status(format!("{}: {page}", self.t("hl.no_page"))),
        }
    }

    /// The links of a shape for its tooltip and context menu.
    pub(crate) fn shape_links(&self, id: u64) -> Vec<Hyperlink> {
        let Some(s) = self.shapes.iter().find(|s| s.id == id) else { return Vec::new() };
        let mut v = s.rich.all_links();
        for l in s.leaves() {
            for k in l.rich.all_links() {
                if !v.contains(&k) {
                    v.push(k);
                }
            }
        }
        v
    }

    /// The windows of this module.
    pub(crate) fn text_windows(&mut self, ctx: &egui::Context) {
        self.links_window(ctx);
        self.find_window(ctx);
        self.path_window(ctx);
    }

    fn links_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tui.links.clone() else { return };
        let lang = self.lang;
        let pages: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let (mut ok, mut cancel, mut remove, mut browse) = (false, false, false, false);
        let mut open = true;
        egui::Window::new(tr(lang, "hl.title")).id(egui::Id::new("sp_links")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            if d.words.is_none() {
                ui.horizontal(|ui| {
                    for (i, l) in d.list.iter().enumerate() {
                        let name = if l.label().is_empty() { format!("{}", i + 1) } else { l.label() };
                        if ui.selectable_label(d.at == i, name).clicked() {
                            d.at = i;
                        }
                    }
                    if ui.button("+").on_hover_text(tr(lang, "hl.add")).clicked() {
                        d.list.push(Hyperlink::default());
                        d.at = d.list.len() - 1;
                    }
                });
                ui.separator();
            }
            let n = d.list.len();
            if let Some(l) = d.list.get_mut(d.at) {
                egui::Grid::new("sp_link_grid").num_columns(2).show(ui, |ui| {
                    ui.label(tr(lang, "hl.text"));
                    ui.add(egui::TextEdit::singleline(&mut l.text).desired_width(300.0));
                    ui.end_row();
                    ui.label(tr(lang, "hl.address"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut l.address).desired_width(220.0).hint_text("https://… / Datei"));
                        if ui.button(tr(lang, "hl.browse")).clicked() {
                            browse = true;
                        }
                    });
                    ui.end_row();
                    ui.label(tr(lang, "hl.page"));
                    egui::ComboBox::from_id_salt("sp_link_page").selected_text(if l.page.is_empty() { "–".to_string() } else { l.page.clone() }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut l.page, String::new(), "–");
                        for p in &pages {
                            ui.selectable_value(&mut l.page, p.clone(), p);
                        }
                    });
                    ui.end_row();
                });
                ui.label(RichText::new(tr(lang, if d.words.is_some() { "hl.hint_words" } else { "hl.hint_shape" })).small().weak());
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "dlg.ok")).clicked() {
                    ok = true;
                }
                if ui.button(tr(lang, "dlg.cancel")).clicked() {
                    cancel = true;
                }
                if (d.words.is_some() || n > 0) && ui.button(tr(lang, "hl.remove")).clicked() {
                    remove = true;
                }
            });
        });
        if browse {
            let ask = crate::docfile::FileAsk { save: false, title: self.t("hl.browse"), dir: self.files.path.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf)), name: String::new(), filters: Vec::new() };
            if let Some(p) = self.ask_file(&ask)
                && let Some(l) = d.list.get_mut(d.at)
            {
                l.address = p.to_string_lossy().to_string();
            }
        }
        if remove {
            if d.words.is_some() {
                d.list.clear();
                ok = true;
            } else if d.at < d.list.len() {
                d.list.remove(d.at);
                d.at = d.at.saturating_sub(1);
                if d.list.is_empty() {
                    ok = true;
                }
            }
        }
        if ok {
            let list: Vec<Hyperlink> = d.list.iter().filter(|l| !l.is_empty()).cloned().collect();
            match d.words {
                Some((a, b)) => {
                    let link = list.first().cloned();
                    let len = self.text_edit.as_ref().map_or(0, |t| t.1.chars().count());
                    let base = self.shapes.iter().find(|s| s.id == d.id).map(|s| s.style.text.clone()).unwrap_or_default();
                    self.tui.rich.format(len, a, b, &base, &|c: &mut CharFmt| c.link = link.clone());
                    self.tui.refocus = true;
                }
                None => {
                    if self.shapes.iter().any(|s| s.id == d.id && s.rich.links != list) {
                        self.remember();
                        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == d.id) {
                            s.rich.links = list;
                        }
                    }
                }
            }
        }
        self.tui.links = if ok || cancel || !open { None } else { Some(d) };
        if !self.tui.links.is_some() && self.text_edit.is_some() {
            self.tui.refocus = true;
        }
    }

    /// Where to look, in order, starting from the current page.
    fn find_places(&self, scope: Scope) -> Vec<(Where, String)> {
        let mut v = Vec::new();
        let n = self.pages.len().max(1);
        let pages: Vec<usize> = match scope {
            Scope::All => (0..n).map(|k| (self.current + k) % n).collect(),
            _ => vec![self.current],
        };
        for p in pages {
            let shapes: &[Shape] = if p == self.current { &self.shapes } else { self.pages.get(p).map_or(&[][..], |e| &e.shapes[..]) };
            for s in shapes {
                if scope == Scope::Selection && !self.sel.contains(&s.id) {
                    continue;
                }
                let mut out = Vec::new();
                texts(s, &mut Vec::new(), &mut out);
                for (path, t) in out {
                    v.push((Where::Shape(p, s.id, path), t));
                }
            }
        }
        if scope != Scope::Selection {
            let mut d = self.doc.clone();
            for (k, f) in props_mut(&mut d).into_iter().enumerate() {
                v.push((Where::Prop(k), f.clone()));
            }
        }
        v
    }

    /// The next match after `after`.
    fn find_next(&self, d: &FindDlg) -> Option<Hit> {
        let places = self.find_places(d.scope);
        let start = d.hit.as_ref().and_then(|h| places.iter().position(|(w, _)| *w == h.at).map(|i| (i, h.b))).unwrap_or((0, 0));
        let n = places.len();
        for k in 0..=n {
            let i = (start.0 + k) % n.max(1);
            let Some((w, t)) = places.get(i) else { continue };
            let from = if k == 0 && d.hit.is_some() { start.1 } else { 0 };
            if k == n && d.hit.is_none() {
                break;
            }
            if let Some((a, b)) = matches(t, &d.what, d.case, d.word).into_iter().find(|(a, _)| *a >= from) {
                return Some(Hit { at: w.clone(), a, b });
            }
        }
        None
    }

    /// Show a match: its page, the shape selected and in view.
    pub(crate) fn show_hit(&mut self, h: &Hit) {
        match &h.at {
            Where::Shape(p, id, _) => {
                self.finish_text_edit();
                self.switch_page(*p);
                self.sel = vec![*id];
                if let Some(s) = self.shapes.iter().find(|s| s.id == *id) {
                    self.canvas.view.center = (s.pin.0 as f32, s.pin.1 as f32);
                }
            }
            Where::Prop(k) => {
                let name = PROP_NAMES.get(*k).map(|t| self.t(t)).unwrap_or_default();
                self.set_status(format!("{}: {name}", self.t("find.in_props")));
            }
            Where::Rev(_) => {}
        }
    }

    /// Replace characters `a..b` of the text at `w` (one undo step for the page).
    pub(crate) fn replace_at(&mut self, w: &Where, a: usize, b: usize, with: &str) {
        match w {
            Where::Shape(p, id, path) => {
                let page = *p;
                let edit = |s: &mut Shape| {
                    if let Some(m) = member_mut(s, path) {
                        let mut t = std::mem::take(&mut m.text);
                        m.rich.replace(&mut t, a, b, with);
                        m.text = t;
                    }
                };
                if page == self.current {
                    if let Some(s) = self.shapes.iter_mut().find(|s| s.id == *id) {
                        edit(s);
                    }
                } else if let Some(e) = self.pages.get_mut(page)
                    && let Some(s) = e.shapes.iter_mut().find(|s| s.id == *id)
                {
                    edit(s);
                }
            }
            Where::Prop(k) => {
                if let Some(f) = props_mut(&mut self.doc).into_iter().nth(*k) {
                    let mut r = Rich::default();
                    r.replace(f, a, b, with);
                }
            }
            Where::Rev(k) => {
                if let Some(mut row) = self.versions.row_of_entry(&self.doc, *k) {
                    Rich::default().replace(&mut row.revision.description, a, b, with);
                    self.versions.set_row_text(&mut self.doc, row.row, &row.revision.description);
                }
            }
        }
    }

    fn find_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tui.find.clone() else { return };
        let lang = self.lang;
        let mut open = true;
        let (mut next, mut one, mut all) = (false, false, false);
        let title = tr(lang, if d.replace { "find.title_replace" } else { "find.title" });
        egui::Window::new(title).id(egui::Id::new("sp_find")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            egui::Grid::new("sp_find_grid").num_columns(2).show(ui, |ui| {
                ui.label(tr(lang, "find.what"));
                let r = ui.add(egui::TextEdit::singleline(&mut d.what).desired_width(260.0));
                if std::mem::take(&mut d.focus) {
                    r.request_focus();
                }
                if r.changed() {
                    d.hit = None;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    next = true;
                }
                ui.end_row();
                if d.replace {
                    ui.label(tr(lang, "find.with"));
                    ui.add(egui::TextEdit::singleline(&mut d.with).desired_width(260.0));
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                for (s, t) in [(Scope::Page, "find.page"), (Scope::All, "find.all_pages"), (Scope::Selection, "find.selection")] {
                    if ui.radio_value(&mut d.scope, s, tr(lang, t)).changed() {
                        d.hit = None;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.case, tr(lang, "find.case"));
                ui.checkbox(&mut d.word, tr(lang, "find.word"));
                if !d.replace && ui.small_button(tr(lang, "find.to_replace")).clicked() {
                    d.replace = true;
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "find.next")).clicked() {
                    next = true;
                }
                if d.replace {
                    if ui.button(tr(lang, "find.replace")).clicked() {
                        one = true;
                    }
                    if ui.button(tr(lang, "find.replace_all")).clicked() {
                        all = true;
                    }
                }
            });
        });
        if one {
            // Replace the shown match if it is still there, then go on.
            if let Some(h) = d.hit.clone() {
                let still = self.find_places(d.scope).into_iter().find(|(w, _)| *w == h.at).is_some_and(|(_, t)| matches(&t, &d.what, d.case, d.word).contains(&(h.a, h.b)));
                if still {
                    if matches!(h.at, Where::Shape(p, ..) if p == self.current) {
                        self.remember();
                    } else if let Where::Shape(p, ..) = h.at
                        && let Some(e) = self.pages.get_mut(p)
                    {
                        e.history.push(e.shapes.clone());
                    }
                    self.replace_at(&h.at, h.a, h.b, &d.with.clone());
                    let n = d.with.chars().count();
                    d.hit = Some(Hit { b: h.a + n, ..h });
                }
            }
            next = true;
        }
        if all && !d.what.is_empty() {
            let places = self.find_places(d.scope);
            let mut count = 0;
            let mut pages_done: Vec<usize> = Vec::new();
            for (w, t) in places {
                let found = matches(&t, &d.what, d.case, d.word);
                if found.is_empty() {
                    continue;
                }
                if let Where::Shape(p, ..) = w
                    && !pages_done.contains(&p)
                {
                    pages_done.push(p);
                    if p == self.current {
                        self.remember();
                    } else if let Some(e) = self.pages.get_mut(p) {
                        e.history.push(e.shapes.clone());
                    }
                }
                // From the back, so the positions before stay right.
                for (a, b) in found.into_iter().rev() {
                    self.replace_at(&w, a, b, &d.with.clone());
                    count += 1;
                }
            }
            d.hit = None;
            self.set_status(format!("{}: {count}", self.t("find.replaced")));
        }
        if next && !d.what.is_empty() {
            match self.find_next(&d) {
                Some(h) => {
                    self.show_hit(&h);
                    d.hit = Some(h);
                }
                None => {
                    d.hit = None;
                    self.set_status(self.t("find.none"));
                }
            }
        }
        self.tui.find = open.then_some(d);
    }

    fn path_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tui.path.clone() else { return };
        let lang = self.lang;
        let mut open = true;
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new(tr(lang, "path.title")).id(egui::Id::new("sp_text_path")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            ui.checkbox(&mut d.on, tr(lang, "path.on"));
            ui.add_enabled_ui(d.on, |ui| {
                egui::Grid::new("sp_path_grid").num_columns(2).show(ui, |ui| {
                    ui.label(tr(lang, "path.side"));
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.pt.side, PathSide::Above, tr(lang, "path.above"));
                        ui.radio_value(&mut d.pt.side, PathSide::Below, tr(lang, "path.below"));
                    });
                    ui.end_row();
                    ui.label(tr(lang, "path.align"));
                    ui.horizontal(|ui| {
                        for (a, t) in [(PathAlign::Start, "path.start"), (PathAlign::Center, "path.center"), (PathAlign::End, "path.end"), (PathAlign::Full, "path.full")] {
                            ui.radio_value(&mut d.pt.align, a, tr(lang, t));
                        }
                    });
                    ui.end_row();
                    ui.label(tr(lang, "path.offset"));
                    ui.add(egui::DragValue::new(&mut d.pt.offset).speed(0.1).range(-100.0..=100.0).suffix(" mm"));
                    ui.end_row();
                });
                ui.label(RichText::new(tr(lang, "path.hint")).small().weak());
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "dlg.ok")).clicked() {
                    ok = true;
                }
                if ui.button(tr(lang, "dlg.cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if ok && !self.sel.is_empty() {
            self.remember();
            let sel = self.sel.clone();
            let p = d.on.then_some(d.pt);
            for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id) && s.kind != Kind::Group) {
                s.rich.path = p;
            }
        }
        self.tui.path = if ok || cancel || !open { None } else { Some(d) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_words_and_parts() {
        assert_eq!(matches("Pumpe pumpt Pumpen", "pump", false, false), vec![(0, 4), (6, 10), (12, 16)]);
        assert_eq!(matches("Pumpe pumpt Pumpen", "Pump", true, false), vec![(0, 4), (12, 16)]);
        assert_eq!(matches("Pumpe pumpt Pumpe", "pumpe", false, true), vec![(0, 5), (12, 17)]);
        assert!(matches("abc", "", false, false).is_empty());
    }

    #[test]
    fn replace_all_on_two_pages_and_undo() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.text = "Ventil V1".into();
        a.add_shape(s.clone(), false);
        a.add_page();
        a.add_shape(s, false);
        a.tui.find = Some(FindDlg { what: "V1".into(), with: "V2".into(), replace: true, scope: Scope::All, case: true, word: true, hit: None, focus: false });
        let places = a.find_places(Scope::All);
        assert_eq!(places.iter().filter(|(_, t)| t.contains("V1")).count(), 2);
        for (w, t) in places {
            for (x, y) in matches(&t, "V1", true, true).into_iter().rev() {
                a.replace_at(&w, x, y, "V2");
            }
        }
        assert!(a.shapes.iter().all(|s| !s.text.contains("V1")));
        assert!(a.pages.iter().enumerate().all(|(i, p)| i == a.current || p.shapes.iter().all(|s| !s.text.contains("V1"))));
    }

    #[test]
    fn bold_in_the_editor_only_for_the_selection() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 10.0));
        s.text = "Hallo Welt".into();
        a.add_shape(s, false);
        let id = a.shapes.last().map_or(0, |s| s.id);
        a.start_text_edit(id);
        a.tui.sel = (6, 10);
        a.run("font.bold");
        a.run("font.superscript");
        a.finish_text_edit();
        let s = a.shapes.iter().find(|s| s.id == id).cloned().unwrap_or_default();
        assert!(!s.style.text.bold, "the shape stays plain");
        assert_eq!(s.rich.runs.len(), 1);
        assert_eq!((s.rich.runs[0].a, s.rich.runs[0].b), (6, 10));
        assert_eq!(s.rich.runs[0].f.bold, Some(true));
        assert_eq!(s.rich.runs[0].f.script, Some(Script::Super));
    }
}
