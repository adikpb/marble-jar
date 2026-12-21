//! Local-calendar helpers: epoch milliseconds, Monday-anchored weeks, and
//! locale-shaped (English) day/week labels.
//!
//! All calendar arithmetic uses the OS local time zone through Rune's
//! `LocalTime` (which delegates to `Date` on the web), so weeks turn over at
//! local Monday 00:00 and DST transitions keep midnight stable.

use rune::time::{LocalTime, UNIX_EPOCH, system_now};

pub const DAY_MS: i64 = 86_400_000;
pub const WEEK_MS: i64 = 7 * DAY_MS;

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_LONG: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn now_ms() -> i64 {
    system_now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Days since 1970-01-01 for a proleptic Gregorian civil date.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date `(year, month, day)` for days since 1970-01-01.
pub fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as u32, d as u32)
}

/// Weekday index with Sunday = 0 … Saturday = 6.
pub fn weekday_sun0(year: i32, month: u32, day: u32) -> u32 {
    // 1970-01-01 was a Thursday (4 with Sunday = 0).
    (days_from_civil(year, month, day) + 4).rem_euclid(7) as u32
}

pub fn local_date(ts_ms: i64) -> (i32, u32, u32) {
    let lt = LocalTime::at(ts_ms);
    (lt.year, lt.month, lt.day)
}

/// Epoch milliseconds of local midnight for a civil date.
pub fn local_midnight_ms(year: i32, month: u32, day: u32) -> i64 {
    let utc_midnight = days_from_civil(year, month, day) * DAY_MS;
    let offset_a = i64::from(LocalTime::at(utc_midnight).offset) * 1000;
    let guess = utc_midnight - offset_a;
    let offset_b = i64::from(LocalTime::at(guess).offset) * 1000;
    utc_midnight - offset_b
}

/// Local Monday 00:00 of the week containing `ts_ms`.
pub fn start_of_week(ts_ms: i64) -> i64 {
    let lt = LocalTime::at(ts_ms);
    let back = i64::from((weekday_sun0(lt.year, lt.month, lt.day) + 6) % 7);
    let (y, m, d) = civil_from_days(days_from_civil(lt.year, lt.month, lt.day) - back);
    local_midnight_ms(y, m, d)
}

/// `weeks` Monday-aligned starts, oldest first, ending with the week containing `now_ms`.
pub fn week_starts(weeks: usize, now_ms: i64) -> Vec<i64> {
    let total = weeks.max(1);
    let lt = LocalTime::at(now_ms);
    let today = days_from_civil(lt.year, lt.month, lt.day);
    let back = i64::from((weekday_sun0(lt.year, lt.month, lt.day) + 6) % 7);
    let monday = today - back;
    (0..total)
        .rev()
        .map(|i| {
            let (y, m, d) = civil_from_days(monday - i as i64 * 7);
            local_midnight_ms(y, m, d)
        })
        .collect()
}

pub fn day_label_shelf(ts_ms: i64, now_ms: i64) -> String {
    let date = local_date(ts_ms);
    let today = local_date(now_ms);
    let today_days = days_from_civil(today.0, today.1, today.2);
    let ts_days = days_from_civil(date.0, date.1, date.2);
    if ts_days == today_days {
        "today".to_owned()
    } else if ts_days == today_days - 1 {
        "yesterday".to_owned()
    } else {
        format!("{} {}", MONTHS_SHORT[(date.1 - 1) as usize], date.2)
    }
}

pub fn day_label_room(ts_ms: i64) -> String {
    let (_, month, day) = local_date(ts_ms);
    format!("{} {}", MONTHS_SHORT[(month - 1) as usize], day)
}

pub fn week_label(week_start_ms: i64, now_ms: i64) -> String {
    let (year, month, day) = local_date(week_start_ms);
    let current_year = local_date(now_ms).0;
    let base = format!("Week of {} {}", MONTHS_LONG[(month - 1) as usize], day);
    if year == current_year {
        base
    } else {
        format!("{base}, {year}")
    }
}

pub fn trend_bar_date(week_start_ms: i64) -> String {
    let (_, month, day) = local_date(week_start_ms);
    format!("{month}/{day}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_roundtrip_and_weekday() {
        for (y, m, d) in [
            (1970, 1, 1),
            (2000, 2, 29),
            (2026, 12, 21),
            (2024, 3, 10),
            (1999, 12, 31),
        ] {
            let days = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(days), (y, m, d));
        }
        assert_eq!(weekday_sun0(1970, 1, 1), 4); // Thursday
        assert_eq!(weekday_sun0(2026, 12, 21), 1); // Monday
    }

    #[test]
    fn monday_week_starts_are_monotonic_and_anchor_today() {
        let now = now_ms();
        let starts = week_starts(8, now);
        assert_eq!(starts.len(), 8);
        assert!(
            starts
                .windows(2)
                .all(|w| w[1] - w[0] >= WEEK_MS - 3_600_000)
        );
        let last = *starts.last().unwrap();
        assert!(last <= now && now - last < WEEK_MS);
        let (y, m, d) = local_date(last);
        assert_eq!(weekday_sun0(y, m, d), 1);
        let lt = LocalTime::at(last);
        assert_eq!((lt.hour, lt.minute, lt.second), (0, 0, 0));
        assert_eq!(start_of_week(now), last);
    }
}
