//! Versions of a drawing (1.18): earlier states kept in the drawing file, with checking and
//! release as CENELEC projects need them.
//!
//! - A version is a complete copy of the drawing (its document, pages, frames and document
//!   stencil). Parts that did not change between versions are kept once ([`History::blobs`], by
//!   content); pictures are kept once anyway (the media store is by content).
//! - Numbers: drafts count after the point (0.1, 0.2 …), a release takes the next whole number
//!   (1.0) and the drafts after it go on from there (1.1 …). Only the newest version can be
//!   deleted, and only while nobody checked, released or signed it; its number is free again then.
//! - The revision list of the title block is a selection of the versions ([`History::rows`], 1.22.12):
//!   each has a text that can be changed and a tick. Lines written by hand in older drawings stay as
//!   earlier revisions ([`crate::frames::DocProps::earlier`]).
//! - Checking marks the newest version as checked; only a checked version that the drawing still
//!   matches can be released. Who did what comes from the operating system's user ([`User`]);
//!   when the checker is the author, or the releaser the checker, a note is kept (not a block yet).
//! - The file keeps `versions.json` (the list) and `versions/<key>.json` (the parts).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::doc::{Drawing, Meta, PageFile};
use crate::frames::{DocProps, FrameTemplate, Revision};
use crate::secure::Signer;
use crate::stencil::Master;

/// What a signature covers: the role, the content and everything the stamp says.
fn message(role: &str, digest: &str, s: &Stamp) -> Vec<u8> {
    format!("ShapePilot signature 1\n{role}\n{digest}\n{}\n{}\n{}\n{}", s.name, s.login, s.at, s.comment).into_bytes()
}

/// The roles of a stamp, as signed.
pub const ROLE_CREATED: &str = "created";
pub const ROLE_CHECKED: &str = "checked";
pub const ROLE_RELEASED: &str = "released";
/// 1.19.3: a version sent back by the checker (not checked yet) or by the releaser (checked).
pub const ROLE_REJECTED: &str = "rejected";

/// The state of the signatures of a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigState {
    /// Nothing signed.
    None,
    /// All signatures fit.
    Valid,
    /// A signature or the content does not fit any more.
    Invalid,
}

/// Something done to the drawing's rules (the role check switched off or on).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub at: String,
    pub login: String,
    pub name: String,
    /// "roles_off", "roles_on".
    pub what: String,
}

/// Most versions kept in one drawing.
pub const MAX_VERSIONS: usize = 2000;
/// Longest comment kept.
pub const MAX_COMMENT: usize = 2000;
/// Longest name of a user.
pub const MAX_NAME: usize = 100;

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
    /// The signer's public key (hex) and the signature (hex); empty when not signed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sig: String,
    /// 1.19.1, signed with a company ID card: the algorithm and the certificate (DER, hex); then
    /// `key` is the SHA-256 of the certificate.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alg: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cert: String,
}

impl Stamp {
    /// A stamp by `user`; with a key the name is the key's.
    pub fn new(user: &User, at: &str, comment: &str, signer: Option<&Signer>) -> Stamp {
        let mut comment = comment.trim().to_string();
        truncate(&mut comment, MAX_COMMENT);
        let name = signer.map_or_else(|| user.name.clone(), |s| s.name.clone());
        Stamp { login: user.login.clone(), name, at: at.to_string(), comment, ..Stamp::default() }
    }

    /// Sign as `role` what `digest` stands for.
    fn sign(&mut self, role: &str, digest: &str, signer: Option<&Signer>) -> Result<(), Refused> {
        if let Some(s) = signer {
            self.key = s.public.clone();
            self.alg = s.alg.clone();
            self.cert = if s.cert.is_empty() { String::new() } else { crate::secure::hex(&s.cert) };
            self.sig = s.sign(&message(role, digest, self)).ok_or(Refused::SignFailed)?;
        }
        Ok(())
    }

    /// Whether the stamp is signed and the signature fits `digest`.
    pub fn valid(&self, role: &str, digest: &str) -> bool {
        if self.sig.is_empty() {
            return false;
        }
        let msg = message(role, digest, self);
        if self.cert.is_empty() {
            return crate::secure::verify(&self.key, &msg, &self.sig);
        }
        let (Some(cert), Some(sig)) = (crate::secure::unhex(&self.cert), crate::secure::unhex(&self.sig)) else { return false };
        crate::secure::sha256_hex(&cert) == self.key && crate::certs::verify(&cert, &self.alg, &msg, &sig)
    }

    /// Signed with a company ID card.
    pub fn by_card(&self) -> bool {
        !self.cert.is_empty()
    }

    /// The certificate of a card signature, as read from it.
    pub fn cert_info(&self) -> Option<crate::certs::CertInfo> {
        crate::certs::cert_info(&crate::secure::unhex(&self.cert)?)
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
/// 1.19.3: rejected by its author (before the check) or by its checker (role check off).
pub const NOTE_REJECTED_BY_AUTHOR: &str = "rejected_by_author";
pub const NOTE_REJECTED_BY_CHECKER: &str = "rejected_by_checker";

/// One version.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub created: Stamp,
    pub checked: Option<Stamp>,
    pub released: Option<Stamp>,
    /// 1.19.3: sent back with a reason – by the checker when `checked` is empty, else by the
    /// releaser. Final for this version: it can no longer be checked or released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected: Option<Stamp>,
    /// [`NOTE_CHECKED_BY_AUTHOR`], [`NOTE_RELEASED_BY_CHECKER`].
    pub notes: Vec<String>,
    /// The title block shows it (its tick).
    pub in_revisions: bool,
    /// The text in the revision table when it is not the comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// What the drawing looked like ([`content_key`]).
    pub key: String,
    /// The same as SHA-256 ([`content_digest`]): what signatures cover.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub digest: String,
    pub parts: Parts,
}

impl Version {
    /// The stamp whose date, name and comment the revision table shows: of the release, else of
    /// who created it.
    fn main_stamp(&self) -> &Stamp {
        self.released.as_ref().unwrap_or(&self.created)
    }

    /// The text in the revision table: what was written for it, else the comment's first line.
    pub fn revision_text(&self) -> &str {
        self.text.as_deref().unwrap_or_else(|| self.main_stamp().comment.lines().next().unwrap_or_default())
    }

    /// The text of a signed release does not change any more.
    pub fn text_locked(&self) -> bool {
        self.released.as_ref().is_some_and(|s| !s.sig.is_empty())
    }

    /// Whether any of its stamps is signed.
    pub fn signed(&self) -> bool {
        [Some(&self.created), self.checked.as_ref(), self.released.as_ref(), self.rejected.as_ref()].into_iter().flatten().any(|s| !s.sig.is_empty())
    }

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
    /// The role check is off: the checker may be the author, the releaser the checker (a note is
    /// kept instead).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub roles_free: bool,
    /// Switching the role check, with who and when.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
    /// The parts by key; not in `versions.json` but in files of their own.
    #[serde(skip)]
    pub blobs: BTreeMap<String, String>,
}

/// Longest text of a line of the revision table.
pub const MAX_TEXT: usize = 200;

/// A line that the revision table can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Written by hand before 1.22.12, by its place in [`crate::frames::DocProps::earlier`].
    Earlier(usize),
    /// A version, by its place in [`History::versions`].
    Version(usize),
}

/// A line with what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct RowInfo {
    pub row: Row,
    pub shown: bool,
    /// Its text cannot be changed.
    pub locked: bool,
    pub revision: Revision,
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
    /// The checker is the author, or the releaser the checker (role check on).
    SamePerson,
    /// Checking and releasing need a personal key.
    NeedsKey,
    /// A released version cannot be deleted.
    Released,
    /// Only the newest version can be deleted.
    NotNewest,
    /// It was checked, sent back or signed: it cannot be deleted.
    InUse,
    /// No such version.
    Missing,
    /// The key or card did not sign (cancelled, card missing, wrong PIN).
    SignFailed,
    /// The newest version was rejected; a new version is needed.
    Rejected,
    /// Rejecting needs a reason in the comment.
    NeedsComment,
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
            Refused::SamePerson => "ver.same_person",
            Refused::NeedsKey => "ver.needs_key",
            Refused::Released => "ver.released_kept",
            Refused::NotNewest => "ver.not_newest",
            Refused::InUse => "ver.in_use",
            Refused::Missing => "ver.missing",
            Refused::SignFailed => "ver.sign_failed",
            Refused::Rejected => "ver.is_rejected",
            Refused::NeedsComment => "ver.needs_comment",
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
        // What tables hold and what was written there goes on; it is not part of a version.
        meta.seen.clear();
        meta.table_log.clear();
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
        let digest = content_digest(d);
        self.last = num;
        self.versions.push(Version { major: num.0, minor: num.1, created, in_revisions, key, digest, parts, ..Version::default() });
        self.versions.len() - 1
    }

    /// Version anlegen: a new draft of `d`. The drawing's author is filled in when empty
    /// or when somebody else made the version before, checker and releaser are emptied, its
    /// revision field shows the new number and, with `in_revisions`, the revision list gets an
    /// entry. Returns the index of the new version.
    pub fn create(
        &mut self,
        d: &mut Drawing,
        user: &User,
        at: &str,
        comment: &str,
        in_revisions: bool,
        signer: Option<&Signer>,
    ) -> Result<usize, Refused> {
        if self.versions.len() >= MAX_VERSIONS {
            return Err(Refused::Full);
        }
        let num = self.next_draft();
        let mut stamp = Stamp::new(user, at, comment, signer);
        stamp.sign(ROLE_CREATED, &content_digest(d), signer)?;
        // The title block tells who made this version: the name typed in stays while it is the
        // same person. Nobody has checked or approved it yet (1.22.13).
        let other = self.newest().is_some_and(|v| !same_person(&stamp, &v.created, signer));
        let p = &mut d.meta.props;
        if p.author.trim().is_empty() || (other && !stamp.who().trim().is_empty()) {
            p.author = stamp.who().to_string();
        }
        for v in [&mut p.checker, &mut p.checker_date, &mut p.approved, &mut p.approved_date] {
            v.clear();
        }
        d.meta.props.author_date = stamp_date(&d.meta.props, &stamp);
        mark_revision(d, num);
        let i = self.push(d, num, stamp, in_revisions);
        self.fill_revisions(&mut d.meta.props);
        self.retake(i, d);
        Ok(i)
    }

    /// Prüfen: the newest version counts as checked by `user`; the drawing's checker is filled in.
    pub fn check(&mut self, d: &mut Drawing, user: &User, at: &str, comment: &str, signer: Option<&Signer>) -> Result<(), Refused> {
        let free = self.roles_free;
        let v = self.versions.last_mut().ok_or(Refused::NoVersion)?;
        if v.released.is_some() {
            return Err(Refused::IsRelease);
        }
        if v.rejected.is_some() {
            return Err(Refused::Rejected);
        }
        if v.checked.is_some() {
            return Err(Refused::AlreadyChecked);
        }
        let mut stamp = Stamp::new(user, at, comment, signer);
        let by_author = same_person(&stamp, &v.created, signer);
        if by_author && !free {
            return Err(Refused::SamePerson);
        }
        let digest = if v.digest.is_empty() { content_digest(d) } else { v.digest.clone() };
        stamp.sign(ROLE_CHECKED, &digest, signer)?;
        if by_author {
            v.notes.push(NOTE_CHECKED_BY_AUTHOR.into());
        }
        d.meta.props.checker = stamp.who().to_string();
        d.meta.props.checker_date = stamp_date(&d.meta.props, &stamp);
        v.checked = Some(stamp);
        Ok(())
    }

    /// Freigeben: the newest version, checked and still what the drawing shows, is released as
    /// the next whole number. The drawing's releaser is filled in; with `in_revisions` the revision
    /// list gets an entry. Returns the index of the release.
    /// Send the newest version back with a reason (1.19.3): the checker before it is checked, the
    /// releaser after. Signed like a check; the version then can no longer be checked or
    /// released, a new version is needed. Nothing goes into the title block.
    pub fn reject(&mut self, d: &Drawing, user: &User, at: &str, comment: &str, signer: Option<&Signer>) -> Result<(), Refused> {
        let free = self.roles_free;
        let v = self.versions.last_mut().ok_or(Refused::NoVersion)?;
        if v.released.is_some() {
            return Err(Refused::IsRelease);
        }
        if v.rejected.is_some() {
            return Err(Refused::Rejected);
        }
        if comment.trim().is_empty() {
            return Err(Refused::NeedsComment);
        }
        let mut stamp = Stamp::new(user, at, comment, signer);
        let (other, note) = match &v.checked {
            Some(c) => (c, NOTE_REJECTED_BY_CHECKER),
            None => (&v.created, NOTE_REJECTED_BY_AUTHOR),
        };
        let same = same_person(&stamp, other, signer);
        if same && !free {
            return Err(Refused::SamePerson);
        }
        let digest = if v.digest.is_empty() { content_digest(d) } else { v.digest.clone() };
        stamp.sign(ROLE_REJECTED, &digest, signer)?;
        if same {
            v.notes.push(note.into());
        }
        v.rejected = Some(stamp);
        Ok(())
    }

    pub fn release(
        &mut self,
        d: &mut Drawing,
        user: &User,
        at: &str,
        comment: &str,
        in_revisions: bool,
        signer: Option<&Signer>,
    ) -> Result<usize, Refused> {
        let newest = self.newest().ok_or(Refused::NoVersion)?;
        if newest.released.is_some() {
            return Err(Refused::IsRelease);
        }
        if newest.rejected.is_some() {
            return Err(Refused::Rejected);
        }
        let Some(checked) = newest.checked.clone() else { return Err(Refused::NotChecked) };
        if !self.unchanged(d) {
            return Err(Refused::Changed);
        }
        if self.versions.len() >= MAX_VERSIONS {
            return Err(Refused::Full);
        }
        let num = self.next_release();
        let mut stamp = Stamp::new(user, at, comment, signer);
        let mut notes = Vec::new();
        if same_person(&stamp, &checked, signer) {
            if !self.roles_free {
                return Err(Refused::SamePerson);
            }
            notes.push(NOTE_RELEASED_BY_CHECKER.to_string());
        }
        stamp.sign(ROLE_RELEASED, &content_digest(d), signer)?;
        d.meta.props.approved = stamp.who().to_string();
        d.meta.props.approved_date = stamp_date(&d.meta.props, &stamp);
        mark_revision(d, num);
        // Without a comment of its own the release goes on with the text of its draft.
        let text = if stamp.comment.trim().is_empty() { self.newest().map(|v| v.revision_text().to_string()).filter(|t| !t.is_empty()) } else { None };
        let i = self.push(d, num, newest_created(self), in_revisions);
        if let Some(v) = self.versions.get_mut(i) {
            v.checked = Some(checked);
            v.released = Some(stamp);
            v.notes = notes;
            v.text = text;
        }
        self.fill_revisions(&mut d.meta.props);
        self.retake(i, d);
        Ok(i)
    }

    /// Wiederherstellen: version `i` becomes the newest version again (as SharePoint does). The
    /// drawing as it is now is kept first when it differs from the newest version. The revision
    /// list and its fields stay as they are now. Returns the drawing to show.
    pub fn restore(
        &mut self,
        now: &Drawing,
        i: usize,
        user: &User,
        at: &str,
        before: &str,
        after: &str,
        signer: Option<&Signer>,
    ) -> Result<Drawing, Refused> {
        let mut back = self.drawing(i).ok_or(Refused::Missing)?;
        if self.versions.len() + 2 > MAX_VERSIONS {
            return Err(Refused::Full);
        }
        let mut now = now.clone();
        if !self.unchanged(&now) {
            self.create(&mut now, user, at, before, false, signer)?;
        }
        let p = &now.meta.props;
        back.meta.props.revisions = p.revisions.clone();
        back.meta.props.earlier = p.earlier.clone();
        back.meta.props.oldest_top = p.oldest_top;
        back.meta.seen.clone_from(&now.meta.seen);
        back.meta.table_log.clone_from(&now.meta.table_log);
        self.create(&mut back, user, at, after, true, signer)?;
        Ok(back)
    }

    /// Whether version `i` can be deleted: only the newest one, while nobody checked, released,
    /// sent back or signed it.
    pub fn deletable(&self, i: usize) -> Result<(), Refused> {
        let v = self.versions.get(i).ok_or(Refused::Missing)?;
        if v.released.is_some() {
            return Err(Refused::Released);
        }
        if v.checked.is_some() || v.rejected.is_some() || v.signed() {
            return Err(Refused::InUse);
        }
        if i + 1 != self.versions.len() {
            return Err(Refused::NotNewest);
        }
        Ok(())
    }

    /// Löschen: the newest version ([`Self::deletable`]); its number is free again. The drawing's
    /// revision fields `p` go back to the version before.
    pub fn delete(&mut self, i: usize, p: &mut DocProps) -> Result<(), Refused> {
        self.deletable(i)?;
        let gone = self.versions.remove(i);
        self.prune();
        // Its place in the title block goes back to the newest version without one.
        if gone.in_revisions
            && let Some(v) = self.versions.iter_mut().rev().find(|v| !v.in_revisions)
        {
            v.in_revisions = true;
        }
        self.last = self.newest().map_or((0, 0), |v| (v.major, v.minor));
        match self.versions.last() {
            Some(v) => {
                p.revision = label(v.major, v.minor, p.english);
                p.author_date = stamp_date(p, &v.created);
                if !same_person(&gone.created, &v.created, None) || p.author == gone.created.who() {
                    p.author = v.created.who().to_string();
                }
                // Who checked and approved the version that is the newest again.
                let of = |s: &Option<Stamp>| s.as_ref().map(|s| (s.who().to_string(), stamp_date(p, s))).unwrap_or_default();
                let (checked, released) = (of(&v.checked), of(&v.released));
                (p.checker, p.checker_date) = checked;
                (p.approved, p.approved_date) = released;
            }
            None => {
                p.revision.clear();
                p.author_date.clear();
            }
        }
        self.fill_revisions(p);
        Ok(())
    }

    /// The name of who created version `i`, as long as nobody signed, checked or released it and it
    /// is the newest ([`Self::deletable`], 1.22.15). The login stays. The drawing's author in `p`
    /// goes along when it is the name so far.
    pub fn set_name(&mut self, i: usize, p: &mut DocProps, name: &str) -> Result<(), Refused> {
        self.deletable(i)?;
        let name: String = name.replace(['\n', '\r'], " ").chars().take(MAX_NAME).collect();
        let v = self.versions.get_mut(i).ok_or(Refused::Missing)?;
        let old = v.created.who().to_string();
        v.created.name = name;
        let new = v.created.who().to_string();
        if p.author == old {
            p.author = new.clone();
        }
        self.fill_revisions(p);
        // The state kept with the version names the same person.
        let kept = self.versions.get(i).and_then(|v| self.blobs.get(&v.parts.meta)).and_then(|t| serde_json::from_str::<Meta>(t).ok());
        if let Some(mut meta) = kept {
            if meta.props.author == old {
                meta.props.author = new;
            }
            self.fill_revisions(&mut meta.props);
            let key = self.put(&meta);
            if let Some(v) = self.versions.get_mut(i) {
                v.parts.meta = key;
            }
            self.prune();
        }
        Ok(())
    }

    /// All lines the revision table can show, oldest first: those written by hand, then the
    /// versions.
    pub fn rows(&self, p: &DocProps) -> Vec<RowInfo> {
        let by_hand = p.earlier.iter().enumerate().map(|(i, e)| RowInfo { row: Row::Earlier(i), shown: e.shown, locked: false, revision: e.revision.clone() });
        let versions = self.versions.iter().enumerate().map(|(i, v)| {
            let s = v.main_stamp();
            RowInfo {
                row: Row::Version(i),
                shown: v.in_revisions,
                locked: v.text_locked(),
                revision: Revision { version: v.label(p.english), description: v.revision_text().to_string(), date: stamp_date(p, s), name: s.who().to_string() },
            }
        });
        by_hand.chain(versions).collect()
    }

    /// The drawing's revision list is what is ticked. Whether it changed.
    pub fn fill_revisions(&self, p: &mut DocProps) -> bool {
        let list: Vec<Revision> = self.rows(p).into_iter().filter(|r| r.shown).map(|r| r.revision).collect();
        let changed = p.revisions != list;
        p.revisions = list;
        changed
    }

    /// The line behind entry `k` of the revision list.
    pub fn row_of_entry(&self, p: &DocProps, k: usize) -> Option<RowInfo> {
        self.rows(p).into_iter().filter(|r| r.shown).nth(k)
    }

    /// Tick a line or take its tick away.
    pub fn show_row(&mut self, p: &mut DocProps, row: Row, shown: bool) {
        match row {
            Row::Earlier(i) => {
                if let Some(e) = p.earlier.get_mut(i) {
                    e.shown = shown;
                }
            }
            Row::Version(i) => {
                if let Some(v) = self.versions.get_mut(i) {
                    v.in_revisions = shown;
                }
            }
        }
        self.fill_revisions(p);
    }

    /// Change the text of a line; `false` when it is locked.
    pub fn set_row_text(&mut self, p: &mut DocProps, row: Row, text: &str) -> bool {
        let text: String = text.replace(['\n', '\r'], " ").chars().take(MAX_TEXT).collect();
        match row {
            Row::Earlier(i) => {
                let Some(e) = p.earlier.get_mut(i) else { return false };
                e.revision.description = text;
            }
            Row::Version(i) => {
                let Some(v) = self.versions.get_mut(i).filter(|v| !v.text_locked()) else { return false };
                v.text = Some(text);
            }
        }
        self.fill_revisions(p);
        true
    }

    /// After a new version: with more ticks than the `places` of the title block, the oldest go,
    /// but the very first line and the newest stay.
    pub fn move_ticks(&mut self, p: &mut DocProps, places: usize) {
        if places == 0 {
            return;
        }
        loop {
            let shown: Vec<Row> = self.rows(p).iter().filter(|r| r.shown).map(|r| r.row).collect();
            if shown.len() <= places {
                break;
            }
            // With one place only the newest stays.
            let Some(go) = shown.get(usize::from(places > 1)).copied() else { break };
            self.show_row(p, go, false);
        }
        self.fill_revisions(p);
    }

    /// Bring a drawing from before 1.22.12 to one list: entries of its revision list that belong
    /// to a version become its tick and text, all others are earlier revisions. Doing it again
    /// changes nothing.
    pub fn merge_revisions(&mut self, p: &mut DocProps) {
        let list = std::mem::take(&mut p.revisions);
        let mut claimed = vec![false; self.versions.len()];
        let mut by_hand = Vec::new();
        for r in list {
            if p.earlier.iter().any(|e| e.shown && e.revision == r) {
                continue;
            }
            let name = r.version.trim().to_lowercase();
            let is = |v: &Version| [false, true].iter().any(|en| v.label(*en).to_lowercase() == name);
            match self.versions.iter_mut().zip(claimed.iter_mut()).find(|(v, c)| !**c && is(v)) {
                Some((v, c)) => {
                    *c = true;
                    if v.revision_text() != r.description {
                        v.text = Some(r.description);
                    }
                }
                None if r != Revision::default() => by_hand.push(crate::frames::Earlier { revision: r, shown: true }),
                None => {}
            }
        }
        p.earlier.extend(by_hand);
        for (v, c) in self.versions.iter_mut().zip(claimed) {
            v.in_revisions = c;
        }
        self.fill_revisions(p);
    }

    /// Switch the role check (`free`: off), keeping who did it and when.
    pub fn set_roles_free(&mut self, free: bool, user: &User, at: &str, signer: Option<&Signer>) {
        if self.roles_free == free {
            return;
        }
        self.roles_free = free;
        let name = signer.map_or_else(|| user.name.clone(), |s| s.name.clone());
        if self.events.len() < 1000 {
            self.events.push(Event { at: at.into(), login: user.login.clone(), name, what: if free { "roles_off" } else { "roles_on" }.into() });
        }
    }

    /// Check the signatures of version `i` against what it holds.
    pub fn verify(&self, i: usize) -> SigState {
        let Some(v) = self.versions.get(i) else { return SigState::Invalid };
        let stamps = [(ROLE_CREATED, Some(&v.created)), (ROLE_CHECKED, v.checked.as_ref()), (ROLE_RELEASED, v.released.as_ref()), (ROLE_REJECTED, v.rejected.as_ref())];
        let signed: Vec<(&str, &Stamp)> = stamps.into_iter().filter_map(|(r, s)| s.filter(|s| !s.sig.is_empty()).map(|s| (r, s))).collect();
        if signed.is_empty() {
            return SigState::None;
        }
        // The content must still be what the version said, and that what was signed.
        let Some(d) = self.drawing(i) else { return SigState::Invalid };
        let digest = content_digest(&d);
        if digest != v.digest {
            return SigState::Invalid;
        }
        if signed.iter().all(|(r, s)| s.valid(r, &digest)) { SigState::Valid } else { SigState::Invalid }
    }

    /// The signed stamps of version `i` with their roles and whether each fits (the content must
    /// still be what the version said). For the details of the signatures (1.19.1).
    pub fn signatures(&self, i: usize) -> Vec<(&'static str, Stamp, bool)> {
        let (Some(v), Some(d)) = (self.versions.get(i), self.drawing(i)) else { return Vec::new() };
        stamps_of(v, &d)
    }

    /// Whether version `i` has a stamp signed with a company ID card.
    pub fn by_card(&self, i: usize) -> bool {
        self.versions.get(i).is_some_and(|v| [Some(&v.created), v.checked.as_ref(), v.released.as_ref(), v.rejected.as_ref()].into_iter().flatten().any(Stamp::by_card))
    }

    /// The versions whose signatures do not fit.
    pub fn invalid(&self) -> Vec<usize> {
        (0..self.versions.len()).filter(|i| self.verify(*i) == SigState::Invalid).collect()
    }

    /// Clamp what was read from a file.
    pub fn sanitize(&mut self) {
        self.versions.truncate(MAX_VERSIONS);
        for v in &mut self.versions {
            for s in [Some(&mut v.created), v.checked.as_mut(), v.released.as_mut(), v.rejected.as_mut()].into_iter().flatten() {
                truncate(&mut s.comment, MAX_COMMENT);
                truncate(&mut s.name, 200);
                truncate(&mut s.login, 200);
                truncate(&mut s.at, 40);
                if s.cert.len() > 2 * crate::certs::MAX_CERT {
                    s.cert.clear();
                }
                truncate(&mut s.alg, 40);
            }
            v.notes.truncate(10);
            if let Some(t) = &mut v.text {
                truncate(t, 4 * MAX_TEXT);
            }
        }
        // Numbers never go back, even when the list says less.
        for v in &self.versions {
            if (v.major, v.minor) > self.last {
                self.last = (v.major, v.minor);
            }
        }
    }
}

/// The stamps of version `v` (created, checked, released, those there are) with their roles and
/// whether each signature fits; `d` is the drawing the version holds. Unsigned stamps show as
/// not fitting only when signed; their `sig` is empty (1.19.2: also for the viewer's band).
pub fn stamps_of(v: &Version, d: &Drawing) -> Vec<(&'static str, Stamp, bool)> {
    let digest = Some(content_digest(d)).filter(|x| *x == v.digest);
    [(ROLE_CREATED, Some(&v.created)), (ROLE_CHECKED, v.checked.as_ref()), (ROLE_RELEASED, v.released.as_ref()), (ROLE_REJECTED, v.rejected.as_ref())]
        .into_iter()
        .filter_map(|(r, s)| s.map(|s| (r, s.clone(), !s.sig.is_empty() && digest.as_deref().is_some_and(|d| s.valid(r, d)))))
        .collect()
}

fn newest_created(h: &History) -> Stamp {
    h.newest().map(|v| v.created.clone()).unwrap_or_default()
}

/// The same person: the same key, or the same name (words in any order, so "Kiesel Dieter" on a
/// company ID card and "Dieter Kiesel" on a personal key are one person, 1.19.1); without keys
/// also the same login. `signer` is who acts now (`a`).
fn same_person(a: &Stamp, b: &Stamp, signer: Option<&Signer>) -> bool {
    let ka = signer.map(|s| s.public.as_str()).unwrap_or(a.key.as_str());
    if !ka.is_empty() && ka == b.key {
        return true;
    }
    if crate::certs::same_name(&a.name, &b.name) {
        return true;
    }
    if !ka.is_empty() && !b.key.is_empty() {
        return false;
    }
    if !a.login.is_empty() || !b.login.is_empty() { a.login.eq_ignore_ascii_case(&b.login) } else { a.name.trim() == b.name.trim() }
}

/// The day of a stamp in the drawing's date format.
fn stamp_date(p: &DocProps, stamp: &Stamp) -> String {
    let iso = stamp.at.split(' ').next().unwrap_or_default();
    let mut it = iso.split('-').map(|x| x.parse::<i64>().ok());
    match (it.next().flatten(), it.next().flatten(), it.next().flatten()) {
        (Some(y), Some(m), Some(d)) => p.date_fmt.format((y, m.clamp(1, 12) as u32, d.clamp(1, 31) as u32)),
        _ => iso.to_string(),
    }
}

/// The revision field shows `num`.
fn mark_revision(d: &mut Drawing, num: (u32, u32)) {
    let p = &mut d.meta.props;
    p.revision = label(num.0, num.1, p.english);
}

/// What decides whether the drawing changed for checking and release: everything but the views,
/// the active page and the fields versions fill in themselves (author, checker, releaser,
/// revision, the revision list).
pub fn content_key(d: &Drawing) -> String {
    key_of(normal_text(d).as_bytes())
}

/// The same content as SHA-256, what signatures cover.
pub fn content_digest(d: &Drawing) -> String {
    crate::secure::sha256_hex(normal_text(d).as_bytes())
}

/// The drawing as text without views, field values and what versions fill in themselves.
fn normal_text(d: &Drawing) -> String {
    let mut meta = d.meta.clone();
    meta.current = 0;
    meta.program.clear();
    meta.template = false;
    meta.view_only.clear();
    meta.view_version = None;
    meta.pages.clear();
    meta.format = 0;
    let p = &mut meta.props;
    p.author.clear();
    p.checker.clear();
    p.approved.clear();
    p.author_date.clear();
    p.checker_date.clear();
    p.approved_date.clear();
    p.revision.clear();
    p.revisions.clear();
    p.earlier.clear();
    p.oldest_top = false;
    // What the spell check takes as right is no change of the drawing.
    p.words.clear();
    meta.sources.clear();
    meta.seen.clear();
    meta.table_log.clear();
    // Field values (a title block showing the revision, the date …) follow the drawing; only
    // the fields themselves count.
    let mut pages: Vec<PageFile> = d.pages.iter().map(|p| PageFile { view: None, ..p.clone() }).collect();
    for p in &mut pages {
        for sh in &mut p.shapes {
            blank_fields(sh, 0);
        }
    }
    meta.guard.clear();
    serde_json::to_string(&(&meta, &pages, &d.frames, &d.masters)).unwrap_or_default()
}

/// Field values of `s` and its members as one placeholder each.
fn blank_fields(s: &mut crate::shapes::Shape, depth: usize) {
    s.spell.clear();
    // The values count, not where they come from.
    s.row = None;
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
        assert_eq!(h.create(&mut d, &a, "2026-12-21 10:00", "erste", true, None), Ok(0));
        assert_eq!(d.meta.props.author, "anna Name");
        assert_eq!(d.meta.props.revision, "0.1 Entwurf");
        assert_eq!(d.meta.props.revisions.len(), 1);
        assert_eq!(d.meta.props.revisions[0].date, "2026-12-21");
        h.create(&mut d, &a, "2026-12-21 10:05", "zweite", false, None).ok();
        assert_eq!((h.versions[1].major, h.versions[1].minor), (0, 2));
        assert_eq!(d.meta.props.revisions.len(), 1, "no entry asked for");
        // Only the newest can be deleted; its number is free again.
        assert_eq!(h.delete(0, &mut d.meta.props), Err(Refused::NotNewest));
        assert_eq!(h.delete(1, &mut d.meta.props), Ok(()));
        assert_eq!(d.meta.props.revision, "0.1 Entwurf");
        h.create(&mut d, &a, "2026-12-21 10:06", "", false, None).ok();
        assert_eq!((h.versions[1].major, h.versions[1].minor), (0, 2));
        // Not once somebody checked it.
        h.roles_free = true;
        h.check(&mut d, &a, "t", "", None).ok();
        assert_eq!(h.delete(1, &mut d.meta.props), Err(Refused::InUse));
    }

    #[test]
    fn ticks_move_on_and_texts_can_be_changed() {
        let mut h = History::default();
        let mut d = drawing();
        let a = user("anna");
        let shown = |d: &Drawing| d.meta.props.revisions.iter().map(|r| r.version.trim_end_matches(" Entwurf").to_string()).collect::<Vec<_>>();
        for k in 1..=5 {
            h.create(&mut d, &a, "2026-12-21 10:00", &format!("Text {k}\nmehr"), true, None).ok();
            h.move_ticks(&mut d.meta.props, 3);
        }
        assert_eq!(shown(&d), ["0.1", "0.4", "0.5"], "the first, the last and the present one");
        assert_eq!(d.meta.props.revisions[1].description, "Text 4");
        // A text of its own; the comment stays.
        assert!(h.set_row_text(&mut d.meta.props, Row::Version(3), "Kameras"));
        assert_eq!((d.meta.props.revisions[1].description.as_str(), h.versions[3].created.comment.as_str()), ("Kameras", "Text 4\nmehr"));
        h.show_row(&mut d.meta.props, Row::Version(0), false);
        assert_eq!(shown(&d), ["0.4", "0.5"]);
        h.show_row(&mut d.meta.props, Row::Version(0), true);
        // Deleting the newest: the version before it comes back into the title block.
        assert_eq!(h.delete(4, &mut d.meta.props), Ok(()));
        assert_eq!(shown(&d), ["0.1", "0.3", "0.4"]);
        // What is shown and written is no change of the drawing.
        assert!(h.unchanged(&d));
        // The release goes on with the text of its draft; signed, the text is fixed.
        h.roles_free = true;
        let k = crate::secure::KeyFile::create("Anna", "t", "1").expect("key").unlock("1").expect("unlocked");
        assert_eq!(h.check(&mut d, &a, "t", "", Some(&k)), Ok(()));
        let i = h.release(&mut d, &a, "2026-12-22 10:00", "", true, Some(&k)).expect("released");
        h.move_ticks(&mut d.meta.props, 3);
        assert_eq!(shown(&d), ["0.1", "0.4", "1.0"]);
        assert_eq!((d.meta.props.revisions[2].description.as_str(), d.meta.props.revisions[2].date.as_str()), ("Kameras", "2026-12-22"));
        assert!(!h.set_row_text(&mut d.meta.props, Row::Version(i), "anders"));
        assert_eq!(h.verify(i), SigState::Valid);
        h.move_ticks(&mut d.meta.props, 1);
        assert_eq!(shown(&d), ["1.0"]);
    }

    #[test]
    fn older_drawings_get_one_list() {
        let mut h = History::default();
        let mut d = drawing();
        let a = user("anna");
        for _ in 0..3 {
            h.create(&mut d, &a, "2026-12-21 10:00", "", false, None).ok();
        }
        // As 1.22.11 left it: a line by hand, one of a version since deleted, one with its own text.
        let line = |v: &str, t: &str| Revision { version: v.into(), description: t.into(), date: "x".into(), name: "y".into() };
        d.meta.props.revisions = vec![line("A", "Papier"), line("0.9 Entwurf", ""), line("0.2 draft", "Kabel"), Revision::default()];
        h.merge_revisions(&mut d.meta.props);
        let p = d.meta.props.clone();
        assert_eq!(p.earlier.iter().map(|e| e.revision.version.as_str()).collect::<Vec<_>>(), ["A", "0.9 Entwurf"]);
        assert_eq!(h.versions.iter().map(|v| v.in_revisions).collect::<Vec<_>>(), [false, true, false]);
        assert_eq!(p.revisions.iter().map(|r| (r.version.as_str(), r.description.as_str(), r.name.as_str())).collect::<Vec<_>>(), [("A", "Papier", "y"), ("0.9 Entwurf", "", "y"), ("0.2 Entwurf", "Kabel", "anna Name")]);
        let was = h.clone();
        h.merge_revisions(&mut d.meta.props);
        assert!(h == was && d.meta.props == p, "again changes nothing");
        assert_eq!(h.row_of_entry(&p, 2).map(|r| r.row), Some(Row::Version(1)));
    }

    #[test]
    fn check_and_release() {
        let mut h = History::default();
        let mut d = drawing();
        let (a, b, c) = (user("anna"), user("bert"), user("carl"));
        // The role check off: same persons are allowed, with a note.
        h.set_roles_free(true, &a, "t", None);
        assert_eq!(h.events.len(), 1);
        assert_eq!(h.check(&mut d, &b, "t", "", None), Err(Refused::NoVersion));
        h.create(&mut d, &a, "t", "", false, None).ok();
        assert_eq!(h.release(&mut d, &c, "t", "", true, None), Err(Refused::NotChecked));
        assert_eq!(h.check(&mut d, &a, "t", "selbst", None), Ok(()));
        assert_eq!(h.versions[0].notes, vec![NOTE_CHECKED_BY_AUTHOR.to_string()]);
        assert_eq!(d.meta.props.checker, "anna Name");
        assert!(!d.meta.props.checker_date.is_empty() && !d.meta.props.author_date.is_empty());
        assert_eq!(h.check(&mut d, &b, "t", "", None), Err(Refused::AlreadyChecked));
        // Filling in the checker is no change; moving a shape is.
        d.pages[0].shapes[0].pin.0 += 5.0;
        assert_eq!(h.release(&mut d, &c, "t", "", true, None), Err(Refused::Changed));
        h.create(&mut d, &a, "t", "", false, None).ok();
        h.check(&mut d, &b, "t", "ok", None).ok();
        assert!(h.versions[1].notes.is_empty());
        // A different view is no change either.
        d.pages[0].view = Some(crate::page::View { center: (1.0, 2.0), zoom: 3.0, turn: 0 });
        let i = h.release(&mut d, &c, "2026-12-22 09:00", "Freigabe", true, None);
        assert_eq!(i, Ok(2));
        let r = &h.versions[2];
        assert_eq!((r.major, r.minor), (1, 0));
        assert_eq!(r.checked.as_ref().map(|s| s.login.as_str()), Some("bert"));
        assert_eq!(r.released.as_ref().map(|s| s.login.as_str()), Some("carl"));
        assert_eq!(d.meta.props.approved, "carl Name");
        assert_eq!(d.meta.props.revision, "1.0");
        assert_eq!(d.meta.props.revisions.last().map(|r| r.version.as_str()), Some("1.0"));
        assert_eq!(h.release(&mut d, &c, "t", "", true, None), Err(Refused::IsRelease));
        assert_eq!(h.check(&mut d, &b, "t", "", None), Err(Refused::IsRelease));
        // Releases are kept, drafts after them count on.
        assert_eq!(h.deletable(2), Err(Refused::Released));
        h.create(&mut d, &a, "t", "", false, None).ok();
        assert_eq!(h.versions[3].label(false), "1.1");
        h.check(&mut d, &b, "t", "", None).ok();
        h.release(&mut d, &b, "t", "", false, None).ok();
        assert_eq!(h.versions[4].label(false), "2.0");
        assert_eq!(h.versions[4].notes, vec![NOTE_RELEASED_BY_CHECKER.to_string()]);
    }

    #[test]
    fn roles_and_signatures() {
        let mut h = History::default();
        let mut d = drawing();
        let (a, b, c) = (user("anna"), user("bert"), user("carl"));
        let ka = crate::secure::KeyFile::create("Anna A.", "t", "1").expect("key").unlock("1").expect("unlocked");
        let kb = crate::secure::KeyFile::create("Bert B.", "t", "2").expect("key").unlock("2").expect("unlocked");
        h.create(&mut d, &a, "t", "", false, Some(&ka)).ok();
        assert_eq!(h.versions[0].created.name, "Anna A.", "the key's name");
        // The role check is on by default: the author cannot check.
        assert_eq!(h.check(&mut d, &a, "t", "", Some(&ka)), Err(Refused::SamePerson));
        // Another login with the author's key is still the author.
        assert_eq!(h.check(&mut d, &b, "t", "", Some(&ka)), Err(Refused::SamePerson));
        assert_eq!(h.check(&mut d, &b, "t", "ok", Some(&kb)), Ok(()));
        assert_eq!(h.release(&mut d, &c, "t", "", true, Some(&kb)), Err(Refused::SamePerson));
        let kc = crate::secure::KeyFile::create("Carl C.", "t", "3").expect("key").unlock("3").expect("unlocked");
        assert_eq!(h.release(&mut d, &c, "t", "frei", true, Some(&kc)), Ok(1));
        assert_eq!(h.verify(0), SigState::Valid);
        assert_eq!(h.verify(1), SigState::Valid, "author and checker signatures carry over to the release");
        assert!(h.invalid().is_empty());
        // A changed name, or a changed part, makes the signature fail.
        let mut forged = h.clone();
        if let Some(r) = forged.versions[1].released.as_mut() {
            r.name = "Jemand".into();
        }
        assert_eq!(forged.verify(1), SigState::Invalid);
        let mut forged = h.clone();
        let k = forged.versions[1].parts.pages[0].clone();
        if let Some(t) = forged.blobs.get_mut(&k) {
            *t = t.replace("\"Seite-1\"", "\"Seite-X\"");
        }
        assert_eq!(forged.verify(1), SigState::Invalid);
        // Unsigned versions are just that.
        h.create(&mut d, &a, "t", "", false, None).ok();
        assert_eq!(h.verify(2), SigState::None);
    }

    #[test]
    fn versions_can_be_rejected() {
        use crate::certs::testdata::{RSA, card};
        let mut h = History::default();
        let mut d = drawing();
        let (a, b, c) = (user("anna"), user("bert"), user("carl"));
        let ka = crate::secure::KeyFile::create("Anna A.", "t", "1").expect("key").unlock("1").expect("unlocked");
        let kb = crate::secure::KeyFile::create("Bert B.", "t", "2").expect("key").unlock("2").expect("unlocked");
        h.create(&mut d, &a, "t", "", false, Some(&ka)).ok();
        // A reason is needed, and the author may not send back his own version.
        assert_eq!(h.reject(&d, &b, "t", "  ", Some(&kb)), Err(Refused::NeedsComment));
        assert_eq!(h.reject(&d, &a, "t", "falsch", Some(&ka)), Err(Refused::SamePerson));
        // The checker sends it back: final for this version.
        assert_eq!(h.reject(&d, &b, "t", "Maße fehlen", Some(&kb)), Ok(()));
        assert_eq!(h.versions[0].rejected.as_ref().map(|s| s.comment.as_str()), Some("Maße fehlen"));
        assert_eq!(h.verify(0), SigState::Valid);
        assert_eq!(h.check(&mut d, &b, "t", "", Some(&kb)), Err(Refused::Rejected));
        assert_eq!(h.reject(&d, &b, "t", "nochmal", Some(&kb)), Err(Refused::Rejected));
        assert_eq!(d.meta.props.checker, "", "nothing in the title block");
        // A new version goes on as usual; the releaser can send a checked version back.
        h.create(&mut d, &a, "t", "", false, Some(&ka)).ok();
        assert_eq!(h.check(&mut d, &b, "t", "", Some(&kb)), Ok(()));
        assert_eq!(h.reject(&d, &b, "t", "selbst", Some(&kb)), Err(Refused::SamePerson), "the checker may not refuse the release");
        let kc = card(RSA);
        assert_eq!(h.reject(&d, &c, "t", "Freigabe verweigert", Some(&kc)), Ok(()));
        assert_eq!(h.release(&mut d, &c, "t", "", true, Some(&kc)), Err(Refused::Rejected));
        assert_eq!(h.verify(1), SigState::Valid);
        assert_eq!(h.signatures(1).iter().map(|(r, _, ok)| (*r, *ok)).collect::<Vec<_>>(), vec![(ROLE_CREATED, true), (ROLE_CHECKED, true), (ROLE_REJECTED, true)]);
        // A changed reason breaks the signature.
        let mut forged = h.clone();
        if let Some(r) = forged.versions[1].rejected.as_mut() {
            r.comment = "passt doch".into();
        }
        assert_eq!(forged.verify(1), SigState::Invalid);
        // With the role check off, the author may send back, with a note.
        h.create(&mut d, &a, "t", "", false, Some(&ka)).ok();
        h.set_roles_free(true, &a, "t", None);
        assert_eq!(h.reject(&d, &a, "t", "zurück", Some(&ka)), Ok(()));
        assert_eq!(h.versions[2].notes, vec![NOTE_REJECTED_BY_AUTHOR.to_string()]);
    }

    #[test]
    fn company_cards_sign_and_count_by_name() {
        use crate::certs::testdata::{P256, RSA, card};
        let mut h = History::default();
        let mut d = drawing();
        let (a, b) = (user("anna"), user("bert"));
        // Anna's personal key says "Anna Muster", her card "Muster Anna": one person.
        let ka = crate::secure::KeyFile::create("Anna Muster", "t", "1").expect("key").unlock("1").expect("unlocked");
        h.create(&mut d, &a, "2026-12-22 10:00", "", false, Some(&ka)).ok();
        assert_eq!(h.check(&mut d, &b, "t", "", Some(&card(RSA))), Err(Refused::SamePerson));
        // Two cards of the same person are one person too.
        let mut h2 = History::default();
        h2.create(&mut d, &a, "t", "", false, Some(&card(P256))).ok();
        assert!(h2.versions[0].created.by_card());
        assert_eq!(h2.versions[0].created.name, "Muster Anna", "the name comes from the certificate");
        assert_eq!(h2.check(&mut d, &b, "t", "", Some(&card(RSA))), Err(Refused::SamePerson));
        let kb = crate::secure::KeyFile::create("Bert B.", "t", "2").expect("key").unlock("2").expect("unlocked");
        assert_eq!(h2.check(&mut d, &b, "t", "", Some(&kb)), Ok(()));
        assert_eq!(h2.verify(0), SigState::Valid);
        assert_eq!(h2.versions[0].created.cert_info().map(|i| i.serial_attr), Some("T0001".to_string()));
        // Another certificate in the stamp, or a changed name, fails.
        let mut forged = h2.clone();
        forged.versions[0].created.cert = crate::secure::hex(RSA);
        assert_eq!(forged.verify(0), SigState::Invalid);
        let mut forged = h2.clone();
        forged.versions[0].created.name = "Jemand".into();
        assert_eq!(forged.verify(0), SigState::Invalid);
        // A card that does not sign leaves no version.
        let refused = crate::secure::Signer::card(RSA.to_vec(), Box::new(|_| Err("abgebrochen".into()))).expect("signer");
        let n = h2.versions.len();
        assert_eq!(h2.create(&mut d, &a, "t", "", false, Some(&refused)), Err(Refused::SignFailed));
        assert_eq!(h2.versions.len(), n);
    }

    #[test]
    fn parts_are_kept_once_and_come_back() {
        let mut h = History::default();
        let mut d = drawing();
        let a = user("anna");
        h.create(&mut d, &a, "t", "", false, None).ok();
        let n = h.blobs.len();
        d.pages[1].shapes.push(Shape::line(9, (0.0, 0.0), (5.0, 5.0)));
        h.create(&mut d, &a, "t", "", false, None).ok();
        // Only the changed page and the document (its revision field) are new.
        assert_eq!(h.blobs.len(), n + 2);
        let first = h.drawing(0).expect("version 0.1");
        assert!(first.pages[1].shapes.is_empty() && first.pages[0].shapes.len() == 1);
        // Restoring keeps the revision list of now and makes the old state the newest version.
        d.meta.props.earlier.push(crate::frames::Earlier { revision: Revision { version: "x".into(), ..Revision::default() }, shown: true });
        d.pages[0].shapes[0].pin.0 += 1.0;
        // What was written into tables is no part of a version and stays.
        let digest = content_digest(&d);
        d.meta.table_log.push(crate::link::LogLine { new: "7".into(), ..Default::default() });
        d.meta.seen.insert("q".into(), Default::default());
        assert_eq!(content_digest(&d), digest);
        let back = h.restore(&d, 0, &a, "t", "vorher", "zurück", None).expect("restored");
        assert!(back.pages[1].shapes.is_empty());
        assert_eq!(back.meta.props.revisions.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["x", "0.4 Entwurf"]);
        assert_eq!((back.meta.table_log.len(), back.meta.seen.len()), (1, 1));
        assert!(!h.blobs.values().any(|b| b.contains("table_log")));
        assert_eq!(h.versions.len(), 4, "the changed state was kept first");
        assert_eq!(h.versions[3].created.comment, "zurück");
        assert!(h.unchanged(&back));
        assert_eq!(h.versions[3].label(false), "0.4 Entwurf");
    }

    #[test]
    fn who_belongs_to_the_newest_version() {
        let mut h = History::default();
        let mut d = drawing();
        let (a, b, c) = (user("anna"), user("bert"), user("carl"));
        d.meta.props.author = "AN".into();
        d.meta.props.checker = "geplant".into();
        h.create(&mut d, &a, "2026-12-20 09:00", "", true, None).ok();
        assert_eq!((d.meta.props.author.as_str(), d.meta.props.checker.as_str()), ("AN", ""), "the name typed in stays");
        h.check(&mut d, &b, "2026-12-21 09:00", "", None).ok();
        h.release(&mut d, &c, "2026-12-22 09:00", "", true, None).ok();
        assert_eq!((d.meta.props.checker_date.as_str(), d.meta.props.approved.as_str()), ("2026-12-21", "carl Name"));
        // Somebody else goes on: nobody has checked or approved that yet.
        h.create(&mut d, &b, "2026-12-23 09:00", "", true, None).ok();
        let p = &d.meta.props;
        assert_eq!((p.author.as_str(), p.author_date.as_str()), ("bert Name", "2026-12-23"));
        assert!(p.checker.is_empty() && p.checker_date.is_empty() && p.approved.is_empty() && p.approved_date.is_empty());
        // Deleted again, the release is the newest and its names are back.
        assert_eq!(h.delete(2, &mut d.meta.props), Ok(()));
        let p = &d.meta.props;
        assert_eq!((p.author.as_str(), p.checker.as_str(), p.approved.as_str()), ("anna Name", "bert Name", "carl Name"));
        assert_eq!((p.checker_date.as_str(), p.approved_date.as_str()), ("2026-12-21", "2026-12-22"));
    }

    #[test]
    fn the_name_of_an_open_version_can_be_changed() {
        let mut h = History::default();
        let mut d = drawing();
        h.create(&mut d, &user("anna"), "2026-12-20 09:00", "", true, None).ok();
        assert_eq!(h.set_name(0, &mut d.meta.props, "A. Muster"), Ok(()));
        assert_eq!((h.versions[0].created.who(), h.versions[0].created.login.as_str()), ("A. Muster", "anna"));
        assert_eq!((d.meta.props.author.as_str(), d.meta.props.revisions[0].name.as_str()), ("A. Muster", "A. Muster"));
        let kept = h.drawing(0).expect("kept");
        assert_eq!((kept.meta.props.author.as_str(), kept.meta.props.revisions[0].name.as_str()), ("A. Muster", "A. Muster"));
        assert!(h.unchanged(&d));
        // Without a name the login is shown.
        assert_eq!(h.set_name(0, &mut d.meta.props, ""), Ok(()));
        assert_eq!(d.meta.props.author, "anna");
        // An author typed in by hand stays; an older version is fixed.
        d.meta.props.author = "AM".into();
        assert_eq!(h.set_name(0, &mut d.meta.props, "Anna"), Ok(()));
        assert_eq!(d.meta.props.author, "AM");
        h.create(&mut d, &user("anna"), "2026-12-21 09:00", "", true, None).ok();
        assert_eq!(h.set_name(0, &mut d.meta.props, "X"), Err(Refused::NotNewest));
    }
}
