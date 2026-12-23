//! Spreadsheet files as a table: the first sheet, the first row holds the headings.

use cadcraft_shapes::table::{self, Table};

use crate::{ColKind, Column, Conn, Fail, NewRows, Rows, TableRef};

fn kind(c: &Conn) -> Result<table::Kind, Fail> {
    let ext = std::path::Path::new(c.path.trim()).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    table::Kind::from_ext(&ext).ok_or_else(|| Fail::Other(format!(".{ext}?")))
}

fn load(c: &Conn) -> Result<Table, Fail> {
    let k = kind(c)?;
    let b = std::fs::read(c.path.trim()).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Fail::NoFile } else { Fail::of(e) })?;
    table::read(&b, k).map_err(Fail::Other)
}

fn stem(c: &Conn) -> String {
    std::path::Path::new(c.path.trim()).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

pub fn test(c: &Conn) -> Result<String, Fail> {
    load(c).map(|t| format!("{}: {}", stem(c), t.rows.len().saturating_sub(1)))
}

pub fn tables(c: &Conn) -> Result<Vec<TableRef>, Fail> {
    load(c)?;
    Ok(vec![TableRef { name: stem(c), ..Default::default() }])
}

pub fn read(c: &Conn) -> Result<Rows, Fail> {
    let t = load(c)?;
    let mut rows = t.rows.into_iter();
    let head = rows.next().unwrap_or_default();
    let width = head.len();
    let rows: Vec<Vec<Option<String>>> = rows
        .filter(|r| r.iter().any(|v| !v.trim().is_empty()))
        .map(|r| (0..width).map(|k| r.get(k).filter(|v| !v.is_empty()).cloned()).collect())
        .collect();
    // Columns without a heading are left out.
    let keep: Vec<usize> = (0..width).filter(|k| head.get(*k).is_some_and(|h| !h.trim().is_empty())).collect();
    let columns = keep
        .iter()
        .map(|k| Column {
            name: head.get(*k).map(|h| h.trim().to_string()).unwrap_or_default(),
            kind: kind_of(&rows, *k),
        })
        .collect();
    let rows = rows.into_iter().map(|r| keep.iter().map(|k| r.get(*k).cloned().flatten()).collect()).collect();
    Ok(Rows { columns, rows, cut: false })
}

/// The kind of a column from what is in it; a decimal comma counts as well.
fn kind_of(rows: &[Vec<Option<String>>], k: usize) -> ColKind {
    let v: Vec<String> = rows.iter().filter_map(|r| r.get(k).cloned().flatten()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
    let day = |v: &String| {
        let b = v.as_bytes();
        b.iter().take(10).enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() }) && (b.len() == 10 || b.len() == 19 && b.get(10) == Some(&b'T'))
    };
    if v.is_empty() {
        ColKind::Text
    } else if v.iter().all(day) {
        ColKind::Date
    } else if v.iter().all(|v| v == "TRUE" || v == "FALSE") {
        ColKind::Bool
    } else {
        let point: Vec<String> = v.iter().map(|v| v.replacen(',', ".", 1)).collect();
        crate::guess(point.iter().map(String::as_str))
    }
}

pub fn add(c: &Conn, n: &NewRows) -> Result<usize, Fail> {
    // Writing a file anew would lose its formats and formulas, so only new files are made.
    if !n.create || std::path::Path::new(c.path.trim()).exists() {
        return Err(Fail::FileExists);
    }
    let mut t = Table { rows: vec![n.columns.iter().map(|c| c.name.clone()).collect()] };
    t.rows.extend(n.rows.iter().map(|r| r.iter().map(|v| v.clone().unwrap_or_default()).collect()));
    let b = table::write(&t, kind(c)?, if n.table.name.is_empty() { "Liste" } else { &n.table.name }).map_err(Fail::Other)?;
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(c.path.trim()).map_err(Fail::of)?;
    f.write_all(&b).map_err(Fail::of)?;
    Ok(n.rows.len())
}
