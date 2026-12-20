//! The computer's local time offset (1.15.4: {now} and {today} in local time, summer time
//! included), without unsafe code and without a time zone library.
//!
//! Linux and other Unix systems: the time zone file (`TZ`, else `/etc/localtime`, in the TZif
//! format) and its POSIX rule for times after the last transition. Windows: the current bias from
//! the registry (`reg query`, as `ActiveTimeBias` already includes summer time).

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Seconds to add to UTC for local time at `utc` (seconds since 1970); 0 when unknown.
pub fn offset_at(utc: i64) -> i64 {
    zone().map_or(0, |z| z.offset(utc))
}

/// A time zone: transitions with their offsets, and the rule after the last one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    /// (UTC time from which, offset in seconds).
    pub transitions: Vec<(i64, i64)>,
    /// The offset before the first transition.
    pub initial: i64,
    pub rule: Option<Rule>,
    /// Windows: a fixed offset read just now (the zone is read again after a while).
    pub fixed: Option<i64>,
}

impl Zone {
    pub fn offset(&self, utc: i64) -> i64 {
        if let Some(f) = self.fixed {
            return f;
        }
        match self.transitions.iter().rposition(|t| t.0 <= utc) {
            None if self.transitions.is_empty() => self.rule.as_ref().map_or(self.initial, |r| r.offset(utc)),
            None => self.initial,
            Some(i) if i + 1 == self.transitions.len() => self.rule.as_ref().map_or(self.transitions[i].1, |r| r.offset(utc)),
            Some(i) => self.transitions[i].1,
        }
    }
}

/// A POSIX TZ rule such as "CET-1CEST,M3.5.0,M10.5.0/3".
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// Standard offset east of UTC in seconds.
    pub std: i64,
    /// Summer time: its offset and when it starts and ends (in local standard / summer time).
    pub dst: Option<(i64, Day, i64, Day, i64)>,
}

/// The day of a rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Day {
    /// Month 1–12, week 1–5 (5 = the last), weekday 0–6 (0 = Sunday).
    M(u32, u32, u32),
    /// Day 1–365 without 29 February.
    J(u32),
    /// Day 0–365 counting 29 February.
    N(u32),
}

/// Days since 1970-01-01 of a date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn year_of(days: i64) -> i64 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let y = yoe + era * 400;
    if mp >= 10 { y + 1 } else { y }
}

fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

impl Day {
    /// Days since 1970 of this day in year `y`.
    fn in_year(self, y: i64) -> i64 {
        let jan1 = days_from_civil(y, 1, 1);
        match self {
            Day::J(n) => {
                let n = i64::from(n.clamp(1, 365));
                jan1 + n - 1 + i64::from(leap(y) && n >= 60)
            }
            Day::N(n) => jan1 + i64::from(n.min(365)),
            Day::M(m, w, d) => {
                let m = m.clamp(1, 12);
                let first = days_from_civil(y, m, 1);
                let len = days_from_civil(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1) - first;
                let wd0 = (first + 4).rem_euclid(7);
                let mut day = (i64::from(d.min(6)) - wd0).rem_euclid(7) + (i64::from(w.clamp(1, 5)) - 1) * 7;
                while day >= len {
                    day -= 7;
                }
                first + day
            }
        }
    }
}

impl Rule {
    pub fn offset(&self, utc: i64) -> i64 {
        let Some((dst, start, start_t, end, end_t)) = self.dst else { return self.std };
        let y = year_of((utc + self.std).div_euclid(86_400));
        let on = start.in_year(y) * 86_400 + start_t - self.std;
        let off = end.in_year(y) * 86_400 + end_t - dst;
        let summer = if on < off { on <= utc && utc < off } else { !(off <= utc && utc < on) };
        if summer { dst } else { self.std }
    }

    /// Read a POSIX TZ string; None if it is not one.
    pub fn parse(s: &str) -> Option<Rule> {
        let mut p = Parser { b: s.trim().as_bytes(), i: 0 };
        p.name()?;
        let std = -p.time()?;
        if p.done() {
            return Some(Rule { std, dst: None });
        }
        p.name()?;
        let dst = if p.peek().is_some_and(|c| c == b'+' || c == b'-' || c.is_ascii_digit()) { -p.time()? } else { std + 3600 };
        let (start, start_t, end, end_t) = if p.done() {
            (Day::M(3, 2, 0), 7200, Day::M(11, 1, 0), 7200)
        } else {
            p.eat(b',')?;
            let (a, at) = p.rule_day()?;
            p.eat(b',')?;
            let (b, bt) = p.rule_day()?;
            (a, at, b, bt)
        };
        p.done().then_some(Rule { std, dst: Some((dst, start, start_t, end, end_t)) })
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn done(&self) -> bool {
        self.i >= self.b.len()
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        (self.peek() == Some(c)).then(|| self.i += 1)
    }
    fn name(&mut self) -> Option<()> {
        if self.eat(b'<').is_some() {
            while self.peek()? != b'>' {
                self.i += 1;
            }
            self.i += 1;
            return Some(());
        }
        let from = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        (self.i - from >= 3).then_some(())
    }
    fn num(&mut self) -> Option<i64> {
        let from = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        std::str::from_utf8(&self.b[from..self.i]).ok()?.parse().ok()
    }
    /// [+-]hh[:mm[:ss]] in seconds.
    fn time(&mut self) -> Option<i64> {
        let sign = if self.eat(b'-').is_some() {
            -1
        } else {
            let _ = self.eat(b'+');
            1
        };
        let mut t = self.num()? * 3600;
        if self.eat(b':').is_some() {
            t += self.num()? * 60;
            if self.eat(b':').is_some() {
                t += self.num()?;
            }
        }
        Some(sign * t)
    }
    fn rule_day(&mut self) -> Option<(Day, i64)> {
        let day = if self.eat(b'M').is_some() {
            let m = self.num()?;
            self.eat(b'.')?;
            let w = self.num()?;
            self.eat(b'.')?;
            let d = self.num()?;
            Day::M(u32::try_from(m).ok()?, u32::try_from(w).ok()?, u32::try_from(d).ok()?)
        } else if self.eat(b'J').is_some() {
            Day::J(u32::try_from(self.num()?).ok()?)
        } else {
            Day::N(u32::try_from(self.num()?).ok()?)
        };
        let t = if self.eat(b'/').is_some() { self.time()? } else { 7200 };
        Some((day, t))
    }
}

fn be32(b: &[u8], at: usize) -> Option<i64> {
    let s = b.get(at..at + 4)?;
    Some(i64::from(i32::from_be_bytes([s[0], s[1], s[2], s[3]])))
}

fn be64(b: &[u8], at: usize) -> Option<i64> {
    let s = b.get(at..at + 8)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    Some(i64::from_be_bytes(a))
}

/// Read a time zone file (TZif, versions 1 to 4).
pub fn parse_tzif(b: &[u8]) -> Option<Zone> {
    if b.get(..4)? != b"TZif" {
        return None;
    }
    let version = *b.get(4)?;
    let counts = |at: usize| -> Option<[usize; 6]> {
        let mut c = [0usize; 6];
        for (k, v) in c.iter_mut().enumerate() {
            *v = usize::try_from(be32(b, at + 20 + 4 * k)?).ok()?;
        }
        Some(c)
    };
    let [isut, isstd, leap, timecnt, typecnt, charcnt] = counts(0)?;
    let v1_len = timecnt * 5 + typecnt * 6 + charcnt + leap * 8 + isstd + isut;
    let (base, wide, [isut, isstd, leap, timecnt, typecnt, charcnt]) = if version >= b'2' {
        let h2 = 44 + v1_len;
        (h2 + 44, true, counts(h2)?)
    } else {
        (44, false, [isut, isstd, leap, timecnt, typecnt, charcnt])
    };
    let tsize = if wide { 8 } else { 4 };
    let times_at = base;
    let idx_at = times_at + timecnt * tsize;
    let types_at = idx_at + timecnt;
    let mut types = Vec::with_capacity(typecnt);
    for k in 0..typecnt {
        let at = types_at + 6 * k;
        types.push((be32(b, at)?, *b.get(at + 4)? != 0));
    }
    if types.is_empty() {
        return None;
    }
    let mut transitions = Vec::with_capacity(timecnt);
    for k in 0..timecnt {
        let t = if wide { be64(b, times_at + 8 * k)? } else { be32(b, times_at + 4 * k)? };
        let ty = usize::from(*b.get(idx_at + k)?);
        transitions.push((t, types.get(ty)?.0));
    }
    let initial = types.iter().find(|t| !t.1).unwrap_or(&types[0]).0;
    let end = types_at + typecnt * 6 + charcnt + leap * (tsize + 4) + isstd + isut;
    let rule = if wide {
        b.get(end..)
            .and_then(|rest| std::str::from_utf8(rest).ok())
            .and_then(|t| t.trim_matches('\n').lines().next().map(str::to_string))
            .and_then(|t| Rule::parse(&t))
    } else {
        None
    };
    Some(Zone { transitions, initial, rule, fixed: None })
}

static CACHE: Mutex<Option<(Instant, Option<Zone>)>> = Mutex::new(None);

/// The zone, read again at most every minute.
fn zone() -> Option<Zone> {
    let mut c = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, z)) = c.as_ref()
        && at.elapsed() < Duration::from_secs(60)
    {
        return z.clone();
    }
    let z = read_zone();
    *c = Some((Instant::now(), z.clone()));
    z
}

#[cfg(windows)]
fn read_zone() -> Option<Zone> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(["query", "HKLM\\SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation", "/v", "ActiveTimeBias"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let hex = text.split_whitespace().find(|w| w.starts_with("0x"))?;
    let bias = u32::from_str_radix(hex.trim_start_matches("0x"), 16).ok()? as i32;
    Some(Zone { fixed: Some(-i64::from(bias) * 60), ..Zone::default() })
}

#[cfg(not(windows))]
fn read_zone() -> Option<Zone> {
    let tz = std::env::var("TZ").ok().map(|t| t.trim_start_matches(':').to_string()).filter(|t| !t.is_empty());
    match tz {
        None => parse_tzif(&std::fs::read("/etc/localtime").ok()?),
        Some(t) => {
            let path = if t.starts_with('/') {
                Some(std::path::PathBuf::from(&t))
            } else if !t.contains("..") {
                Some(std::path::Path::new("/usr/share/zoneinfo").join(&t))
            } else {
                None
            };
            if let Some(z) = path.and_then(|p| std::fs::read(p).ok()).and_then(|b| parse_tzif(&b)) {
                return Some(z);
            }
            Rule::parse(&t).map(|r| Zone { rule: Some(r), ..Zone::default() })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i64, m: u32, d: u32, h: i64, min: i64) -> i64 {
        days_from_civil(y, m, d) * 86_400 + h * 3600 + min * 60
    }

    #[test]
    fn central_europe() {
        let r = Rule::parse("CET-1CEST,M3.5.0,M10.5.0/3").unwrap_or(Rule { std: 0, dst: None });
        assert_eq!(r.std, 3600);
        assert_eq!(r.offset(at(2026, 1, 15, 12, 0)), 3600);
        assert_eq!(r.offset(at(2026, 7, 15, 12, 0)), 7200);
        // 29 March 2026, 01:00 UTC: clocks go from 2:00 to 3:00.
        assert_eq!(r.offset(at(2026, 3, 29, 0, 59)), 3600);
        assert_eq!(r.offset(at(2026, 3, 29, 1, 0)), 7200);
        // 25 October 2026, 01:00 UTC: back from 3:00 to 2:00.
        assert_eq!(r.offset(at(2026, 10, 25, 0, 59)), 7200);
        assert_eq!(r.offset(at(2026, 10, 25, 1, 0)), 3600);
    }

    #[test]
    fn other_rules() {
        // Manila: no summer time, UTC+8 (written "<+08>-8").
        let r = Rule::parse("<+08>-8").unwrap_or(Rule { std: 0, dst: None });
        assert_eq!(r.offset(at(2026, 7, 1, 0, 0)), 8 * 3600);
        // Sydney, southern summer.
        let r = Rule::parse("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap_or(Rule { std: 0, dst: None });
        assert_eq!(r.offset(at(2026, 1, 10, 0, 0)), 11 * 3600);
        assert_eq!(r.offset(at(2026, 7, 10, 0, 0)), 10 * 3600);
        // New York with the default rule (no dates given).
        let r = Rule::parse("EST5EDT").unwrap_or(Rule { std: 0, dst: None });
        assert_eq!(r.offset(at(2026, 7, 4, 12, 0)), -4 * 3600);
        assert_eq!(r.offset(at(2026, 12, 24, 12, 0)), -5 * 3600);
        assert!(Rule::parse("not a zone 1").is_none());
    }

    #[test]
    fn tzif_file() {
        // A small version 2 file: one transition to +1 h in 2000, then the rule.
        let mut v1 = Vec::new();
        v1.extend_from_slice(b"TZif2");
        v1.extend_from_slice(&[0; 15]);
        for c in [0u32, 0, 0, 0, 1, 4] {
            v1.extend_from_slice(&c.to_be_bytes());
        }
        v1.extend_from_slice(&0i32.to_be_bytes());
        v1.extend_from_slice(&[0, 0]);
        v1.extend_from_slice(b"UTC\0");
        let mut f = v1.clone();
        f.extend_from_slice(b"TZif2");
        f.extend_from_slice(&[0; 15]);
        for c in [0u32, 0, 0, 1, 2, 8] {
            f.extend_from_slice(&c.to_be_bytes());
        }
        f.extend_from_slice(&946_684_800i64.to_be_bytes());
        f.push(1);
        f.extend_from_slice(&0i32.to_be_bytes());
        f.extend_from_slice(&[0, 0]);
        f.extend_from_slice(&3600i32.to_be_bytes());
        f.extend_from_slice(&[0, 4]);
        f.extend_from_slice(b"UTC\0CET\0");
        f.extend_from_slice(b"\nCET-1CEST,M3.5.0,M10.5.0/3\n");
        let z = parse_tzif(&f).unwrap_or_default();
        assert_eq!(z.offset(at(1990, 6, 1, 0, 0)), 0);
        assert_eq!(z.offset(at(2026, 6, 1, 0, 0)), 7200);
        assert_eq!(z.offset(at(2026, 12, 1, 0, 0)), 3600);
    }

    #[test]
    fn days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(year_of(days_from_civil(2026, 12, 31)), 2026);
        assert_eq!(year_of(days_from_civil(2027, 1, 1)), 2027);
    }
}
