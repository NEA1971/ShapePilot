//! PostgreSQL.

use postgres::{Client, Config, NoTls, config::SslMode, error::SqlState};
use std::time::Duration;

use crate::{ColKind, Column, Conn, Fail, MAX_ROWS, NewRows, Rows, TableRef, quoted};

fn fail(e: postgres::Error) -> Fail {
    let why = std::error::Error::source(&e).map(|s| format!(": {s}")).unwrap_or_default();
    if e.code().is_some_and(|c| *c == SqlState::INVALID_PASSWORD || *c == SqlState::INVALID_AUTHORIZATION_SPECIFICATION)
        || why.contains("password missing")
    {
        return Fail::Password;
    }
    match e.as_db_error() {
        Some(d) => Fail::Other(d.message().to_string()),
        // "error connecting to server" alone says little.
        None => Fail::Other(format!("{e}{why}")),
    }
}

fn connect(c: &Conn, password: &str) -> Result<Client, Fail> {
    let mut f = Config::new();
    f.host(c.host.trim())
        .port(c.port())
        .user(c.user.trim())
        .dbname(c.database.trim())
        .application_name("ShapePilot")
        .connect_timeout(Duration::from_secs(crate::CONNECT_SECS))
        .options(&format!("-c statement_timeout={}s", crate::QUERY_SECS));
    if !password.is_empty() {
        f.password(password);
    }
    if c.tls {
        f.ssl_mode(SslMode::Require);
        f.connect(tokio_postgres_rustls::MakeRustlsConnect::new(crate::tls_config(c)?)).map_err(fail)
    } else {
        f.ssl_mode(SslMode::Disable);
        f.connect(NoTls).map_err(fail)
    }
}

pub fn test(c: &Conn, password: &str) -> Result<String, Fail> {
    let mut db = connect(c, password)?;
    let v: String = db.query_one("SELECT current_setting('server_version')", &[]).map_err(fail)?.get(0);
    Ok(format!("PostgreSQL {v}"))
}

pub fn tables(c: &Conn, password: &str) -> Result<Vec<TableRef>, Fail> {
    let mut db = connect(c, password)?;
    let v = db
        .query(
            "SELECT n.nspname::text, c.relname::text, c.relkind IN ('v','m') FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE c.relkind IN ('r','v','m','p','f') AND n.nspname NOT LIKE 'pg\\_%' AND n.nspname <> 'information_schema' \
             AND has_table_privilege(c.oid, 'SELECT') ORDER BY n.nspname <> 'public', 1, 2",
            &[],
        )
        .map_err(fail)?;
    Ok(v.iter().map(|r| TableRef { schema: r.get(0), name: r.get(1), view: r.get(2) }).collect())
}

pub fn read(c: &Conn, password: &str, from: &str) -> Result<Rows, Fail> {
    let mut db = connect(c, password)?;
    let mut t = db.build_transaction().read_only(true).start().map_err(fail)?;
    let q = t.prepare(&format!("SELECT * FROM {from}")).map_err(fail)?;
    let mut columns = Vec::new();
    let mut parts = Vec::new();
    for c in q.columns() {
        let n = quoted(c.name());
        let (kind, part) = match c.type_().name() {
            "int2" | "int4" | "int8" | "float4" | "float8" | "numeric" => (ColKind::Number, format!("{n}::text")),
            "bool" => (ColKind::Bool, format!("{n}::text")),
            "date" => (ColKind::Date, format!("to_char({n}, 'YYYY-MM-DD')")),
            "timestamp" | "timestamptz" => (ColKind::Date, format!("to_char({n}, 'YYYY-MM-DD\"T\"HH24:MI:SS')")),
            _ => (ColKind::Text, format!("{n}::text")),
        };
        columns.push(Column { name: c.name().to_string(), kind });
        parts.push(part);
    }
    if columns.is_empty() {
        return Ok(Rows::default());
    }
    let rows = t.query(&format!("SELECT {} FROM {from} LIMIT {}", parts.join(", "), MAX_ROWS + 1), &[]).map_err(fail)?;
    let rows = rows.iter().map(|r| (0..columns.len()).map(|k| r.try_get::<_, Option<String>>(k).ok().flatten()).collect()).collect();
    Ok(Rows { columns, rows, cut: false })
}

pub fn add(c: &Conn, password: &str, n: &NewRows) -> Result<usize, Fail> {
    let mut db = connect(c, password)?;
    let mut t = db.transaction().map_err(fail)?;
    let table = if n.table.schema.is_empty() { quoted(&n.table.name) } else { format!("{}.{}", quoted(&n.table.schema), quoted(&n.table.name)) };
    if n.create {
        let cols: Vec<String> = n
            .columns
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let ty = match c.kind {
                    ColKind::Text => "text",
                    ColKind::Number => "double precision",
                    ColKind::Bool => "boolean",
                    ColKind::Date if n.has_time(k) => "timestamp",
                    ColKind::Date => "date",
                };
                format!("{} {ty}{}", quoted(&c.name), if k == 0 { " PRIMARY KEY" } else { "" })
            })
            .collect();
        t.batch_execute(&format!("CREATE TABLE {table} ({})", cols.join(", "))).map_err(fail)?;
    }
    let names: Vec<String> = n.columns.iter().map(|c| quoted(&c.name)).collect();
    let probe = t.prepare(&format!("SELECT {} FROM {table} LIMIT 0", names.join(", "))).map_err(fail)?;
    // The values come as text; the server turns them into what the column holds.
    let marks: Vec<String> = probe
        .columns()
        .iter()
        .enumerate()
        .map(|(k, c)| format!("CAST(${}::text AS {}.{})", k + 1, quoted(c.type_().schema()), quoted(c.type_().name())))
        .collect();
    let q = t.prepare(&format!("INSERT INTO {table} ({}) VALUES ({})", names.join(", "), marks.join(", "))).map_err(fail)?;
    for r in &n.rows {
        let v: Vec<Option<String>> = (0..n.columns.len()).map(|k| r.get(k).cloned().flatten()).collect();
        let p: Vec<&(dyn postgres::types::ToSql + Sync)> = v.iter().map(|x| x as &(dyn postgres::types::ToSql + Sync)).collect();
        t.execute(&q, &p).map_err(fail)?;
    }
    t.commit().map_err(fail)?;
    Ok(n.rows.len())
}
