//! Keyboard shortcuts: the defaults (as in Visio, the old Visio for grouping, the drafting
//! switches as in CAD) and the user's own, one per command. Kept for the whole program, so menus
//! and buttons can show them.

use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

use egui::{Key, Modifiers};

use crate::Lang;
use crate::commands::{self, COMMANDS};

/// A key with its modifiers, written "Ctrl+Shift+B" (stored) or "Strg+Umschalt+B" (German).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl Combo {
    /// Read "Ctrl+Shift+B" (also the German names).
    pub fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo { ctrl: false, shift: false, alt: false, key: Key::A };
        let parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let (last, mods) = parts.split_last()?;
        for m in mods {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "strg" | "cmd" => c.ctrl = true,
                "shift" | "umschalt" => c.shift = true,
                "alt" => c.alt = true,
                _ => return None,
            }
        }
        c.key = Key::from_name(last)?;
        Some(c)
    }

    /// The stored form, "Ctrl+Shift+B".
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        s.push_str(self.key.name());
        s
    }

    /// The form shown to the user (punctuation as its sign).
    pub fn display(&self, lang: Lang) -> String {
        let mut t = self.text();
        if self.key.name().len() > 1 && self.key.symbol_or_name().chars().count() == 1 {
            t = format!("{}{}", &t[..t.len() - self.key.name().len()], self.key.symbol_or_name());
        }
        match lang {
            Lang::De => t.replace("Ctrl", "Strg").replace("Shift", "Umschalt").replace("Space", "Leertaste").replace("PageUp", "Bild↑").replace("PageDown", "Bild↓"),
            Lang::En => t,
        }
    }

    pub fn modifiers(&self) -> Modifiers {
        let mut m = Modifiers::NONE;
        if self.ctrl {
            m = m | Modifiers::COMMAND;
        }
        if self.shift {
            m = m | Modifiers::SHIFT;
        }
        if self.alt {
            m = m | Modifiers::ALT;
        }
        m
    }

    /// A key pressed with `m`.
    pub fn from_press(m: Modifiers, key: Key) -> Combo {
        Combo { ctrl: m.command || m.ctrl, shift: m.shift, alt: m.alt, key }
    }

    /// Whether it may be used for a command: a function key alone, else with Ctrl or Alt; not
    /// the fixed keys (Esc, Del, Enter, Tab, arrows, Backspace, copy/cut/paste).
    pub fn usable(&self) -> bool {
        let f_key = matches!(
            self.key,
            Key::F1 | Key::F2 | Key::F3 | Key::F4 | Key::F5 | Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 | Key::F11 | Key::F12
        );
        let fixed = matches!(
            self.key,
            Key::Escape | Key::Delete | Key::Enter | Key::Tab | Key::Backspace | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
        );
        let clip = self.ctrl && !self.shift && !self.alt && matches!(self.key, Key::C | Key::X | Key::V);
        let redo = self.ctrl && self.shift && !self.alt && self.key == Key::Z;
        !fixed && !clip && !redo && !is_modifier(self.key) && (f_key || self.ctrl || self.alt)
    }
}

/// Commands whose key is fixed (the system's copy, cut and paste).
pub const FIXED: &[&str] = &["edit.copy", "edit.cut", "edit.paste"];

/// The default key of command `id`.
pub fn default_key(id: &str) -> Option<&'static str> {
    Some(match id {
        "file.new" => "Ctrl+N",
        "file.open" => "Ctrl+O",
        "file.save" => "Ctrl+S",
        "file.save_as" => "Ctrl+Shift+S",
        "file.print" => "Ctrl+P",
        "edit.undo" => "Ctrl+Z",
        "edit.redo" => "Ctrl+Y",
        "edit.cut" => "Ctrl+X",
        "edit.copy" => "Ctrl+C",
        "edit.paste" => "Ctrl+V",
        "edit.duplicate" => "Ctrl+D",
        "edit.select_all" => "Ctrl+A",
        "edit.find" => "Ctrl+F",
        "edit.replace" => "Ctrl+Alt+F",
        "insert.hyperlink" => "Ctrl+K",
        "edit.text" => "F2",
        "tool.pointer" => "Ctrl+1",
        "tool.text" => "Ctrl+2",
        "tool.connector" => "Ctrl+3",
        "draw.pencil" => "Ctrl+4",
        "draw.freeform" => "Ctrl+5",
        "draw.line" => "Ctrl+6",
        "draw.arc" => "Ctrl+7",
        "draw.rectangle" => "Ctrl+8",
        "draw.ellipse" => "Ctrl+9",
        "tool.connection_point" => "Ctrl+Shift+1",
        "insert.crop" => "Ctrl+Shift+2",
        "tool.stamp" => "Ctrl+Shift+3",
        "tool.text_block" => "Ctrl+Shift+4",
        "tool.edit_points" => "Ctrl+Shift+5",
        "shape.rotate_left" => "Ctrl+L",
        "shape.rotate_right" => "Ctrl+R",
        "shape.flip_h" => "Ctrl+H",
        "shape.flip_v" => "Ctrl+J",
        "shape.group" => "Ctrl+G",
        "shape.ungroup" => "Ctrl+U",
        "shape.front" => "Ctrl+Shift+F",
        "shape.back" => "Ctrl+Shift+H",
        "font.bold" => "Ctrl+Shift+B",
        "font.italic" => "Ctrl+Shift+I",
        "font.underline" => "Ctrl+Shift+U",
        // On a US keyboard Shift+. is ">" and Shift+, is "<", as in Visio.
        "font.grow" => "Ctrl+Shift+Period",
        "font.shrink" => "Ctrl+Shift+Comma",
        "view.ribbon_collapse" => "Ctrl+F1",
        "cmdline.focus" => "Ctrl+Space",
        "help.commands" => "F1",
        "view.whole_page" => "Ctrl+Shift+W",
        "view.preview" => "Ctrl+F2",
        "page.prev" => "Ctrl+PageUp",
        "page.next" => "Ctrl+PageDown",
        "snap.enabled" => "F3",
        "view.grid" => "F7",
        "tools.spell" => "Shift+F7",
        "draw.ortho" => "F8",
        "snap.to_grid" => "F9",
        "draw.polar" => "F10",
        _ => return None,
    })
}

/// The user's own keys: command → key ("" for none).
fn own() -> &'static RwLock<BTreeMap<String, String>> {
    static OWN: OnceLock<RwLock<BTreeMap<String, String>>> = OnceLock::new();
    OWN.get_or_init(|| RwLock::new(BTreeMap::new()))
}

/// The user's own keys.
pub fn overrides() -> BTreeMap<String, String> {
    own().read().map(|m| m.clone()).unwrap_or_default()
}

/// Take over the user's own keys (only those that differ from the defaults are kept).
pub fn set_overrides(map: &BTreeMap<String, String>) {
    let clean: BTreeMap<String, String> = map.iter().filter(|(id, k)| default_key(id).unwrap_or("") != k.as_str()).map(|(a, b)| (a.clone(), b.clone())).collect();
    if let Ok(mut m) = own().write() {
        *m = clean;
    }
}

/// The key of `id` with the user's keys `map`.
pub fn key_in(map: &BTreeMap<String, String>, id: &str) -> Option<Combo> {
    match map.get(id) {
        Some(k) if k.is_empty() => None,
        Some(k) => Combo::parse(k),
        None => default_key(id).and_then(Combo::parse),
    }
}

/// The key of `id` now.
pub fn key_for(id: &str) -> Option<Combo> {
    match own().read() {
        Ok(m) => key_in(&m, id),
        Err(_) => default_key(id).and_then(Combo::parse),
    }
}

/// The key a press stands for: the letter as labelled; with Shift, digits and punctuation by
/// their place on the keyboard (Shift+1 gives "!" on the key, but the shortcut means 1).
pub fn pressed_key(key: Key, physical: Option<Key>, shift: bool) -> Key {
    let letter = key.name().len() == 1 && key.name().chars().all(|c| c.is_ascii_uppercase());
    if shift && !letter { physical.unwrap_or(key) } else { key }
}

/// Shift, Ctrl, Alt or the Windows/Super key on their own (Windows reports them as key presses).
pub fn is_modifier(k: egui::Key) -> bool {
    use egui::Key::{AltLeft, AltRight, ControlLeft, ControlRight, ShiftLeft, ShiftRight, SuperLeft, SuperRight};
    matches!(k, ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight)
}

/// Take a press of `c` out of this frame's input; whether there was one.
pub fn take(i: &mut egui::InputState, c: Combo) -> bool {
    let pos = i.events.iter().position(|e| match e {
        egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
            Combo::from_press(*modifiers, pressed_key(*key, *physical_key, modifiers.shift)) == c
        }
        _ => false,
    });
    match pos {
        Some(p) => {
            i.events.remove(p);
            true
        }
        None => false,
    }
}

/// The key text of `id` as shown in menus.
pub fn shown(lang: Lang, id: &str) -> Option<String> {
    key_for(id).map(|c| c.display(lang))
}

/// Whether the key of `id` can be changed: the command works and its key is not fixed.
pub fn assignable(id: &str) -> bool {
    commands::is_active(id) && !FIXED.contains(&id)
}

/// The command that has `c` with the keys `map`, apart from `except`.
pub fn holder(map: &BTreeMap<String, String>, c: Combo, except: &str) -> Option<&'static str> {
    COMMANDS.iter().map(|k| k.id).find(|id| *id != except && key_in(map, id) == Some(c))
}

/// Give `id` the key `c` in `map`; the command that had it before loses it.
pub fn assign(map: &mut BTreeMap<String, String>, id: &str, c: Option<Combo>) {
    if let Some(c) = c
        && let Some(other) = holder(map, c, id)
    {
        map.insert(other.to_string(), String::new());
    }
    map.insert(id.to_string(), c.map(|c| c.text()).unwrap_or_default());
}

/// All active bindings, those with more modifiers first (Ctrl+Shift+S before Ctrl+S).
pub fn bindings() -> Vec<(&'static str, Combo)> {
    let map = overrides();
    let mut v: Vec<(&'static str, Combo)> = COMMANDS.iter().filter(|c| !FIXED.contains(&c.id)).filter_map(|c| key_in(&map, c.id).map(|k| (c.id, k))).collect();
    v.sort_by_key(|(_, c)| std::cmp::Reverse(u8::from(c.ctrl) + u8::from(c.shift) + u8::from(c.alt)));
    v
}

/// The user's keys as one settings value: "id>key|id>key".
pub fn to_setting(map: &BTreeMap<String, String>) -> String {
    map.iter().map(|(a, b)| format!("{a}>{b}")).collect::<Vec<_>>().join("|")
}

/// Read the settings value back.
pub fn from_setting(v: &str) -> BTreeMap<String, String> {
    v.split('|')
        .filter_map(|p| {
            let (a, b) = p.split_once('>')?;
            let known = COMMANDS.iter().any(|c| c.id == a);
            (known && (b.is_empty() || Combo::parse(b).is_some())).then(|| (a.to_string(), b.to_string()))
        })
        .collect()
}

/// The group a command is listed under in the settings.
pub fn group(id: &str) -> &'static str {
    let p = id.split('.').next().unwrap_or("");
    match p {
        "file" => "k_file",
        "edit" => "k_edit",
        "tool" | "draw" | "insert" | "cline" => "k_tools",
        "shape" | "format" | "align" | "dist" => "k_shape",
        "font" | "para" => "k_text",
        "view" | "snap" | "glue" | "ext" | "window" | "dock" | "polar" | "page" => "k_view",
        _ => "k_other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combos_read_and_write() {
        let c = Combo::parse("Strg+Umschalt+B").unwrap_or(Combo { ctrl: false, shift: false, alt: false, key: Key::Q });
        assert_eq!(c.text(), "Ctrl+Shift+B");
        assert_eq!(c.display(Lang::De), "Strg+Umschalt+B");
        assert_eq!(Combo::parse("F3").map(|c| c.text()), Some("F3".into()));
        assert_eq!(Combo::parse("Ctrl+Shift+Plus").map(|c| c.key), Some(Key::Plus));
        assert_eq!(Combo::parse("Ctrl+Shift+Period").map(|c| c.display(Lang::De)), Some("Strg+Umschalt+.".into()));
        // Shift+1 is "!" on the key, the shortcut means 1; letters as labelled (German Z/Y).
        assert_eq!(pressed_key(Key::Exclamationmark, Some(Key::Num1), true), Key::Num1);
        assert_eq!(pressed_key(Key::Z, Some(Key::Y), false), Key::Z);
        assert_eq!(pressed_key(Key::Z, Some(Key::Y), true), Key::Z);
        assert!(Combo::parse("Ctrl+").is_none() && Combo::parse("Hyper+A").is_none());
        assert!(Combo::parse("Ctrl+U").is_some_and(|c| c.usable()));
        assert!(!Combo::parse("U").is_some_and(|c| c.usable()), "a letter alone is for typing");
        assert!(!Combo::parse("Ctrl+C").is_some_and(|c| c.usable()), "copy stays");
        assert!(Combo::parse("F11").is_some_and(|c| c.usable()));
    }

    #[test]
    fn defaults_are_unique_and_readable() {
        let mut seen: Vec<Combo> = Vec::new();
        for c in COMMANDS {
            if let Some(k) = default_key(c.id) {
                let combo = Combo::parse(k);
                assert!(combo.is_some(), "{k}");
                let combo = combo.unwrap_or(Combo { ctrl: false, shift: false, alt: false, key: Key::Q });
                assert!(!seen.contains(&combo), "{k} twice");
                seen.push(combo);
            }
        }
        assert_eq!(default_key("shape.ungroup"), Some("Ctrl+U"), "as in the old Visio");
        assert_eq!(default_key("font.bold"), Some("Ctrl+Shift+B"));
    }

    #[test]
    fn assigning_takes_the_key_from_the_other_command() {
        let mut m = BTreeMap::new();
        let b = Combo::parse("Ctrl+Shift+B");
        assert_eq!(b.and_then(|b| holder(&m, b, "")), Some("font.bold"));
        assign(&mut m, "shape.back", b);
        assert_eq!(key_in(&m, "shape.back"), b);
        assert_eq!(key_in(&m, "font.bold"), None, "bold lost its key");
        assign(&mut m, "font.bold", None);
        let back = from_setting(&to_setting(&m));
        assert_eq!(back, m);
        assert!(from_setting("nonsense>Ctrl+Q|file.new>Bad+Key").is_empty());
        // The order of the bindings: more modifiers first.
        let v = bindings();
        let save_as = v.iter().position(|(id, _)| *id == "file.save_as");
        let save = v.iter().position(|(id, _)| *id == "file.save");
        assert!(save_as < save);
    }
}
