//! The stencils that come with ShapePilot. ShapePilot has no shapes of its own: the stencils are
//! files, shipped next to the program (`stencils/de`, `stencils/en`; in the AppImage under
//! `usr/share/shapepilot/stencils`), and copied into the stencil folder:
//!
//! - the first time, all of the language of the interface;
//! - a shipped stencil that changed since it was copied replaces the copy, if the copy was not
//!   changed by the user; if it was, the user decides (keep, overwrite, put the new one beside it
//!   as "… (updated)");
//! - a copy the user deleted stays deleted (Wiederherstellen brings the shipped ones back).
//!
//! What was copied is noted in `.shapepilot-shipped` in the stencil folder.

use std::path::{Path, PathBuf};

use egui::RichText;

use crate::{ShapeApp, tr};

/// Names of the shipped stencils (in the order of the files up to 1.9.8), German and English.
pub(crate) const NAMES_DE: [&str; 6] = ["Standardformen", "Flussdiagramm", "Netzwerk", "SCADA und Leittechnik", "Kommunikation und Sicherheit", "Architektur"];
pub(crate) const NAMES_EN: [&str; 6] = ["Basic Shapes", "Flowchart", "Network", "SCADA and control", "Communication and security", "Architecture"];

/// Shipped stencils there are no more, by language. An update can leave the shipped file in the
/// program's folder, it is not copied again (1.22.22). The copy goes too; one the user changed is
/// put aside under another ending, so it is out of the list and not lost.
const RETIRED: [(&str, &str); 2] = [("de", "Architektur und Blöcke"), ("en", "Architecture and blocks")];

/// The ending put behind the name of a changed copy of a retired stencil.
const ASIDE: &str = "old";

/// The note of what was copied, in the stencil folder.
const NOTE: &str = ".shapepilot-shipped";

/// A shipped stencil that changed while the user changed the copy: what to do is asked.
#[derive(Clone, Debug)]
pub(crate) struct Conflict {
    pub key: String,
    pub source: PathBuf,
    pub target: PathBuf,
    pub hash: u64,
}

/// A hash of the bytes of a file (FNV-1a, enough to tell versions apart).
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// The folder with the shipped stencils of language `lang` ("de", "en"), if there is one.
pub(crate) fn source_dir(lang: &str) -> Option<PathBuf> {
    let mut tries: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("SHAPEPILOT_STENCILS") {
        tries.push(PathBuf::from(d));
    }
    if let Some(d) = std::env::var_os("APPDIR") {
        tries.push(PathBuf::from(d).join("usr/share/shapepilot/stencils"));
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        tries.push(exe.join("stencils"));
        tries.push(exe.join("../share/shapepilot/stencils"));
    }
    tries.into_iter().map(|d| d.join(lang)).find(|d| d.is_dir())
}

/// The note in folder `dir`: key ("de/Netzwerk") and hash of what was copied.
fn read_note(dir: &Path) -> Vec<(String, u64)> {
    std::fs::read_to_string(dir.join(NOTE))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(k, h)| Some((k.to_string(), u64::from_str_radix(h.trim(), 16).ok()?)))
        .take(1000)
        .collect()
}

fn write_note(dir: &Path, note: &[(String, u64)]) {
    let text: String = note.iter().map(|(k, h)| format!("{k}\t{h:016x}\n")).collect();
    let _ = std::fs::write(dir.join(NOTE), text);
}

fn set_note(note: &mut Vec<(String, u64)>, key: &str, h: u64) {
    note.retain(|n| n.0 != key);
    note.push((key.to_string(), h));
}

/// The files called `file` in `f` and its subfolders.
fn named(f: &crate::stencils::Folder, file: &str, out: &mut Vec<PathBuf>) {
    out.extend(f.files.iter().filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == file)).cloned());
    for s in &f.sub {
        named(s, file, out);
    }
}

/// Copy the shipped stencils of `lang` from `from` into `dir` as described above; `restore`
/// brings back the deleted ones too. The stencils whose copies the user changed come back to be
/// asked about.
pub(crate) fn deploy(from: &Path, dir: &Path, lang: &str, restore: bool) -> Vec<Conflict> {
    let mut asks = Vec::new();
    let mut files: Vec<PathBuf> = crate::stencils::stencil_files(from);
    files.retain(|f| !RETIRED.iter().any(|r| f.file_stem().is_some_and(|n| n.to_string_lossy() == r.1)));
    files.truncate(100);
    if files.is_empty() || std::fs::create_dir_all(dir).is_err() {
        return asks;
    }
    let mut note = read_note(dir);
    let before = note.len();
    for (l, name) in RETIRED {
        let file = format!("{name}.{}", crate::stencil::EXT);
        let key = format!("{l}/{file}");
        let Some(h) = note.iter().find(|n| n.0 == key).map(|n| n.1) else { continue };
        // The user may have moved it into a subfolder.
        let mut copies = Vec::new();
        named(&crate::stencils::stencil_tree(dir), &file, &mut copies);
        let put_away = |target: &PathBuf| match std::fs::read(target) {
            Ok(b) if hash(&b) == h => std::fs::remove_file(target).is_ok(),
            Ok(_) => {
                let free = (0..100).map(|k| target.with_file_name(if k == 0 { format!("{file}.{ASIDE}") } else { format!("{file}.{ASIDE}{k}") })).find(|p| !p.exists());
                free.is_some_and(|p| std::fs::rename(target, p).is_ok())
            }
            Err(_) => false,
        };
        // (All of them, also when one cannot be put away.)
        if copies.iter().map(put_away).fold(true, |a, b| a && b) {
            note.retain(|n| n.0 != key);
        }
    }
    if note.len() != before {
        write_note(dir, &note);
    }
    // A language set is copied by itself only once: the first time, or after Wiederherstellen.
    let first = !note.iter().any(|n| n.0.starts_with(&format!("{lang}/")));
    let any_before = !note.is_empty();
    if first && any_before && !restore {
        // Another language was copied before: this one only on request.
        return asks;
    }
    for src in files {
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
        let Ok(bytes) = std::fs::read(&src) else { continue };
        let h = hash(&bytes);
        let key = format!("{lang}/{name}");
        let target = dir.join(&name);
        let had = note.iter().find(|n| n.0 == key).map(|n| n.1);
        let now = std::fs::read(&target).ok().map(|b| hash(&b));
        match (had, now) {
            // Never copied: copy it.
            (None, None) => {
                if std::fs::write(&target, &bytes).is_ok() {
                    set_note(&mut note, &key, h);
                }
            }
            // Deleted by the user: stays deleted, unless restored.
            (Some(_), None) => {
                if restore && std::fs::write(&target, &bytes).is_ok() {
                    set_note(&mut note, &key, h);
                }
            }
            // There already: the same is fine; else the user's own file of that name.
            (None, Some(n)) => {
                if n == h {
                    set_note(&mut note, &key, h);
                } else {
                    asks.push(Conflict { key, source: src, target, hash: h });
                }
            }
            (Some(old), Some(n)) => {
                if h == old || n == h {
                    set_note(&mut note, &key, h);
                } else if n == old {
                    // Not changed by the user: the new version replaces it.
                    if std::fs::write(&target, &bytes).is_ok() {
                        set_note(&mut note, &key, h);
                    }
                } else {
                    asks.push(Conflict { key, source: src, target, hash: h });
                }
            }
        }
    }
    write_note(dir, &note);
    asks
}

/// What the user chose for a changed stencil.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Keep,
    Overwrite,
    Beside,
}

/// Carry out `choice` for conflict `c`; the name of the file written beside, if any.
pub(crate) fn resolve(c: &Conflict, choice: Choice) -> Option<PathBuf> {
    let dir = c.target.parent()?;
    let mut note = read_note(dir);
    let mut beside = None;
    match choice {
        Choice::Keep => {}
        Choice::Overwrite => {
            let _ = std::fs::copy(&c.source, &c.target);
        }
        Choice::Beside => {
            let stem = c.target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let ext = c.target.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let p = dir.join(format!("{stem} (updated).{ext}"));
            if std::fs::copy(&c.source, &p).is_ok() {
                beside = Some(p);
            }
        }
    }
    set_note(&mut note, &c.key, c.hash);
    write_note(dir, &note);
    beside
}

impl ShapeApp {
    /// The code of the interface language for the shipped stencils.
    pub(crate) fn stencil_lang(&self) -> &'static str {
        if self.lang == crate::Lang::En { "en" } else { "de" }
    }

    /// Copy the shipped stencils into the stencil folder (once at the start; `restore` from the
    /// menu); changed ones are asked about.
    pub(crate) fn deploy_shipped(&mut self, restore: bool) {
        let lang = self.stencil_lang();
        let (Some(from), Some(dir)) = (source_dir(lang), self.stencil_dir()) else { return };
        let asks = deploy(&from, &dir, lang, restore);
        self.stencils.shipped_ask.extend(asks);
    }

    /// The file of shipped stencil number `i` in the stencil folder (for settings from before
    /// 1.9.9, which named the built-in stencils by number).
    pub(crate) fn shipped_file(&self, i: usize) -> Option<PathBuf> {
        let names = if self.lang == crate::Lang::En { NAMES_EN } else { NAMES_DE };
        let name = names.get(i)?;
        self.stencil_dir().map(|d| d.join(format!("{name}.{}", crate::stencil::EXT)))
    }

    /// The question about a shipped stencil whose copy was changed.
    pub(crate) fn shipped_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.stencils.shipped_ask.first().cloned() else { return };
        let lang = self.lang;
        let name = c.target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut choice = None;
        egui::Window::new(tr(lang, "st.shipped_title")).id(egui::Id::new("sp_shipped_ask")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(tr(lang, "st.shipped_text").replace("{}", &name));
            ui.label(RichText::new(c.target.display().to_string()).small().weak());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "st.shipped_keep")).clicked() {
                    choice = Some(Choice::Keep);
                }
                if ui.button(tr(lang, "st.shipped_overwrite")).clicked() {
                    choice = Some(Choice::Overwrite);
                }
                if ui.button(tr(lang, "st.shipped_beside")).clicked() {
                    choice = Some(Choice::Beside);
                }
            });
        });
        let Some(choice) = choice else { return };
        self.stencils.shipped_ask.remove(0);
        let beside = resolve(&c, choice);
        // An open copy shows the new content.
        if choice == Choice::Overwrite {
            let src = crate::stencils::Source::File(c.target.clone());
            if let Some(i) = self.stencils.open.iter().position(|o| o.source == src)
                && let Ok(b) = std::fs::read(&c.target)
                && let Ok(st) = crate::stencil::read(&b)
            {
                self.stencils.open[i].stencil = st;
                self.stencils.open[i].dirty = false;
            }
        }
        if let Some(p) = beside {
            self.set_status(tr(lang, "st.shipped_saved").replace("{}", &p.display().to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stencil_that_is_no_longer_shipped_goes_even_if_the_program_folder_still_has_it() {
        let base = std::env::temp_dir().join(format!("sp-retired-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, dir) = (base.join("from"), base.join("to"));
        let (_, _) = (std::fs::create_dir_all(&from), std::fs::create_dir_all(&dir));
        let old = format!("Architektur und Blöcke.{}", crate::stencil::EXT);
        let new = format!("Architektur.{}", crate::stencil::EXT);
        // Installed over an older version: the old file is still there.
        let _ = std::fs::write(from.join(&old), b"old");
        let _ = std::fs::write(from.join(&new), b"new");
        let copy = |text: &[u8]| {
            let _ = std::fs::write(dir.join(&old), text);
            let mut n = read_note(&dir);
            set_note(&mut n, &format!("de/{old}"), hash(b"old"));
            write_note(&dir, &n);
        };
        copy(b"old");
        for restore in [false, false, true] {
            deploy(&from, &dir, "de", restore);
            assert!(!dir.join(&old).exists() && dir.join(&new).exists());
        }
        // Changed by the user: put aside, with the interface in the other language too.
        copy(b"mine");
        deploy(&from, &dir, "en", false);
        assert!(!dir.join(&old).exists());
        assert_eq!(std::fs::read(dir.join(format!("{old}.old"))).ok().as_deref(), Some(&b"mine"[..]));
        assert_eq!(crate::stencils::stencil_files(&dir).len(), 1);
        // Sorted into a subfolder.
        copy(b"old");
        let _ = std::fs::create_dir_all(dir.join("Alt"));
        let _ = std::fs::rename(dir.join(&old), dir.join("Alt").join(&old));
        deploy(&from, &dir, "de", false);
        assert!(!dir.join("Alt").join(&old).exists() && !dir.join(&old).exists());
        // A stencil of the user that happens to have the name stays.
        let _ = std::fs::write(dir.join(&old), b"own");
        deploy(&from, &dir, "de", false);
        assert!(dir.join(&old).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn shipped_stencils_are_copied_kept_and_asked_about() {
        let base = std::env::temp_dir().join(format!("sp-shipped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, dir) = (base.join("from"), base.join("dir"));
        let _ = std::fs::create_dir_all(&from);
        let w = |p: &Path, t: &str| {
            let _ = std::fs::write(p, t);
        };
        w(&from.join("A.spss"), "a1");
        w(&from.join("B.spss"), "b1");
        // First time: both copied.
        assert!(deploy(&from, &dir, "de", false).is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("A.spss")).ok().as_deref(), Some("a1"));
        // Deleted stays deleted; a new version of an unchanged copy replaces it.
        let _ = std::fs::remove_file(dir.join("B.spss"));
        w(&from.join("A.spss"), "a2");
        assert!(deploy(&from, &dir, "de", false).is_empty());
        assert!(!dir.join("B.spss").exists());
        assert_eq!(std::fs::read_to_string(dir.join("A.spss")).ok().as_deref(), Some("a2"));
        // Changed by the user, then a new version: asked; beside as "(updated)".
        w(&dir.join("A.spss"), "mine");
        w(&from.join("A.spss"), "a3");
        let asks = deploy(&from, &dir, "de", false);
        assert_eq!(asks.len(), 1);
        let p = asks.first().and_then(|c| resolve(c, Choice::Beside));
        assert_eq!(p, Some(dir.join("A (updated).spss")));
        assert_eq!(std::fs::read_to_string(dir.join("A.spss")).ok().as_deref(), Some("mine"));
        assert!(deploy(&from, &dir, "de", false).is_empty(), "not asked again");
        // Restore brings the deleted one back; the other language only on request.
        assert!(deploy(&from, &dir, "de", true).is_empty());
        assert!(dir.join("B.spss").exists());
        let _ = std::fs::remove_file(dir.join("B.spss"));
        assert!(deploy(&from, &dir, "en", false).is_empty());
        assert!(!dir.join("B.spss").exists(), "English set not copied by itself after the German one");
        let _ = std::fs::remove_dir_all(&base);
    }
}
