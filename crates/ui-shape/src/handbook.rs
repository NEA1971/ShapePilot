//! Handbuch (1.17): the manual as Markdown files built into the program (German), shown in the
//! third tab of the help window and laid out as A4 pages for PDF and printing. The appendices are
//! made from the program's own data: commands, formulas and the keys as set.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use egui::epaint::ClippedShape;
use egui::epaint::text::{Galley, LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Ui, pos2, vec2};

use crate::i18n::{Lang, tr};

/// The chapters, in order.
const FILES: &[&str] = &[
    include_str!("../handbook/de/00-vorwort.md"),
    include_str!("../handbook/de/01-erste-schritte.md"),
    include_str!("../handbook/de/02-oberflaeche.md"),
    include_str!("../handbook/de/03-zeichnen.md"),
    include_str!("../handbook/de/04-shapes-schablonen.md"),
    include_str!("../handbook/de/05-gruppen.md"),
    include_str!("../handbook/de/06-verbinder.md"),
    include_str!("../handbook/de/07-text-felder.md"),
    include_str!("../handbook/de/08-format-vorlagen-ebenen.md"),
    include_str!("../handbook/de/09-seiten-ansichten.md"),
    include_str!("../handbook/de/10-rahmen-schriftfeld.md"),
    include_str!("../handbook/de/11-daten-formeln.md"),
    include_str!("../handbook/de/12-berichte.md"),
    include_str!("../handbook/de/13-drucken-pdf.md"),
    include_str!("../handbook/de/14-visio-drawio.md"),
    include_str!("../handbook/de/15-einstellungen-tasten.md"),
    include_str!("../handbook/de/16-freigabe-einfuehrung.md"),
    include_str!("../handbook/de/17-versionen.md"),
    include_str!("../handbook/de/18-schutz.md"),
    include_str!("../handbook/de/19-viewer.md"),
    include_str!("../handbook/de/20-anhang-a.md"),
    include_str!("../handbook/de/21-anhang-b.md"),
    include_str!("../handbook/de/22-anhang-c.md"),
    include_str!("../handbook/de/23-anhang-d.md"),
];

/// A piece of text in a line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Span {
    Text(String),
    Bold(String),
    Italic(String),
    Code(String),
    /// The key of a command as set (`{k:id}`).
    Key(String),
}

/// What is made from the program's data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Insert {
    Commands,
    Formulas,
    Keys,
    /// The A3 title block with numbered fields.
    Head,
}

/// A block of a chapter.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    /// Level 2 or deeper; `number` like "3.4" (empty when unnumbered), `anchor` unique.
    Heading {
        level: u8,
        number: String,
        title: String,
        anchor: String,
    },
    Para(Vec<Span>),
    Bullets(Vec<Vec<Span>>),
    Steps(Vec<Vec<Span>>),
    Table {
        head: Vec<Vec<Span>>,
        rows: Vec<Vec<Vec<Span>>>,
    },
    /// A box (Tipp, Für Visio-Umsteiger).
    Note(Vec<Span>),
    Insert(Insert),
}

/// A chapter: the level-1 heading and what follows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chapter {
    pub number: Option<u32>,
    pub title: String,
    pub anchor: String,
    pub blocks: Vec<Block>,
    /// The Markdown text (for search and for finding where a command is explained).
    pub raw: String,
}

impl Chapter {
    /// "3 Zeichnen und Bearbeiten" or the title alone.
    pub fn label(&self) -> String {
        match self.number {
            Some(n) => format!("{n} {}", self.title),
            None => self.title.clone(),
        }
    }
}

/// A section for the table of contents and the search.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
    pub chapter: usize,
    pub level: u8,
    pub anchor: String,
    pub label: String,
    /// Its text, lower case, without Markdown marks.
    pub text: String,
    /// Its Markdown text.
    pub raw: String,
}

/// The inline marks of a line.
pub(crate) fn spans(s: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut bold, mut italic) = (false, false);
    let flush = |cur: &mut String, out: &mut Vec<Span>, bold: bool, italic: bool| {
        if !cur.is_empty() {
            let t = std::mem::take(cur);
            out.push(if bold {
                Span::Bold(t)
            } else if italic {
                Span::Italic(t)
            } else {
                Span::Text(t)
            });
        }
    };
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if i + 1 < chars.len() => {
                cur.push(chars[i + 1]);
                i += 2;
                continue;
            }
            '`' => {
                if let Some(end) = chars[i + 1..].iter().position(|&d| d == '`') {
                    flush(&mut cur, &mut out, bold, italic);
                    out.push(Span::Code(chars[i + 1..i + 1 + end].iter().collect()));
                    i += end + 2;
                    continue;
                }
                cur.push(c);
            }
            '*' if chars.get(i + 1) == Some(&'*') => {
                flush(&mut cur, &mut out, bold, italic);
                bold = !bold;
                i += 2;
                continue;
            }
            // A lone "*" (as in "+ − * /") is a character, not a mark.
            '*' if (italic && i > 0 && !chars[i - 1].is_whitespace()) || (!italic && chars.get(i + 1).is_some_and(|c| !c.is_whitespace())) => {
                flush(&mut cur, &mut out, bold, italic);
                italic = !italic;
            }
            '{' if chars.get(i + 1) == Some(&'k') && chars.get(i + 2) == Some(&':') => {
                if let Some(end) = chars[i..].iter().position(|&d| d == '}') {
                    flush(&mut cur, &mut out, bold, italic);
                    out.push(Span::Key(chars[i + 3..i + end].iter().collect()));
                    i += end + 1;
                    continue;
                }
                cur.push(c);
            }
            _ => cur.push(c),
        }
        i += 1;
    }
    flush(&mut cur, &mut out, bold, italic);
    out
}

/// The text of spans without marks.
pub(crate) fn plain(sp: &[Span], lang: Lang) -> String {
    sp.iter()
        .map(|s| match s {
            Span::Text(t) | Span::Bold(t) | Span::Italic(t) | Span::Code(t) => t.clone(),
            Span::Key(id) => key_text(lang, id),
        })
        .collect()
}

/// Cells of a table line.
fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in t.chars() {
        if esc {
            cur.push('\\');
            cur.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '|' {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// Read the chapters; numbers count the numbered chapters, sections take the chapter's number.
pub(crate) fn parse(files: &[&str]) -> Vec<Chapter> {
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut n_chap = 0u32;
    let mut counters = [0u32; 4];
    let mut unnumbered_chapter = false;
    for file in files {
        let lines: Vec<&str> = file.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            let trimmed = line.trim();
            if trimmed.is_empty() {
                i += 1;
                continue;
            }
            if let Some(ch) = chapters.last_mut() {
                ch.raw.push_str(line);
                ch.raw.push('\n');
            }
            let hashes = trimmed.chars().take_while(|&c| c == '#').count();
            if hashes > 0 && trimmed.chars().nth(hashes) == Some(' ') {
                let mut title = trimmed[hashes + 1..].trim().to_string();
                let unnumbered = title.ends_with("{.unnumbered}");
                if unnumbered {
                    title = title.trim_end_matches("{.unnumbered}").trim().to_string();
                }
                if hashes == 1 {
                    let number = if unnumbered {
                        None
                    } else {
                        n_chap += 1;
                        Some(n_chap)
                    };
                    unnumbered_chapter = unnumbered;
                    counters = [0; 4];
                    let anchor = match number {
                        Some(n) => n.to_string(),
                        None => format!("u{}", chapters.len()),
                    };
                    chapters.push(Chapter { number, title, anchor, blocks: Vec::new(), raw: format!("{line}\n") });
                } else if let Some(ch) = chapters.last_mut() {
                    let level = hashes.min(4) as u8;
                    let k = usize::from(level - 2);
                    counters[k] += 1;
                    for c in counters.iter_mut().skip(k + 1) {
                        *c = 0;
                    }
                    let number = match ch.number {
                        Some(n) if !unnumbered && !unnumbered_chapter => {
                            let mut s = n.to_string();
                            for c in &counters[..=k] {
                                s.push('.');
                                s.push_str(&c.to_string());
                            }
                            s
                        }
                        _ => String::new(),
                    };
                    let anchor = if number.is_empty() { format!("{}-{}", ch.anchor, ch.blocks.len()) } else { number.clone() };
                    ch.blocks.push(Block::Heading { level, number, title, anchor });
                }
                i += 1;
                continue;
            }
            let Some(ch) = chapters.last_mut() else {
                i += 1;
                continue;
            };
            // Everything up to the next empty line or heading.
            let mut j = i;
            let more = |l: &str| !l.trim().is_empty() && !l.trim_start().starts_with('#');
            while j + 1 < lines.len() && more(lines[j + 1]) {
                j += 1;
                ch.raw.push_str(lines[j]);
                ch.raw.push('\n');
            }
            let group = &lines[i..=j];
            i = j + 1;
            let first = group[0].trim_start();
            if first.starts_with("{{") {
                let what = match first.trim() {
                    "{{commands}}" => Some(Insert::Commands),
                    "{{formulas}}" => Some(Insert::Formulas),
                    "{{keys}}" => Some(Insert::Keys),
                    "{{head}}" => Some(Insert::Head),
                    _ => None,
                };
                if let Some(w) = what {
                    ch.blocks.push(Block::Insert(w));
                }
            } else if first.starts_with('>') {
                let text: Vec<&str> = group.iter().map(|l| l.trim_start().trim_start_matches('>').trim()).collect();
                ch.blocks.push(Block::Note(spans(&text.join(" "))));
            } else if first.starts_with('|') {
                let mut rows: Vec<Vec<Vec<Span>>> = Vec::new();
                for l in group {
                    let c = cells(l);
                    if c.iter().all(|x| !x.is_empty() && x.chars().all(|ch| ch == '-' || ch == ':')) {
                        continue;
                    }
                    rows.push(c.iter().map(|x| spans(x)).collect());
                }
                if !rows.is_empty() {
                    let head = rows.remove(0);
                    ch.blocks.push(Block::Table { head, rows });
                }
            } else if first.starts_with("- ") || numbered(first).is_some() {
                let ordered = numbered(first).is_some();
                let mut items: Vec<String> = Vec::new();
                for l in group {
                    let t = l.trim_start();
                    if let Some(rest) = t.strip_prefix("- ").filter(|_| !ordered) {
                        items.push(rest.to_string());
                    } else if let Some(rest) = numbered(t).filter(|_| ordered) {
                        items.push(rest.to_string());
                    } else if let Some(last) = items.last_mut() {
                        last.push(' ');
                        last.push_str(t.trim());
                    }
                }
                let items: Vec<Vec<Span>> = items.iter().map(|t| spans(t)).collect();
                ch.blocks.push(if ordered { Block::Steps(items) } else { Block::Bullets(items) });
            } else {
                let text: Vec<&str> = group.iter().map(|l| l.trim()).collect();
                ch.blocks.push(Block::Para(spans(&text.join(" "))));
            }
        }
    }
    chapters
}

/// The text after "12. ", if the line starts like that.
fn numbered(t: &str) -> Option<&str> {
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    (digits > 0 && t[digits..].starts_with(". ")).then(|| &t[digits + 2..])
}

/// The manual.
pub(crate) fn book() -> &'static [Chapter] {
    static BOOK: OnceLock<Vec<Chapter>> = OnceLock::new();
    BOOK.get_or_init(|| parse(FILES))
}

/// Chapters, sections and subsections, with their text.
pub(crate) fn sections() -> &'static [Section] {
    static SECTIONS: OnceLock<Vec<Section>> = OnceLock::new();
    SECTIONS.get_or_init(|| {
        let mut out = Vec::new();
        for (ci, ch) in book().iter().enumerate() {
            out.push(Section { chapter: ci, level: 1, anchor: ch.anchor.clone(), label: ch.label(), text: String::new(), raw: String::new() });
            let mut cur = out.len() - 1;
            for b in &ch.blocks {
                if let Block::Heading { level, number, title, anchor } = b {
                    let label = if number.is_empty() { title.clone() } else { format!("{number} {title}") };
                    out.push(Section { chapter: ci, level: *level, anchor: anchor.clone(), label, text: String::new(), raw: String::new() });
                    cur = out.len() - 1;
                }
                let (txt, raw) = block_text(b);
                if let Some(s) = out.get_mut(cur) {
                    s.text.push_str(&txt.to_lowercase());
                    s.text.push(' ');
                    s.raw.push_str(&raw);
                    s.raw.push('\n');
                }
            }
            if let Some(s) = out.iter_mut().find(|s| s.chapter == ci && s.level == 1) {
                s.text = format!("{} {}", ch.title.to_lowercase(), s.text);
            }
        }
        for s in &mut out {
            s.text = format!("{} {}", s.label.to_lowercase(), s.text);
        }
        out
    })
}

/// A block's plain text and Markdown-like text (bold kept as `**`).
fn block_text(b: &Block) -> (String, String) {
    let both = |sp: &[Span]| -> (String, String) {
        let p = plain(sp, Lang::De);
        let r: String = sp
            .iter()
            .map(|s| match s {
                Span::Bold(t) => format!("**{t}**"),
                Span::Text(t) | Span::Italic(t) | Span::Code(t) => t.clone(),
                Span::Key(_) => String::new(),
            })
            .collect();
        (p, r)
    };
    let join = |v: Vec<(String, String)>| -> (String, String) {
        let (a, b): (Vec<String>, Vec<String>) = v.into_iter().unzip();
        (a.join(" "), b.join(" "))
    };
    match b {
        Block::Heading { title, .. } => (title.clone(), title.clone()),
        Block::Para(s) | Block::Note(s) => both(s),
        Block::Bullets(v) | Block::Steps(v) => join(v.iter().map(|s| both(s)).collect()),
        Block::Table { head, rows } => join(head.iter().chain(rows.iter().flatten()).map(|s| both(s)).collect()),
        Block::Insert(_) => (String::new(), String::new()),
    }
}

/// Sections whose text has every word of `needle` (lower case).
pub(crate) fn search(needle: &str) -> Vec<&'static Section> {
    if needle.trim().is_empty() {
        return Vec::new();
    }
    sections().iter().filter(|s| s.level <= 3 && needle.split_whitespace().all(|w| s.text.contains(w))).collect()
}

/// Where command `id` is explained: the first section (after the foreword) that names it in bold.
pub(crate) fn section_for(id: &str) -> Option<&'static Section> {
    static MAP: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        let mut m = HashMap::new();
        for c in crate::commands::COMMANDS {
            let label = tr(Lang::De, c.id).trim_end_matches('…').trim().to_string();
            if label.chars().count() < 3 {
                continue;
            }
            let found = sections().iter().position(|s| {
                let ch = book().get(s.chapter);
                let skip = ch.is_none_or(|c| c.number.is_none());
                !skip
                    && s.level >= 2
                    && [format!("**{label}**"), format!("**{label}…**"), format!("› {label}**"), format!("› {label}…**")]
                        .iter()
                        .any(|p| s.raw.contains(p.as_str()))
            });
            if let Some(k) = found {
                m.insert(c.id, k);
            }
        }
        m
    });
    map.get(id).and_then(|&k| sections().get(k))
}

/// The key of command `id` as set, in brackets, with the standard key after it if changed.
pub(crate) fn key_text(lang: Lang, id: &str) -> String {
    let now = crate::keys::shown(lang, id);
    let std = crate::keys::default_key(id).and_then(crate::keys::Combo::parse).map(|c| c.display(lang));
    match (now, std) {
        (Some(a), Some(b)) if a == b => bracketed(&a),
        (Some(a), Some(b)) => format!("{} ({})", bracketed(&a), bracketed(&b)),
        (Some(a), None) => bracketed(&a),
        (None, Some(b)) => format!("– ({})", bracketed(&b)),
        (None, None) => String::new(),
    }
}

/// "Strg+Umschalt+S" as "[Strg]+[Umschalt]+[S]".
pub(crate) fn bracketed(k: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in k.chars() {
        if c == '+' && !cur.is_empty() {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    // Arrows are not in every font (the PDF): in words, as the manual is German.
    let word = |p: &str| -> String {
        match p {
            "Bild↑" | "PageUp" => "Bild auf".into(),
            "Bild↓" | "PageDown" => "Bild ab".into(),
            "⏶" => "Pfeil oben".into(),
            "⏷" => "Pfeil unten".into(),
            "⏴" => "Pfeil links".into(),
            "⏵" => "Pfeil rechts".into(),
            _ => p.to_string(),
        }
    };
    parts.iter().map(|p| format!("[{}]", word(p))).collect::<Vec<_>>().join("+")
}

// --- The appendices from the program's data --------------------------------------------------

/// Rows of the command reference: group title and (name and key, text and places) per command.
fn command_rows(lang: Lang) -> Vec<(String, Vec<(Vec<Span>, Vec<Span>)>)> {
    crate::system::reference_groups()
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(title, ids)| {
            let rows = ids
                .into_iter()
                .map(|id| {
                    let mut name = tr(lang, id).to_string();
                    if !crate::commands::is_active(id) {
                        name = format!("{name} ({})", tr(lang, "cmdref.later"));
                    }
                    let mut c1 = vec![Span::Bold(name)];
                    let key = key_text(lang, id);
                    if !key.is_empty() {
                        c1.push(Span::Text(format!("\n{key}")));
                    }
                    let mut text = crate::cmdhelp::describe(lang, id).to_string();
                    if let Some(l) = crate::cmdhelp::long(lang, id) {
                        text.push(' ');
                        text.push_str(l);
                    }
                    let mut c2 = vec![Span::Text(text)];
                    let places: Vec<String> = crate::system::places(lang, id).into_iter().filter(|p| p != tr(lang, "cmdref.filepage")).collect();
                    if !places.is_empty() {
                        c2.push(Span::Italic(format!("\n{}", places.join(" · "))));
                    }
                    (c1, c2)
                })
                .collect();
            (tr(lang, title).to_string(), rows)
        })
        .collect()
}

/// Rows of the formula reference per group.
fn formula_rows(lang: Lang) -> Vec<(String, Vec<(Vec<Span>, Vec<Span>)>)> {
    let en = lang == Lang::En;
    crate::fxhelp::GROUPS
        .iter()
        .enumerate()
        .map(|(g, title)| {
            let rows = crate::fxhelp::FX
                .iter()
                .filter(|f| f.group == g)
                .map(|f| {
                    let c1 = vec![Span::Bold(f.name.to_string()), Span::Text("\n".into()), Span::Code(f.sig(lang).to_string())];
                    let mut c2 = vec![Span::Text(f.text(lang).to_string())];
                    for e in f.ex {
                        let (fx, res) = if en { (e[2], e[3]) } else { (e[0], e[1]) };
                        let fx = format!("={fx}");
                        c2.push(Span::Text("\n".into()));
                        c2.push(Span::Code(fx));
                        c2.push(Span::Text(format!("  ergibt  {res}")));
                    }
                    (c1, c2)
                })
                .collect();
            (tr(lang, title).to_string(), rows)
        })
        .collect()
}

/// Rows of the key list per group (as in the settings): command and key.
fn key_rows(lang: Lang) -> Vec<(String, Vec<(Vec<Span>, Vec<Span>)>)> {
    const GROUPS: [(&str, &str); 7] = [
        ("k_file", "keys.g_file"),
        ("k_edit", "keys.g_edit"),
        ("k_tools", "keys.g_tools"),
        ("k_shape", "keys.g_shape"),
        ("k_text", "keys.g_text"),
        ("k_view", "keys.g_view"),
        ("k_other", "keys.g_other"),
    ];
    GROUPS
        .iter()
        .filter_map(|(g, title)| {
            let rows: Vec<(Vec<Span>, Vec<Span>)> = crate::commands::COMMANDS
                .iter()
                .filter(|c| crate::keys::group(c.id) == *g && crate::commands::is_active(c.id))
                .filter_map(|c| {
                    let k = key_text(lang, c.id);
                    (!k.is_empty()).then(|| (vec![Span::Text(tr(lang, c.id).to_string())], vec![Span::Text(k)]))
                })
                .collect();
            (!rows.is_empty()).then(|| (tr(lang, title).to_string(), rows))
        })
        .collect()
}

// --- In the help window -----------------------------------------------------------------------

/// A click in the manual.
pub(crate) enum Nav {
    /// To the commands (0) or formulas (1) tab.
    Tab(u8),
}

/// Spans as an egui text, `size` points, wrapped at `width`.
fn screen_job(ui: &Ui, sp: &[Span], size: f32, width: f32, lang: Lang) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width.max(40.0);
    let base = ui.visuals().text_color();
    let strong = ui.visuals().strong_text_color();
    for s in sp {
        let (text, fmt) = match s {
            Span::Text(t) => (t.clone(), TextFormat { font_id: FontId::proportional(size), color: base, ..Default::default() }),
            Span::Bold(t) => (t.clone(), TextFormat { font_id: FontId::proportional(size), color: strong, ..Default::default() }),
            Span::Italic(t) => (t.clone(), TextFormat { font_id: FontId::proportional(size), color: base, italics: true, ..Default::default() }),
            Span::Code(t) => (t.clone(), TextFormat { font_id: FontId::monospace(size * 0.92), color: strong, ..Default::default() }),
            Span::Key(id) => (key_text(lang, id), TextFormat { font_id: FontId::proportional(size), color: strong, ..Default::default() }),
        };
        job.append(&text, 0.0, fmt);
    }
    job
}

/// Put a text that was wrapped at its own width (in a row or a table egui would let it run on).
fn put(ui: &mut Ui, job: LayoutJob) {
    let g = ui.painter().layout_job(job);
    ui.label(g);
}

/// Show chapter `ci`; scroll to `focus` (an anchor) once. Returns a click on a link.
pub(crate) fn chapter_ui(ui: &mut Ui, lang: Lang, ci: usize, focus: &mut String) -> Option<Nav> {
    let mut nav = None;
    let Some(ch) = book().get(ci) else { return None };
    let size = 13.5;
    let width = ui.available_width() - 8.0;
    let top = ui.cursor().min.y;
    ui.label(RichText::new(ch.label()).size(22.0).strong());
    if *focus == ch.anchor {
        ui.scroll_to_rect(Rect::from_min_max(pos2(ui.min_rect().left(), top), ui.cursor().min), Some(egui::Align::TOP));
        focus.clear();
    }
    ui.add_space(6.0);
    for b in &ch.blocks {
        match b {
            Block::Heading { level, number, title, anchor } => {
                ui.add_space(if *level == 2 { 10.0 } else { 6.0 });
                let top = ui.cursor().min.y;
                let text = if number.is_empty() { title.clone() } else { format!("{number}  {title}") };
                ui.label(RichText::new(text).size(if *level == 2 { 17.0 } else { 14.5 }).strong().color(crate::widgets::accent()));
                if focus == anchor {
                    ui.scroll_to_rect(Rect::from_min_max(pos2(ui.min_rect().left(), top), ui.cursor().min), Some(egui::Align::TOP));
                    focus.clear();
                }
            }
            Block::Para(sp) => {
                put(ui, screen_job(ui, sp, size, width, lang));
                ui.add_space(4.0);
            }
            Block::Bullets(items) | Block::Steps(items) => {
                let ordered = matches!(b, Block::Steps(_));
                for (k, it) in items.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        let mark = if ordered { format!("{}.", k + 1) } else { "•".to_string() };
                        ui.add_sized([18.0, 16.0], egui::Label::new(RichText::new(mark).size(size)));
                        let w = ui.available_width();
                        put(ui, screen_job(ui, it, size, w - 8.0, lang));
                    });
                }
                ui.add_space(4.0);
            }
            Block::Note(sp) => {
                egui::Frame::group(ui.style()).fill(ui.visuals().faint_bg_color).show(ui, |ui| {
                    ui.set_width(width - 16.0);
                    put(ui, screen_job(ui, sp, size, width - 24.0, lang));
                });
                ui.add_space(4.0);
            }
            Block::Table { head, rows } => {
                table_ui(ui, lang, &format!("{}-{}", ch.anchor, rows.len()), head, rows, width, size);
            }
            Block::Insert(Insert::Commands) => {
                if ui.link(tr(lang, "help.goto_commands")).clicked() {
                    nav = Some(Nav::Tab(0));
                }
            }
            Block::Insert(Insert::Formulas) => {
                if ui.link(tr(lang, "help.goto_formulas")).clicked() {
                    nav = Some(Nav::Tab(1));
                }
            }
            Block::Insert(Insert::Head) => {
                let w = width.min(900.0);
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, head_height(lang, w)), egui::Sense::hover());
                paint_head(ui.painter(), lang, r.min, w);
                ui.add_space(6.0);
            }
            Block::Insert(Insert::Keys) => {
                for (title, rows) in key_rows(lang) {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).strong().size(15.0));
                    let rows: Vec<Vec<Vec<Span>>> = rows.into_iter().map(|(a, b)| vec![a, b]).collect();
                    let head = vec![vec![Span::Text(tr(lang, "help.col_command").into())], vec![Span::Text(tr(lang, "help.col_key").into())]];
                    table_ui(ui, lang, "keys", &head, &rows, width, size);
                }
            }
        }
    }
    nav
}

/// A table in the window: equal shares, the first column a little narrower when there are more.
fn table_ui(ui: &mut Ui, lang: Lang, id: &str, head: &[Vec<Span>], rows: &[Vec<Vec<Span>>], width: f32, size: f32) {
    let n = head.len().max(1);
    let col = (width - 12.0 * n as f32) / n as f32;
    egui::Grid::new(("sp_book_table", id, ui.next_auto_id())).striped(true).num_columns(n).spacing([12.0, 4.0]).show(ui, |ui| {
        for c in head {
            let mut j = screen_job(ui, c, size, col, lang);
            for s in &mut j.sections {
                s.format.color = ui.visuals().strong_text_color();
            }
            put(ui, j);
        }
        ui.end_row();
        for r in rows {
            for k in 0..n {
                let c = r.get(k).cloned().unwrap_or_default();
                put(ui, screen_job(ui, &c, size, col, lang));
            }
            ui.end_row();
        }
    });
    ui.add_space(6.0);
}

// --- As pages for PDF and printing ------------------------------------------------------------

/// What goes into the PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// Title page, contents and all chapters.
    Whole,
    /// One chapter.
    Chapter(usize),
    /// Appendix A alone.
    Commands,
    /// Appendix B alone.
    Formulas,
}

/// Units per mm (as the captured drawings).
const Z: f32 = crate::output::Z;
const PAGE: (f32, f32) = (210.0, 297.0);
const MARGIN: f32 = 20.0;
const BODY_PT: f32 = 10.0;
const INK: Color32 = Color32::from_rgb(20, 20, 20);
const BLUE: Color32 = Color32::from_rgb(31, 78, 140);
const GREY: Color32 = Color32::from_rgb(150, 150, 150);
const NOTE_BG: Color32 = Color32::from_rgb(236, 242, 250);

/// Points in page units.
fn pt(p: f32) -> f32 {
    p * 25.4 / 72.0 * Z
}

/// Lays out the manual on pages.
struct Pager {
    painter: egui::Painter,
    lang: Lang,
    pages: Vec<Vec<ClippedShape>>,
    y: f32,
    /// Headings placed: level, label, page index.
    toc: Vec<(u8, String, usize)>,
    /// Shown at the top of each page.
    header: String,
    /// Page numbers start at this for the first page laid out.
    first_number: usize,
}

impl Pager {
    fn new(ctx: &egui::Context, lang: Lang, first_number: usize) -> Self {
        let layer = egui::LayerId::new(egui::Order::Background, egui::Id::new("sp_handbook_layout"));
        Pager {
            painter: egui::Painter::new(ctx.clone(), layer, Rect::NOTHING),
            lang,
            pages: Vec::new(),
            y: 0.0,
            toc: Vec::new(),
            header: String::new(),
            first_number,
        }
    }

    fn left(&self) -> f32 {
        MARGIN * Z
    }
    fn width(&self) -> f32 {
        (PAGE.0 - 2.0 * MARGIN) * Z
    }
    fn top(&self) -> f32 {
        MARGIN * Z
    }
    fn bottom(&self) -> f32 {
        (PAGE.1 - MARGIN) * Z
    }

    fn new_page(&mut self) {
        let mut page = Vec::new();
        let n = self.first_number + self.pages.len();
        // Page number at the bottom, the chapter at the top.
        let g = self.layout(&[Span::Text(n.to_string())], 8.5, GREY, f32::INFINITY);
        page.push(shape(pos2((PAGE.0 * Z - g.size().x) / 2.0, (PAGE.1 - 12.0) * Z), &g, GREY));
        if !self.header.is_empty() {
            let h = self.layout(&[Span::Text(self.header.clone())], 8.5, GREY, self.width());
            page.push(shape(pos2(self.left(), 10.0 * Z), &h, GREY));
            page.push(line(pos2(self.left(), 10.0 * Z + h.size().y + 4.0), pos2(self.left() + self.width(), 10.0 * Z + h.size().y + 4.0), GREY, 1.0));
        }
        self.pages.push(page);
        self.y = self.top();
    }

    fn page(&mut self) -> &mut Vec<ClippedShape> {
        if self.pages.is_empty() {
            self.new_page();
        }
        let k = self.pages.len() - 1;
        &mut self.pages[k]
    }

    /// Space for `h` units, else a new page.
    fn need(&mut self, h: f32) {
        if self.pages.is_empty() || (self.y + h > self.bottom() && self.y > self.top() + 1.0) {
            self.new_page();
        }
    }

    /// A galley of spans; bold parts get a second galley painted a hair to the right.
    fn layout(&self, sp: &[Span], size_pt: f32, color: Color32, width: f32) -> Arc<Galley> {
        self.painter.layout_job(self.job(sp, size_pt, color, width, false))
    }

    fn job(&self, sp: &[Span], size_pt: f32, color: Color32, width: f32, only_bold: bool) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        let px = pt(size_pt);
        for s in sp {
            let (text, font, italics, bold) = match s {
                Span::Text(t) => (t.clone(), FontId::proportional(px), false, false),
                Span::Bold(t) => (t.clone(), FontId::proportional(px), false, true),
                Span::Italic(t) => (t.clone(), FontId::proportional(px), true, false),
                Span::Code(t) => (t.clone(), FontId::new(px * 0.92, FontFamily::Monospace), false, false),
                Span::Key(id) => (key_text(self.lang, id), FontId::proportional(px), false, false),
            };
            let c = if only_bold && !bold { Color32::TRANSPARENT } else { color };
            job.append(&text, 0.0, TextFormat { font_id: font, color: c, italics, ..Default::default() });
        }
        job
    }

    /// Put spans at `x` (indent from the left margin) across pages if needed; returns the height
    /// used on the last page.
    fn text(&mut self, sp: &[Span], size_pt: f32, color: Color32, indent: f32, width: f32) {
        let job = self.job(sp, size_pt, color, width, false);
        let g = self.painter.layout_job(job);
        let has_bold = sp.iter().any(|s| matches!(s, Span::Bold(_)));
        let over = has_bold.then(|| self.painter.layout_job(self.job(sp, size_pt, color, width, true)));
        let x = self.left() + indent;
        let mut done = 0.0f32;
        let total = g.size().y;
        loop {
            self.need(pt(size_pt) * 1.3);
            let avail = self.bottom() - self.y;
            let rest = total - done;
            // The rows that fit.
            let cut = if rest <= avail {
                total
            } else {
                let mut cut = done;
                for r in &g.rows {
                    let b = r.rect().max.y;
                    if b > done && b - done <= avail {
                        cut = b;
                    }
                }
                if cut <= done {
                    // Not even one row: next page.
                    self.new_page();
                    continue;
                }
                cut
            };
            let pos = pos2(x, self.y - done);
            let clip = Rect::from_min_max(pos2(0.0, self.y - 0.5), pos2(PAGE.0 * Z, self.y + (cut - done) + 0.5));
            let page = self.page();
            page.push(clipped(clip, egui::Shape::galley(pos, g.clone(), color)));
            if let Some(o) = &over {
                page.push(clipped(clip, egui::Shape::galley(pos + vec2(pt(size_pt) * 0.04, 0.0), o.clone(), color)));
            }
            self.y += cut - done;
            done = cut;
            if done >= total - 0.01 {
                break;
            }
            self.new_page();
        }
    }

    fn gap(&mut self, mm: f32) {
        self.y += mm * Z;
    }

    fn heading(&mut self, level: u8, label: &str) {
        let (size, before, after) = match level {
            1 => (20.0, 0.0, 5.0),
            2 => (13.5, 5.0, 2.0),
            _ => (11.5, 3.5, 1.5),
        };
        if level == 1 {
            self.header = label.to_string();
            self.new_page();
        } else {
            // Keep a heading with at least three lines of what follows.
            self.need(before * Z + pt(size) * 1.4 + pt(BODY_PT) * 4.5);
            if self.y > self.top() + 1.0 {
                self.gap(before);
            }
        }
        let idx = self.pages.len().saturating_sub(1);
        self.toc.push((level, label.to_string(), idx));
        let w = self.width();
        self.text(&[Span::Bold(label.to_string())], size, BLUE, 0.0, w);
        self.gap(after);
    }

    fn para(&mut self, sp: &[Span]) {
        let w = self.width();
        self.text(sp, BODY_PT, INK, 0.0, w);
        self.gap(2.2);
    }

    fn list(&mut self, items: &[Vec<Span>], ordered: bool) {
        let w = self.width() - 7.0 * Z;
        for (k, it) in items.iter().enumerate() {
            self.need(pt(BODY_PT) * 1.4);
            let mark = if ordered { format!("{}.", k + 1) } else { "•".to_string() };
            let g = self.layout(&[Span::Text(mark)], BODY_PT, INK, f32::INFINITY);
            let (x, y) = (self.left() + 1.5 * Z, self.y);
            self.page().push(shape(pos2(x, y), &g, INK));
            self.text(it, BODY_PT, INK, 7.0 * Z, w);
            self.gap(1.0);
        }
        self.gap(1.5);
    }

    fn note(&mut self, sp: &[Span]) {
        let pad = 2.5 * Z;
        let w = self.width() - 2.0 * pad - 1.5 * Z;
        let g = self.layout(sp, BODY_PT, INK, w);
        let h = g.size().y + 2.0 * pad;
        self.need(h.min(self.bottom() - self.top()));
        let r = Rect::from_min_size(pos2(self.left(), self.y), vec2(self.width(), h));
        let page = self.page();
        page.push(clipped(Rect::EVERYTHING, egui::Shape::rect_filled(r, 0.0, NOTE_BG)));
        page.push(line(r.left_top(), r.left_bottom(), BLUE, 0.8 * Z));
        self.y += pad;
        let indent = pad + 1.5 * Z;
        self.text(sp, BODY_PT, INK, indent, w);
        self.y += pad;
        self.gap(2.5);
    }

    /// A table; `shares` the column widths as parts of the text width (else from the content).
    fn table(&mut self, head: &[Vec<Span>], rows: &[Vec<Vec<Span>>], shares: Option<&[f32]>) {
        let n = head.len().max(1);
        let total = self.width();
        let widths: Vec<f32> = match shares {
            Some(s) if s.len() == n => s.iter().map(|f| f * total).collect(),
            _ => {
                // By the longest text of each column, at least a sixth of the average.
                let longest: Vec<f32> = (0..n)
                    .map(|k| {
                        std::iter::once(head.get(k))
                            .chain(rows.iter().map(|r| r.get(k)))
                            .flatten()
                            .map(|c| plain(c, self.lang).chars().count() as f32)
                            .fold(4.0, f32::max)
                            .min(70.0)
                    })
                    .collect();
                let sum: f32 = longest.iter().sum();
                let floor = 1.0 / (n as f32 * 3.0);
                let mut f: Vec<f32> = longest.iter().map(|l| (l / sum).max(floor)).collect();
                let s: f32 = f.iter().sum();
                for x in &mut f {
                    *x /= s;
                }
                let mut w: Vec<f32> = f.iter().map(|x| x * total).collect();
                // No column narrower than its longest word (head in bold, a little wider).
                let min: Vec<f32> = (0..n)
                    .map(|k| {
                        std::iter::once(head.get(k))
                            .chain(rows.iter().map(|r| r.get(k)))
                            .flatten()
                            .flat_map(|c| plain(c, self.lang).split_whitespace().map(str::to_string).collect::<Vec<_>>())
                            .map(|word| self.layout(&[Span::Text(word)], BODY_PT, INK, f32::INFINITY).size().x * 1.06)
                            .fold(0.0, f32::max)
                            + 3.2 * Z
                    })
                    .collect();
                for (x, m) in w.iter_mut().zip(&min) {
                    *x = x.max(*m);
                }
                let over: f32 = w.iter().sum::<f32>() - total;
                let slack: f32 = w.iter().zip(&min).map(|(x, m)| (x - m).max(0.0)).sum();
                if over > 0.0 && slack > 0.0 {
                    let k = (over / slack).min(1.0);
                    for (x, m) in w.iter_mut().zip(&min) {
                        *x -= (*x - m).max(0.0) * k;
                    }
                }
                w
            }
        };
        let pad = 1.5 * Z;
        let size = BODY_PT - 0.5;
        let head_bold: Vec<Vec<Span>> = head.iter().map(|c| vec![Span::Bold(plain(c, self.lang))]).collect();
        let draw_row = |this: &mut Pager, cells: &[Vec<Span>], color: Color32, rule: Color32, rule_w: f32| {
            let galleys: Vec<Arc<Galley>> =
                (0..n).map(|k| this.layout(cells.get(k).map_or(&[][..], |c| &c[..]), size, color, widths[k] - 2.0 * pad)).collect();
            let overs: Vec<Option<Arc<Galley>>> = (0..n)
                .map(|k| {
                    let c = cells.get(k).map_or(&[][..], |c| &c[..]);
                    c.iter()
                        .any(|s| matches!(s, Span::Bold(_)))
                        .then(|| this.painter.layout_job(this.job(c, size, color, widths[k] - 2.0 * pad, true)))
                })
                .collect();
            let h = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * pad;
            (galleys, overs, h, rule, rule_w)
        };
        let place = |this: &mut Pager, row: (Vec<Arc<Galley>>, Vec<Option<Arc<Galley>>>, f32, Color32, f32), color: Color32| {
            let (galleys, overs, h, rule, rule_w) = row;
            let mut x = this.left();
            let y = this.y;
            let left = this.left();
            let page = this.page();
            for (k, g) in galleys.iter().enumerate() {
                let p = pos2(x + pad, y + pad);
                page.push(shape(p, g, color));
                if let Some(Some(o)) = overs.get(k) {
                    page.push(shape(p + vec2(pt(size) * 0.04, 0.0), o, color));
                }
                if k > 0 {
                    page.push(line(pos2(x, y), pos2(x, y + h), Color32::from_gray(205), 1.0));
                }
                x += widths[k];
            }
            page.push(line(pos2(left, y + h), pos2(left + total, y + h), rule, rule_w));
            this.y += h;
        };
        let head_row = |this: &mut Pager| {
            let r = draw_row(this, &head_bold, INK, INK, 2.0);
            let h = r.2;
            this.need(h + pt(size) * 3.0);
            let (l, y) = (this.left(), this.y);
            this.page().push(line(pos2(l, y), pos2(l + total, y), INK, 2.0));
            place(this, r, INK);
        };
        head_row(self);
        for r in rows {
            let row = draw_row(self, r, INK, Color32::from_gray(205), 1.0);
            if self.y + row.2 > self.bottom() {
                self.new_page();
                head_row(self);
            }
            place(self, row, INK);
        }
        self.gap(3.0);
    }

    fn blocks(&mut self, ch: &Chapter) {
        self.heading(1, &ch.label());
        for b in &ch.blocks {
            match b {
                Block::Heading { level, number, title, .. } => {
                    let label = if number.is_empty() { title.clone() } else { format!("{number}  {title}") };
                    self.heading(*level, &label);
                }
                Block::Para(sp) => self.para(sp),
                Block::Bullets(items) => self.list(items, false),
                Block::Steps(items) => self.list(items, true),
                Block::Note(sp) => self.note(sp),
                Block::Table { head, rows } => self.table(head, rows, None),
                Block::Insert(what) => self.insert(*what),
            }
        }
    }

    /// The picture of the title block.
    fn head(&mut self) {
        let w = self.width();
        let h = head_height(self.lang, w);
        self.need(h);
        // A layer of its own each time: the manual is laid out more than once in a frame.
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let ctx = self.painter.ctx().clone();
        let layer = egui::LayerId::new(egui::Order::Background, egui::Id::new(("sp_handbook_head", N.fetch_add(1, Ordering::Relaxed))));
        let painter = crate::viewport::capture_painter(&ctx, layer);
        paint_head(&painter, self.lang, pos2(self.left(), self.y), w);
        let shapes = crate::viewport::captured(&ctx, layer);
        self.page().extend(shapes);
        self.y += h;
        self.gap(3.0);
    }

    fn insert(&mut self, what: Insert) {
        let lang = self.lang;
        let (groups, head, shares): (Vec<(String, Vec<(Vec<Span>, Vec<Span>)>)>, Vec<&str>, &[f32]) = match what {
            Insert::Commands => (command_rows(lang), vec!["help.col_command", "help.col_text", "help.col_notes"], &[0.25, 0.55, 0.20]),
            Insert::Formulas => (formula_rows(lang), vec!["help.col_function", "help.col_examples", "help.col_notes"], &[0.27, 0.53, 0.20]),
            Insert::Head => return self.head(),
            Insert::Keys => (key_rows(lang), vec!["help.col_command", "help.col_key"], &[0.6, 0.4]),
        };
        let head: Vec<Vec<Span>> = head.iter().map(|h| vec![Span::Text(tr(lang, h).to_string())]).collect();
        for (title, rows) in groups {
            self.heading(3, &title);
            let rows: Vec<Vec<Vec<Span>>> =
                rows.into_iter().map(|(a, b)| if head.len() == 3 { vec![a, b, Vec::new()] } else { vec![a, b] }).collect();
            self.table(&head, &rows, Some(shares));
        }
    }
}

/// Space between the two halves of the title block, as a share of the width.
const HEAD_GAP: f32 = 0.03;

/// Height of the picture of the title block at width `w`.
fn head_height(lang: Lang, w: f32) -> f32 {
    crate::headui::head_picture(lang).iter().map(|(s, _)| w * (s.h / s.w.max(1.0)) as f32 + w * HEAD_GAP).sum()
}

/// The title block in two halves below each other, `w` wide from `at`, with numbered fields.
fn paint_head(painter: &egui::Painter, lang: Lang, at: Pos2, w: f32) {
    let fonts = crate::fonts::FontStore::default();
    let mut y = at.y + w * HEAD_GAP / 2.0;
    for (mut s, marks) in crate::headui::head_picture(lang) {
        crate::headui::fitted(painter.ctx(), &fonts, &mut s);
        let k = w / s.w.max(1.0) as f32;
        let h = s.h as f32 * k;
        let (x0, y1) = (s.pin.0 - s.w / 2.0, s.pin.1 + s.h / 2.0);
        let to = |p: crate::shapes::P| pos2(at.x + (p.0 - x0) as f32 * k, y + (y1 - p.1) as f32 * k);
        painter.rect_filled(Rect::from_min_size(pos2(at.x, y), egui::vec2(w, h)), 0.0, Color32::WHITE);
        crate::format::paint_shape(painter, &s, &to, k, &fonts, false);
        // The logo field shows no logo here: a word instead.
        for l in s.members().iter().filter(|m| m.logo) {
            painter.text(to(l.pin), egui::Align2::CENTER_CENTER, tr(lang, "logo.placeholder"), FontId::proportional(k * 4.0), GREY);
        }
        for (p, n) in marks {
            painter.circle_filled(to(p), k * 1.5, BLUE);
            painter.text(to(p), egui::Align2::CENTER_CENTER, n.to_string(), FontId::proportional(k * 2.1), Color32::WHITE);
        }
        y += h + w * HEAD_GAP;
    }
}

fn clipped(clip_rect: Rect, shape: egui::Shape) -> ClippedShape {
    ClippedShape { clip_rect, shape, transform_after_tessellation: egui::emath::TSTransform::IDENTITY }
}

fn shape(pos: Pos2, g: &Arc<Galley>, color: Color32) -> ClippedShape {
    clipped(Rect::EVERYTHING, egui::Shape::galley(pos, g.clone(), color))
}

fn line(a: Pos2, b: Pos2, c: Color32, w: f32) -> ClippedShape {
    clipped(Rect::EVERYTHING, egui::Shape::line_segment([a, b], Stroke::new(w, c)))
}

/// The pages of `part` (A4 portrait, in capture units, y down), ready for the PDF.
pub(crate) fn pages(ctx: &egui::Context, lang: Lang, part: Part, version: &str, date: &str) -> Vec<((f32, f32), Vec<ClippedShape>)> {
    let chapters = book();
    let content = |first: usize| -> Pager {
        let mut p = Pager::new(ctx, lang, first);
        match part {
            Part::Whole => {
                for ch in chapters {
                    p.blocks(ch);
                }
            }
            Part::Chapter(i) => {
                if let Some(ch) = chapters.get(i) {
                    p.blocks(ch);
                }
            }
            Part::Commands | Part::Formulas => {
                let file = if part == Part::Commands { "20-" } else { "21-" };
                let idx = chapters.iter().position(|c| c.raw.contains(if file == "20-" { "{{commands}}" } else { "{{formulas}}" }));
                if let Some(ch) = idx.and_then(|i| chapters.get(i)) {
                    p.blocks(ch);
                }
            }
        }
        p
    };
    if part != Part::Whole {
        let p = content(1);
        return p.pages.into_iter().map(|s| (PAGE, s)).collect();
    }
    // Title page and contents first: lay the content out once to know the pages, then again
    // with the right numbers if the contents took more pages than guessed.
    let mut toc_pages = 1;
    let mut body = content(2 + toc_pages);
    for _ in 0..3 {
        let mut probe = Pager::new(ctx, lang, 2);
        contents(&mut probe, &body.toc, 2 + toc_pages);
        let need = probe.pages.len().max(1);
        if need == toc_pages {
            break;
        }
        toc_pages = need;
        body = content(2 + toc_pages);
    }
    let mut front = Pager::new(ctx, lang, 1);
    // Title page.
    front.new_page();
    front.pages[0].clear();
    front.y = 90.0 * Z;
    let w = front.width();
    front.text(&[Span::Bold("ShapePilot".into())], 34.0, BLUE, 0.0, w);
    front.gap(4.0);
    front.text(&[Span::Text(tr(lang, "help.book_title").into())], 20.0, INK, 0.0, w);
    front.gap(10.0);
    front.text(&[Span::Text(format!("{} {version} · {date}", tr(lang, "help.book_version")))], 11.0, GREY, 0.0, w);
    // Contents.
    let mut toc = Pager::new(ctx, lang, 2);
    contents(&mut toc, &body.toc, 2 + toc_pages);
    let mut all: Vec<Vec<ClippedShape>> = front.pages;
    all.extend(toc.pages);
    all.extend(body.pages);
    all.into_iter().map(|s| (PAGE, s)).collect()
}

/// The table of contents: chapters and sections with their page numbers.
fn contents(p: &mut Pager, toc: &[(u8, String, usize)], first: usize) {
    p.header = String::new();
    p.new_page();
    let w = p.width();
    p.text(&[Span::Bold(tr(p.lang, "help.book_contents").into())], 18.0, BLUE, 0.0, w);
    p.gap(4.0);
    for (level, label, page) in toc.iter().filter(|t| t.0 <= 2) {
        let size = if *level == 1 { 10.5 } else { 9.5 };
        let indent = if *level == 1 { 0.0 } else { 8.0 * Z };
        p.need(pt(size) * 1.6);
        let num = p.layout(&[Span::Text((first + page).to_string())], size, INK, f32::INFINITY);
        let sp = if *level == 1 { vec![Span::Bold(label.clone())] } else { vec![Span::Text(label.clone())] };
        if *level == 1 {
            p.gap(1.5);
        }
        let (x, y) = (p.left() + w - num.size().x, p.y);
        p.page().push(shape(pos2(x, y), &num, INK));
        p.text(&sp, size, INK, indent, w - indent - 15.0 * Z);
        p.gap(if *level == 1 { 0.8 } else { 0.3 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manual_reads() {
        let b = book();
        let numbered: Vec<u32> = b.iter().filter_map(|c| c.number).collect();
        assert_eq!(numbered, (1..=19).collect::<Vec<_>>());
        assert!(b.iter().filter(|c| c.number.is_none()).count() >= 5, "foreword and appendices");
        // Sections are numbered under their chapter, appendices not at all.
        let s = sections();
        assert!(s.iter().any(|s| s.anchor == "3.4" && s.label.starts_with("3.4 ")));
        assert!(s.iter().filter(|s| s.chapter == 0).all(|s| !s.label.starts_with(char::is_numeric)));
        // Every insert is there once.
        for w in [Insert::Commands, Insert::Formulas, Insert::Keys] {
            assert_eq!(b.iter().flat_map(|c| &c.blocks).filter(|x| **x == Block::Insert(w)).count(), 1);
        }
        // Tables and notes are recognised.
        assert!(b.iter().flat_map(|c| &c.blocks).any(|x| matches!(x, Block::Table { head, .. } if head.len() == 3)));
        assert!(b.iter().flat_map(|c| &c.blocks).any(|x| matches!(x, Block::Note(_))));
    }

    #[test]
    fn marks_and_keys() {
        assert_eq!(
            spans("a **b** *c* `d` \\*e {k:file.new}"),
            vec![
                Span::Text("a ".into()),
                Span::Bold("b".into()),
                Span::Text(" ".into()),
                Span::Italic("c".into()),
                Span::Text(" ".into()),
                Span::Code("d".into()),
                Span::Text(" *e ".into()),
                Span::Key("file.new".into())
            ]
        );
        assert_eq!(bracketed("Strg+Umschalt+S"), "[Strg]+[Umschalt]+[S]");
        assert_eq!(bracketed("Strg++"), "[Strg]+[+]");
        assert_eq!(spans("+ − * / und"), vec![Span::Text("+ − * / und".into())]);
        assert_eq!(bracketed("Strg+Bild↑"), "[Strg]+[Bild auf]");
        assert!(key_text(Lang::De, "file.new").starts_with("[Strg]+[N]"));
    }

    #[test]
    fn search_and_where_commands_are() {
        assert!(search("seitenansicht").iter().any(|s| s.label.contains("Seitenansicht")));
        assert!(search("").is_empty());
        let s = section_for("shape.open_group").map(|s| s.label.clone()).unwrap_or_default();
        assert!(s.contains("Gruppe öffnen"), "{s}");
        let at = |id: &str| section_for(id).map(|s| s.label.clone()).unwrap_or_default();
        for (id, want) in [
            ("cad.trim", "genau bearbeiten"),
            ("cad.extend", "genau bearbeiten"),
            ("cad.parallel", "genau bearbeiten"),
            ("cad.round", "genau bearbeiten"),
            ("cad.bevel", "genau bearbeiten"),
            ("dim.linear", "Maß setzen"),
            ("view.cmdline", "Befehlszeile"),
            ("insert.cad", "DXF- oder DWG-Datei einfügen"),
            ("file.export_cad", "Als DXF oder DWG exportieren"),
            ("ops.offset", "Operationen"),
            ("ops.trim", "Operationen"),
        ] {
            assert!(at(id).contains(want), "{id}: {}", at(id));
        }
        // The list of the command line's names is the one the program has.
        let list = sections().iter().find(|s| s.label.contains("Die Befehle")).map(|s| s.raw.clone()).unwrap_or_default();
        for w in crate::cmdwords::WORDS {
            for n in [w.de.first(), w.de_short.first(), w.en.first(), w.en_short.first()].into_iter().flatten() {
                assert!(list.contains(n), "{n} is missing");
            }
        }
    }

    #[test]
    fn the_manual_as_pdf() {
        let ctx = egui::Context::default();
        let mut bytes = Vec::new();
        let mut n = 0;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let pages = pages(ui.ctx(), Lang::De, Part::Whole, "1.17.0", "21.12.2026");
            n = pages.len();
            let defs = ui.ctx().fonts(|f| f.definitions().clone());
            let k = crate::output::PT_PER_MM / Z;
            let out: Vec<crate::output::OutPage> = pages
                .into_iter()
                .map(|((w, h), shapes)| crate::output::OutPage {
                    size_pt: (w * crate::output::PT_PER_MM, h * crate::output::PT_PER_MM),
                    xf: craft_pdf::write::backend::geom::Transform::from_scale(k, k),
                    shapes,
                })
                .collect();
            bytes =
                crate::output::write_pdf(defs, out, craft_pdf::write::Metadata::default(), crate::output::ColorMode::Color, &[]).unwrap_or_default();
        }).textures_delta.clear();
        assert!(n > 40, "{n} pages");
        assert!(bytes.starts_with(b"%PDF") && bytes.len() > 50_000, "{}", bytes.len());
    }
}
