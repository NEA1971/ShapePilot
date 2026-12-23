//! Tables outside the drawing (1.21): SQLite, PostgreSQL, MariaDB/MySQL and spreadsheet files.
//! One interface for all of them: what tables there are, the rows of one, new rows, and changed
//! cells of a database table ([`update`], 1.21.2). Nothing here deletes a row, spreadsheet files are
//! never written over, and a query of the user can only read.
//!
//! [`vault`] keeps passwords encrypted; the key lies in the key store of the system.

mod files;
mod my;
mod pg;
mod sqlite;
pub mod vault;

use serde::{Deserialize, Serialize};

/// Most rows read.
pub const MAX_ROWS: usize = 20_000;
/// Seconds to wait for a server, and for a query.
const CONNECT_SECS: u64 = 8;
const QUERY_SECS: u64 = 60;

/// What a connection leads to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Sqlite,
    /// A spreadsheet file: .xlsx, .ods, .csv.
    File,
    Postgres,
    /// MariaDB and MySQL.
    Mysql,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::File, Kind::Sqlite, Kind::Postgres, Kind::Mysql];

    pub fn is_server(self) -> bool {
        matches!(self, Kind::Postgres | Kind::Mysql)
    }

    pub fn port(self) -> u16 {
        match self {
            Kind::Postgres => 5432,
            Kind::Mysql => 3306,
            _ => 0,
        }
    }
}

/// A connection, kept on this computer; a drawing knows only its name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conn {
    pub name: String,
    pub kind: Kind,
    /// The file (SQLite and spreadsheets).
    pub path: String,
    pub host: String,
    /// 0: the usual one.
    pub port: u16,
    pub database: String,
    pub user: String,
    /// Encrypted, with a certificate the system (or `ca`) vouches for.
    pub tls: bool,
    /// A certificate file (PEM) of the company's own authority.
    pub ca: String,
    /// The password as [`vault::seal`] made it; empty: none kept.
    pub sealed: String,
}

impl Conn {
    fn port(&self) -> u16 {
        if self.port == 0 { self.kind.port() } else { self.port }
    }
}

/// Why something did not work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    /// The server wants a (another) password.
    Password,
    /// The file is not there.
    NoFile,
    /// New rows cannot be added to an existing spreadsheet file, or the file exists already.
    FileExists,
    /// Only a query that reads is allowed.
    NotReading,
    /// Not a table of a database whose cells can be changed (a view, a file).
    NotWritable,
    /// The table's storage cannot take back a change that failed half way.
    NoUndo,
    /// Meanwhile another value stands where the change was to go; the key of the row.
    Changed(String),
    /// No row, or more than one, has this key.
    Row(String),
    /// The database did not take a value: key, column, what it said.
    Refused(String, String, String),
    Other(String),
}

impl Fail {
    fn of(e: impl std::fmt::Display) -> Fail {
        Fail::Other(e.to_string())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TableRef {
    /// PostgreSQL only.
    pub schema: String,
    pub name: String,
    pub view: bool,
}

/// What to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    Table(TableRef),
    Sql(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColKind {
    #[default]
    Text,
    Number,
    Bool,
    /// A day (2026-12-23), or a day with a time (2026-12-23T10:00:00).
    Date,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: ColKind,
}

/// A table as it is now. Cells are texts; `None` is NULL.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Option<String>>>,
    /// There are more than [`MAX_ROWS`].
    pub cut: bool,
}

impl Rows {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name).or_else(|| self.columns.iter().position(|c| c.name.eq_ignore_ascii_case(name)))
    }
}

/// Rows to add, in a table that is there or a new one. The first column is the key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewRows {
    pub table: TableRef,
    pub create: bool,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Option<String>>>,
}

impl NewRows {
    /// Whether a date column needs a time of day too.
    fn has_time(&self, col: usize) -> bool {
        self.rows.iter().any(|r| r.get(col).and_then(Option::as_ref).is_some_and(|v| v.contains(['T', ':'])))
    }
}

/// Another value for a cell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// The key of the row, as read.
    pub key: String,
    pub column: String,
    /// What was read there last; if something else stands there, nothing is written.
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Cells to change in a table of a database.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub table: TableRef,
    /// The key column.
    pub key: String,
    pub list: Vec<Change>,
}

/// What to put into a cell: empty text stays empty text where the column takes no NULL.
fn filled(to: &Option<String>, not_null: bool, text: bool) -> Option<String> {
    match to {
        Some(v) if !v.is_empty() => Some(v.clone()),
        _ => (not_null && text).then(String::new),
    }
}

/// Connect once; what answered (name and version).
pub fn test(c: &Conn, password: &str) -> Result<String, Fail> {
    match c.kind {
        Kind::Sqlite => sqlite::test(c),
        Kind::File => files::test(c),
        Kind::Postgres => pg::test(c, password),
        Kind::Mysql => my::test(c, password),
    }
}

/// The tables and views.
pub fn tables(c: &Conn, password: &str) -> Result<Vec<TableRef>, Fail> {
    match c.kind {
        Kind::Sqlite => sqlite::tables(c),
        Kind::File => files::tables(c),
        Kind::Postgres => pg::tables(c, password),
        Kind::Mysql => my::tables(c, password),
    }
}

/// The rows of a table or query, at most [`MAX_ROWS`].
pub fn read(c: &Conn, password: &str, q: &Query) -> Result<Rows, Fail> {
    let from = |quote: &dyn Fn(&str) -> String| match q {
        Query::Table(t) if t.schema.is_empty() => Ok(quote(&t.name)),
        Query::Table(t) => Ok(format!("{}.{}", quote(&t.schema), quote(&t.name))),
        Query::Sql(s) => Ok(format!("(\n{}\n) AS sp_q", reading(s)?)),
    };
    let mut r = match c.kind {
        Kind::Sqlite => sqlite::read(c, &from(&quoted)?)?,
        Kind::File => files::read(c)?,
        Kind::Postgres => pg::read(c, password, &from(&quoted)?)?,
        Kind::Mysql => my::read(c, password, &from(&my::quoted)?)?,
    };
    if r.rows.len() > MAX_ROWS {
        r.rows.truncate(MAX_ROWS);
        r.cut = true;
    }
    Ok(r)
}

/// Add rows, all or none; how many.
pub fn add(c: &Conn, password: &str, n: &NewRows) -> Result<usize, Fail> {
    match c.kind {
        Kind::Sqlite => sqlite::add(c, n),
        Kind::File => files::add(c, n),
        Kind::Postgres => pg::add(c, password, n),
        Kind::Mysql => my::add(c, password, n),
    }
}

/// Change cells, all or none; what stands in each cell afterwards.
pub fn update(c: &Conn, password: &str, ch: &Changes) -> Result<Vec<Option<String>>, Fail> {
    if ch.list.iter().any(|x| x.column.eq_ignore_ascii_case(&ch.key)) {
        return Err(Fail::NotWritable);
    }
    match c.kind {
        Kind::Sqlite => sqlite::update(c, ch),
        Kind::File => Err(Fail::NotWritable),
        Kind::Postgres => pg::update(c, password, ch),
        Kind::Mysql => my::update(c, password, ch),
    }
}

/// A name in SQL.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A query that only reads: one statement that starts with SELECT, WITH or VALUES. The
/// connection is opened for reading as well.
fn reading(sql: &str) -> Result<&str, Fail> {
    let s = sql.trim().trim_end_matches(|c: char| c == ';' || c.is_whitespace());
    let first: String = s.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_lowercase();
    if matches!(first.as_str(), "select" | "with" | "values") { Ok(s) } else { Err(Fail::NotReading) }
}

/// The kind of a column nothing is said about, from its values. Numbers with a leading zero
/// ("0815") are names.
fn guess<'a>(values: impl Iterator<Item = &'a str>) -> ColKind {
    let mut any = false;
    for v in values.map(str::trim).filter(|v| !v.is_empty()) {
        let zero = v.trim_start_matches('-');
        if v.len() > 30
            || v.starts_with('+')
            || (zero.starts_with('0') && zero.len() > 1 && !zero.starts_with("0."))
            || !v.parse::<f64>().is_ok_and(f64::is_finite)
        {
            return ColKind::Text;
        }
        any = true;
    }
    if any { ColKind::Number } else { ColKind::Text }
}

fn is_true(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "t" | "wahr" | "ja" | "yes")
}

/// The TLS settings for a server.
fn tls_config(c: &Conn) -> Result<rustls::ClientConfig, Fail> {
    use rustls_platform_verifier::ConfigVerifierExt;
    if c.ca.trim().is_empty() {
        // ring, whatever else is linked in.
        let _ = rustls::crypto::ring::default_provider().install_default();
        return rustls::ClientConfig::with_platform_verifier().map_err(Fail::of);
    }
    use rustls::pki_types::{CertificateDer, pem::PemObject};
    let mut roots = rustls::RootCertStore::empty();
    for cert in CertificateDer::pem_file_iter(c.ca.trim()).map_err(Fail::of)? {
        roots.add(cert.map_err(Fail::of)?).map_err(Fail::of)?;
    }
    rustls::ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
        .with_safe_default_protocol_versions()
        .map_err(Fail::of)
        .map(|b| b.with_root_certificates(roots).with_no_client_auth())
}

#[cfg(test)]
mod tests;
