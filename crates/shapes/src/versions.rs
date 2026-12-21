//! Versions of a drawing (1.18): earlier states kept in the drawing file, with checking and
//! release as CENELEC projects need them.
//!
//! - A version is a complete copy of the drawing (its document, pages, frames and document
//!   stencil). Parts that did not change between versions are kept once ([`History::blobs`], by
//!   content); pictures are kept once anyway (the media store is by content).
//! - Numbers: drafts count after the point (0.1, 0.2 …), a release takes the next whole number
//!   (1.0) and the drafts after it go on from there (1.1 …). Numbers once given are never given
//!   again, even when a version is deleted.
//! - Checking marks the newest version as checked; only a checked version that the drawing still
//!   matches can be released. Who did what comes from the operating system's user ([`User`]);
//!   when the checker is the author, or the releaser the checker, a note is kept (not a block yet).
//! - The file keeps `versions.json` (the list) and `versions/<key>.json` (the parts).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::doc::{Drawing, Meta, PageFile};
use crate::frames::{FrameTemplate, Revision};
use crate::stencil::Master;

/// Most versions kept in one drawing.
pub const MAX_VERSIONS: usize = 2000;
/// Longest comment kept.
pub const MAX_COMMENT: usize = 2000;

/// Who works on the drawing: the login of the operating system and the name to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct User {
    pub login: String,
    pub name: String,
}

/// Who did something, when, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stamp {
    /// Login of the operating system's user.
    pub login: String,
    /// The user's name as shown.
    pub name: String,
    /// Local date and time, "2026-12-21 14:05".
    pub at: String,
    pub comment: String,
}

impl Stamp {
    pub fn new(user: &User, at: &str, comment: &str) -> Stamp {
        let mut comment = comment.trim().to_string();
        truncate(&mut comment, MAX_COMMENT);
        Stamp { login: user.login.clone(), name: user.name.clone(), at: at.to_string(), comment }
    }

    /// The name, else the login.
    pub fn who(&self) -> &str {
        if self.name.trim().is_empty() { &self.login } else { &self.name }
    }
}

/// The parts of a version, by their keys in [`History::blobs`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parts {
    pub meta: String,
    pub pages: Vec<String>,
    pub frames: String,
    pub masters: String,
    /// The pictures the version shows (kept in the file with it).
    pub media: Vec<String>,
}

/// A note kept with a version.
pub const NOTE_CHECKED_BY_AUTHOR: &str = "checked_by_author";
pub const NOTE_RELEASED_BY_CHECKER: &str = "released_by_checker";

/// One version.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub created: Stamp,
    pub checked: Option<Stamp>,
    pub released: Option<Stamp>,
    /// [`NOTE_CHECKED_BY_AUTHOR`], [`NOTE_RELEASED_BY_CHECKER`].
    pub notes: Vec<String>,
    /// It has an entry in the revision list.
    pub in_revisions: bool,
    /// What the drawing looked like ([`content_key`]).
    pub key: String,
    pub parts: Parts,
}

impl Version {
    /// "0.3 Entwurf" / "0.3 draft", "1.2".
    pub fn label(&self, english: bool) -> String {
        label(self.major, self.minor, english)
    }
}

/// The number as shown: drafts before the first release carry "Entwurf" (German) or "draft".
pub fn label(major: u32, minor: u32, english: bool) -> String {
    if major == 0 { format!("{major}.{minor} {}", if english { "draft" } else { "Entwurf" }) } else { format!("{major}.{minor}") }
}

/// The versions of a drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    /// The highest number given so far.
    pub last: (u32, u32),
    /// Oldest first.
    pub versions: Vec<Version>,
    /// The parts by key; not in `versions.json` but in files of their own.
    #[serde(skip)]
    pub blobs: BTreeMap<String, String>,
}

/// Why something cannot be done (an interface text id each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// There is no version yet.
    NoVersion,
    /// Too many versions.
    Full,
    /// The newest version is checked already.
    AlreadyChecked,
    /// The newest version is a release.
    IsRelease,
    /// The newest version is not checked.
    NotChecked,
    /// The drawing changed since the newest version.
    Changed,
    /// A released version cannot be deleted.
    Released,
    /// No such version.
    Missing,
}

impl Refused {
    pub fn text_id(self) -> &'static str {
        match self {
            Refused::NoVersion => "ver.no_version",
            Refused::Full => "ver.full",
            Refused::AlreadyChecked => "ver.already_checked",
            Refused::IsRelease => "ver.is_release",
            Refused::NotChecked => "ver.not_checked",
            Refused::Changed => "ver.changed",
            Refused::Released => "ver.released_kept",
            Refused::Missing => "ver.missing",
        }
    }
}

impl History {
    pub fn is_empty(&self) -> bool {
        self.versions.is_empty()
    }

    pub fn newest(&self) -> Option<&Version> {
        self.versions.last()
    }

    /// The number the next draft gets.
    pub fn next_draft(&self) -> (u32, u32) {
        (self.last.0, self.last.1.saturating_add(1))
    }

    /// The number the next release gets.
    pub fn next_release(&self) -> (u32, u32) {
        (self.last.0.saturating_add(1), 0)
    }

    /// Whether the drawing `d` is still what the newest version holds.
    pub fn unchanged(&self, d: &Drawing) -> bool {
        self.newest().is_some_and(|v| v.key == content_key(d))
    }

    /// Keep the parts of `d` and say where they are.
    fn keep(&mut self, d: &Drawing) -> Parts {
        let mut meta = d.meta.clone();
        meta.view_only.clear();
        meta.template = false;
        let meta = self.put(&meta);
        let pages = d.pages.iter().map(|p| self.put(p)).collect();
        let frames = self.put(&d.frames);
        let masters = self.put(&d.masters);
        let media = crate::doc::media_ids(d).into_iter().collect();
        Parts { meta, pages, frames, masters, media }
    }

    fn put<T: Serialize>(&mut self, v: &T) -> String {
        let text = serde_json::to_string(v).unwrap_or_default();
        let key = key_of(text.as_bytes());
        self.blobs.entry(key.clone()).or_insert(text);
        key
    }

    /// Take the parts of version `i` again from `d` (after the drawing filled in its fields).
    pub fn retake(&mut self, i: usize, d: &Drawing) {
        if i >= self.versions.len() {
            return;
        }
        let parts = self.keep(d);
        let key = content_key(d);
        if let Some(v) = self.versions.get_mut(i) {
            v.parts = parts;
            v.key = key;
        }
        self.prune();
    }

    /// The drawing as version `i` holds it (without versions); `None` when a part is missing.
    pub fn drawing(&self, i: usize) -> Option<Drawing> {
        let v = self.versions.get(i)?;
        let get = |k: &str| self.blobs.get(k);
        let mut meta: Meta = serde_json::from_str(get(&v.parts.meta)?).ok()?;
        let mut pages = Vec::new();
        for k in &v.parts.pages {
            let mut p: PageFile = serde_json::from_str(get(k)?).ok()?;
            p.settings.sanitize();
            for s in &mut p.shapes {
                s.sanitize();
            }
            pages.push(p);
        }
        if pages.is_empty() {
            return None;
        }
        let frames: Vec<FrameTemplate> = serde_json::from_str(get(&v.parts.frames)?).ok()?;
        let masters: Vec<Master> = serde_json::from_str(get(&v.parts.masters)?).ok()?;
        meta.current = meta.current.min(pages.len() - 1);
        Some(Drawing { meta, pages, frames, masters, history: History::default() })
    }

    /// The pictures any version shows.
    pub fn media(&self) -> BTreeSet<String> {
        self.versions.iter().flat_map(|v| v.parts.media.iter().cloned()).collect()
    }

    /// The keys of the parts the versions use.
    pub fn used_blobs(&self) -> BTreeSet<String> {
        let mut s = BTreeSet::new();
        for v in &self.versions {
            s.insert(v.parts.meta.clone());
            s.insert(v.parts.frames.clone());
            s.insert(v.parts.masters.clone());
            s.extend(v.parts.pages.iter().cloned());
        }
        s
    }

    /// Forget parts no version uses.
    pub fn prune(&mut self) {
        let used = self.used_blobs();
        self.blobs.retain(|k, _| used.contains(k));
    }

    /// Add a version of `d` numbered `num`.
    fn push(&mut self, d: &Drawing, num: (u32, u32), created: Stamp, in_revisions: bool) -> usize {
        let parts = self.keep(d);
        let key = content_key(d);
        self.last = num;
        self.versions.push(Version { major: num.0, minor: num.1, created, in_revisions, key, parts, ..Version::default() });
        self.versions.len() - 1
    }

    /// Version anlegen: a new draft of `d`. The drawing's author is filled in when empty, its
    /// revision field shows the new number and, with `in_revisions`, the revision list gets an
    /// entry. Returns the index of the new version.
    pub fn create(&mut self, d: &mut Drawing, user: &User, at: &str, comment: &str, in_revisions: bool) -> Result<usize, Refused> {
        if self.versions.len() >= MAX_VERSIONS {
            return Err(Refused::Full);
        }
        let num = self.next_draft();
        let stamp = Stamp::new(user, at, comment);
        if d.meta.props.author.trim().is_empty() {
            d.meta.props.author = stamp.who().to_string();
        }
        mark_revision(d, num, &stamp, in_revisions);
        Ok(self.push(d, num, stamp, in_revisions))
    }

    /// Prüfen: the newest version counts as checked by `user`; the drawing's checker is filled in.
    pub fn check(&mut self, d: &mut Drawing, user: &User, at: &str, comment: &str) -> Result<(), Refused> {
        let v = self.versions.last_mut().ok_or(Refused::NoVersion)?;
        if v.released.is_some() {
            return Err(Refused::IsRelease);
        }
        if v.checked.is_some() {
            return Err(Refused::AlreadyChecked);
        }
        let stamp = Stamp::new(user, at, comment);
        if same_person(&stamp, &v.created) {
            v.notes.push(NOTE_CHECKED_BY_AUTHOR.into());
        }
        d.meta.props.checker = stamp.who().to_string();
        v.checked = Some(stamp);
        Ok(())
    }

    /// Freigeben: the newest version, checked and still what the drawing shows, is released as
    /// the next whole number. The drawing's releaser is filled in; with `in_revisions` the revision
    /// list gets an entry. Returns the index of the release.
    pub fn release(&mut self, d: &mut Drawing, user: &User, at: &str, comment: &str, in_revisions: bool) -> Result<usize, Refused> {
        let newest = self.newest().ok_or(Refused::NoVersion)?;
        if newest.released.is_some() {
            return Err(Refused::IsRelease);
        }
        let Some(checked) = newest.checked.clone() else { return Err(Refused::NotChecked) };
        if !self.unchanged(d) {
            return Err(Refused::Changed);
        }
        if self.versions.len() >= MAX_VERSIONS {
            return Err(Refused::Full);
        }
        let num = self.next_release();
        let stamp = Stamp::new(user, at, comment);
        let mut notes = Vec::new();
        if same_person(&stamp, &checked) {
            notes.push(NOTE_RELEASED_BY_CHECKER.to_string());
        }
        d.meta.props.approved = stamp.who().to_string();
        mark_revision(d, num, &stamp, in_revisions);
        let i = self.push(d, num, newest_created(self), in_revisions);
        if let Some(v) = self.versions.get_mut(i) {
            v.checked = Some(checked);
            v.released = Some(stamp);
            v.notes = notes;
        }
        Ok(i)
    }

    /// Wiederherstellen: version `i` becomes the newest version again (as SharePoint does). The
    /// drawing as it is now is kept first when it differs from the newest version. The revision
    /// list and its fields stay as they are now. Returns the drawing to show.
    pub fn restore(&mut self, now: &Drawing, i: usize, user: &User, at: &str, before: &str, after: &str) -> Result<Drawing, Refused> {
        let mut back = self.drawing(i).ok_or(Refused::Missing)?;
        if self.versions.len() + 2 > MAX_VERSIONS {
            return Err(Refused::Full);
        }
        let mut now = now.clone();
        if !self.unchanged(&now) {
            self.create(&mut now, user, at, before, false)?;
        }
        let p = &now.meta.props;
        back.meta.props.revisions = p.revisions.clone();
        back.meta.props.oldest_top = p.oldest_top;
        self.create(&mut back, user, at, after, false)?;
        Ok(back)
    }

    /// Löschen: a version that is not a release.
    pub fn delete(&mut self, i: usize) -> Result<(), Refused> {
        let v = self.versions.get(i).ok_or(Refused::Missing)?;
        if v.released.is_some() {
            return Err(Refused::Released);
        }
        self.versions.remove(i);
        self.prune();
        Ok(())
    }

    /// Ältere Entwürfe löschen: all drafts before version `i`; returns how many.
    pub fn delete_older(&mut self, i: usize) -> usize {
        let before = self.versions.len();
        let mut k = 0;
        self.versions.retain(|v| {
            let keep = k >= i || v.released.is_some();
            k += 1;
            keep
        });
        self.prune();
        before - self.versions.len()
    }

    /// Clamp what was read from a file.
    pub fn sanitize(&mut self) {
        self.versions.truncate(MAX_VERSIONS);
        for v in &mut self.versions {
            for s in [Some(&mut v.created), v.checked.as_mut(), v.released.as_mut()].into_iter().flatten() {
                truncate(&mut s.comment, MAX_COMMENT);
                truncate(&mut s.name, 200);
                truncate(&mut s.login, 200);
                truncate(&mut s.at, 40);
            }
            v.notes.truncate(10);
        }
        // Numbers never go back, even when the list says less.
        for v in &self.versions {
            if (v.major, v.minor) > self.last {
                self.last = (v.major, v.minor);
            }
        }
    }
}

fn newest_created(h: &History) -> Stamp {
    h.newest().map(|v| v.created.clone()).unwrap_or_default()
}

/// The same person: the same login (or, without logins, the same name).
fn same_person(a: &Stamp, b: &Stamp) -> bool {
    if !a.login.is_empty() || !b.login.is_empty() { a.login.eq_ignore_ascii_case(&b.login) } else { a.name.trim() == b.name.trim() }
}

/// The revision field shows `num`; with `entry` the revision list gets a line for it.
fn mark_revision(d: &mut Drawing, num: (u32, u32), stamp: &Stamp, entry: bool) {
    let p = &mut d.meta.props;
    let text = label(num.0, num.1, p.english);
    p.revision = text.clone();
    if entry && p.revisions.len() < 500 {
        let iso = stamp.at.split(' ').next().unwrap_or_default();
        let mut it = iso.split('-').map(|x| x.parse::<i64>().ok());
        let date = match (it.next().flatten(), it.next().flatten(), it.next().flatten()) {
            (Some(y), Some(m), Some(d)) => p.date_fmt.format((y, m.clamp(1, 12) as u32, d.clamp(1, 31) as u32)),
            _ => iso.to_string(),
        };
        p.revisions.push(Revision {
            version: text,
            description: stamp.comment.lines().next().unwrap_or_default().to_string(),
            date,
            name: stamp.who().to_string(),
        });
    }
}

/// What decides whether the drawing changed for checking and release: everything but the views,
/// the active page and the fields versions fill in themselves (author, checker, releaser,
/// revision, the revision list).
pub fn content_key(d: &Drawing) -> String {
    let mut meta = d.meta.clone();
    meta.current = 0;
    meta.program.clear();
    meta.template = false;
    meta.view_only.clear();
    meta.pages.clear();
    meta.format = 0;
    let p = &mut meta.props;
    p.author.clear();
    p.checker.clear();
    p.approved.clear();
    p.revision.clear();
    p.revisions.clear();
    p.oldest_top = false;
    // Field values (a title block showing the revision, the date …) follow the drawing; only
    // the fields themselves count.
    let mut pages: Vec<PageFile> = d.pages.iter().map(|p| PageFile { view: None, ..p.clone() }).collect();
    for p in &mut pages {
        for sh in &mut p.shapes {
            blank_fields(sh, 0);
        }
    }
    let text = serde_json::to_string(&(&meta, &pages, &d.frames, &d.masters)).unwrap_or_default();
    key_of(text.as_bytes())
}

/// Field values of `s` and its members as one placeholder each.
fn blank_fields(s: &mut crate::shapes::Shape, depth: usize) {
    if s.rich.has_fields() {
        let mut text = s.text.clone();
        s.rich.refresh_fields(&mut text, &|_| "\u{1}".to_string());
        s.text = text;
    }
    if depth < crate::shapes::MAX_DEPTH {
        for c in &mut s.children {
            blank_fields(c, depth + 1);
        }
    }
}

/// A 128-bit key of `b` (two FNV-1a hashes), as hex.
fn key_of(b: &[u8]) -> String {
    let fnv = |seed: u64, prime: u64| {
        let mut h = seed;
        for x in b {
            h ^= u64::from(*x);
            h = h.wrapping_mul(prime);
        }
        h ^ (b.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    };
    format!("{:016x}{:016x}", fnv(0xcbf2_9ce4_8422_2325, 0x0100_0000_01b3), fnv(0x6c62_272e_07bb_0142, 0x0000_0100_0000_01b3 ^ 0x2d))
}

fn truncate(s: &mut String, max: usize) {
    if s.len() > max {
        let mut k = max;
        while !s.is_char_boundary(k) {
            k -= 1;
        }
        s.truncate(k);
    }
}

/// Whether `key` may be a part's name in the file.
pub fn valid_key(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{Kind, Shape};

    fn user(l: &str) -> User {
        User { login: l.into(), name: format!("{l} Name") }
    }

    fn drawing() -> Drawing {
        let mut p = PageFile { name: "Seite-1".into(), ..PageFile::default() };
        p.shapes.push(Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 10.0)));
        Drawing { pages: vec![p, PageFile { name: "Seite-2".into(), ..PageFile::default() }], ..Drawing::default() }
    }

    #[test]
    fn numbers_and_labels() {
        assert_eq!(label(0, 3, false), "0.3 Entwurf");
        assert_eq!(label(0, 3, true), "0.3 draft");
        assert_eq!(label(2, 1, false), "2.1");
        let mut h = History::default();
        let mut d = drawing();
        let a = user("anna");
        assert_eq!(h.create(&mut d, &a, "2026-12-21 10:00", "erste", true), Ok(0));
        assert_eq!(d.meta.props.author, "anna Name");
        assert_eq!(d.meta.props.revision, "0.1 Entwurf");
        assert_eq!(d.meta.props.revisions.len(), 1);
        assert_eq!(d.meta.props.revisions[0].date, "2026-12-21");
        h.create(&mut d, &a, "2026-12-21 10:05", "zweite", false).ok();
        assert_eq!((h.versions[1].major, h.versions[1].minor), (0, 2));
        assert_eq!(d.meta.props.revisions.len(), 1, "no entry asked for");
        // Deleting the newest does not give its number again.
        assert_eq!(h.delete(1), Ok(()));
        h.create(&mut d, &a, "2026-12-21 10:06", "", false).ok();
        assert_eq!((h.versions[1].major, h.versions[1].minor), (0, 3));
    }

    #[test]
    fn check_and_release() {
        let mut h = History::default();
        let mut d = drawing();
        let (a, b, c) = (user("anna"), user("bert"), user("carl"));
        assert_eq!(h.check(&mut d, &b, "t", ""), Err(Refused::NoVersion));
        h.create(&mut d, &a, "t", "", false).ok();
        assert_eq!(h.release(&mut d, &c, "t", "", true), Err(Refused::NotChecked));
        assert_eq!(h.check(&mut d, &a, "t", "selbst"), Ok(()));
        assert_eq!(h.versions[0].notes, vec![NOTE_CHECKED_BY_AUTHOR.to_string()]);
        assert_eq!(d.meta.props.checker, "anna Name");
        assert_eq!(h.check(&mut d, &b, "t", ""), Err(Refused::AlreadyChecked));
        // Filling in the checker is no change; moving a shape is.
        d.pages[0].shapes[0].pin.0 += 5.0;
        assert_eq!(h.release(&mut d, &c, "t", "", true), Err(Refused::Changed));
        h.create(&mut d, &a, "t", "", false).ok();
        h.check(&mut d, &b, "t", "ok").ok();
        assert!(h.versions[1].notes.is_empty());
        // A different view is no change either.
        d.pages[0].view = Some(crate::page::View { center: (1.0, 2.0), zoom: 3.0, turn: 0 });
        let i = h.release(&mut d, &c, "2026-12-22 09:00", "Freigabe", true);
        assert_eq!(i, Ok(2));
        let r = &h.versions[2];
        assert_eq!((r.major, r.minor), (1, 0));
        assert_eq!(r.checked.as_ref().map(|s| s.login.as_str()), Some("bert"));
        assert_eq!(r.released.as_ref().map(|s| s.login.as_str()), Some("carl"));
        assert_eq!(d.meta.props.approved, "carl Name");
        assert_eq!(d.meta.props.revision, "1.0");
        assert_eq!(d.meta.props.revisions.last().map(|r| r.version.as_str()), Some("1.0"));
        assert_eq!(h.release(&mut d, &c, "t", "", true), Err(Refused::IsRelease));
        assert_eq!(h.check(&mut d, &b, "t", ""), Err(Refused::IsRelease));
        // Releases are kept, drafts after them count on.
        assert_eq!(h.delete(2), Err(Refused::Released));
        h.create(&mut d, &a, "t", "", false).ok();
        assert_eq!(h.versions[3].label(false), "1.1");
        h.check(&mut d, &b, "t", "").ok();
        h.release(&mut d, &b, "t", "", false).ok();
        assert_eq!(h.versions[4].label(false), "2.0");
        assert_eq!(h.versions[4].notes, vec![NOTE_RELEASED_BY_CHECKER.to_string()]);
        assert_eq!(h.delete_older(4), 3, "drafts 0.1, 0.2 and 1.1 go, 1.0 stays");
        assert_eq!(h.versions.iter().map(|v| v.label(false)).collect::<Vec<_>>(), vec!["1.0", "2.0"]);
    }

    #[test]
    fn parts_are_kept_once_and_come_back() {
        let mut h = History::default();
        let mut d = drawing();
        let a = user("anna");
        h.create(&mut d, &a, "t", "", false).ok();
        let n = h.blobs.len();
        d.pages[1].shapes.push(Shape::line(9, (0.0, 0.0), (5.0, 5.0)));
        h.create(&mut d, &a, "t", "", false).ok();
        // Only the changed page and the document (its revision field) are new.
        assert_eq!(h.blobs.len(), n + 2);
        let first = h.drawing(0).expect("version 0.1");
        assert!(first.pages[1].shapes.is_empty() && first.pages[0].shapes.len() == 1);
        // Restoring keeps the revision list of now and makes the old state the newest version.
        d.meta.props.revisions.push(Revision { version: "x".into(), ..Revision::default() });
        d.pages[0].shapes[0].pin.0 += 1.0;
        let back = h.restore(&d, 0, &a, "t", "vorher", "zurück").expect("restored");
        assert!(back.pages[1].shapes.is_empty());
        assert_eq!(back.meta.props.revisions.len(), 1);
        assert_eq!(h.versions.len(), 4, "the changed state was kept first");
        assert_eq!(h.versions[3].created.comment, "zurück");
        assert!(h.unchanged(&back));
        assert_eq!(h.versions[3].label(false), "0.4 Entwurf");
    }
}
