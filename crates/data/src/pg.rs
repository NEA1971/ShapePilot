//! PostgreSQL.

use postgres::{Client, Config, NoTls, config::SslMode, error::SqlState};
use std::time::Duration;

use crate::{Changes, ColKind, Column, Conn, Fail, MAX_ROWS, NewRows, Rows, TableRef, quoted};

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

fn name_of(t: &TableRef) -> String {
    if t.schema.is_empty() { quoted(&t.name) } else { format!("{}.{}", quoted(&t.schema), quoted(&t.name)) }
}

/// The kind of a column, and the expression that gives its cells as text.
fn shown(n: &str, ty: &str) -> (ColKind, String) {
    match ty {
        "int2" | "int4" | "int8" | "float4" | "float8" | "numeric" => (ColKind::Number, format!("{n}::text")),
        "bool" => (ColKind::Bool, format!("{n}::text")),
        "date" => (ColKind::Date, format!("to_char({n}, 'YYYY-MM-DD')")),
        "timestamp" | "timestamptz" => (ColKind::Date, format!("to_char({n}, 'YYYY-MM-DD\"T\"HH24:MI:SS')")),
        _ => (ColKind::Text, format!("{n}::text")),
    }
}

pub fn read(c: &Conn, password: &str, from: &str) -> Result<Rows, Fail> {
    let mut db = connect(c, password)?;
    let mut t = db.build_transaction().read_only(true).start().map_err(fail)?;
    let q = t.prepare(&format!("SELECT * FROM {from}")).map_err(fail)?;
    let mut columns = Vec::new();
    let mut parts = Vec::new();
    for c in q.columns() {
        let n = quoted(c.name());
        let (kind, part) = shown(&n, c.type_().name());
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
    let table = name_of(&n.table);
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

pub fn update(c: &Conn, password: &str, ch: &Changes) -> Result<Vec<Option<String>>, Fail> {
    let mut db = connect(c, password)?;
    let table = name_of(&ch.table);
    let is_table = db.query_opt("SELECT relkind IN ('r','p') FROM pg_class WHERE oid = to_regclass($1::text)", &[&table]).map_err(fail)?;
    if !is_table.is_some_and(|r| r.get::<_, bool>(0)) {
        return Err(Fail::NotWritable);
    }
    let not_null: Vec<String> = db
        .query("SELECT attname::text FROM pg_attribute WHERE attrelid = to_regclass($1::text) AND attnotnull AND attnum > 0", &[&table])
        .map_err(fail)?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut t = db.transaction().map_err(fail)?;
    let probe = t.prepare(&format!("SELECT * FROM {table} LIMIT 0")).map_err(fail)?;
    let find = |n: &str| probe.columns().iter().find(|c| c.name() == n).or_else(|| probe.columns().iter().find(|c| c.name().eq_ignore_ascii_case(n)));
    let missing = |n: &str| Fail::Other(format!("{n}?"));
    let k = find(&ch.key).ok_or_else(|| missing(&ch.key))?;
    let key = shown(&quoted(k.name()), k.type_().name()).1;
    let mut out = Vec::new();
    for x in &ch.list {
        let c = find(&x.column).ok_or_else(|| missing(&x.column))?;
        let name = quoted(c.name());
        let (kind, part) = shown(&name, c.type_().name());
        let look = format!("SELECT {part} FROM {table} WHERE {key} = $1 LIMIT 2 FOR UPDATE");
        let now: Vec<Option<String>> = t.query(&look, &[&x.key]).map_err(fail)?.iter().map(|r| r.get(0)).collect();
        match now.as_slice() {
            [v] if *v == x.from => {}
            [_] => return Err(Fail::Changed(x.key.clone())),
            _ => return Err(Fail::Row(x.key.clone())),
        }
        let v = crate::filled(&x.to, not_null.iter().any(|n| n == c.name()), kind == ColKind::Text);
        let set = format!(
            "UPDATE {table} SET {name} = CAST($2::text AS {}.{}) WHERE {key} = $1",
            quoted(c.type_().schema()),
            quoted(c.type_().name())
        );
        t.execute(&set, &[&x.key, &v]).map_err(|e| {
            let why = match fail(e) {
                Fail::Other(e) => e,
                e => format!("{e:?}"),
            };
            Fail::Refused(x.key.clone(), x.column.clone(), why)
        })?;
        out.push(t.query(&look, &[&x.key]).map_err(fail)?.first().and_then(|r| r.get(0)));
    }
    t.commit().map_err(fail)?;
    Ok(out)
}
