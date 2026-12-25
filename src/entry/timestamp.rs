//! Reads the time stamps of log lines and shows epoch numbers as UTC time.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970-01-01 in UTC.
pub type Millis = i64;

pub const SECOND: Millis = 1000;
pub const MINUTE: Millis = 60 * SECOND;
pub const HOUR: Millis = 60 * MINUTE;
pub const DAY: Millis = 24 * HOUR;

// Below each limit the number is in that unit. Every limit is thousands of years after 1970.
const SECONDS_LIMIT: f64 = 1e11;
const MILLIS_LIMIT: f64 = 1e14;
const MICROS_LIMIT: f64 = 1e17;
const NANOS_LIMIT: f64 = 1e20;

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// Names that announce a time in a plain line, as in `time="2026-03-04T12:00:01Z"`.
const TIME_KEYS: [&str; 3] = ["time=", "ts=", "timestamp="];
/// How far into a line the bracketed time of a web server is searched.
const BRACKETS_SEARCHED: usize = 3;
const MAX_ZONE_HOURS: i64 = 14;
/// Length of `Dec 25 00:09:16`.
#[cfg(any(feature = "gui", test))]
const SYSLOG_BYTES: usize = 15;

pub fn now() -> Millis {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    Millis::try_from(since_epoch.as_millis()).unwrap_or(Millis::MAX)
}

/// Accepts seconds, milliseconds, microseconds or nanoseconds, told apart by their size.
pub fn from_epoch(number: f64) -> Option<Millis> {
    let millis = match number {
        n if n < 0.0 => return None,
        n if n < SECONDS_LIMIT => n * 1e3,
        n if n < MILLIS_LIMIT => n,
        n if n < MICROS_LIMIT => n / 1e3,
        n if n < NANOS_LIMIT => n / 1e6,
        _ => return None,
    };
    Some(millis.round() as Millis)
}

pub fn format_epoch(number: f64) -> Option<String> {
    from_epoch(number).map(format_millis)
}

pub fn format_millis(millis: Millis) -> String {
    let (year, month, day) = civil_date(millis.div_euclid(DAY));
    format!("{year:04}-{month:02}-{day:02}T{}Z", format_clock(millis))
}

/// The time of day in UTC: `12:00:01.500`.
pub fn format_clock(millis: Millis) -> String {
    let of_day = millis.rem_euclid(DAY);
    let (hours, minutes, seconds) = (of_day / HOUR, of_day / MINUTE % 60, of_day / SECOND % 60);
    format!("{hours:02}:{minutes:02}:{seconds:02}.{:03}", of_day % SECOND)
}

/// Reads a time stamp at the start of `text`, as in `2026-03-04 12:00:01,5 +03:00`.
/// Without a time zone it is taken as UTC.
pub fn parse(text: &str) -> Option<Millis> {
    Reader(text).date_and_time()
}

/// Leaves out the time at the start of a plain line, for places that show it separately.
#[cfg(any(feature = "gui", test))]
pub fn without_stamp(line: &str) -> &str {
    let start = line.trim_start_matches(['[', '(', ' ']);
    let mut date_first = Reader(start);
    let mut syslog = Reader(start);
    let rest = if date_first.date_and_time().is_some() {
        date_first.0
    } else if syslog.month_name().is_some() && start.len() > SYSLOG_BYTES && parse_syslog(start, 0).is_some()
    {
        &start[SYSLOG_BYTES..]
    } else {
        return line;
    };
    let rest = rest.trim_start_matches("UTC").trim_start_matches([']', ')', ' ']);
    if rest.is_empty() { line } else { rest }
}

/// Finds the time stamp of a plain line. `now` completes stamps without a year.
pub fn find_in_line(line: &str, now: Millis) -> Option<Millis> {
    let start = line.trim_start_matches(['[', '(', ' ']);
    parse(start)
        .or_else(|| parse_syslog(start, now))
        .or_else(|| find_after_key(line))
        .or_else(|| find_web_server_time(line))
}

fn find_after_key(line: &str) -> Option<Millis> {
    TIME_KEYS.iter().find_map(|key| {
        let rest = &line[line.find(key)? + key.len()..];
        parse(rest.trim_start_matches('"'))
    })
}

/// `Dec 25 00:09:16`: the latest such moment that is not in the future.
fn parse_syslog(text: &str, now: Millis) -> Option<Millis> {
    let mut reader = Reader(text);
    let month = reader.month_name()?;
    reader.expect(" ")?;
    let day = if reader.skip(" ") { reader.digits(1)? } else { reader.digits(2)? };
    reader.expect(" ")?;
    let of_day = reader.time_of_day()?;
    let (this_year, ..) = civil_date(now.div_euclid(DAY));
    let in_year = |year| Some(days_from_civil(year, month, day)? * DAY + of_day);
    // A day of tolerance, because the stamp can come from another time zone.
    in_year(this_year).filter(|moment| *moment <= now + DAY).or_else(|| in_year(this_year - 1))
}

/// `[25/Dec/2026:00:09:16 +0000]`, as Apache and nginx write it.
fn find_web_server_time(line: &str) -> Option<Millis> {
    line.split('[').skip(1).take(BRACKETS_SEARCHED).find_map(|part| {
        let mut reader = Reader(part);
        let day = reader.digits(2)?;
        reader.expect("/")?;
        let month = reader.month_name()?;
        reader.expect("/")?;
        let year = reader.digits(4)?;
        reader.expect(":")?;
        let of_day = reader.time_of_day()?;
        Some(days_from_civil(year, month, day)? * DAY + of_day - reader.zone())
    })
}

/// The text that is still to be read.
struct Reader<'a>(&'a str);

impl Reader<'_> {
    fn date_and_time(&mut self) -> Option<Millis> {
        let year = self.digits(4)?;
        let separator = if self.skip("-") { "-" } else { "/" };
        if separator == "/" {
            self.expect("/")?;
        }
        let month = self.digits(2)?;
        self.expect(separator)?;
        let day = self.digits(2)?;
        if !self.skip("T") {
            self.expect(" ")?;
        }
        let of_day = self.time_of_day()?;
        Some(days_from_civil(year, month, day)? * DAY + of_day - self.zone())
    }

    fn skip(&mut self, expected: &str) -> bool {
        let rest = self.0.strip_prefix(expected);
        self.0 = rest.unwrap_or(self.0);
        rest.is_some()
    }

    fn expect(&mut self, expected: &str) -> Option<()> {
        self.skip(expected).then_some(())
    }

    fn digits(&mut self, count: usize) -> Option<i64> {
        let digits = self.0.get(..count).filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))?;
        self.0 = &self.0[count..];
        digits.parse().ok()
    }

    fn month_name(&mut self) -> Option<i64> {
        let index = MONTHS.iter().position(|name| self.skip(name))?;
        i64::try_from(index + 1).ok()
    }

    /// `12:00:01` with an optional fraction.
    fn time_of_day(&mut self) -> Option<Millis> {
        let hours = self.digits(2).filter(|hours| *hours < 24)?;
        self.expect(":")?;
        let minutes = self.digits(2).filter(|minutes| *minutes < 60)?;
        self.expect(":")?;
        // 60 is a leap second.
        let seconds = self.digits(2).filter(|seconds| *seconds <= 60)?;
        Some(hours * HOUR + minutes * MINUTE + seconds * SECOND + self.fraction())
    }

    fn fraction(&mut self) -> Millis {
        let Some(rest) = self.0.strip_prefix(['.', ',']) else {
            return 0;
        };
        let length = rest.bytes().take_while(u8::is_ascii_digit).count();
        let (digits, rest) = rest.split_at(length);
        self.0 = rest;
        let places = digits.bytes().chain(*b"000").take(3);
        places.fold(0, |value, digit| value * 10 + Millis::from(digit - b'0'))
    }

    /// How far the time is ahead of UTC. Anything that is no time zone is left alone.
    fn zone(&mut self) -> Millis {
        if self.skip("Z") {
            return 0;
        }
        self.skip(" ");
        let direction = match self.0.bytes().next() {
            Some(b'+') => 1,
            Some(b'-') => -1,
            _ => return 0,
        };
        self.0 = &self.0[1..];
        let hours = self.digits(2);
        self.skip(":");
        let minutes = self.digits(2);
        match (hours, minutes) {
            (Some(hours @ 0..=MAX_ZONE_HOURS), Some(minutes @ 0..60)) => {
                direction * (hours * HOUR + minutes * MINUTE)
            }
            _ => 0,
        }
    }
}

const DAYS_FROM_YEAR_ZERO: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;

/// Converts days since 1970-01-01 to year, month and day. The year is counted from March, which
/// puts the leap day at its end (Howard Hinnant's `civil_from_days`).
fn civil_date(days_since_epoch: i64) -> (i64, i64, i64) {
    let days = days_since_epoch + DAYS_FROM_YEAR_ZERO;
    let era = days.div_euclid(DAYS_PER_ERA);
    let day_of_era = days.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let is_next_year = month <= 2;
    (era * YEARS_PER_ERA + year_of_era + i64::from(is_next_year), month, day)
}

/// The reverse of [`civil_date`]. Returns `None` for a date that does not exist.
fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    let year_from_march = if month <= 2 { year - 1 } else { year };
    let month_from_march = (month + 9) % 12;
    let year_of_era = year_from_march.rem_euclid(YEARS_PER_ERA);
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = year_from_march.div_euclid(YEARS_PER_ERA) * DAYS_PER_ERA + day_of_era - DAYS_FROM_YEAR_ZERO;
    (civil_date(days) == (year, month, day)).then_some(days)
}
