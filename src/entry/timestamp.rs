//! Shows epoch numbers as UTC time.

const MILLIS_PER_SECOND: i64 = 1000;
const MILLIS_PER_DAY: i64 = 86_400 * MILLIS_PER_SECOND;

// Below each limit the number is in that unit. Every limit is thousands of years after 1970.
const SECONDS_LIMIT: f64 = 1e11;
const MILLIS_LIMIT: f64 = 1e14;
const MICROS_LIMIT: f64 = 1e17;
const NANOS_LIMIT: f64 = 1e20;

/// Accepts seconds, milliseconds, microseconds or nanoseconds, told apart by their size.
pub fn format_epoch(number: f64) -> Option<String> {
    let millis = match number {
        n if n < 0.0 => return None,
        n if n < SECONDS_LIMIT => n * 1e3,
        n if n < MILLIS_LIMIT => n,
        n if n < MICROS_LIMIT => n / 1e3,
        n if n < NANOS_LIMIT => n / 1e6,
        _ => return None,
    };
    Some(format_millis(millis.round() as i64))
}

fn format_millis(millis: i64) -> String {
    let (year, month, day) = civil_date(millis / MILLIS_PER_DAY);
    let of_day = millis % MILLIS_PER_DAY;
    let seconds = of_day / MILLIS_PER_SECOND;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        of_day % MILLIS_PER_SECOND
    )
}

/// Converts days since 1970-01-01 to year, month and day. The year is counted from March, which
/// puts the leap day at its end (Howard Hinnant's `civil_from_days`).
fn civil_date(days_since_epoch: i64) -> (i64, i64, i64) {
    const DAYS_FROM_YEAR_ZERO: i64 = 719_468;
    const DAYS_PER_ERA: i64 = 146_097;
    const YEARS_PER_ERA: i64 = 400;

    let days = days_since_epoch + DAYS_FROM_YEAR_ZERO;
    let era = days / DAYS_PER_ERA;
    let day_of_era = days % DAYS_PER_ERA;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let is_next_year = month <= 2;
    (era * YEARS_PER_ERA + year_of_era + i64::from(is_next_year), month, day)
}
