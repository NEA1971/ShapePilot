//! Tables for the exchange with spreadsheets: Excel (.xlsx), LibreOffice (.ods) and CSV, written
//! and read. One sheet, the first row holds the headings. Cells are texts; numbers are written as
//! numbers when they read as one.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};

use crate::visio::{Node, parse_xml};

/// Most rows and columns read.
const MAX_ROWS: usize = 100_000;
const MAX_COLS: usize = 500;

/// A table: rows of cells, the first row the headings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
}

/// A report kept in the drawing (Daten › Bericht…): which shapes, which columns, summed up by
/// one column or not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportDef {
    pub name: String,
    /// 0 the whole drawing, 1 the current page, 2 the selected shapes.
    pub scope: u8,
    /// Only copies of this master (its name); empty: all.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub master: String,
    /// Only shapes on this layer (its name); empty: all.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    /// Only shapes whose field `field` has the value `value`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub field: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub value: String,
    /// The columns: `@page`, `@id`, `@name`, `@master`, `@layers` or a field name.
    pub columns: Vec<String>,
    /// Sum up by this column (one row per value with the count and sums); empty: one row per shape.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group_by: String,
}

/// The file formats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Xlsx,
    Ods,
    Csv,
}

impl Kind {
    pub fn from_ext(ext: &str) -> Option<Kind> {
        match ext.to_ascii_lowercase().as_str() {
            "xlsx" => Some(Kind::Xlsx),
            "ods" => Some(Kind::Ods),
            "csv" | "txt" => Some(Kind::Csv),
            _ => None,
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Kind::Xlsx => "xlsx",
            Kind::Ods => "ods",
            Kind::Csv => "csv",
        }
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

/// A cell that is a plain number (written as a number).
fn as_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.len() > 30 || t.starts_with('+') || (t.starts_with('0') && t.len() > 1 && !t.starts_with("0.")) {
        return None;
    }
    t.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// Column letters of column `i` (0: A).
fn col_name(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// Column number of a cell reference like "AB12".
fn col_of(r: &str) -> Option<usize> {
    let mut n = 0usize;
    let mut any = false;
    for c in r.chars() {
        if c.is_ascii_alphabetic() {
            n = n.checked_mul(26)?.checked_add((c.to_ascii_uppercase() as u8 - b'A') as usize + 1)?;
            any = true;
        } else {
            break;
        }
    }
    any.then(|| n - 1)
}

fn zip_write(files: &[(&str, Vec<u8>, bool)]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, stored) in files {
        let m = if *stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
        let opt = zip::write::SimpleFileOptions::default().compression_method(m);
        z.start_file(*name, opt).map_err(|e| e.to_string())?;
        z.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

fn zip_read(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let f = z.by_name(name).ok()?;
    let mut b = Vec::new();
    f.take(64 * 1024 * 1024).read_to_end(&mut b).ok()?;
    String::from_utf8(b).ok()
}

/// The table as a file of kind `kind`; `sheet` names the sheet.
pub fn write(t: &Table, kind: Kind, sheet: &str) -> Result<Vec<u8>, String> {
    match kind {
        Kind::Csv => Ok(write_csv(t)),
        Kind::Xlsx => write_xlsx(t, sheet),
        Kind::Ods => write_ods(t, sheet),
    }
}

/// The table of a file of kind `kind`.
pub fn read(bytes: &[u8], kind: Kind) -> Result<Table, String> {
    let mut t = match kind {
        Kind::Csv => read_csv(bytes),
        Kind::Xlsx => read_xlsx(bytes)?,
        Kind::Ods => read_ods(bytes)?,
    };
    // Empty rows at the end and ragged rows.
    while t.rows.last().is_some_and(|r| r.iter().all(|c| c.trim().is_empty())) {
        t.rows.pop();
    }
    Ok(t)
}

/// CSV with ; (as Excel and LibreOffice expect it in German), UTF-8 with BOM.
pub fn write_csv(t: &Table) -> Vec<u8> {
    let mut o = String::from("\u{feff}");
    for r in &t.rows {
        let cells: Vec<String> = r
            .iter()
            .map(|c| {
                if c.contains([';', '"', '\n', '\r']) || c.starts_with(' ') || c.ends_with(' ') {
                    format!("\"{}\"", c.replace('"', "\"\""))
                } else {
                    c.clone()
                }
            })
            .collect();
        o.push_str(&cells.join(";"));
        o.push_str("\r\n");
    }
    o.into_bytes()
}

/// CSV with ;, , or tab between the cells (whichever the first line uses most).
pub fn read_csv(bytes: &[u8]) -> Table {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let sep = [';', ',', '\t'].into_iter().max_by_key(|s| first.matches(*s).count()).unwrap_or(';');
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() => quoted = true,
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
                if rows.len() >= MAX_ROWS {
                    break;
                }
            }
            c if c == sep => {
                if row.len() < MAX_COLS {
                    row.push(std::mem::take(&mut cell));
                } else {
                    cell.clear();
                }
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    Table { rows }
}

fn write_xlsx(t: &Table, sheet: &str) -> Result<Vec<u8>, String> {
    let sheet: String = sheet.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
    let sheet = if sheet.trim().is_empty() { "Daten".to_string() } else { sheet };
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>",
    );
    for (i, r) in t.rows.iter().enumerate() {
        s.push_str(&format!("<row r=\"{}\">", i + 1));
        for (k, c) in r.iter().enumerate() {
            let at = format!("{}{}", col_name(k), i + 1);
            match as_number(c) {
                Some(x) if i > 0 => s.push_str(&format!("<c r=\"{at}\"><v>{x}</v></c>")),
                _ if c.is_empty() => {}
                _ => s.push_str(&format!("<c r=\"{at}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", esc(c))),
            }
        }
        s.push_str("</row>");
    }
    s.push_str("</sheetData></worksheet>");
    let ct = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>";
    let wb = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
        esc(&sheet)
    );
    let wbrels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>";
    zip_write(&[
        ("[Content_Types].xml", ct.as_bytes().to_vec(), false),
        ("_rels/.rels", rels.as_bytes().to_vec(), false),
        ("xl/workbook.xml", wb.into_bytes(), false),
        ("xl/_rels/workbook.xml.rels", wbrels.as_bytes().to_vec(), false),
        ("xl/worksheets/sheet1.xml", s.into_bytes(), false),
    ])
}

/// Whether a number format of Excel shows a date (or a time): d, m, y, h or s outside quotes,
/// brackets and escapes.
fn is_date_format(code: &str) -> bool {
    let mut quoted = false;
    let mut bracket = false;
    let mut skip = false;
    for c in code.chars() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '[' => bracket = true,
            ']' => bracket = false,
            _ if bracket => {}
            '\\' | '_' | '*' => skip = true,
            // The part for negative numbers says nothing new.
            ';' => return false,
            c if matches!(c.to_ascii_lowercase(), 'd' | 'm' | 'y' | 'h' | 's' | 'j' | 't') => return true,
            _ => {}
        }
    }
    false
}

/// A day number of Excel as a date, with the time if there is one.
fn excel_date(v: &str, from_1904: bool) -> Option<String> {
    let x = v.trim().parse::<f64>().ok().filter(|x| (0.0..2_958_466.0).contains(x))?;
    let secs = ((x - x.floor()) * 86_400.0).round() as i64;
    let (day, secs) = (x.floor() as i64 + secs / 86_400, secs % 86_400);
    let time = format!("{:02}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60);
    if day == 0 && !from_1904 {
        return Some(time);
    }
    // Day 1 is 1 January 1900; Excel counts a 29 February 1900 that never was.
    let unix = if from_1904 { day - 24_107 } else { day - 25_569 + i64::from(day < 60) };
    let (y, m, d) = crate::frames::civil_from_days(unix);
    Some(if secs == 0 { format!("{y:04}-{m:02}-{d:02}") } else { format!("{y:04}-{m:02}-{d:02}T{time}") })
}

/// Which cell styles of a workbook show dates.
fn date_styles(styles: &Node) -> Vec<bool> {
    let mut own = Vec::new();
    styles.find_all("numFmt", &mut own);
    let mut xfs = Vec::new();
    styles.find_all("cellXfs", &mut xfs);
    let Some(xfs) = xfs.first() else { return Vec::new() };
    xfs.all("xf")
        .map(|x| {
            let id = x.attr("numFmtId").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            match own.iter().find(|f| f.attr("numFmtId").and_then(|v| v.parse::<u32>().ok()) == Some(id)) {
                Some(f) => f.attr("formatCode").is_some_and(is_date_format),
                None => matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58),
            }
        })
        .collect()
}

fn read_xlsx(bytes: &[u8]) -> Result<Table, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    // The first sheet of the workbook.
    let mut path = "xl/worksheets/sheet1.xml".to_string();
    if let (Some(wb), Some(rels)) = (zip_read(&mut z, "xl/workbook.xml"), zip_read(&mut z, "xl/_rels/workbook.xml.rels"))
        && let (Ok(wb), Ok(rels)) = (parse_xml(&wb), parse_xml(&rels))
    {
        let mut sheets = Vec::new();
        wb.find_all("sheet", &mut sheets);
        if let Some(id) = sheets.first().and_then(|s| s.attr("id")) {
            let mut rs = Vec::new();
            rels.find_all("Relationship", &mut rs);
            if let Some(t) = rs.iter().find(|r| r.attr("Id") == Some(id)).and_then(|r| r.attr("Target")) {
                path = match t.strip_prefix('/') {
                    Some(abs) => abs.to_string(),
                    None => format!("xl/{t}"),
                };
            }
        }
    }
    let shared: Vec<String> = zip_read(&mut z, "xl/sharedStrings.xml")
        .and_then(|x| parse_xml(&x).ok())
        .map(|n| {
            let mut si = Vec::new();
            n.find_all("si", &mut si);
            si.iter()
                .map(|s| {
                    let mut ts = Vec::new();
                    s.find_all("t", &mut ts);
                    ts.iter().map(|t| t.text()).collect::<String>()
                })
                .collect()
        })
        .unwrap_or_default();
    let dates = zip_read(&mut z, "xl/styles.xml").and_then(|x| parse_xml(&x).ok()).map(|n| date_styles(&n)).unwrap_or_default();
    let from_1904 = zip_read(&mut z, "xl/workbook.xml").and_then(|x| parse_xml(&x).ok()).is_some_and(|n| {
        let mut p = Vec::new();
        n.find_all("workbookPr", &mut p);
        p.first().and_then(|p| p.attr("date1904")).is_some_and(|v| v == "1" || v == "true")
    });
    let text = zip_read(&mut z, &path).ok_or_else(|| "no sheet".to_string())?;
    let n = parse_xml(&text)?;
    let mut rows_el = Vec::new();
    n.find_all("row", &mut rows_el);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for r in rows_el.iter().take(MAX_ROWS) {
        let want = r.attr("r").and_then(|v| v.parse::<usize>().ok()).unwrap_or(rows.len() + 1);
        while rows.len() + 1 < want && rows.len() < MAX_ROWS {
            rows.push(Vec::new());
        }
        let mut row: Vec<String> = Vec::new();
        for c in r.all("c") {
            let k = c.attr("r").and_then(col_of).unwrap_or(row.len());
            if k >= MAX_COLS {
                continue;
            }
            while row.len() < k {
                row.push(String::new());
            }
            let v = c.first("v").map(Node::text).unwrap_or_default();
            let val = match c.attr("t") {
                Some("s") => v.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default(),
                Some("inlineStr") => c.first("is").map(Node::text).unwrap_or_default(),
                Some("b") => (if v.trim() == "1" { "TRUE" } else { "FALSE" }).to_string(),
                Some("str" | "d" | "e") => v,
                _ => {
                    let date = c.attr("s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| dates.get(s)).copied().unwrap_or(false);
                    if date { excel_date(&v, from_1904).unwrap_or(v) } else { v }
                }
            };
            row.push(val);
        }
        rows.push(row);
    }
    Ok(Table { rows })
}

fn write_ods(t: &Table, sheet: &str) -> Result<Vec<u8>, String> {
    let sheet = if sheet.trim().is_empty() { "Daten" } else { sheet };
    let mut c = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\"><office:body><office:spreadsheet>",
    );
    c.push_str(&format!("<table:table table:name=\"{}\">", esc(sheet)));
    for (i, r) in t.rows.iter().enumerate() {
        c.push_str("<table:table-row>");
        for v in r {
            match as_number(v) {
                Some(x) if i > 0 => c.push_str(&format!(
                    "<table:table-cell office:value-type=\"float\" office:value=\"{x}\"><text:p>{}</text:p></table:table-cell>",
                    esc(v)
                )),
                _ if v.is_empty() => c.push_str("<table:table-cell/>"),
                _ => {
                    c.push_str("<table:table-cell office:value-type=\"string\">");
                    for line in v.split('\n') {
                        c.push_str(&format!("<text:p>{}</text:p>", esc(line)));
                    }
                    c.push_str("</table:table-cell>");
                }
            }
        }
        c.push_str("</table:table-row>");
    }
    c.push_str("</table:table></office:spreadsheet></office:body></office:document-content>");
    let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.spreadsheet\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>";
    zip_write(&[
        ("mimetype", b"application/vnd.oasis.opendocument.spreadsheet".to_vec(), true),
        ("META-INF/manifest.xml", manifest.as_bytes().to_vec(), false),
        ("content.xml", c.into_bytes(), false),
    ])
}

fn ods_cell_text(c: &Node) -> String {
    if c.attr("value-type") == Some("float")
        && let Some(v) = c.attr("value")
    {
        return v.to_string();
    }
    if c.attr("value-type") == Some("boolean")
        && let Some(v) = c.attr("boolean-value")
    {
        return (if v == "true" { "TRUE" } else { "FALSE" }).to_string();
    }
    if let Some(v) = c.attr("date-value") {
        return v.to_string();
    }
    c.all("p").map(Node::text).collect::<Vec<_>>().join("\n")
}

fn read_ods(bytes: &[u8]) -> Result<Table, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let text = zip_read(&mut z, "content.xml").ok_or_else(|| "no content".to_string())?;
    let n = parse_xml(&text)?;
    let mut tables = Vec::new();
    n.find_all("table", &mut tables);
    let Some(tb) = tables.first() else { return Ok(Table::default()) };
    let mut rows_el = Vec::new();
    tb.find_all("table-row", &mut rows_el);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for r in rows_el {
        let mut row: Vec<String> = Vec::new();
        for c in r.kids().filter(|k| k.name == "table-cell" || k.name == "covered-table-cell") {
            let rep = c.attr("number-columns-repeated").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, MAX_COLS);
            let v = ods_cell_text(c);
            for _ in 0..rep {
                if row.len() < MAX_COLS {
                    row.push(v.clone());
                }
            }
        }
        while row.last().is_some_and(String::is_empty) {
            row.pop();
        }
        let rep = r.attr("number-rows-repeated").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 1000);
        // Many empty rows at the end of a sheet are not rows.
        let rep = if row.is_empty() { rep.min(1) } else { rep };
        for _ in 0..rep {
            if rows.len() < MAX_ROWS {
                rows.push(row.clone());
            }
        }
    }
    Ok(Table { rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_of_excel() {
        for (c, yes) in [("dd.mm.yyyy", true), ("[$-407]d. mmmm yyyy", true), ("0.00\"kW mit d\"", false), ("#,##0.00", false), ("[Red]0;-0", false), ("hh:mm", true), ("0\\d", false)] {
            assert_eq!(is_date_format(c), yes, "{c}");
        }
        assert_eq!(excel_date("46379", false).as_deref(), Some("2026-12-23"));
        assert_eq!(excel_date("46379.5", false).as_deref(), Some("2026-12-23T12:00:00"));
        assert_eq!(excel_date("1", false).as_deref(), Some("1900-01-01"));
        assert_eq!(excel_date("44917", true).as_deref(), Some("2026-12-23"));
        assert_eq!(excel_date("0.75", false).as_deref(), Some("18:00:00"));
    }

    fn sample() -> Table {
        Table {
            rows: vec![
                vec!["Seite".into(), "ID".into(), "Hostname".into(), "Leistung".into()],
                vec!["Seite-1".into(), "3".into(), "srv; \"01\"".into(), "12.5".into()],
                vec!["Seite-1".into(), "4".into(), String::new(), "007".into()],
            ],
        }
    }

    #[test]
    fn tables_go_and_come_back() {
        for k in [Kind::Csv, Kind::Xlsx, Kind::Ods] {
            let Ok(bytes) = write(&sample(), k, "Daten") else { panic!("written {k:?}") };
            let Ok(t) = read(&bytes, k) else { panic!("read {k:?}") };
            assert_eq!(t.rows[0], sample().rows[0], "{k:?}");
            assert_eq!(t.rows[1][2], "srv; \"01\"", "{k:?}");
            assert_eq!(t.rows[1][3], "12.5", "{k:?}");
            assert_eq!(t.rows[2][3], "007", "{k:?}");
        }
        assert_eq!(col_name(0), "A");
        assert_eq!(col_name(27), "AB");
        assert_eq!(col_of("AB12"), Some(27));
        let t = read_csv(b"a,b\n1,\"x\ny\"\n");
        assert_eq!(t.rows, vec![vec!["a".to_string(), "b".into()], vec!["1".into(), "x\ny".into()]]);
    }
}
