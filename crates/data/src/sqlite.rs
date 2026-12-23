//! SQLite files.

use rusqlite::{Connection, OpenFlags, types::ValueRef};

use crate::{Changes, ColKind, Column, Conn, Fail, MAX_ROWS, NewRows, Rows, TableRef, quoted};

fn open(c: &Conn, write: bool, create: bool) -> Result<Connection, Fail> {
    let p = std::path::Path::new(c.path.trim());
    if !create && !p.is_file() {
        return Err(Fail::NoFile);
    }
    let mut f = if write { OpenFlags::SQLITE_OPEN_READ_WRITE } else { OpenFlags::SQLITE_OPEN_READ_ONLY } | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if create {
        f |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let db = Connection::open_with_flags(p, f).map_err(Fail::of)?;
    db.busy_timeout(std::time::Duration::from_secs(crate::CONNECT_SECS)).map_err(Fail::of)?;
    Ok(db)
}

pub fn test(c: &Conn) -> Result<String, Fail> {
    let n = tables(c)?.len();
    Ok(format!("SQLite {}: {n}", rusqlite::version()))
}

pub fn tables(c: &Conn) -> Result<Vec<TableRef>, Fail> {
    let db = open(c, false, false)?;
    let mut q = db
        .prepare("SELECT name, type FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(Fail::of)?;
    let v = q
        .query_map([], |r| Ok(TableRef { schema: String::new(), name: r.get(0)?, view: r.get::<_, String>(1)? == "view" }))
        .map_err(Fail::of)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(Fail::of)?;
    Ok(v)
}

fn text(v: rusqlite::Result<ValueRef<'_>>) -> Option<String> {
    match v {
        Ok(ValueRef::Integer(i)) => Some(i.to_string()),
        Ok(ValueRef::Real(x)) => Some(x.to_string()),
        Ok(ValueRef::Text(t)) => Some(String::from_utf8_lossy(t).into_owned()),
        Ok(ValueRef::Blob(b)) => Some(cadcraft_shapes::secure::hex(b)),
        _ => None,
    }
}

/// A text as the value a column of this kind holds.
fn value(v: Option<String>, kind: ColKind) -> rusqlite::types::Value {
    use rusqlite::types::Value;
    match (v, kind) {
        (None, _) => Value::Null,
        (Some(x), ColKind::Bool) => Value::Integer(i64::from(crate::is_true(&x))),
        (Some(x), ColKind::Number) => x.parse::<i64>().map(Value::Integer).or_else(|_| x.parse::<f64>().map(Value::Real)).unwrap_or(Value::Text(x)),
        (Some(x), _) => Value::Text(x),
    }
}

fn kind_of(decl: Option<&str>) -> Option<ColKind> {
    let d = decl?.to_ascii_uppercase();
    let has = |w: &[&str]| w.iter().any(|x| d.contains(x));
    Some(if has(&["BOOL"]) {
        ColKind::Bool
    } else if has(&["DATE", "TIMESTAMP"]) {
        ColKind::Date
    } else if has(&["INT", "REAL", "NUM", "DEC", "FLOA", "DOUB"]) {
        ColKind::Number
    } else {
        ColKind::Text
    })
}

pub fn read(c: &Conn, from: &str) -> Result<Rows, Fail> {
    let db = open(c, false, false)?;
    let mut q = db.prepare(&format!("SELECT * FROM {from} LIMIT {}", MAX_ROWS + 1)).map_err(Fail::of)?;
    if !q.readonly() {
        return Err(Fail::NotReading);
    }
    let decl: Vec<(String, Option<ColKind>)> = q.columns().iter().map(|c| (c.name().to_string(), kind_of(c.decl_type()))).collect();
    let mut rows: Vec<Vec<Option<String>>> = Vec::new();
    let mut r = q.query([]).map_err(Fail::of)?;
    while let Some(row) = r.next().map_err(Fail::of)? {
        rows.push(
            (0..decl.len())
                .map(|k| text(row.get_ref(k)))
                .collect(),
        );
    }
    let columns = decl
        .into_iter()
        .enumerate()
        .map(|(k, (name, d))| Column {
            name,
            kind: d.unwrap_or_else(|| crate::guess(rows.iter().filter_map(|r| r.get(k).and_then(Option::as_deref)))),
        })
        .collect();
    Ok(Rows { columns, rows, cut: false })
}

pub fn add(c: &Conn, n: &NewRows) -> Result<usize, Fail> {
    let mut db = open(c, true, n.create)?;
    let t = db.transaction().map_err(Fail::of)?;
    let table = quoted(&n.table.name);
    if n.create {
        let cols: Vec<String> = n
            .columns
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let ty = match c.kind {
                    ColKind::Text => "TEXT",
                    ColKind::Number => "REAL",
                    ColKind::Bool => "BOOLEAN",
                    ColKind::Date => "DATE",
                };
                format!("{} {ty}{}", quoted(&c.name), if k == 0 { " PRIMARY KEY" } else { "" })
            })
            .collect();
        t.execute(&format!("CREATE TABLE {table} ({})", cols.join(", ")), []).map_err(Fail::of)?;
    }
    let names: Vec<String> = n.columns.iter().map(|c| quoted(&c.name)).collect();
    let marks: Vec<String> = (1..=n.columns.len()).map(|k| format!("?{k}")).collect();
    {
        let mut q = t.prepare(&format!("INSERT INTO {table} ({}) VALUES ({})", names.join(", "), marks.join(", "))).map_err(Fail::of)?;
        for r in &n.rows {
            let v = n.columns.iter().enumerate().map(|(k, c)| value(r.get(k).cloned().flatten(), c.kind));
            q.execute(rusqlite::params_from_iter(v)).map_err(Fail::of)?;
        }
    }
    t.commit().map_err(Fail::of)?;
    Ok(n.rows.len())
}

pub fn update(c: &Conn, ch: &Changes) -> Result<Vec<Option<String>>, Fail> {
    let mut db = open(c, true, false)?;
    let is_table: bool = db
        .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [&ch.table.name], |r| r.get::<_, i64>(0))
        .map_err(Fail::of)?
        > 0;
    if !is_table {
        return Err(Fail::NotWritable);
    }
    let mut cols: Vec<(String, Option<ColKind>, bool)> = Vec::new();
    {
        let mut q = db.prepare("SELECT name, type, \"notnull\" FROM pragma_table_info(?1)").map_err(Fail::of)?;
        let mut r = q.query([&ch.table.name]).map_err(Fail::of)?;
        while let Some(row) = r.next().map_err(Fail::of)? {
            let ty: String = row.get(1).map_err(Fail::of)?;
            cols.push((row.get(0).map_err(Fail::of)?, kind_of(Some(&ty).filter(|t| !t.is_empty()).map(String::as_str)), row.get(2).map_err(Fail::of)?));
        }
    }
    let table = quoted(&ch.table.name);
    let key = quoted(&ch.key);
    let one = format!("({key} = ?1 OR CAST({key} AS TEXT) = ?1)");
    // Nobody else writes from here to the end.
    let t = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(Fail::of)?;
    let mut out = Vec::new();
    for x in &ch.list {
        let col = quoted(&x.column);
        let look = || -> Result<Vec<Option<String>>, Fail> {
            let mut q = t.prepare(&format!("SELECT {col} FROM {table} WHERE {one} LIMIT 2")).map_err(Fail::of)?;
            let mut r = q.query([&x.key]).map_err(Fail::of)?;
            let mut v = Vec::new();
            while let Some(row) = r.next().map_err(Fail::of)? {
                v.push(text(row.get_ref(0)));
            }
            Ok(v)
        };
        match look()?.as_slice() {
            [now] if *now == x.from => {}
            [_] => return Err(Fail::Changed(x.key.clone())),
            _ => return Err(Fail::Row(x.key.clone())),
        }
        let known = cols.iter().find(|c| c.0.eq_ignore_ascii_case(&x.column));
        // A column without a type: a number stays one.
        let kind = known.and_then(|c| c.1).unwrap_or_else(|| crate::guess(x.from.iter().chain(&x.to).map(String::as_str)));
        let v = value(crate::filled(&x.to, known.is_some_and(|c| c.2), kind == ColKind::Text), kind);
        t.prepare(&format!("UPDATE {table} SET {col} = ?2 WHERE {one}"))
            .and_then(|mut q| q.execute(rusqlite::params![x.key, v]))
            .map_err(|e| Fail::Refused(x.key.clone(), x.column.clone(), e.to_string()))?;
        // A trigger or the change of another row may have moved the row away.
        out.push(look()?.first().cloned().flatten());
    }
    t.commit().map_err(Fail::of)?;
    Ok(out)
}
