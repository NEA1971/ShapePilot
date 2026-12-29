//! Drawing frames (Zeichnungsrahmen): templates with frame line, grid reference fields (numbers
//! across, letters down, as in ISO 5457), centring marks, header and footer, and a title block
//! (simple or after DIN EN ISO 7200) filled from the drawing properties. Pure data and geometry
//! in page mm (origin bottom left, y up); painting is in the canvas.

use serde::{Deserialize, Serialize};

/// Which title block a frame has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TitleKind {
    None,
    #[default]
    Simple,
    Iso7200,
}

impl TitleKind {
    pub const ALL: [TitleKind; 3] = [TitleKind::None, TitleKind::Simple, TitleKind::Iso7200];

    pub fn text_id(self) -> &'static str {
        match self {
            TitleKind::None => "frame.title_none",
            TitleKind::Simple => "frame.title_simple",
            TitleKind::Iso7200 => "frame.title_iso",
        }
    }
}

/// The corner of the frame a title block sits in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dock {
    #[default]
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

impl Dock {
    pub const ALL: [Dock; 4] = [Dock::BottomRight, Dock::BottomLeft, Dock::TopRight, Dock::TopLeft];

    pub fn text_id(self) -> &'static str {
        match self {
            Dock::BottomRight => "dock.bottom_right",
            Dock::BottomLeft => "dock.bottom_left",
            Dock::TopRight => "dock.top_right",
            Dock::TopLeft => "dock.top_left",
        }
    }
}

/// How far in from the paper edge a title block sits on a page without a frame (mm).
pub const DOCK_INSET: f32 = 5.0;

/// Where a shape docked at `dock` goes: the shift that brings the matching corner of its box
/// `b` (x0, y0, x1, y1) onto the same corner of `area`.
pub fn dock_shift(dock: Dock, b: (f64, f64, f64, f64), area: (f64, f64, f64, f64)) -> (f64, f64) {
    match dock {
        Dock::BottomRight => (area.2 - b.2, area.1 - b.1),
        Dock::BottomLeft => (area.0 - b.0, area.1 - b.1),
        Dock::TopRight => (area.2 - b.2, area.3 - b.3),
        Dock::TopLeft => (area.0 - b.0, area.3 - b.3),
    }
}

/// What a title block docks to on a page of `size` mm: the inner frame line of frame `t`, or
/// without a frame the paper 10 mm in from its edges.
pub fn dock_area(t: Option<&FrameTemplate>, size: (f32, f32)) -> (f64, f64, f64, f64) {
    let r = t.and_then(|t| t.frame_rect(size)).unwrap_or((DOCK_INSET, DOCK_INSET, size.0 - DOCK_INSET, size.1 - DOCK_INSET));
    (f64::from(r.0), f64::from(r.1), f64::from(r.2), f64::from(r.3))
}

/// Fold marks for filing (DIN 824).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoldKind {
    None,
    /// Form A: with a 20 mm filing margin.
    #[default]
    FormA,
    /// Form B: without filing margin.
    FormB,
}

impl FoldKind {
    pub const ALL: [FoldKind; 3] = [FoldKind::None, FoldKind::FormA, FoldKind::FormB];

    pub fn text_id(self) -> &'static str {
        match self {
            FoldKind::None => "frame.fold_none",
            FoldKind::FormA => "frame.fold_a",
            FoldKind::FormB => "frame.fold_b",
        }
    }
}

/// Where the legal notice goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoticePos {
    None,
    /// Along the left edge, read from bottom to top.
    #[default]
    LeftUp,
    /// Along the left edge, read from top to bottom.
    LeftDown,
    /// Across, bottom left inside the frame.
    BottomLeft,
}

impl NoticePos {
    pub const ALL: [NoticePos; 4] = [NoticePos::None, NoticePos::LeftUp, NoticePos::LeftDown, NoticePos::BottomLeft];

    pub fn text_id(self) -> &'static str {
        match self {
            NoticePos::None => "frame.notice_none",
            NoticePos::LeftUp => "frame.notice_up",
            NoticePos::LeftDown => "frame.notice_down",
            NoticePos::BottomLeft => "frame.notice_bottom",
        }
    }
}

/// Date format for {date}-like fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFmt {
    /// 28.11.2026
    De,
    /// 2026-11-28
    #[default]
    Iso,
}

impl DateFmt {
    pub fn code(self) -> &'static str {
        match self {
            DateFmt::De => "de",
            DateFmt::Iso => "iso",
        }
    }

    pub fn from_code(c: &str) -> DateFmt {
        if c == "de" { DateFmt::De } else { DateFmt::Iso }
    }

    pub fn text_id(self) -> &'static str {
        match self {
            DateFmt::De => "date.de",
            DateFmt::Iso => "date.iso",
        }
    }

    /// A date in this format.
    pub fn format(self, (y, m, d): (i64, u32, u32)) -> String {
        match self {
            DateFmt::De => format!("{d:02}.{m:02}.{y:04}"),
            DateFmt::Iso => format!("{y:04}-{m:02}-{d:02}"),
        }
    }
}

/// The date `text` stands for, written in one of the two formats (1.22.13): 2026-11-28 or
/// 28.11.2026, also 28.11.26 and without leading zeros. `None` when it is anything else.
pub fn read_date(text: &str) -> Option<(i64, u32, u32)> {
    let t = text.trim();
    let part = |sep: char| {
        let v: Vec<&str> = t.split(sep).map(str::trim).collect();
        let [a, b, c] = v.as_slice() else { return None };
        [a, b, c].iter().all(|x| !x.is_empty() && x.len() <= 4 && x.bytes().all(|b| b.is_ascii_digit())).then(|| [a.to_string(), b.to_string(), c.to_string()])
    };
    let (y, m, d) = if let Some([y, m, d]) = part('-') {
        if y.len() != 4 {
            return None;
        }
        (y.parse::<i64>().ok()?, m, d)
    } else {
        let [d, m, y] = part('.')?;
        let n = y.parse::<i64>().ok()?;
        match y.len() {
            4 => (n, m, d),
            2 => (2000 + n, m, d),
            _ => return None,
        }
    };
    let (m, d) = (m.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (1..=days).contains(&d).then_some((y, m, d))
}

/// Year, month, day of a day count since 1970-01-01 (proleptic Gregorian).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Today and now in the computer's local time (summer time included) in format `f`:
/// ("2026-11-28", "2026-11-28 12:47").
pub fn today_now(f: DateFmt) -> (String, String) {
    let utc = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    today_now_at(f, utc + crate::localtime::offset_at(utc))
}

/// Today and now for local time `secs` (seconds since 1970 in local time).
pub fn today_now_at(f: DateFmt, secs: i64) -> (String, String) {
    let date = f.format(civil_from_days(secs.div_euclid(86_400)));
    let s = secs.rem_euclid(86_400);
    (date.clone(), format!("{date} {:02}:{:02}", s / 3600, (s % 3600) / 60))
}

/// Fold mark positions (DIN 824) for a sheet of `w` × `h` mm with the title block bottom right:
/// x positions of vertical fold lines (and, for form A, the 20 mm filing margin mark) and y
/// positions of horizontal ones.
///
/// Form A, A0–A3 landscape, as in the standard's figures: A3 125 | 105 | 190; A2 210 | 192 | 192;
/// A1 210 | 190 | intermediate fold | 190; A0 210 | rest fold | 4 × 190; across 297 mm from the
/// bottom, every 297 mm (A0: 297 and 594). Other sizes: 190 mm from the right; if what is left is at most
/// 400 mm, the second fold lies halfway between it and the filing margin (so the folded edge comes
/// back onto the 20 mm mark), otherwise a 210 mm part on the left and equal parts between.
/// Form B: parts of at most 210 mm from the right.
pub fn fold_lines(kind: FoldKind, w: f32, h: f32) -> (Vec<f32>, Vec<f32>) {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    // A4 and smaller (also A4 landscape) is filed as it is.
    if kind == FoldKind::None || !(w.is_finite() && h.is_finite()) || (w <= 297.5 && h <= 297.5) {
        return (xs, ys);
    }
    let split = |from: f32, to: f32, max: f32, out: &mut Vec<f32>| {
        let len = to - from;
        if len <= 0.5 {
            return;
        }
        let n = (len / max).ceil().max(1.0) as usize;
        let step = len / n as f32;
        for i in 1..n {
            out.push(from + i as f32 * step);
        }
    };
    let is = |a: f32, b: f32| (w - a).abs() < 1.0 && (h - b).abs() < 1.0;
    match kind {
        FoldKind::FormA if w > 210.0 + 0.5 => {
            xs.push(20.0);
            if is(420.0, 297.0) {
                xs.extend([125.0, 230.0]);
            } else if is(594.0, 420.0) {
                xs.extend([210.0, 402.0]);
            } else if is(841.0, 594.0) {
                xs.extend([210.0, 400.0, 525.5, 651.0]);
            } else if is(1189.0, 841.0) {
                xs.extend([210.0, 319.5, 429.0, 619.0, 809.0, 999.0]);
            } else {
                let first = w - 190.0;
                xs.push(first);
                if first <= 400.0 {
                    xs.push((first + 20.0) / 2.0);
                } else {
                    xs.push(210.0);
                    split(210.0, first, 190.0, &mut xs);
                }
            }
        }
        FoldKind::FormB if w > 210.0 + 0.5 => {
            let first = w - 210.0;
            xs.push(first);
            split(0.0, first, 210.0, &mut xs);
        }
        _ => {}
    }
    // Across: every 297 mm from the bottom.
    let mut y = 297.0;
    while y < h - 0.5 && ys.len() < 20 {
        ys.push(y);
        y += 297.0;
    }
    xs.retain(|x| *x > 0.5 && *x < w - 0.5);
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    ys.sort_by(f32::total_cmp);
    (xs, ys)
}

fn zero() -> u32 {
    0
}

/// A frame template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrameTemplate {
    pub name: String,
    /// Format version: 0 = from 0.4.5, where `margin` went to the inner frame line.
    #[serde(default = "zero")]
    pub version: u32,
    /// Distance from the paper edge to the outer frame line: left, top, right, bottom (mm).
    pub margin: [f32; 4],
    /// Width of the inner frame line (mm).
    pub line_mm: f32,
    /// Grid reference fields along the frame.
    pub zones: bool,
    /// Wanted field length (mm); the real one divides each side evenly.
    pub zone_mm: f32,
    /// Frame thickness: distance between outer and inner frame line, where the field labels go (mm).
    pub band_mm: f32,
    /// Centring marks in the middle of each side.
    pub center_marks: bool,
    /// Text above and below the frame (only without fields); fields like {title}, {sheet}, {date}.
    pub header: String,
    pub footer: String,
    /// Fold marks for filing.
    pub fold: FoldKind,
    /// Where the legal notice goes, and its text height (mm).
    pub notice: NoticePos,
    pub notice_mm: f32,
    pub title: TitleKind,
    /// Width of the title block (mm).
    pub title_w: f32,
    /// Height of one title block row (mm).
    pub row_mm: f32,
    /// Height of label text (mm).
    pub text_mm: f32,
}

impl Default for FrameTemplate {
    fn default() -> Self {
        FrameTemplate {
            name: String::new(),
            version: 1,
            margin: [15.0, 5.0, 5.0, 5.0],
            line_mm: 0.7,
            zones: true,
            zone_mm: 50.0,
            band_mm: 5.0,
            center_marks: true,
            header: String::new(),
            footer: String::new(),
            fold: FoldKind::FormA,
            notice: NoticePos::LeftUp,
            notice_mm: 1.8,
            title: TitleKind::Iso7200,
            title_w: 180.0,
            row_mm: 9.0,
            text_mm: 2.5,
        }
    }
}

impl FrameTemplate {
    /// A new frame with zones (1.22.10): up to the edge of the paper, without marks. The values of
    /// [`Default`] stay what missing ones in older files mean.
    pub fn fresh() -> FrameTemplate {
        FrameTemplate { margin: [0.0; 4], center_marks: false, fold: FoldKind::None, notice: NoticePos::None, ..FrameTemplate::default() }
    }

    /// The templates a new library starts with.
    pub fn presets() -> Vec<FrameTemplate> {
        vec![
            FrameTemplate { name: "ISO 5457 + ISO 7200".into(), ..FrameTemplate::fresh() },
            FrameTemplate { name: "ISO 5457 einfach".into(), title: TitleKind::Simple, ..FrameTemplate::fresh() },
            FrameTemplate {
                name: "Druckrand".into(),
                margin: [5.0, 5.0, 5.0, 5.0],
                band_mm: 0.0,
                line_mm: 0.35,
                zones: false,
                fold: FoldKind::None,
                center_marks: false,
                title: TitleKind::None,
                footer: "{title} · {pageno}/{pages} · {today}".into(),
                ..FrameTemplate::default()
            },
        ]
    }

    /// Bring stored values into safe ranges.
    pub fn sanitize(&mut self) {
        let fin = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        // From 0.4.5: the margin went to the inner line, now to the outer one.
        if self.version == 0 {
            let band = fin(self.band_mm, 0.0, 50.0, 5.0);
            for m in &mut self.margin {
                *m = (*m - band).max(0.0);
            }
            self.version = 1;
        }
        self.notice_mm = fin(self.notice_mm, 0.8, 10.0, 1.8);
        for m in &mut self.margin {
            *m = fin(*m, 0.0, 200.0, 10.0);
        }
        self.line_mm = fin(self.line_mm, 0.05, 5.0, 0.7);
        self.zone_mm = fin(self.zone_mm, 10.0, 500.0, 50.0);
        self.band_mm = fin(self.band_mm, 0.0, 50.0, 5.0);
        self.title_w = fin(self.title_w, 40.0, 1000.0, 180.0);
        self.row_mm = fin(self.row_mm, 4.0, 50.0, 9.0);
        self.text_mm = fin(self.text_mm, 1.0, 20.0, 2.5);
        self.name.truncate(80);
        self.header.truncate(300);
        self.footer.truncate(300);
    }

    /// The outer frame rectangle (x0, y0, x1, y1) on a page of `size` mm.
    pub fn outer_rect(&self, size: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
        let [l, t, r, b] = self.margin;
        let (x0, y0, x1, y1) = (l, b, size.0 - r, size.1 - t);
        (x1 - x0 > 10.0 && y1 - y0 > 10.0).then_some((x0, y0, x1, y1))
    }

    /// The inner frame rectangle (the drawing area); `None` if margins leave no room.
    pub fn frame_rect(&self, size: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
        let (x0, y0, x1, y1) = self.outer_rect(size)?;
        let b = self.band_mm;
        let (x0, y0, x1, y1) = (x0 + b, y0 + b, x1 - b, y1 - b);
        (x1 - x0 > 10.0 && y1 - y0 > 10.0).then_some((x0, y0, x1, y1))
    }
}

/// An even number of fields (at least 2) for a side of `len` mm with fields of about `target` mm.
pub fn zone_count(len: f32, target: f32) -> usize {
    if !(len.is_finite() && target.is_finite() && len > 0.0 && target > 0.0) {
        return 2;
    }
    let n = (len / target).round().max(2.0) as usize;
    let n = if n % 2 == 1 { n + 1 } else { n };
    n.min(200)
}

/// Field letter `i` (0 = A), skipping I and O as ISO 5457 asks; after Z: AA, AB …
pub fn zone_letter(i: usize) -> String {
    const L: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    if i < L.len() {
        (L[i] as char).to_string()
    } else {
        let a = i / L.len() - 1;
        format!("{}{}", zone_letter(a), L[i % L.len()] as char)
    }
}

/// The drawing properties used in title blocks and header/footer fields.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocProps {
    pub title: String,
    pub subtitle: String,
    pub number: String,
    pub project: String,
    pub author: String,
    pub approved: String,
    pub department: String,
    pub techref: String,
    pub doctype: String,
    pub status: String,
    pub revision: String,
    pub date: String,
    pub language: String,
    pub owner: String,
    pub classification: String,
    /// Who checked the drawing (Geprüft von).
    pub checker: String,
    /// The organisation the drawing comes from (company, department name).
    pub organisation: String,
    /// The logo shown by logo placeholders ([`crate::shapes::Shape::logo`]): a picture in the
    /// media store, empty for none.
    pub logo: String,
    /// Size of the logo in pixels.
    pub logo_px: (u32, u32),
    /// The revision list as title blocks show it, oldest first: the ticked lines, filled in by
    /// [`crate::versions::History::fill_revisions`].
    pub revisions: Vec<Revision>,
    /// Revision tables show the oldest at the top (default: the newest).
    pub oldest_top: bool,
    /// Legal notice (copyright etc.), may have several lines.
    pub notice: String,
    /// Language of the printed texts (title block labels).
    pub english: bool,
    pub date_fmt: DateFmt,
    /// Words of the project that the spell check takes as right (1.20).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
    /// When it was created, checked and approved (1.22.11).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author_date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub checker_date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub approved_date: String,
    /// Properties the user made.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<OwnProp>,
    /// Revisions written by hand before 1.22.12 (now the versions are the revision list).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Earlier>,
}

/// A revision written by hand, and whether the title block shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Earlier {
    pub revision: Revision,
    pub shown: bool,
}

/// A property of the drawing the user made: name and value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnProp {
    pub name: String,
    pub value: String,
}

/// One entry of the revision list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Revision {
    pub version: String,
    pub description: String,
    pub date: String,
    pub name: String,
}

impl Revision {
    /// Field `key` (version, description, date, name).
    pub fn field(&self, key: &str) -> Option<&str> {
        Some(match key {
            "version" => &self.version,
            "description" => &self.description,
            "date" => &self.date,
            "name" => &self.name,
            _ => return None,
        })
    }
}

/// The revision shown in row `row` (1 = top) of a revision table with `rows` rows: with more
/// revisions than rows, the initial version and the newest ones; newest at the top unless
/// `oldest_top`. With the newest at the top the table fills from the bottom: the first version is
/// in the lowest row (1.22.11).
pub fn revision_in_row(list: &[Revision], row: usize, rows: usize, oldest_top: bool) -> Option<&Revision> {
    let rows = rows.max(1);
    let mut shown: Vec<&Revision> = if list.len() <= rows {
        list.iter().collect()
    } else if rows == 1 {
        list.last().into_iter().collect()
    } else {
        list.first().into_iter().chain(list[list.len() - (rows - 1)..].iter()).collect()
    };
    let mut row = row.checked_sub(1)?;
    if !oldest_top {
        shown.reverse();
        row = row.checked_sub(rows.saturating_sub(shown.len()))?;
    }
    shown.get(row).copied()
}

/// The editable drawing properties: (field key, text id).
pub const PROP_FIELDS: &[(&str, &str)] = &[
    ("title", "prop.title"),
    ("subtitle", "prop.subtitle"),
    ("number", "prop.number"),
    ("project", "prop.project"),
    ("author", "prop.author"),
    ("author_date", "prop.author_date"),
    ("checker", "prop.checker"),
    ("checker_date", "prop.checker_date"),
    ("approved", "prop.approved"),
    ("approved_date", "prop.approved_date"),
    ("organisation", "prop.organisation"),
    ("department", "prop.department"),
    ("techref", "prop.techref"),
    ("doctype", "prop.doctype"),
    ("status", "prop.status"),
    ("revision", "prop.revision"),
    ("date", "prop.date"),
    ("language", "prop.language"),
    ("owner", "prop.owner"),
    ("classification", "prop.classification"),
];

/// The properties that hold a date.
pub const DATE_FIELDS: [&str; 4] = ["author_date", "checker_date", "approved_date", "date"];

impl DocProps {
    /// Date `key` in the format of the drawing; what is no date stays.
    pub fn tidy_date(&mut self, key: &str) {
        let f = self.date_fmt;
        if let Some(v) = self.field_mut(key)
            && let Some(d) = read_date(v)
        {
            *v = f.format(d);
        }
    }

    /// All dates in the format of the drawing, also those of revisions written by hand.
    pub fn tidy_dates(&mut self) {
        for key in DATE_FIELDS {
            self.tidy_date(key);
        }
        for e in &mut self.earlier {
            if let Some(d) = read_date(&e.revision.date) {
                e.revision.date = self.date_fmt.format(d);
            }
        }
    }

    pub fn field_mut(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "title" => &mut self.title,
            "subtitle" => &mut self.subtitle,
            "number" => &mut self.number,
            "project" => &mut self.project,
            "author" => &mut self.author,
            "approved" => &mut self.approved,
            "checker" => &mut self.checker,
            "author_date" => &mut self.author_date,
            "checker_date" => &mut self.checker_date,
            "approved_date" => &mut self.approved_date,
            "organisation" => &mut self.organisation,
            "department" => &mut self.department,
            "techref" => &mut self.techref,
            "doctype" => &mut self.doctype,
            "status" => &mut self.status,
            "revision" => &mut self.revision,
            "date" => &mut self.date,
            "language" => &mut self.language,
            "owner" => &mut self.owner,
            "classification" => &mut self.classification,
            _ => return None,
        })
    }

    pub fn field(&self, key: &str) -> &str {
        match key {
            "title" => &self.title,
            "subtitle" => &self.subtitle,
            "number" => &self.number,
            "project" => &self.project,
            "author" => &self.author,
            "approved" => &self.approved,
            "checker" => &self.checker,
            "author_date" => &self.author_date,
            "checker_date" => &self.checker_date,
            "approved_date" => &self.approved_date,
            "organisation" => &self.organisation,
            "department" => &self.department,
            "techref" => &self.techref,
            "doctype" => &self.doctype,
            "status" => &self.status,
            "revision" => &self.revision,
            "date" => &self.date,
            "language" => &self.language,
            "owner" => &self.owner,
            "classification" => &self.classification,
            _ => self.own_value(key).unwrap_or(""),
        }
    }

    /// The value of the property the user made under `name`.
    pub fn own_value(&self, name: &str) -> Option<&str> {
        let n = name.trim().to_lowercase();
        self.own.iter().find(|p| p.name.trim().to_lowercase() == n).map(|p| p.value.as_str())
    }

    /// Own properties need a name of their own: without one they go, a name used already (also by
    /// a property ShapePilot has) gets a number.
    pub fn tidy_own(&mut self) {
        self.own.retain(|p| !(p.name.trim().is_empty() && p.value.trim().is_empty()));
        self.own.truncate(100);
        let mut taken: Vec<String> = PROP_FIELDS.iter().map(|p| p.0.to_string()).chain(["filename", "file", "page", "sheet", "pageno", "pages", "today", "now", "scale", "format"].map(String::from)).collect();
        for (i, p) in self.own.iter_mut().enumerate() {
            let base: String = p.name.trim().chars().take(100).collect();
            let base = if base.is_empty() { format!("Feld {}", i + 1) } else { base };
            let mut name = base.clone();
            let mut n = 2;
            while taken.contains(&name.to_lowercase()) {
                name = format!("{base} {n}");
                n += 1;
            }
            taken.push(name.to_lowercase());
            p.name = name;
            p.value = p.value.chars().take(500).collect();
        }
    }
}

/// Values that come from the page and the clock, not from the properties.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageInfo {
    pub page: String,
    pub sheet: String,
    pub pageno: String,
    pub pages: String,
    pub scale: String,
    pub format: String,
    pub today: String,
    pub now: String,
    /// The drawing's file name with its ending (empty before it is saved).
    pub file: String,
}

/// The value of field `key`: a page value, a property, or (for a page title) the page name.
pub fn field_value(key: &str, props: &DocProps, info: &PageInfo) -> String {
    match key {
        "page" => info.page.clone(),
        "sheet" => info.sheet.clone(),
        "pageno" => info.pageno.clone(),
        "pages" => info.pages.clone(),
        "today" => info.today.clone(),
        "now" => info.now.clone(),
        "scale" => info.scale.clone(),
        "format" => info.format.clone(),
        "file" => info.file.clone(),
        _ => props.field(key).to_string(),
    }
}

/// Replace `{field}` in a header or footer text.
pub fn fill(text: &str, props: &DocProps, info: &PageInfo) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('}') {
            Some(b) => {
                out.push_str(&field_value(&after[..b], props, info));
                rest = &after[b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// One cell of a title block: rectangle (x0, y0, x1, y1) in page mm, label text id, field key.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub rect: (f32, f32, f32, f32),
    pub label: &'static str,
    pub key: &'static str,
}

/// Title block rows from top to bottom: (label text id, field key, columns spanned of 4).
fn rows(kind: TitleKind) -> &'static [&'static [(&'static str, &'static str, u8)]] {
    match kind {
        TitleKind::None => &[],
        TitleKind::Simple => &[
            &[("prop.title", "title", 3), ("prop.number", "number", 1)],
            &[("prop.project", "project", 2), ("prop.date", "date", 1), ("tb.scale", "scale", 1)],
            &[("prop.author", "author", 2), ("prop.revision", "revision", 1), ("tb.sheet", "sheet", 1)],
        ],
        TitleKind::Iso7200 => &[
            &[("prop.department", "department", 1), ("prop.techref", "techref", 1), ("prop.doctype", "doctype", 1), ("prop.status", "status", 1)],
            &[("prop.author", "author", 1), ("prop.approved", "approved", 1), ("prop.title", "title", 2)],
            &[("prop.owner", "owner", 2), ("prop.subtitle", "subtitle", 2)],
            &[("prop.number", "number", 2), ("prop.revision", "revision", 1), ("prop.date", "date", 1)],
            &[("prop.classification", "classification", 1), ("prop.language", "language", 1), ("tb.scale", "scale", 1), ("tb.sheet", "sheet", 1)],
        ],
    }
}

/// The title block cells in the bottom right corner of the frame.
pub fn title_cells(t: &FrameTemplate, frame: (f32, f32, f32, f32)) -> Vec<Cell> {
    let rows = rows(t.title);
    let (_, y0, x1, _) = frame;
    let w = t.title_w.min(frame.2 - frame.0);
    let col = w / 4.0;
    let x_start = x1 - w;
    let mut out = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let top = y0 + (rows.len() - r) as f32 * t.row_mm;
        let bottom = top - t.row_mm;
        let mut x = x_start;
        for &(label, key, span) in row.iter() {
            let x2 = x + col * f32::from(span);
            out.push(Cell { rect: (x, bottom, x2, top), label, key });
            x = x2;
        }
    }
    out
}

/// Positions (page mm along the side) of the field dividers and label centres for one side of
/// the frame from `a` to `b`.
pub fn zone_marks(a: f32, b: f32, target: f32) -> (Vec<f32>, Vec<f32>) {
    let n = zone_count(b - a, target);
    let step = (b - a) / n as f32;
    let dividers = (1..n).map(|i| a + i as f32 * step).collect();
    let centres = (0..n).map(|i| a + (i as f32 + 0.5) * step).collect();
    (dividers, centres)
}

/// Frame `t` for a page of `size` mm as shapes (for the export to Visio, where it becomes a
/// background page): the same lines, marks, texts and title block the canvas paints. `label`
/// gives the text of a label id.
pub fn frame_shapes(t: &FrameTemplate, size: (f32, f32), props: &DocProps, info: &PageInfo, label: &dyn Fn(&str) -> String) -> Vec<crate::shapes::Shape> {
    use crate::shapes::{Kind, Shape};
    use crate::style::{Dash, HAlign, MM_PER_PT, VAlign};
    let mut out: Vec<Shape> = Vec::new();
    let Some((x0, y0, x1, y1)) = t.frame_rect(size) else { return out };
    let outer = t.outer_rect(size).unwrap_or((x0, y0, x1, y1));
    let ink = [30, 30, 30];
    let mut id = 0u64;
    let mut next = || {
        id += 1;
        id
    };
    let f = |v: f32| f64::from(v);
    let rect = |out: &mut Vec<Shape>, id: u64, a: (f32, f32), b: (f32, f32), w: f64, fill: bool| {
        let mut s = Shape::from_drag(id, Kind::Rect, (f(a.0), f(a.1)), (f(b.0), f(b.1)));
        s.style.fill = fill.then_some([255, 255, 255]);
        s.style.line = Some(ink);
        s.style.line_w = w;
        out.push(s);
    };
    let line = |out: &mut Vec<Shape>, id: u64, a: (f32, f32), b: (f32, f32), w: f64, dash: Dash| {
        let mut s = Shape::line(id, (f(a.0), f(a.1)), (f(b.0), f(b.1)));
        s.style.line = Some(ink);
        s.style.line_w = w;
        s.style.dash = dash;
        out.push(s);
    };
    // Text anchored at `p`: `ax` −1 left, 0 centre, 1 right; `ay` −1 bottom, 0 centre, 1 top.
    let text = |out: &mut Vec<Shape>, id: u64, p: (f32, f32), txt: &str, mm: f32, ax: i8, ay: i8, angle: f64| {
        if txt.trim().is_empty() || mm <= 0.0 {
            return;
        }
        let mm = f64::from(mm);
        let longest = txt.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
        let (w, h) = (longest * mm * 0.6 + 1.0, txt.lines().count().max(1) as f64 * mm * 1.3);
        let c = (f(p.0) - f64::from(ax) * w / 2.0, f(p.1) - f64::from(ay) * h / 2.0);
        let mut s = Shape::from_drag(id, Kind::Text, (c.0 - w / 2.0, c.1 - h / 2.0), (c.0 + w / 2.0, c.1 + h / 2.0));
        s.style.fill = None;
        s.style.line = None;
        s.style.text.size_pt = mm / MM_PER_PT;
        s.style.text.color = ink;
        s.style.text.margin = 0.0;
        s.style.text.wrap = false;
        s.style.text.halign = match ax {
            -1 => HAlign::Left,
            1 => HAlign::Right,
            _ => HAlign::Center,
        };
        s.style.text.valign = match ay {
            -1 => VAlign::Bottom,
            1 => VAlign::Top,
            _ => VAlign::Middle,
        };
        s.text = txt.to_string();
        if angle.abs() > 1e-9 {
            let pin = s.pin;
            s.angle = angle;
            s.pin = pin;
        }
        out.push(s);
    };
    let (thick, thin) = (f64::from(t.line_mm), 0.25);
    let band = t.band_mm;
    if band > 0.05 {
        rect(&mut out, next(), (outer.0, outer.1), (outer.2, outer.3), thin, false);
    }
    rect(&mut out, next(), (x0, y0), (x1, y1), thick, false);
    if t.zones && band > 0.5 {
        let (dx, cx) = zone_marks(x0, x1, t.zone_mm);
        for x in dx {
            line(&mut out, next(), (x, y1), (x, outer.3), thin, Dash::Solid);
            line(&mut out, next(), (x, y0), (x, outer.1), thin, Dash::Solid);
        }
        for (i, x) in cx.iter().enumerate() {
            let n = (i + 1).to_string();
            text(&mut out, next(), (*x, (y1 + outer.3) / 2.0), &n, t.text_mm, 0, 0, 0.0);
            text(&mut out, next(), (*x, (y0 + outer.1) / 2.0), &n, t.text_mm, 0, 0, 0.0);
        }
        let (dy, cy) = zone_marks(y0, y1, t.zone_mm);
        for y in dy {
            line(&mut out, next(), (x0, y), (outer.0, y), thin, Dash::Solid);
            line(&mut out, next(), (x1, y), (outer.2, y), thin, Dash::Solid);
        }
        for (i, y) in cy.iter().rev().enumerate() {
            let l = zone_letter(i);
            text(&mut out, next(), ((x0 + outer.0) / 2.0, *y), &l, t.text_mm, 0, 0, 0.0);
            text(&mut out, next(), ((x1 + outer.2) / 2.0, *y), &l, t.text_mm, 0, 0, 0.0);
        }
    }
    let (w, h) = size;
    if t.center_marks {
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        line(&mut out, next(), (mx, h), (mx, y1 - 5.0), 0.7, Dash::Solid);
        line(&mut out, next(), (mx, 0.0), (mx, y0 + 5.0), 0.7, Dash::Solid);
        line(&mut out, next(), (0.0, my), (x0 + 5.0, my), 0.7, Dash::Solid);
        line(&mut out, next(), (w, my), (x1 - 5.0, my), 0.7, Dash::Solid);
    }
    let (fx, fy) = fold_lines(t.fold, w, h);
    for x in fx {
        line(&mut out, next(), (x, h), (x, h - 8.0), 0.5, Dash::Dotted);
        line(&mut out, next(), (x, 0.0), (x, 8.0), 0.5, Dash::Dotted);
    }
    for y in fy {
        line(&mut out, next(), (0.0, y), (8.0, y), 0.5, Dash::Dotted);
        line(&mut out, next(), (w, y), (w - 8.0, y), 0.5, Dash::Dotted);
    }
    if !t.zones {
        let room = t.text_mm * 1.8;
        let header = fill(&t.header, props, info);
        let footer = fill(&t.footer, props, info);
        let hy = if h - outer.3 >= room { (outer.3 + h) / 2.0 } else { y1 - room / 2.0 };
        let fy = if outer.1 >= room { outer.1 / 2.0 } else { y0 + room / 2.0 };
        text(&mut out, next(), ((x0 + x1) / 2.0, hy), &header, t.text_mm, 0, 0, 0.0);
        text(&mut out, next(), ((x0 + x1) / 2.0, fy), &footer, t.text_mm, 0, 0, 0.0);
    }
    let cells = title_cells(t, (x0, y0, x1, y1));
    let mut title_left = x1;
    if !cells.is_empty() {
        let x_min = cells.iter().map(|c| c.rect.0).fold(f32::INFINITY, f32::min);
        let y_max = cells.iter().map(|c| c.rect.3).fold(f32::NEG_INFINITY, f32::max);
        title_left = x_min;
        rect(&mut out, next(), (x_min, y0), (x1, y_max), thick, true);
        for c in &cells {
            rect(&mut out, next(), (c.rect.0, c.rect.1), (c.rect.2, c.rect.3), thin, false);
            text(&mut out, next(), (c.rect.0 + 1.0, c.rect.3 - 1.0), &label(c.label), t.text_mm * 0.7, -1, 1, 0.0);
            text(&mut out, next(), (c.rect.0 + 1.0, c.rect.1 + 1.0), &field_value(c.key, props, info), t.text_mm * 1.3, -1, -1, 0.0);
        }
    }
    let notice = props.notice.trim();
    if !notice.is_empty() && t.notice_mm > 0.0 {
        match t.notice {
            NoticePos::LeftUp => text(&mut out, next(), ((outer.0 / 2.0).max(x0 + 2.0).min(x0 + 2.0), (y0 + y1) / 2.0), notice, t.notice_mm, 0, 0, 90.0),
            NoticePos::LeftDown => text(&mut out, next(), ((outer.0 / 2.0).max(x0 + 2.0).min(x0 + 2.0), (y0 + y1) / 2.0), notice, t.notice_mm, 0, 0, -90.0),
            NoticePos::BottomLeft => {
                let _ = title_left;
                text(&mut out, next(), (x0 + 2.0, y0 + 2.0), notice, t.notice_mm, -1, -1, 0.0);
            }
            NoticePos::None => {}
        }
    }
    out
}

/// Title block labels in German and English (the shipped stencil is made without the
/// interface texts).
const LABELS: &[(&str, &str, &str)] = &[
    ("tb.scale", "Maßstab", "Scale"),
    ("tb.sheet", "Blatt", "Sheet"),
    ("prop.title", "Titel", "Title"),
    ("prop.subtitle", "Untertitel", "Supplementary title"),
    ("prop.number", "Zeichnungsnummer", "Drawing number"),
    ("prop.project", "Projekt", "Project"),
    ("prop.author", "Erstellt durch", "Created by"),
    ("prop.approved", "Genehmigt von", "Approved by"),
    ("prop.checker", "Geprüft von", "Checked by"),
    ("prop.organisation", "Organisation", "Organisation"),
    ("prop.department", "Verantwortliche Abteilung", "Responsible department"),
    ("prop.techref", "Technische Referenz", "Technical reference"),
    ("prop.doctype", "Dokumentenart", "Document type"),
    ("prop.status", "Dokumentenstatus", "Document status"),
    ("prop.revision", "Änderung", "Revision"),
    ("prop.date", "Ausgabedatum", "Date of issue"),
    ("prop.language", "Sprache", "Language"),
    ("prop.owner", "Rechtlicher Eigentümer", "Legal owner"),
    ("prop.classification", "Klassifizierung", "Classification"),
    ("prop.author_date", "Erstellt am", "Created on"),
    ("prop.checker_date", "Geprüft am", "Checked on"),
    ("prop.approved_date", "Genehmigt am", "Approved on"),
    ("fld.pagename", "Seitenname", "Page name"),
    ("fld.pageno", "Seitennummer", "Page number"),
    ("fld.pages", "Seitenanzahl", "Number of pages"),
    ("fld.format", "Blattformat", "Sheet size"),
    ("fld.filename", "Dateiname", "File name"),
];

fn label_text(id: &str, english: bool) -> String {
    LABELS.iter().find(|l| l.0 == id).map(|l| if english { l.2 } else { l.1 }).unwrap_or(id).to_string()
}

/// The formula of a title block label: its German or English text, by the drawing's language.
pub fn lang_formula(id: &str) -> String {
    let (de, en) = LABELS.iter().find(|l| l.0 == id).map_or((id, id), |l| (l.1, l.2));
    format!("LANG(\"{}\"; \"{}\")", de.replace('"', "\"\""), en.replace('"', "\"\""))
}

/// The formula of title block field `key`: a page value or a drawing property.
pub fn field_formula(key: &str) -> String {
    match key {
        "scale" | "sheet" | "pagename" | "pageno" | "pages" | "format" => format!("PAGEPROPERTY(\"{key}\")"),
        _ => format!("DOCPROPERTY(\"{key}\")"),
    }
}

/// A text shape from `a` to `b` (page mm), `mm` high letters, aligned left/bottom or left/top.
fn cell_text(a: (f64, f64), b: (f64, f64), mm: f64, top: bool) -> crate::shapes::Shape {
    use crate::shapes::{Kind, Shape};
    use crate::style::{HAlign, MM_PER_PT, VAlign};
    let mut s = Shape::from_drag(0, Kind::Text, a, b);
    s.style.fill = None;
    s.style.line = None;
    s.style.text.font = "Arial".into();
    s.style.text.size_pt = mm / MM_PER_PT;
    s.style.text.color = [30, 30, 30];
    s.style.text.margin = 0.0;
    s.style.text.wrap = false;
    s.style.text.halign = HAlign::Left;
    s.style.text.valign = if top { VAlign::Top } else { VAlign::Bottom };
    s
}

/// A title block as one group shape (bottom right corner at (0, 0)): cells with their labels
/// and fields for the drawing properties, docked bottom right and protected against moving,
/// sizing and turning.
pub fn title_block(kind: TitleKind, english: bool) -> Option<crate::shapes::Shape> {
    use crate::shapes::{Kind, Shape};
    let t = FrameTemplate { title: kind, ..FrameTemplate::default() };
    let w = t.title_w;
    let cells = title_cells(&t, (-w, 0.0, 0.0, 1000.0));
    if cells.is_empty() {
        return None;
    }
    let f = |v: f32| f64::from(v);
    let ink = [30, 30, 30];
    let top = cells.iter().map(|c| c.rect.3).fold(0.0f32, f32::max);
    let mut members = Vec::new();
    let mut outer = Shape::from_drag(0, Kind::Rect, (f(-w), 0.0), (0.0, f(top)));
    outer.style.fill = Some([255, 255, 255]);
    outer.style.line = Some(ink);
    outer.style.line_w = f64::from(t.line_mm);
    members.push(outer);
    let (small, big) = (f(t.text_mm) * 0.7, f(t.text_mm) * 1.3);
    for c in &cells {
        let (x0, y0, x1, y1) = (f(c.rect.0), f(c.rect.1), f(c.rect.2), f(c.rect.3));
        let mut r = Shape::from_drag(0, Kind::Rect, (x0, y0), (x1, y1));
        r.style.fill = None;
        r.style.line = Some(ink);
        r.style.line_w = 0.25;
        members.push(r);
        // The label follows the language of the drawing.
        let mut l = cell_text((x0 + 1.0, y1 - 1.0 - small * 1.3), (x1 - 1.0, y1 - 1.0), small, true);
        let field = crate::rich::TextField { id: 1, formula: lang_formula(c.label), format: String::new() };
        let mut text = String::new();
        l.rich.insert_field(&mut text, 0, &label_text(c.label, english), field);
        l.text = text;
        l.slot = crate::head::Slot::Label;
        members.push(l);
        let mut v = cell_text((x0 + 1.0, y0 + 1.0), (x1 - 1.0, y1 - 1.0 - small * 1.3), big, false);
        let field = crate::rich::TextField { id: 1, formula: field_formula(c.key), format: String::new() };
        let mut text = String::new();
        v.rich.insert_field(&mut text, 0, " ", field);
        v.text = text;
        v.slot = crate::head::Slot::Value;
        members.push(v);
    }
    let mut g = Shape::group(0, members);
    g.dock = Some(Dock::BottomRight);
    protect(&mut g);
    Some(g)
}

/// Protect against moving, sizing and turning (frames and shipped title blocks).
pub(crate) fn protect(s: &mut crate::shapes::Shape) {
    let l = &mut s.lock;
    (l.x, l.y, l.width, l.height, l.aspect, l.rotate) = (true, true, true, true, true, true);
}

/// A frame shape with template `t` on a page of `size` mm (it covers the page).
pub fn frame_shape(mut t: FrameTemplate, size: (f32, f32)) -> crate::shapes::Shape {
    use crate::shapes::{Kind, Shape};
    t.title = TitleKind::None;
    let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (f64::from(size.0), f64::from(size.1)));
    s.style.fill = None;
    s.style.line = None;
    s.frame = Some(Box::new(t));
    protect(&mut s);
    s
}

/// The frame templates of the shipped stencil: ISO 5457 (with fields) and a print margin.
pub fn frame_templates(english: bool) -> [FrameTemplate; 2] {
    let p = FrameTemplate::presets();
    let iso = FrameTemplate { name: if english { "Frame ISO 5457" } else { "Rahmen ISO 5457" }.into(), title: TitleKind::None, ..FrameTemplate::fresh() };
    let print = p.into_iter().nth(2).map(|t| FrameTemplate { name: if english { "Print margin" } else { "Druckrand" }.into(), ..t }).unwrap_or_default();
    [iso, print]
}

/// Master ids of the shipped frames and title blocks.
pub const MASTER_FRAME_ISO: &str = "sp.frame.iso5457";
pub const MASTER_FRAME_PRINT: &str = "sp.frame.print";
pub const MASTER_TITLE_SIMPLE: &str = "sp.title.simple";
pub const MASTER_TITLE_ISO: &str = "sp.title.iso7200";
pub const MASTER_TITLE_A3: &str = "sp.title.a3";
pub const MASTER_TITLE_LARGE: &str = "sp.title.a2";

/// The shipped stencil "Rahmen und Zeichnungsköpfe": two frames, two title blocks (up to 1.22.10 also a simple one, still made for frames from before
/// 1.10); each master
/// with its pin at (0, 0).
pub fn frame_stencil(english: bool) -> crate::stencil::Stencil {
    use crate::stencil::{Master, Stencil};
    let t = |de: &str, en: &str| if english { en.to_string() } else { de.to_string() };
    let mk = |id: &str, name: String, mut shape: crate::shapes::Shape| {
        let pin = shape.pin;
        shape.shift((-pin.0, -pin.1));
        shape.id = 0;
        Master { id: id.into(), name, shape }
    };
    let [iso, print] = frame_templates(english);
    let mut masters = vec![
        mk(MASTER_FRAME_ISO, iso.name.clone(), frame_shape(iso, (420.0, 297.0))),
        mk(MASTER_FRAME_PRINT, print.name.clone(), frame_shape(print, (297.0, 210.0))),
    ];
    if let Some(s) = title_block(TitleKind::Iso7200, english) {
        masters.push(mk(MASTER_TITLE_ISO, t("Zeichnungskopf ISO 7200", "Title block ISO 7200"), s));
    }
    masters.push(mk(MASTER_TITLE_A3, t("Zeichnungskopf A3", "Title block A3"), crate::head::title_block_a3()));
    masters.push(mk(MASTER_TITLE_LARGE, t("Zeichnungskopf A2–A0", "Title block A2–A0"), crate::head::title_block_large()));
    Stencil { name: t("Rahmen und Zeichnungsköpfe", "Frames and title blocks"), masters }
}

/// Whether `s` is or holds a logo placeholder.
pub fn has_logo(s: &crate::shapes::Shape) -> bool {
    s.logo || s.children.iter().any(has_logo)
}

/// `s` as it is shown and printed: each logo placeholder in it showing picture `id` of `px`
/// pixels (fitted into its box, centred, no fill, line or text), or nothing when `id` is empty.
pub fn put_logo(s: &mut crate::shapes::Shape, id: &str, px: (u32, u32)) {
    crate::head::logo_room(s);
    for c in &mut s.children {
        put_logo(c, id, px);
    }
    if !s.logo {
        return;
    }
    s.style.fill = None;
    s.style.line = None;
    s.style.gradient = None;
    s.style.pattern = None;
    s.text.clear();
    s.rich = Default::default();
    if id.is_empty() || px.0 == 0 || px.1 == 0 {
        s.image = None;
        return;
    }
    let k = (s.w / f64::from(px.0)).min(s.h / f64::from(px.1));
    if k.is_finite() && k > 0.0 {
        s.w = f64::from(px.0) * k;
        s.h = f64::from(px.1) * k;
    }
    s.image = Some(crate::media::Picture::new(id, px));
}

/// Keep frames and docked shapes in place on a page of `size` mm: one frame per page (the
/// newest), covering the page, at the very back; docked shapes in their corner of the frame (or
/// of the page). Whether anything moved.
pub fn fit_layout(shapes: &mut Vec<crate::shapes::Shape>, size: (f32, f32)) -> bool {
    let mut changed = false;
    let frames: Vec<usize> = shapes.iter().enumerate().filter(|(_, s)| s.frame.is_some()).map(|(i, _)| i).collect();
    if let Some(&keep) = frames.last() {
        for &i in frames.iter().rev().skip(1) {
            shapes.remove(i);
            changed = true;
        }
        let keep = keep - (frames.len() - 1);
        if keep != 0 {
            let f = shapes.remove(keep);
            shapes.insert(0, f);
            changed = true;
        }
    }
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let mut template = None;
    if let Some(f) = shapes.first_mut().filter(|s| s.frame.is_some()) {
        if !(near(f.w, w) && near(f.h, h) && near(f.pin.0, w / 2.0) && near(f.pin.1, h / 2.0) && f.angle == 0.0) {
            f.w = w;
            f.h = h;
            f.pin = (w / 2.0, h / 2.0);
            f.angle = 0.0;
            changed = true;
        }
        template = f.frame.as_deref().cloned();
    }
    let area = dock_area(template.as_ref(), size);
    for s in shapes.iter_mut() {
        let Some(d) = s.dock else { continue };
        if s.frame.is_some() {
            continue;
        }
        changed |= crate::head::fit_head(s, (area.2 - area.0, area.3 - area.1));
        let m = dock_shift(d, s.bounds(), area);
        if m.0.abs() > 1e-6 || m.1.abs() > 1e-6 {
            s.shift(m);
            changed = true;
        }
    }
    changed
}

/// The frame of a page from before 1.10 (a frame name on the page) as shapes: the frame and,
/// when it had a title block, a docked head with master id. Ids are 0.
pub fn migrate(t: &FrameTemplate, size: (f32, f32), english: bool) -> Vec<crate::shapes::Shape> {
    let mut out = vec![frame_shape(t.clone(), size)];
    let id = match t.title {
        TitleKind::None => None,
        TitleKind::Simple => Some(MASTER_TITLE_SIMPLE),
        TitleKind::Iso7200 => Some(MASTER_TITLE_ISO),
    };
    if let (Some(id), Some(mut head)) = (id, title_block(t.title, english)) {
        head.master = Some(id.to_string());
        out.push(head);
    }
    fit_layout(&mut out, size);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_read_in_both_formats() {
        for (t, d) in [
            ("2026-12-13", Some((2026, 12, 13))),
            (" 13.12.2026 ", Some((2026, 12, 13))),
            ("3.2.26", Some((2026, 2, 3))),
            ("2026-2-3", Some((2026, 2, 3))),
            ("29.02.2028", Some((2028, 2, 29))),
            ("29.02.2026", None),
            ("13.13.2026", None),
            ("26-12-13", None),
            ("1.2.026", None),
            ("KW 50", None),
            ("", None),
        ] {
            assert_eq!(read_date(t), d, "{t}");
        }
        let mut p = DocProps { author_date: "13.12.2026".into(), date: "Ausgabedatum".into(), ..DocProps::default() };
        p.tidy_dates();
        assert_eq!((p.author_date.as_str(), p.date.as_str()), ("2026-12-13", "Ausgabedatum"));
        p.date_fmt = DateFmt::De;
        p.tidy_dates();
        assert_eq!(p.author_date, "13.12.2026");
    }

    #[test]
    fn new_frames_are_plain_and_old_ones_stay() {
        let [iso, print] = frame_templates(false);
        assert_eq!((iso.margin, iso.band_mm, iso.line_mm, iso.zones, iso.center_marks, iso.fold), ([0.0; 4], 5.0, 0.7, true, false, FoldKind::None));
        assert_eq!((iso.notice, iso.text_mm), (NoticePos::None, 2.5));
        assert!(!print.zones && print.footer.contains("{title}"));
        // Values missing in an older file mean what they meant then.
        let old: FrameTemplate = serde_json::from_str(r#"{"name":"alt","v":1}"#).unwrap();
        assert!(old.fold == FoldKind::FormA && old.center_marks && old.margin == [15.0, 5.0, 5.0, 5.0], "{old:?}");
    }

    #[test]
    fn frames_fill_the_page_and_heads_dock() {
        let t = FrameTemplate::default();
        let mut shapes = migrate(&t, (420.0, 297.0), false);
        assert_eq!(shapes.len(), 2);
        let inner = t.frame_rect((420.0, 297.0)).unwrap_or_default();
        let b = shapes[1].bounds();
        assert!((b.2 - f64::from(inner.2)).abs() < 1e-6 && (b.1 - f64::from(inner.1)).abs() < 1e-6, "{b:?}");
        // A second frame replaces the first; a smaller page moves the head along.
        shapes.push(frame_shape(frame_templates(false)[1].clone(), (10.0, 10.0)));
        assert!(fit_layout(&mut shapes, (297.0, 210.0)));
        assert_eq!(shapes.iter().filter(|s| s.frame.is_some()).count(), 1);
        assert!(shapes[0].frame.is_some() && (shapes[0].w - 297.0).abs() < 1e-9);
        let inner = shapes[0].frame.as_deref().and_then(|t| t.frame_rect((297.0, 210.0))).unwrap_or_default();
        let b = shapes[1].bounds();
        assert!((b.2 - f64::from(inner.2)).abs() < 1e-6, "{b:?}");
        assert!(!fit_layout(&mut shapes, (297.0, 210.0)), "nothing more to do");
        // Hit only on the frame line (print margin: 5 mm in), not inside.
        assert!(!shapes[0].hit((150.0, 105.0), 1.0));
        assert!(shapes[0].hit((5.0, 105.0), 1.0));
        // Without a frame: the page corner, a little in.
        shapes.remove(0);
        fit_layout(&mut shapes, (297.0, 210.0));
        let b = shapes[0].bounds();
        assert!((b.2 - (297.0 - f64::from(DOCK_INSET))).abs() < 1e-6 && (b.1 - f64::from(DOCK_INSET)).abs() < 1e-6);
    }

    #[test]
    fn revision_tables_show_the_initial_and_the_newest() {
        let r = |v: &str| Revision { version: v.into(), ..Revision::default() };
        let list: Vec<Revision> = ["1", "2", "3", "4", "5"].iter().map(|v| r(v)).collect();
        let rows = |n: usize, oldest: bool| (1..=n).map(|i| revision_in_row(&list, i, n, oldest).map(|x| x.version.clone()).unwrap_or_default()).collect::<Vec<_>>();
        assert_eq!(rows(3, false), ["5", "4", "1"]);
        assert_eq!(rows(3, true), ["1", "4", "5"]);
        assert_eq!(rows(6, false), ["", "5", "4", "3", "2", "1"], "from the bottom up");
        assert_eq!(rows(6, true), ["1", "2", "3", "4", "5", ""]);
        assert_eq!(rows(1, false), ["5"]);
        assert!(revision_in_row(&list, 0, 3, false).is_none());
        assert_eq!(lang_formula("tb.sheet"), "LANG(\"Blatt\"; \"Sheet\")");
    }

    #[test]
    fn logo_placeholders_fit_the_logo() {
        use crate::shapes::{Kind, Shape};
        let mut box_ = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 10.0));
        box_.logo = true;
        let mut g = Shape::group(0, vec![box_, Shape::from_drag(0, Kind::Rect, (0.0, 20.0), (5.0, 25.0))]);
        assert!(has_logo(&g));
        let mut empty = g.clone();
        put_logo(&mut empty, "", (0, 0));
        assert!(empty.children[0].image.is_none() && empty.children[0].style.line.is_none());
        let before = g.children[0].pin;
        put_logo(&mut g, "0123456789abcdef.png", (200, 100));
        let c = &g.children[0];
        assert!(c.image.is_some());
        assert!((c.w - 20.0).abs() < 1e-9 && (c.h - 10.0).abs() < 1e-9, "fitted: {} × {}", c.w, c.h);
        assert_eq!(c.pin, before, "centred where the box was");
    }

    #[test]
    fn the_frame_stencil_has_frames_and_heads() {
        for english in [false, true] {
            let st = frame_stencil(english);
            assert_eq!(st.masters.len(), 5);
            assert!(st.masters[0].shape.frame.is_some() && st.masters[1].shape.frame.is_some());
            assert!(st.masters[2].shape.dock.is_some() && st.masters[3].shape.lock.x);
            assert!(st.masters[3].shape.leaves().iter().any(|m| m.rich.has_fields()));
            assert!(st.masters[4].shape.dock.is_some() && st.masters[4].shape.lock.x);
        }
    }

    #[test]
    fn frames_become_shapes() {
        let mut t = FrameTemplate::presets().into_iter().next().unwrap_or_default();
        t.title = TitleKind::Simple;
        let info = PageInfo { sheet: "{sheet}".into(), ..PageInfo::default() };
        let props = DocProps { title: "Netz".into(), ..DocProps::default() };
        let shapes = frame_shapes(&t, (297.0, 210.0), &props, &info, &|id| id.to_uppercase());
        assert!(shapes.len() > 5);
        assert!(shapes.iter().any(|s| s.text == "Netz"));
        assert!(shapes.iter().any(|s| s.text == "{sheet}"));
        assert!(shapes.iter().any(|s| s.text == "PROP.TITLE"));
    }

    #[test]
    fn zones_are_even_and_symmetric() {
        assert_eq!(zone_count(400.0, 50.0), 8);
        assert_eq!(zone_count(277.0, 50.0), 6);
        assert_eq!(zone_count(180.0, 50.0), 4);
        assert_eq!(zone_count(20.0, 50.0), 2);
        assert_eq!(zone_count(f32::NAN, 50.0), 2);
        let (d, c) = zone_marks(10.0, 410.0, 50.0);
        assert_eq!(d.len(), 7);
        assert_eq!(c.len(), 8);
        // Symmetric around the middle.
        assert!((d[3] - 210.0).abs() < 1e-3);
        assert!((c[0] - 35.0).abs() < 1e-3 && (c[7] - 385.0).abs() < 1e-3);
    }

    #[test]
    fn letters_skip_i_and_o() {
        assert_eq!(zone_letter(0), "A");
        assert_eq!(zone_letter(7), "H");
        assert_eq!(zone_letter(8), "J");
        assert_eq!(zone_letter(12), "N");
        assert_eq!(zone_letter(13), "P");
        assert_eq!(zone_letter(23), "Z");
        assert_eq!(zone_letter(24), "AA");
    }

    #[test]
    fn frame_and_title_block_geometry() {
        let t = FrameTemplate::default();
        let f = t.frame_rect((420.0, 297.0)).unwrap();
        assert_eq!(f, (20.0, 10.0, 410.0, 287.0));
        let cells = title_cells(&t, f);
        // Bottom right, 180 mm wide, 5 rows of 9 mm.
        let x_min = cells.iter().map(|c| c.rect.0).fold(f32::INFINITY, f32::min);
        let x_max = cells.iter().map(|c| c.rect.2).fold(0.0, f32::max);
        let y_max = cells.iter().map(|c| c.rect.3).fold(0.0, f32::max);
        assert!((x_max - 410.0).abs() < 1e-3 && (x_min - 230.0).abs() < 1e-3);
        assert!((y_max - 55.0).abs() < 1e-3);
        // Every row fills the width.
        for row in rows(TitleKind::Iso7200) {
            assert_eq!(row.iter().map(|c| u32::from(c.2)).sum::<u32>(), 4);
        }
        for row in rows(TitleKind::Simple) {
            assert_eq!(row.iter().map(|c| u32::from(c.2)).sum::<u32>(), 4);
        }
        let none = FrameTemplate { margin: [300.0, 0.0, 300.0, 0.0], ..FrameTemplate::default() };
        assert!(none.frame_rect((420.0, 297.0)).is_none());
    }

    #[test]
    fn fields_fill() {
        let props = DocProps { title: "Übersicht".into(), ..DocProps::default() };
        let info = PageInfo { sheet: "2/5".into(), ..PageInfo::default() };
        assert_eq!(fill("{title} · Blatt {sheet}", &props, &info), "Übersicht · Blatt 2/5");
        assert_eq!(fill("ohne {", &props, &info), "ohne {");
        assert_eq!(fill("{unknown}x", &props, &info), "x");
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_785), (2026, 11, 28));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(DateFmt::De.format((2026, 11, 28)), "28.11.2026");
        assert_eq!(DateFmt::Iso.format((2026, 1, 5)), "2026-01-05");
    }

    #[test]
    fn fold_marks_din_824() {
        // As in the figures of DIN 824 form A.
        assert_eq!(fold_lines(FoldKind::FormA, 420.0, 297.0), (vec![20.0, 125.0, 230.0], vec![]));
        assert_eq!(fold_lines(FoldKind::FormA, 594.0, 420.0), (vec![20.0, 210.0, 402.0], vec![297.0]));
        assert_eq!(fold_lines(FoldKind::FormA, 841.0, 594.0), (vec![20.0, 210.0, 400.0, 525.5, 651.0], vec![297.0]));
        assert_eq!(fold_lines(FoldKind::FormA, 1189.0, 841.0), (vec![20.0, 210.0, 319.5, 429.0, 619.0, 809.0, 999.0], vec![297.0, 594.0]));
        // A4 needs none.
        assert_eq!(fold_lines(FoldKind::FormA, 297.0, 210.0), (vec![], vec![]));
        // Other sizes: the second fold brings the edge back onto the 20 mm mark.
        assert_eq!(fold_lines(FoldKind::FormA, 450.0, 297.0).0, vec![20.0, 140.0, 260.0]);
        let (xs, _) = fold_lines(FoldKind::FormB, 594.0, 420.0);
        assert_eq!(xs, vec![192.0, 384.0]);
        assert_eq!(fold_lines(FoldKind::None, 841.0, 594.0), (vec![], vec![]));
    }

    #[test]
    fn old_margins_move_to_the_outer_line() {
        let mut t: FrameTemplate = serde_json::from_str(r#"{"name":"alt","margin":[20,10,10,10],"band_mm":5}"#).unwrap();
        t.sanitize();
        assert_eq!(t.margin, [15.0, 5.0, 5.0, 5.0]);
        assert_eq!(t.frame_rect((420.0, 297.0)), Some((20.0, 10.0, 410.0, 287.0)));
        let mut n = FrameTemplate::default();
        n.margin = [0.0; 4];
        n.sanitize();
        assert_eq!(n.outer_rect((420.0, 297.0)), Some((0.0, 0.0, 420.0, 297.0)));
        assert_eq!(n.frame_rect((420.0, 297.0)), Some((5.0, 5.0, 415.0, 292.0)));
    }

    #[test]
    fn json_and_sanitize() {
        let mut t: FrameTemplate = serde_json::from_str(r#"{"name":"x","line_mm":99,"zone_mm":-1}"#).unwrap();
        t.sanitize();
        assert_eq!(t.line_mm, 5.0);
        assert_eq!(t.zone_mm, 10.0);
        assert_eq!(t.title, TitleKind::Iso7200);
    }
}
