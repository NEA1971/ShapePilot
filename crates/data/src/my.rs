//! MariaDB and MySQL.

use mysql::{AccessMode, Conn as Db, OptsBuilder, Params, SslOpts, TxOpts, Value, consts::ColumnType, prelude::Queryable};
use std::time::Duration;

use crate::{Changes, ColKind, Column, Conn, Fail, MAX_ROWS, NewRows, Rows, TableRef};

fn fail(e: mysql::Error) -> Fail {
    match e {
        // Access denied for the user: another password may help.
        mysql::Error::MySqlError(e) if e.code == 1045 => Fail::Password,
        mysql::Error::MySqlError(e) => Fail::Other(e.message),
        e => Fail::of(e),
    }
}

pub fn quoted(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn connect(c: &Conn, password: &str) -> Result<Db, Fail> {
    let mut o = OptsBuilder::new()
        .ip_or_hostname(Some(c.host.trim()))
        .tcp_port(c.port())
        .db_name(Some(c.database.trim()))
        .user(Some(c.user.trim()))
        .pass(Some(password))
        .prefer_socket(false)
        .tcp_connect_timeout(Some(Duration::from_secs(crate::CONNECT_SECS)))
        .read_timeout(Some(Duration::from_secs(crate::QUERY_SECS)))
        .write_timeout(Some(Duration::from_secs(crate::QUERY_SECS)));
    if c.tls {
        let mut s = SslOpts::default();
        if !c.ca.trim().is_empty() {
            s = s.with_root_cert_path(Some(std::path::PathBuf::from(c.ca.trim())));
        }
        o = o.ssl_opts(Some(s));
    }
    Db::new(o).map_err(fail)
}

pub fn test(c: &Conn, password: &str) -> Result<String, Fail> {
    let v: Option<String> = connect(c, password)?.query_first("SELECT VERSION()").map_err(fail)?;
    let v = v.unwrap_or_default();
    Ok(if v.contains("MariaDB") { v } else { format!("MySQL {v}") })
}

pub fn tables(c: &Conn, password: &str) -> Result<Vec<TableRef>, Fail> {
    connect(c, password)?
        .query_map(
            "SELECT CONVERT(table_name USING utf8mb4), CONVERT(table_type USING utf8mb4) FROM information_schema.tables WHERE table_schema = DATABASE() ORDER BY 1",
            |(name, ty): (String, String)| TableRef { schema: String::new(), name, view: ty.contains("VIEW") },
        )
        .map_err(fail)
}

fn text(v: Value) -> Option<String> {
    match v {
        Value::NULL => None,
        Value::Bytes(b) => Some(String::from_utf8(b).unwrap_or_else(|e| cadcraft_shapes::secure::hex(e.as_bytes()))),
        Value::Int(i) => Some(i.to_string()),
        Value::UInt(i) => Some(i.to_string()),
        Value::Float(x) => Some(x.to_string()),
        Value::Double(x) => Some(x.to_string()),
        Value::Date(y, m, d, 0, 0, 0, 0) => Some(format!("{y:04}-{m:02}-{d:02}")),
        Value::Date(y, m, d, h, mi, s, _) => Some(format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}")),
        Value::Time(neg, d, h, m, s, _) => Some(format!("{}{:02}:{m:02}:{s:02}", if neg { "-" } else { "" }, d * 24 + u32::from(h))),
    }
}

pub fn read(c: &Conn, password: &str, from: &str) -> Result<Rows, Fail> {
    let mut db = connect(c, password)?;
    let mut t = db.start_transaction(TxOpts::default().set_access_mode(Some(AccessMode::ReadOnly))).map_err(fail)?;
    let mut r = t.exec_iter(format!("SELECT * FROM {from} LIMIT {}", MAX_ROWS + 1), Params::Empty).map_err(fail)?;
    let columns: Vec<Column> = r
        .columns()
        .as_ref()
        .iter()
        .map(|c| {
            use ColumnType as T;
            let kind = match c.column_type() {
                T::MYSQL_TYPE_TINY if c.column_length() == 1 => ColKind::Bool,
                T::MYSQL_TYPE_TINY
                | T::MYSQL_TYPE_SHORT
                | T::MYSQL_TYPE_INT24
                | T::MYSQL_TYPE_LONG
                | T::MYSQL_TYPE_LONGLONG
                | T::MYSQL_TYPE_FLOAT
                | T::MYSQL_TYPE_DOUBLE
                | T::MYSQL_TYPE_DECIMAL
                | T::MYSQL_TYPE_NEWDECIMAL => ColKind::Number,
                T::MYSQL_TYPE_DATE | T::MYSQL_TYPE_DATETIME | T::MYSQL_TYPE_TIMESTAMP => ColKind::Date,
                _ => ColKind::Text,
            };
            Column { name: c.name_str().into_owned(), kind }
        })
        .collect();
    let mut rows = Vec::new();
    for row in r.by_ref() {
        rows.push(row.map_err(fail)?.unwrap().into_iter().map(text).collect());
    }
    Ok(Rows { columns, rows, cut: false })
}

pub fn add(c: &Conn, password: &str, n: &NewRows) -> Result<usize, Fail> {
    let mut db = connect(c, password)?;
    let table = quoted(&n.table.name);
    if n.create {
        let cols: Vec<String> = n
            .columns
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let ty = match c.kind {
                    // A key has to have a length.
                    ColKind::Text if k == 0 => "VARCHAR(190)",
                    ColKind::Text => "TEXT",
                    ColKind::Number => "DOUBLE",
                    ColKind::Bool => "BOOLEAN",
                    ColKind::Date if n.has_time(k) => "DATETIME",
                    ColKind::Date => "DATE",
                };
                format!("{} {ty}{}", quoted(&c.name), if k == 0 { " PRIMARY KEY" } else { "" })
            })
            .collect();
        db.query_drop(format!("CREATE TABLE {table} ({}) CHARACTER SET utf8mb4", cols.join(", "))).map_err(fail)?;
    }
    let names: Vec<String> = n.columns.iter().map(|c| quoted(&c.name)).collect();
    let marks = vec!["?"; n.columns.len()];
    let sql = format!("INSERT INTO {table} ({}) VALUES ({})", names.join(", "), marks.join(", "));
    let done = (|| {
        let mut t = db.start_transaction(TxOpts::default())?;
        for r in &n.rows {
            let v: Vec<Value> = n
                .columns
                .iter()
                .enumerate()
                .map(|(k, c)| match r.get(k).cloned().flatten() {
                    None => Value::NULL,
                    Some(x) if c.kind == ColKind::Bool => Value::Int(i64::from(crate::is_true(&x))),
                    Some(x) => Value::Bytes(x.into_bytes()),
                })
                .collect();
            t.exec_drop(&sql, Params::Positional(v))?;
        }
        t.commit()
    })();
    if let Err(e) = done {
        // MySQL cannot take back the creation of a table: remove the one just made.
        if n.create {
            let _ = db.query_drop(format!("DROP TABLE {table}"));
        }
        return Err(fail(e));
    }
    Ok(n.rows.len())
}

pub fn update(c: &Conn, password: &str, ch: &Changes) -> Result<Vec<Option<String>>, Fail> {
    let mut db = connect(c, password)?;
    let about: Option<(String, Option<String>)> = db
        .exec_first(
            "SELECT CONVERT(t.table_type USING utf8mb4), CONVERT(e.transactions USING utf8mb4) FROM information_schema.tables t \
             LEFT JOIN information_schema.engines e ON e.engine = t.engine WHERE t.table_schema = DATABASE() AND t.table_name = ?",
            (&ch.table.name,),
        )
        .map_err(fail)?;
    match about {
        Some((ty, undo)) if ty == "BASE TABLE" => {
            if undo.is_none_or(|u| u != "YES") {
                return Err(Fail::NoUndo);
            }
        }
        _ => return Err(Fail::NotWritable),
    }
    let cols: Vec<(String, String, String)> = db
        .exec(
            "SELECT CONVERT(column_name USING utf8mb4), CONVERT(is_nullable USING utf8mb4), CONVERT(column_type USING utf8mb4) \
             FROM information_schema.columns WHERE table_schema = DATABASE() AND table_name = ?",
            (&ch.table.name,),
        )
        .map_err(fail)?;
    // A value that does not fit is an error, not cut to size.
    db.query_drop("SET SESSION sql_mode = CONCAT(@@sql_mode, ',STRICT_ALL_TABLES')").map_err(fail)?;
    let table = quoted(&ch.table.name);
    let key = quoted(&ch.key);
    let mut t = db.start_transaction(TxOpts::default()).map_err(fail)?;
    let mut out = Vec::new();
    for x in &ch.list {
        let col = quoted(&x.column);
        let look = format!("SELECT {col} FROM {table} WHERE {key} = ? LIMIT 2 FOR UPDATE");
        let now: Vec<Value> = t.exec(&look, (&x.key,)).map_err(fail)?;
        match now.as_slice() {
            [v] if text(v.clone()) == x.from => {}
            [_] => return Err(Fail::Changed(x.key.clone())),
            _ => return Err(Fail::Row(x.key.clone())),
        }
        let known = cols.iter().find(|c| c.0.eq_ignore_ascii_case(&x.column));
        let is = |w: &[&str]| known.is_some_and(|c| w.iter().any(|x| c.2.to_ascii_lowercase().contains(x)));
        let v = match crate::filled(&x.to, known.is_some_and(|c| c.1 == "NO"), is(&["char", "text"])) {
            None => Value::NULL,
            Some(x) if is(&["tinyint(1)"]) => Value::Int(i64::from(crate::is_true(&x))),
            Some(x) => Value::Bytes(x.into_bytes()),
        };
        t.exec_drop(format!("UPDATE {table} SET {col} = ? WHERE {key} = ?"), Params::Positional(vec![v, Value::Bytes(x.key.clone().into_bytes())])).map_err(|e| {
            let why = match fail(e) {
                Fail::Other(e) => e,
                e => format!("{e:?}"),
            };
            Fail::Refused(x.key.clone(), x.column.clone(), why)
        })?;
        let now: Option<Value> = t.exec_first(&look, (&x.key,)).map_err(fail)?;
        out.push(now.and_then(text));
    }
    t.commit().map_err(fail)?;
    Ok(out)
}
