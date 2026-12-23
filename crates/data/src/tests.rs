use super::*;

fn list() -> NewRows {
    let c = |n: &str, kind| Column { name: n.into(), kind };
    let v = |t: &str| (!t.is_empty()).then(|| t.to_string());
    NewRows {
        table: TableRef { name: "geräte \"x\"".into(), ..Default::default() },
        create: true,
        columns: vec![
            c("kennung", ColKind::Text),
            c("Hostname", ColKind::Text),
            c("Leistung", ColKind::Number),
            c("Aktiv", ColKind::Bool),
            c("Seit", ColKind::Date),
        ],
        rows: vec![vec![v("a-1"), v("cam'01"), v("12.5"), v("TRUE"), v("2026-12-23")], vec![v("a-2"), v("Übergang"), v(""), v("FALSE"), v("")]],
    }
}

/// The same for every kind of database.
fn all_of_it(c: &Conn, pw: &str) {
    let mut n = list();
    assert!(!test(c, pw).expect("answers").is_empty());
    assert_eq!(add(c, pw, &n), Ok(2));
    let t = tables(c, pw).expect("tables");
    let t = t.iter().find(|t| t.name == n.table.name).expect("the new table").clone();
    let r = read(c, pw, &Query::Table(t.clone())).expect("rows");
    let kinds: Vec<ColKind> = r.columns.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [ColKind::Text, ColKind::Text, ColKind::Number, ColKind::Bool, ColKind::Date]);
    let row = r.rows.iter().find(|r| r[0].as_deref() == Some("a-1")).expect("first");
    assert_eq!(row[1].as_deref(), Some("cam'01"));
    assert_eq!(row[2].as_deref(), Some("12.5"));
    assert!(is_true(row[3].as_deref().unwrap_or("")));
    assert_eq!(row[4].as_deref(), Some("2026-12-23"));
    let row = r.rows.iter().find(|r| r[0].as_deref() == Some("a-2")).expect("second");
    assert_eq!((row[1].as_deref(), row[2].as_deref(), row[4].as_deref()), (Some("Übergang"), None, None));
    // The same keys again: nothing is added, not even the new one before them.
    n.create = false;
    n.rows.insert(0, vec![Some("a-3".into()), None, None, None, None]);
    assert!(add(c, pw, &n).is_err());
    let q = |s: &str| read(c, pw, &Query::Sql(s.into()));
    let name = if c.kind == Kind::Mysql { my::quoted(&t.name) } else { quoted(&t.name) };
    assert_eq!(
        q(&format!("SELECT kennung AS k FROM {name} ORDER BY kennung; -- all")).map_err(|_| ()),
        Err(()),
        "a remark after the end is a second statement"
    );
    let r = q(&format!("SELECT kennung AS k FROM {name} ORDER BY kennung -- all")).expect("query");
    assert_eq!((r.columns[0].name.as_str(), r.rows.len()), ("k", 2));
    // Nothing but reading.
    assert_eq!(q(&format!("DELETE FROM {name}")), Err(Fail::NotReading));
    for bad in [
        format!("SELECT 1; DELETE FROM {name}"),
        format!("SELECT 1) AS a; DELETE FROM {name}; SELECT * FROM (SELECT 1"),
        format!("WITH d AS (DELETE FROM {name} RETURNING *) SELECT * FROM d"),
    ] {
        assert!(q(&bad).is_err(), "{bad}");
    }
    assert_eq!(read(c, pw, &Query::Table(t.clone())).expect("rows").rows.len(), 2);
    changes(c, pw, &t);
    // Making it again fails and leaves the table alone.
    assert!(add(c, pw, &list()).is_err());
    assert_eq!(read(c, pw, &Query::Table(t)).expect("rows").rows.len(), 2);
}

/// Changed cells: all or none, never over somebody else's change.
fn changes(c: &Conn, pw: &str, t: &TableRef) {
    let v = |t: &str| (!t.is_empty()).then(|| t.to_string());
    let cell = |key: &str, col: &str| {
        let r = read(c, pw, &Query::Table(t.clone())).expect("rows");
        let k = r.column(col).expect("column");
        r.rows.iter().find(|r| r[0].as_deref() == Some(key)).and_then(|r| r[k].clone())
    };
    let ch = |key: &str, col: &str, to: &str| Change { key: key.into(), column: col.into(), from: cell(key, col), to: v(to) };
    let set = |list: Vec<Change>| update(c, pw, &Changes { table: t.clone(), key: "kennung".into(), list });
    let all = vec![ch("a-1", "Hostname", "Tür \"3\" 'x'"), ch("a-1", "Leistung", "7.5"), ch("a-1", "Aktiv", "FALSE"), ch("a-1", "Seit", ""), ch("a-2", "Seit", "2027-01-17")];
    let after = set(all).expect("written");
    assert_eq!((after.len(), after[1].as_deref(), after[3].as_deref(), after[4].as_deref()), (5, Some("7.5"), None, Some("2027-01-17")));
    assert_eq!(cell("a-1", "Hostname").as_deref(), Some("Tür \"3\" 'x'"));
    assert!(!is_true(&cell("a-1", "Aktiv").unwrap_or_default()));
    assert_eq!((cell("a-1", "Seit"), cell("a-2", "Hostname").as_deref()), (None, Some("Übergang")));
    // Somebody changed the second cell meanwhile: the first is not written either.
    let old = Change { from: v("99"), ..ch("a-1", "Leistung", "1") };
    assert_eq!(set(vec![ch("a-1", "Hostname", "neu"), old]), Err(Fail::Changed("a-1".into())));
    assert_eq!(set(vec![ch("a-1", "Hostname", "neu"), Change { key: "a-9".into(), ..ch("a-1", "Hostname", "x") }]), Err(Fail::Row("a-9".into())));
    if c.kind != Kind::Sqlite {
        let r = set(vec![ch("a-1", "Hostname", "neu"), ch("a-1", "Seit", "morgen")]);
        assert!(matches!(&r, Err(Fail::Refused(k, col, why)) if k == "a-1" && col == "Seit" && !why.is_empty()), "{r:?}");
    }
    assert_eq!(cell("a-1", "Hostname").as_deref(), Some("Tür \"3\" 'x'"), "nothing of it");
    // Never the key, never a table that is not there.
    assert_eq!(set(vec![ch("a-1", "Kennung", "b")]), Err(Fail::NotWritable));
    let list = vec![ch("a-1", "Hostname", "neu")];
    assert_eq!(update(c, pw, &Changes { table: TableRef { name: "fehlt".into(), ..t.clone() }, key: "kennung".into(), list }), Err(Fail::NotWritable));
}

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sp_data_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("folder");
    d
}

#[test]
fn sqlite_files() {
    let d = dir("sqlite");
    let c = Conn { kind: Kind::Sqlite, path: d.join("a.sqlite").to_string_lossy().into(), ..Default::default() };
    assert_eq!(tables(&c, ""), Err(Fail::NoFile));
    assert!(!d.join("a.sqlite").exists(), "reading makes no file");
    // `test` needs the file: the list makes it.
    let mut first = list();
    first.table.name = "andere".into();
    assert_eq!(add(&c, "", &first), Ok(2));
    all_of_it(&c, "");
    // A view, a column that takes no NULL, and a value the table refuses.
    let db = rusqlite::Connection::open(d.join("a.sqlite")).expect("open");
    db.execute_batch("CREATE TABLE n (id INTEGER PRIMARY KEY, a TEXT NOT NULL, b REAL CHECK (b < 10)); INSERT INTO n VALUES (5,'x',1.5); CREATE VIEW w AS SELECT * FROM n").expect("made");
    let one = |table: &str, column: &str, from: &str, to: &str| {
        let list = vec![Change { key: "5".into(), column: column.into(), from: Some(from.into()), to: Some(to.into()) }];
        update(&c, "", &Changes { table: TableRef { name: table.into(), ..Default::default() }, key: "id".into(), list })
    };
    assert_eq!(one("n", "a", "x", ""), Ok(vec![Some(String::new())]));
    assert_eq!(one("n", "b", "1.5", "2"), Ok(vec![Some("2".into())]));
    assert!(matches!(one("n", "b", "2", "11"), Err(Fail::Refused(..))));
    assert_eq!(one("w", "a", "", "y"), Err(Fail::NotWritable));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn spreadsheets() {
    let d = dir("files");
    for ext in ["xlsx", "ods", "csv"] {
        let c = Conn { kind: Kind::File, path: d.join(format!("a.{ext}")).to_string_lossy().into(), ..Default::default() };
        assert_eq!(read(&c, "", &Query::Table(TableRef::default())), Err(Fail::NoFile));
        assert_eq!(add(&c, "", &list()), Ok(2));
        assert_eq!(add(&c, "", &list()), Err(Fail::FileExists));
        let r = read(&c, "", &Query::Table(TableRef::default())).expect("rows");
        assert_eq!(r.columns[2], Column { name: "Leistung".into(), kind: ColKind::Number }, "{ext}");
        assert_eq!(r.rows[0][2].as_deref(), Some("12.5"), "{ext}");
        assert_eq!(r.rows[1][2], None, "{ext}");
        assert_eq!(r.columns.iter().map(|c| c.kind).collect::<Vec<_>>()[3..], [ColKind::Bool, ColKind::Date], "{ext}");
        assert_eq!(tables(&c, "").map(|t| t.len()), Ok(1));
        assert_eq!(update(&c, "", &Changes::default()), Err(Fail::NotWritable));
    }
    let _ = std::fs::remove_dir_all(d);
}

/// "host:port:database:user:password" in an environment variable; without it nothing is tested.
fn server(var: &str, kind: Kind) -> Option<(Conn, String)> {
    let v = std::env::var(var).ok()?;
    let p: Vec<&str> = v.split(':').collect();
    Some((
        Conn { kind, host: p[0].into(), port: p[1].parse().expect("port"), database: p[2].into(), user: p[3].into(), ..Default::default() },
        p[4].to_string(),
    ))
}

fn on_server(var: &str, kind: Kind) {
    let Some((mut c, pw)) = server(var, kind) else { return };
    assert_eq!(test(&c, "falsch"), Err(Fail::Password));
    assert_eq!(test(&c, ""), Err(Fail::Password));
    all_of_it(&c, &pw);
    // Encrypted, when a certificate is given for it.
    if let Ok(ca) = std::env::var("SHAPEPILOT_TEST_CA") {
        c.host = "localhost".into();
        c.tls = true;
        assert!(matches!(test(&c, &pw), Err(Fail::Other(_))), "nobody vouches for the certificate");
        c.ca = ca;
        assert!(test(&c, &pw).is_ok(), "{:?}", test(&c, &pw));
        c.tls = false;
    }
    c.port = 1;
    assert!(matches!(test(&c, &pw), Err(Fail::Other(_))));
}

#[test]
fn postgres_server() {
    on_server("SHAPEPILOT_TEST_PG", Kind::Postgres);
}

#[test]
fn mariadb_server() {
    on_server("SHAPEPILOT_TEST_MY", Kind::Mysql);
}

#[test]
fn secrets() {
    vault::use_key([7; 32]);
    let s = vault::seal("geheim").expect("sealed");
    assert!(!s.contains("geheim"));
    assert_ne!(vault::seal("geheim").expect("sealed"), s, "never the same twice");
    assert_eq!(vault::open(&s).as_deref(), Ok("geheim"));
    assert_eq!(vault::open(""), Ok(String::new()));
    vault::use_key([8; 32]);
    assert!(vault::open(&s).is_err(), "another computer cannot read it");
    vault::use_key([7; 32]);
}

#[test]
fn column_kinds_from_values() {
    assert_eq!(guess(["1", "2.5", "-3", ""].into_iter()), ColKind::Number);
    assert_eq!(guess(["0815", "1"].into_iter()), ColKind::Text);
    assert_eq!(guess(["10.0.0.1"].into_iter()), ColKind::Text);
    assert_eq!(guess([""].into_iter()), ColKind::Text);
}

/// The real key store (needs one: set SHAPEPILOT_TEST_KEYRING).
#[test]
fn system_key_store() {
    if std::env::var("SHAPEPILOT_TEST_KEYRING").is_ok() {
        let e = keyring::Entry::new("io.github.nea1971.ShapePilot.test", "a").expect("entry");
        assert!(matches!(e.get_password(), Err(keyring::Error::NoEntry)));
        e.set_password("x").expect("kept");
        assert_eq!(keyring::Entry::new("io.github.nea1971.ShapePilot.test", "a").and_then(|e| e.get_password()).ok().as_deref(), Some("x"));
        e.delete_credential().expect("removed");
    }
}
