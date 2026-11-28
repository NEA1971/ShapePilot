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

/// A frame template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrameTemplate {
    pub name: String,
    /// Distance from the paper edge to the frame line: left, top, right, bottom (mm).
    pub margin: [f32; 4],
    /// Width of the frame line (mm).
    pub line_mm: f32,
    /// Grid reference fields along the frame.
    pub zones: bool,
    /// Wanted field length (mm); the real one divides each side evenly.
    pub zone_mm: f32,
    /// Width of the band for the field labels, outside the frame line (mm).
    pub band_mm: f32,
    /// Centring marks in the middle of each side.
    pub center_marks: bool,
    /// Text above and below the frame; fields like {title}, {sheet}, {date}.
    pub header: String,
    pub footer: String,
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
            margin: [20.0, 10.0, 10.0, 10.0],
            line_mm: 0.7,
            zones: true,
            zone_mm: 50.0,
            band_mm: 5.0,
            center_marks: true,
            header: String::new(),
            footer: String::new(),
            title: TitleKind::Iso7200,
            title_w: 180.0,
            row_mm: 9.0,
            text_mm: 2.5,
        }
    }
}

impl FrameTemplate {
    /// The templates a new library starts with.
    pub fn presets() -> Vec<FrameTemplate> {
        vec![
            FrameTemplate { name: "ISO 5457 + ISO 7200".into(), ..FrameTemplate::default() },
            FrameTemplate { name: "ISO 5457 einfach".into(), title: TitleKind::Simple, ..FrameTemplate::default() },
            FrameTemplate {
                name: "Druckrand".into(),
                margin: [5.0, 5.0, 5.0, 5.0],
                line_mm: 0.35,
                zones: false,
                center_marks: false,
                title: TitleKind::None,
                footer: "{title} · {sheet}".into(),
                ..FrameTemplate::default()
            },
        ]
    }

    /// Bring stored values into safe ranges.
    pub fn sanitize(&mut self) {
        let fin = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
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

    /// The frame rectangle (x0, y0, x1, y1) on a page of `size` mm; `None` if margins leave no room.
    pub fn frame_rect(&self, size: (f32, f32)) -> Option<(f32, f32, f32, f32)> {
        let [l, t, r, b] = self.margin;
        let (x0, y0, x1, y1) = (l, b, size.0 - r, size.1 - t);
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
}

/// The editable drawing properties: (field key, text id).
pub const PROP_FIELDS: &[(&str, &str)] = &[
    ("title", "prop.title"),
    ("subtitle", "prop.subtitle"),
    ("number", "prop.number"),
    ("project", "prop.project"),
    ("author", "prop.author"),
    ("approved", "prop.approved"),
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

impl DocProps {
    pub fn field_mut(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "title" => &mut self.title,
            "subtitle" => &mut self.subtitle,
            "number" => &mut self.number,
            "project" => &mut self.project,
            "author" => &mut self.author,
            "approved" => &mut self.approved,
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
            "department" => &self.department,
            "techref" => &self.techref,
            "doctype" => &self.doctype,
            "status" => &self.status,
            "revision" => &self.revision,
            "date" => &self.date,
            "language" => &self.language,
            "owner" => &self.owner,
            "classification" => &self.classification,
            _ => "",
        }
    }
}

/// Values that come from the page, not from the properties.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageInfo {
    pub page: String,
    pub sheet: String,
    pub scale: String,
    pub format: String,
}

/// The value of field `key`: a page value, a property, or (for a page title) the page name.
pub fn field_value(key: &str, props: &DocProps, info: &PageInfo) -> String {
    match key {
        "page" => info.page.clone(),
        "sheet" => info.sheet.clone(),
        "scale" => info.scale.clone(),
        "format" => info.format.clone(),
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn json_and_sanitize() {
        let mut t: FrameTemplate = serde_json::from_str(r#"{"name":"x","line_mm":99,"zone_mm":-1}"#).unwrap();
        t.sanitize();
        assert_eq!(t.line_mm, 5.0);
        assert_eq!(t.zone_mm, 10.0);
        assert_eq!(t.title, TitleKind::Iso7200);
    }
}
