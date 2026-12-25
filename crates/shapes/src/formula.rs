//! Formulas of text fields, written as in Visio with English function names: numbers, texts in
//! quotes, TRUE/FALSE; `+ - * / ^`, `&` joins texts, `= <> < > <= >=`; arguments separated by `;`
//! or `,`. References: `Prop.Name` (shape data), `Width`, `Height`, `Angle`, `PinX`, `PinY`,
//! `Data1`–`Data3`. Functions: IF, AND, OR, NOT, ROUND, INT, ABS, MIN, MAX, SUM, LEN, LEFT, RIGHT,
//! MID, UPPER, LOWER, TRIM, FORMAT, NOW, and those the caller answers (NAME, PAGENAME, …).
//!
//! Dates are seconds since 1970 (UTC).

use crate::frames::civil_from_days;

/// The value of a formula.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Str(String),
    Bool(bool),
    /// Seconds since 1 January 1970.
    Date(f64),
    /// Something went wrong: what.
    Err(String),
}

impl Value {
    /// As a number, if it is one or a text that reads as one.
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(x) => Some(*x),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            Value::Str(s) => s.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()),
            Value::Date(d) => Some(*d / 86_400.0),
            Value::Err(_) => None,
        }
    }

    pub fn truth(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Str(s) => matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "wahr" | "ja" | "yes"),
            v => v.num().is_some_and(|x| x != 0.0),
        }
    }

    /// As text without a format (numbers with up to six decimals).
    pub fn text(&self, comma: bool) -> String {
        format_value(self, "", comma)
    }
}

/// What a formula can ask its shape, page and drawing.
pub trait Env {
    /// `Prop.Name`: the shape data field `name`.
    fn prop(&self, name: &str) -> Option<Value>;
    /// `Width`, `Height`, `Angle`, `PinX`, `PinY`, and `Data1`–`Data3` for the shape data of these names.
    fn cell(&self, name: &str) -> Option<Value>;
    /// A function the formula language does not have itself (NAME, PAGENAME, …), upper case.
    fn call(&self, name: &str, args: &[Value]) -> Option<Value>;
    /// The time for NOW().
    fn now(&self) -> f64;
}

/// Longest formula and deepest nesting looked at.
const MAX_LEN: usize = 2000;
const MAX_DEPTH: usize = 48;

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Id(String),
    Op(&'static str),
    Open,
    Close,
    Sep,
}

fn tokens(src: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = src.chars().take(MAX_LEN + 1).collect();
    if c.len() > MAX_LEN {
        return Err("too long".into());
    }
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&ch) = c.get(i) {
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let a = i;
            while c.get(i).is_some_and(|x| x.is_ascii_digit() || *x == '.') {
                i += 1;
            }
            let s: String = c.get(a..i).unwrap_or(&[]).iter().collect();
            out.push(Tok::Num(s.parse::<f64>().map_err(|_| format!("number {s}"))?));
        } else if ch == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                match c.get(i) {
                    None => return Err("text without closing quote".into()),
                    Some('"') if c.get(i + 1) == Some(&'"') => {
                        s.push('"');
                        i += 2;
                    }
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some(x) => {
                        s.push(*x);
                        i += 1;
                    }
                }
            }
            out.push(Tok::Str(s));
        } else if ch.is_alphabetic() || ch == '_' {
            let a = i;
            while c.get(i).is_some_and(|x| x.is_alphanumeric() || *x == '_' || *x == '.') {
                i += 1;
            }
            out.push(Tok::Id(c.get(a..i).unwrap_or(&[]).iter().collect()));
        } else {
            let two: String = c.get(i..i + 2).unwrap_or(&[]).iter().collect();
            let op2 = ["<>", "<=", ">="].into_iter().find(|o| *o == two);
            if let Some(o) = op2 {
                out.push(Tok::Op(o));
                i += 2;
                continue;
            }
            let t = match ch {
                '(' => Tok::Open,
                ')' => Tok::Close,
                ',' | ';' => Tok::Sep,
                '+' => Tok::Op("+"),
                '-' => Tok::Op("-"),
                '*' => Tok::Op("*"),
                '/' => Tok::Op("/"),
                '^' => Tok::Op("^"),
                '&' => Tok::Op("&"),
                '=' => Tok::Op("="),
                '<' => Tok::Op("<"),
                '>' => Tok::Op(">"),
                x => return Err(format!("unknown sign {x}")),
            };
            out.push(t);
            i += 1;
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Lit(Value),
    Ref(String),
    Call(String, Vec<Expr>),
    Neg(Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
}

struct Parser {
    t: Vec<Tok>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.at)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn deeper(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH { Err("nested too deeply".into()) } else { Ok(()) }
    }

    /// Operators from loose to tight: comparison, &, + -, * /, ^.
    fn level(&mut self, k: usize) -> Result<Expr, String> {
        const LEVELS: [&[&str]; 5] = [&["=", "<>", "<", ">", "<=", ">="], &["&"], &["+", "-"], &["*", "/"], &["^"]];
        let Some(ops) = LEVELS.get(k) else { return self.unary() };
        let mut left = self.level(k + 1)?;
        while let Some(Tok::Op(o)) = self.peek() {
            let o = *o;
            if !ops.contains(&o) {
                break;
            }
            self.at += 1;
            let right = self.level(k + 1)?;
            left = Expr::Bin(o, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        self.deeper()?;
        let r = match self.peek() {
            Some(Tok::Op("-")) => {
                self.at += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(Tok::Op("+")) => {
                self.at += 1;
                self.unary()
            }
            _ => self.atom(),
        };
        self.depth -= 1;
        r
    }

    fn atom(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::Num(x)) => Ok(Expr::Lit(Value::Num(x))),
            Some(Tok::Str(s)) => Ok(Expr::Lit(Value::Str(s))),
            Some(Tok::Open) => {
                let e = self.level(0)?;
                match self.next() {
                    Some(Tok::Close) => Ok(e),
                    _ => Err("missing )".into()),
                }
            }
            Some(Tok::Id(id)) => {
                if self.peek() == Some(&Tok::Open) {
                    self.at += 1;
                    let mut args = Vec::new();
                    if self.peek() == Some(&Tok::Close) {
                        self.at += 1;
                    } else {
                        loop {
                            args.push(self.level(0)?);
                            match self.next() {
                                Some(Tok::Sep) => {}
                                Some(Tok::Close) => break,
                                _ => return Err("missing )".into()),
                            }
                        }
                    }
                    Ok(Expr::Call(id.to_ascii_uppercase(), args))
                } else {
                    match id.to_ascii_uppercase().as_str() {
                        "TRUE" => Ok(Expr::Lit(Value::Bool(true))),
                        "FALSE" => Ok(Expr::Lit(Value::Bool(false))),
                        _ => Ok(Expr::Ref(id)),
                    }
                }
            }
            Some(t) => Err(format!("unexpected {t:?}")),
            None => Err("formula ends too early".into()),
        }
    }
}

fn parse(src: &str) -> Result<Expr, String> {
    let t = tokens(src)?;
    if t.is_empty() {
        return Ok(Expr::Lit(Value::Str(String::new())));
    }
    let mut p = Parser { t, at: 0, depth: 0 };
    let e = p.level(0)?;
    if p.at < p.t.len() {
        return Err("more after the end".into());
    }
    Ok(e)
}

/// Whether `src` is a formula this module can read.
pub fn check(src: &str) -> Result<(), String> {
    parse(src).map(|_| ())
}

/// The value of formula `src` (an error value when it cannot be read or worked out).
pub fn eval(src: &str, env: &dyn Env) -> Value {
    match parse(src) {
        Ok(e) => run(&e, env, 0),
        Err(e) => Value::Err(e),
    }
}

fn run(e: &Expr, env: &dyn Env, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return Value::Err("nested too deeply".into());
    }
    let ev = |x: &Expr| run(x, env, depth + 1);
    match e {
        Expr::Lit(v) => v.clone(),
        Expr::Ref(r) => {
            let up = r.to_ascii_uppercase();
            let v = match up.strip_prefix("PROP.") {
                Some(_) => r.get(5..).and_then(|n| env.prop(n)),
                None => env.cell(&up),
            };
            v.unwrap_or_else(|| Value::Err(format!("unknown {r}")))
        }
        Expr::Neg(x) => match ev(x) {
            Value::Err(e) => Value::Err(e),
            v => v.num().map_or_else(|| Value::Err("not a number".into()), |n| Value::Num(-n)),
        },
        Expr::Bin(o, a, b) => {
            let (x, y) = (ev(a), ev(b));
            if let Value::Err(e) = &x {
                return Value::Err(e.clone());
            }
            if let Value::Err(e) = &y {
                return Value::Err(e.clone());
            }
            binary(o, &x, &y)
        }
        Expr::Call(f, args) => call(f, args, env, depth),
    }
}

fn binary(o: &str, x: &Value, y: &Value) -> Value {
    if o == "&" {
        return Value::Str(format!("{}{}", x.text(false), y.text(false)));
    }
    if matches!(o, "=" | "<>" | "<" | ">" | "<=" | ">=") {
        // Numbers as numbers, everything else as text (case ignored).
        let ord = match (x.num(), y.num()) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ => Some(x.text(false).to_lowercase().cmp(&y.text(false).to_lowercase())),
        };
        let Some(ord) = ord else { return Value::Err("cannot compare".into()) };
        use std::cmp::Ordering::{Equal, Greater, Less};
        let r = match o {
            "=" => ord == Equal,
            "<>" => ord != Equal,
            "<" => ord == Less,
            ">" => ord == Greater,
            "<=" => ord != Greater,
            _ => ord != Less,
        };
        return Value::Bool(r);
    }
    let (Some(a), Some(b)) = (x.num(), y.num()) else { return Value::Err("not a number".into()) };
    // A date plus or minus days stays a date.
    let date = |v: f64| Value::Date(v * 86_400.0);
    let r = match o {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        "/" if b == 0.0 => return Value::Err("division by 0".into()),
        "/" => a / b,
        _ => a.powf(b),
    };
    if !r.is_finite() {
        return Value::Err("not a number".into());
    }
    match (x, y, o) {
        (Value::Date(_), Value::Date(_), "-") => Value::Num(r),
        (Value::Date(_), _, "+" | "-") | (_, Value::Date(_), "+") => date(r),
        _ => Value::Num(r),
    }
}

fn call(f: &str, args: &[Expr], env: &dyn Env, depth: usize) -> Value {
    let ev = |x: &Expr| run(x, env, depth + 1);
    // IF only works out the branch it takes.
    if f == "IF" {
        let Some(c) = args.first() else { return Value::Err("IF needs a condition".into()) };
        let c = ev(c);
        if let Value::Err(e) = c {
            return Value::Err(e);
        }
        let pick = if c.truth() { args.get(1) } else { args.get(2) };
        return pick.map_or(Value::Bool(false), ev);
    }
    let v: Vec<Value> = args.iter().map(ev).collect();
    if let Some(Value::Err(e)) = v.iter().find(|x| matches!(x, Value::Err(_))) {
        return Value::Err(e.clone());
    }
    let n = |i: usize| v.get(i).and_then(Value::num);
    let s = |i: usize| v.get(i).map(|x| x.text(false)).unwrap_or_default();
    let nums = || v.iter().filter_map(Value::num).collect::<Vec<f64>>();
    let num_or = |x: Option<f64>| x.map_or_else(|| Value::Err(format!("{f}: not a number")), Value::Num);
    let count = |i: usize| n(i).map_or(0, |x| x.max(0.0).min(100_000.0) as usize);
    match f {
        "AND" => Value::Bool(v.iter().all(Value::truth)),
        "OR" => Value::Bool(v.iter().any(Value::truth)),
        "NOT" => Value::Bool(!v.first().is_some_and(Value::truth)),
        "ROUND" => {
            let k = n(1).unwrap_or(0.0).clamp(-10.0, 10.0).round() as i32;
            let p = 10f64.powi(k);
            num_or(n(0).map(|x| (x * p).round() / p))
        }
        "INT" => num_or(n(0).map(f64::floor)),
        "ABS" => num_or(n(0).map(f64::abs)),
        "MIN" => num_or(nums().into_iter().reduce(f64::min)),
        "MAX" => num_or(nums().into_iter().reduce(f64::max)),
        "SUM" => Value::Num(nums().iter().sum()),
        "LEN" => Value::Num(s(0).chars().count() as f64),
        "LEFT" => Value::Str(s(0).chars().take(if v.len() > 1 { count(1) } else { 1 }).collect()),
        "RIGHT" => {
            let t: Vec<char> = s(0).chars().collect();
            let k = if v.len() > 1 { count(1) } else { 1 }.min(t.len());
            Value::Str(t.get(t.len() - k..).unwrap_or(&[]).iter().collect())
        }
        "MID" => Value::Str(s(0).chars().skip(count(1).saturating_sub(1)).take(count(2)).collect()),
        "UPPER" => Value::Str(s(0).to_uppercase()),
        "LOWER" => Value::Str(s(0).to_lowercase()),
        "TRIM" => Value::Str(s(0).split_whitespace().collect::<Vec<_>>().join(" ")),
        "FORMAT" => Value::Str(format_value(v.first().unwrap_or(&Value::Str(String::new())), &s(1), false)),
        "NOW" => Value::Date(env.now()),
        // A colour from red, green and blue (0–255) as #rrggbb.
        "RGB" => {
            let c = |i: usize| n(i).map(|x| x.round().clamp(0.0, 255.0) as u8);
            match (c(0), c(1), c(2)) {
                (Some(r), Some(g), Some(b)) => Value::Str(format!("#{r:02x}{g:02x}{b:02x}")),
                _ => Value::Err("RGB needs three numbers".into()),
            }
        }
        _ => env.call(f, &v).unwrap_or_else(|| Value::Err(format!("unknown function {f}"))),
    }
}

/// The functions Visio knows; a formula with others is written to Visio as plain text.
const VISIO_FUNCS: [&str; 30] = [
    "IF",
    "AND",
    "OR",
    "NOT",
    "ROUND",
    "INT",
    "ABS",
    "MIN",
    "MAX",
    "SUM",
    "LEN",
    "LEFT",
    "RIGHT",
    "MID",
    "UPPER",
    "LOWER",
    "TRIM",
    "FORMAT",
    "NOW",
    "NAME",
    "ID",
    "MASTERNAME",
    "PAGENAME",
    "PAGENUMBER",
    "PAGECOUNT",
    "TITLE",
    "CREATOR",
    "SUBJECT",
    "FILENAME",
    "TRUE",
];

/// Formula `src` as Visio writes it (arguments separated by commas), or `None` when it uses
/// something Visio does not have.
pub fn to_visio(src: &str) -> Option<String> {
    let t = visio_names(tokens(src).ok()?);
    let mut out = String::new();
    for (i, k) in t.iter().enumerate() {
        match k {
            Tok::Num(x) => out.push_str(&trim_num(*x, 10, false)),
            Tok::Str(s) => {
                out.push('"');
                out.push_str(&s.replace('"', "\"\""));
                out.push('"');
            }
            Tok::Id(id) => {
                let up = id.to_ascii_uppercase();
                let is_call = t.get(i + 1) == Some(&Tok::Open);
                let ok = if is_call {
                    VISIO_FUNCS.contains(&up.as_str())
                } else {
                    up.starts_with("PROP.")
                        || matches!(up.as_str(), "WIDTH" | "HEIGHT" | "TXTWIDTH" | "TXTHEIGHT" | "ANGLE" | "PINX" | "PINY" | "DATA1" | "DATA2" | "DATA3" | "TRUE" | "FALSE")
                };
                if !ok {
                    return None;
                }
                // Shape data since 1.22.10.
                if matches!(up.as_str(), "DATA1" | "DATA2" | "DATA3") {
                    out.push_str("Prop.");
                }
                out.push_str(id);
            }
            Tok::Op(o) => out.push_str(o),
            Tok::Open => out.push('('),
            Tok::Close => out.push(')'),
            Tok::Sep => out.push(','),
        }
    }
    Some(out)
}

/// The Visio form of ShapePilot's names: `DOCPROPERTY("title")` → `TITLE()`, `PAGEPROPERTY("pagename")`
/// → `PAGENAME()`, `DATETIME("now")` → `NOW()`, `PROP("Feld")` → `Prop.Feld`, `SHAPE("width")` →
/// `Width`; what has no Visio form stays (and makes [`to_visio`] give up).
fn visio_names(t: Vec<Tok>) -> Vec<Tok> {
    let call = |n: &str| vec![Tok::Id(n.to_string()), Tok::Open, Tok::Close];
    let mut out = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        if let (Some(Tok::Id(f)), Some(Tok::Open), Some(Tok::Str(k)), Some(Tok::Close)) = (t.get(i), t.get(i + 1), t.get(i + 2), t.get(i + 3)) {
            let k = k.trim().to_ascii_lowercase();
            let new = match (f.to_ascii_uppercase().as_str(), k.as_str()) {
                ("DOCPROPERTY", "title") => Some(call("TITLE")),
                ("DOCPROPERTY", "author") => Some(call("CREATOR")),
                ("DOCPROPERTY", "subtitle") => Some(call("SUBJECT")),
                ("DOCPROPERTY", "filename") => Some(call("FILENAME")),
                ("PAGEPROPERTY", "pagename") => Some(call("PAGENAME")),
                ("PAGEPROPERTY", "pageno") => Some(call("PAGENUMBER")),
                ("PAGEPROPERTY", "pages") => Some(call("PAGECOUNT")),
                ("DATETIME", "now" | "date" | "time") => Some(call("NOW")),
                ("SHAPE", "name") => Some(call("NAME")),
                ("SHAPE", "id") => Some(call("ID")),
                ("SHAPE", "master") => Some(call("MASTERNAME")),
                ("SHAPE", "width") => Some(vec![Tok::Id("Width".into())]),
                ("SHAPE", "height") => Some(vec![Tok::Id("Height".into())]),
                ("SHAPE", "angle") => Some(vec![Tok::Id("Angle".into())]),
                ("SHAPE", "data1" | "data2" | "data3") => Some(vec![Tok::Id(format!("Prop.Data{}", &k[4..]))]),
                ("PROP", _) if !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_') => {
                    let Some(Tok::Str(orig)) = t.get(i + 2) else { break };
                    Some(vec![Tok::Id(format!("Prop.{}", orig.trim()))])
                }
                _ => None,
            };
            if let Some(n) = new {
                out.extend(n);
                i += 4;
                continue;
            }
        }
        out.push(t[i].clone());
        i += 1;
    }
    out
}

/// A number with at most `places` decimals, trailing zeros dropped.
fn trim_num(x: f64, places: usize, comma: bool) -> String {
    let s = format!("{x:.places$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    let s = if s == "-0" { "0".to_string() } else { s };
    if comma { s.replace('.', ",") } else { s }
}

/// Days since 1970 for a date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A date written "2026-12-09", "2026-12-09T08:30:00" or "09.12.2026" (also with " 08:30").
pub fn parse_date(s: &str) -> Option<f64> {
    let s = s.trim();
    let (date, time) = match s.split_once(['T', ' ']) {
        Some((d, t)) => (d, t),
        None => (s, ""),
    };
    let nums = |t: &str, sep: char| -> Option<Vec<i64>> { t.split(sep).map(|p| p.trim().parse::<i64>().ok()).collect() };
    let (y, m, d) = if date.contains('-') {
        let v = nums(date, '-')?;
        (*v.first()?, *v.get(1)?, *v.get(2)?)
    } else {
        let v = nums(date, '.')?;
        (*v.get(2)?, *v.get(1)?, *v.first()?)
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1..=9999).contains(&y) {
        return None;
    }
    let mut secs = days_from_civil(y, m as u32, d as u32) as f64 * 86_400.0;
    if !time.is_empty() {
        let v: Vec<i64> = time.trim_end_matches('Z').split(':').filter_map(|p| p.trim().split('.').next().and_then(|q| q.parse().ok())).collect();
        secs += (v.first().copied().unwrap_or(0).clamp(0, 23) * 3600
            + v.get(1).copied().unwrap_or(0).clamp(0, 59) * 60
            + v.get(2).copied().unwrap_or(0).clamp(0, 59)) as f64;
    }
    Some(secs)
}

/// Date `secs` with picture `pic` (dd, d, MM, M, yyyy, yy, HH, H, mm, ss; text in quotes as it is).
fn format_date(secs: f64, pic: &str) -> String {
    let s = secs.floor() as i64;
    let (y, mo, d) = civil_from_days(s.div_euclid(86_400));
    let t = s.rem_euclid(86_400);
    let (h, mi, se) = (t / 3600, (t % 3600) / 60, t % 60);
    let c: Vec<char> = pic.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&ch) = c.get(i) {
        let run = c.iter().skip(i).take_while(|x| **x == ch).count();
        match ch {
            '"' => {
                i += 1;
                while let Some(&x) = c.get(i) {
                    i += 1;
                    if x == '"' {
                        break;
                    }
                    out.push(x);
                }
                continue;
            }
            'y' => out.push_str(&if run >= 4 { format!("{y:04}") } else { format!("{:02}", y.rem_euclid(100)) }),
            'M' => out.push_str(&if run >= 2 { format!("{mo:02}") } else { mo.to_string() }),
            'd' => out.push_str(&if run >= 2 { format!("{d:02}") } else { d.to_string() }),
            'H' | 'h' => out.push_str(&if run >= 2 { format!("{h:02}") } else { h.to_string() }),
            'm' => out.push_str(&if run >= 2 { format!("{mi:02}") } else { mi.to_string() }),
            's' => out.push_str(&if run >= 2 { format!("{se:02}") } else { se.to_string() }),
            _ => {
                out.push(ch);
                i += 1;
                continue;
            }
        }
        i += run;
    }
    out
}

/// Whether a picture is for dates.
fn date_picture(pic: &str) -> bool {
    let p: String = {
        // Not the text in quotes.
        let mut out = String::new();
        let mut quoted = false;
        for c in pic.chars() {
            if c == '"' {
                quoted = !quoted;
            } else if !quoted {
                out.push(c);
            }
        }
        out
    };
    ["dd", "MM", "yy", "HH", "mm"].iter().any(|t| p.contains(t))
}

/// Value `v` shown with picture `pic`, as Visio's Format cell: `0`, `0.00`, `0.00" kW"`,
/// `dd.MM.yyyy`, `HH:mm`, `@` (the text); empty: as it comes. `comma`: decimal comma.
pub fn format_value(v: &Value, pic: &str, comma: bool) -> String {
    let pic = pic.trim();
    let pic = pic.strip_prefix("{{").and_then(|p| p.strip_suffix("}}")).unwrap_or(pic);
    match v {
        Value::Err(_) => "#?".into(),
        Value::Date(secs) => {
            let p = if pic.is_empty() || !date_picture(pic) {
                let t = secs.rem_euclid(86_400.0) >= 1.0;
                match (comma, t) {
                    (true, false) => "dd.MM.yyyy",
                    (true, true) => "dd.MM.yyyy HH:mm",
                    (false, false) => "yyyy-MM-dd",
                    (false, true) => "yyyy-MM-dd HH:mm",
                }
            } else {
                pic
            };
            format_date(*secs, p)
        }
        Value::Str(s) if date_picture(pic) => parse_date(s).map_or_else(|| s.clone(), |d| format_date(d, pic)),
        Value::Str(s) if pic.contains('@') => pic.replace('@', s).replace('"', ""),
        Value::Str(s) if pic.is_empty() || v.num().is_none() => s.clone(),
        Value::Bool(b) if pic.is_empty() || !pic.contains('0') => (if *b {
            if comma { "Ja" } else { "Yes" }
        } else if comma {
            "Nein"
        } else {
            "No"
        })
        .to_string(),
        _ => {
            let Some(x) = v.num() else { return v.text(comma) };
            if pic.is_empty() {
                return trim_num(x, 6, comma);
            }
            // The number part: zeros, hashes, point and comma; the rest is shown as it is.
            let c: Vec<char> = pic.chars().collect();
            let mut out = String::new();
            let mut i = 0;
            let mut done = false;
            while let Some(&ch) = c.get(i) {
                if ch == '"' {
                    i += 1;
                    while let Some(&x) = c.get(i) {
                        i += 1;
                        if x == '"' {
                            break;
                        }
                        out.push(x);
                    }
                    continue;
                }
                if !done && (ch == '0' || ch == '#') {
                    let a = i;
                    while c.get(i).is_some_and(|x| matches!(x, '0' | '#' | '.' | ',')) {
                        i += 1;
                    }
                    let part: String = c.get(a..i).unwrap_or(&[]).iter().collect();
                    let places = part.split_once('.').map_or(0, |(_, d)| d.chars().filter(|x| *x == '0' || *x == '#').count()).min(10);
                    let s = format!("{x:.places$}");
                    out.push_str(&if comma { s.replace('.', ",") } else { s });
                    done = true;
                    continue;
                }
                out.push(ch);
                i += 1;
            }
            if !done {
                out.insert_str(0, &trim_num(x, 6, comma));
            }
            out
        }
    }
}

/// Decimals and unit of a number picture as the shape data window sets them: `0.00" kW"`.
pub fn number_picture(places: usize, unit: &str) -> String {
    let mut p = String::from("0");
    if places > 0 {
        p.push('.');
        p.push_str(&"0".repeat(places.min(10)));
    }
    let unit = unit.trim().replace('"', "");
    if !unit.is_empty() {
        p.push_str(&format!("\" {unit}\""));
    }
    p
}

/// The other way round: decimals and unit of a picture (`None` when it is not one of ours).
pub fn picture_parts(pic: &str) -> Option<(usize, String)> {
    let pic = pic.trim();
    if pic.is_empty() {
        return Some((0, String::new()));
    }
    let (num, rest) = pic.split_at(pic.find('"').unwrap_or(pic.len()));
    let num = num.trim();
    if !num.starts_with('0') || !num.chars().all(|c| c == '0' || c == '.') || num.matches('.').count() > 1 {
        return None;
    }
    let places = num.split_once('.').map_or(0, |(_, d)| d.len());
    let unit = rest.trim().trim_matches('"').trim().to_string();
    Some((places, unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct E;
    impl Env for E {
        fn prop(&self, name: &str) -> Option<Value> {
            match name {
                "Anzahl" => Some(Value::Num(3.0)),
                "Leistung" => Some(Value::Num(2.5)),
                "Hostname" => Some(Value::Str("srv01".into())),
                _ => None,
            }
        }
        fn cell(&self, name: &str) -> Option<Value> {
            (name == "WIDTH").then_some(Value::Num(25.0))
        }
        fn call(&self, name: &str, _: &[Value]) -> Option<Value> {
            (name == "PAGENAME").then(|| Value::Str("Seite-1".into()))
        }
        fn now(&self) -> f64 {
            parse_date("2026-12-09T08:05:00").unwrap_or(0.0)
        }
    }

    fn t(src: &str) -> String {
        format_value(&eval(src, &E), "", true)
    }

    #[test]
    fn arithmetic_texts_and_functions() {
        assert_eq!(t("Prop.Leistung * Prop.Anzahl"), "7,5");
        assert_eq!(t("1 + 2 * 3 ^ 2"), "19");
        assert_eq!(t("-(2 - 5)"), "3");
        assert_eq!(t("Prop.Hostname & \" / \" & PAGENAME()"), "srv01 / Seite-1");
        assert_eq!(t("IF(Prop.Anzahl > 1; \"viele\"; \"eins\")"), "viele");
        assert_eq!(t("IF(Prop.Anzahl = 1, 1/0, \"ok\")"), "ok");
        assert_eq!(t("ROUND(10 / 3; 2)"), "3,33");
        assert_eq!(t("MAX(1; 7; 3) + MIN(4, 2)"), "9");
        assert_eq!(t("UPPER(LEFT(Prop.Hostname; 3))"), "SRV");
        assert_eq!(t("MID(\"abcdef\"; 2; 3)"), "bcd");
        assert_eq!(t("Width / 2"), "12,5");
        assert_eq!(t("AND(TRUE; NOT(FALSE))"), "Ja");
        assert_eq!(t("\"Er sagte \"\"Hallo\"\"\""), "Er sagte \"Hallo\"");
        assert_eq!(t("1/0"), "#?");
        assert_eq!(t("Prop.Fehlt"), "#?");
        assert_eq!(t("(1 + 2"), "#?");
        assert_eq!(t("FOO(1)"), "#?");
        assert!(check("IF(Prop.A>1;\"x\";\"y\")").is_ok());
        assert!(check("1 +").is_err());
        // Deep nesting stops instead of overflowing.
        assert_eq!(t(&format!("{}1{}", "(".repeat(200), ")".repeat(200))), "#?");
    }

    #[test]
    fn pictures_numbers_and_dates() {
        assert_eq!(format_value(&Value::Num(12.5), "0.00\" kW\"", true), "12,50 kW");
        assert_eq!(format_value(&Value::Num(12.5), "0", false), "12");
        assert_eq!(format_value(&Value::Num(0.1 + 0.2), "", false), "0.3");
        assert_eq!(number_picture(2, "kW"), "0.00\" kW\"");
        assert_eq!(picture_parts("0.00\" kW\""), Some((2, "kW".into())));
        assert_eq!(picture_parts("0"), Some((0, String::new())));
        assert_eq!(picture_parts("dd.MM.yyyy"), None);
        let now = eval("NOW()", &E);
        assert_eq!(format_value(&now, "dd.MM.yyyy", true), "09.12.2026");
        assert_eq!(format_value(&now, "HH:mm", true), "08:05");
        assert_eq!(format_value(&now, "{{yyyy-MM-dd}}", true), "2026-12-09");
        assert_eq!(format_value(&now, "", true), "09.12.2026 08:05");
        assert_eq!(format_value(&Value::Str("2026-03-01".into()), "d.M.yy", true), "1.3.26");
        assert_eq!(parse_date("09.12.2026"), parse_date("2026-12-09"));
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(format_value(&eval("NOW() + 1", &E), "dd.MM.", true), "10.12.");
    }

    #[test]
    fn visio_writing() {
        assert_eq!(to_visio("IF(Prop.Anzahl>1;\"a;b\";Width)").as_deref(), Some("IF(Prop.Anzahl>1,\"a;b\",Width)"));
        assert_eq!(to_visio("DOCPROPERTY(\"title\") & \" \" & PAGEPROPERTY(\"pagename\")").as_deref(), Some("TITLE()&\" \"&PAGENAME()"));
        assert_eq!(to_visio("PROP(\"Leistung\") * SHAPE(\"width\")").as_deref(), Some("Prop.Leistung*Width"));
        assert_eq!(to_visio("PROP(\"ID\"; \"Firewall SIG.4972\")"), None, "another shape: Visio gets the value");
        assert_eq!(to_visio("FIELD(\"scale\")"), None);
        assert_eq!(to_visio("PAGENUMBER()&\"/\"&PAGECOUNT()").as_deref(), Some("PAGENUMBER()&\"/\"&PAGECOUNT()"));
    }
}
