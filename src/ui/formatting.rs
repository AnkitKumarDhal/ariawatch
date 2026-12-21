use std::time::{SystemTime, UNIX_EPOCH};

// just formats the size by like B, KiB, MiB, and such
pub(super) fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    let mut value = bytes as f64;
    let mut unit = 0;

    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

// now this one does the same but for time rmeaining (i wonder how i can reuse this and the one above)
pub(super) fn format_duration(seconds: Option<u64>) -> String {
    let Some(seconds) = seconds else {
        return String::from("N/A");
    };

    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let remaining_seconds = seconds % 60;

    if days > 0 {
        format!("{days}D {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {remaining_seconds}s")
    } else {
        format!("{remaining_seconds}s")
    }
}

fn parse_sqlite_timestamp(value: &str) -> Option<i64> {
    let (date, time) = value.split_once(' ')?;

    if date.len() != 10 || time.len() != 8 {
        return None;
    }

    let mut date_parts = date.split('-');

    let year = date_parts.next()?.parse::<i64>().ok()?;
    let month = date_parts.next()?.parse::<u32>().ok()?;
    let day = date_parts.next()?.parse::<u32>().ok()?;

    if date_parts.next().is_some() {
        return None;
    }

    let mut time_parts = time.split(':');

    let hour = time_parts.next()?.parse::<u32>().ok()?;
    let minute = time_parts.next()?.parse::<u32>().ok()?;
    let second = time_parts.next()?.parse::<u32>().ok()?;

    if time_parts.next().is_some() {
        return None;
    }

    if year < 1 || month == 0 || month > 12 || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);

    let days_in_month = match month {
        2 if leap_year => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };

    if day == 0 || day > days_in_month {
        return None;
    }

    let adjusted_year = year - i64::from(month <= 2);
    let era = adjusted_year / 400;
    let year_of_era = adjusted_year - era * 400;
    let adjusted_month = month as i64 + if month > 2 { -3 } else { 9 };

    let day_of_year = (153 * adjusted_month + 2) / 5 + day as i64 - 1;

    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

    let days_since_epoch = era * 146097 + day_of_era - 719468;

    days_since_epoch
        .checked_mul(86_400)?
        .checked_add(i64::from(hour) * 3600)?
        .checked_add(i64::from(minute) * 60)?
        .checked_add(i64::from(second))
}

fn format_relative_age(seconds: u64) -> String {
    if seconds < 60 {
        String::from("just now")
    } else if seconds < 3_600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3_600)
    } else if seconds < 604_800 {
        format!("{}d ago", seconds / 86_400)
    } else if seconds < 2_592_000 {
        format!("{}w ago", seconds / 604_800)
    } else if seconds < 31_536_000 {
        format!("{}mo ago", seconds / 2_592_000)
    } else {
        format!("{}y ago", seconds / 31_536_000)
    }
}

pub(super) fn format_relative_time(timestamp: Option<&str>, now: &SystemTime) -> String {
    let Some(timestamp) = timestamp.and_then(parse_sqlite_timestamp) else {
        return String::from("—");
    };

    let now_seconds = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .min(i64::MAX as u64) as i64;

    let age = now_seconds.saturating_sub(timestamp).max(0) as u64;

    format_relative_age(age)
}

// Tests for duration formatting
#[cfg(test)]
mod tests {
    use super::{
        format_duration, format_relative_age, format_relative_time, parse_sqlite_timestamp,
    };
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn formats_unknown_duration() {
        assert_eq!(format_duration(None), "N/A");
    }

    #[test]
    fn formats_seconds() {
        assert_eq!(format_duration(Some(59)), "59s");
    }

    #[test]
    fn formats_minutes_and_seconds() {
        assert_eq!(format_duration(Some(125)), "2m 5s");
    }

    #[test]
    fn formats_hours_and_minutes() {
        assert_eq!(format_duration(Some(3661)), "1h 1m");
    }

    #[test]
    fn formats_days_and_hours() {
        assert_eq!(format_duration(Some(90_061)), "1D 1h");
    }

    #[test]
    fn formats_relative_age_units() {
        assert_eq!(format_relative_age(0), "just now");
        assert_eq!(format_relative_age(59), "just now");
        assert_eq!(format_relative_age(60), "1m ago");
        assert_eq!(format_relative_age(120), "2m ago");
        assert_eq!(format_relative_age(3600), "1h ago");
        assert_eq!(format_relative_age(7200), "2h ago");
        assert_eq!(format_relative_age(86_400 * 3), "3d ago");
        assert_eq!(format_relative_age(604_800 * 2), "2w ago");
        assert_eq!(format_relative_age(2_592_000 * 2), "2mo ago");
        assert_eq!(format_relative_age(31_536_000 * 2), "2y ago");
    }

    #[test]
    fn parses_unix_epoch_timestamp() {
        assert_eq!(parse_sqlite_timestamp("1970-01-01 00:00:00"), Some(0));
    }

    #[test]
    fn parses_timestamp_with_calendar_date() {
        assert!(parse_sqlite_timestamp("2026-12-21 12:00:00").is_some());
    }

    #[test]
    fn handles_leap_year_dates() {
        assert!(parse_sqlite_timestamp("2024-02-29 12:00:00").is_some());
        assert_eq!(parse_sqlite_timestamp("2025-02-29 12:00:00"), None);
    }

    #[test]
    fn rejects_invalid_sqlite_timestamps() {
        assert_eq!(parse_sqlite_timestamp("not-a-date"), None);
        assert_eq!(parse_sqlite_timestamp("2026-13-21 12:00:00"), None);
        assert_eq!(parse_sqlite_timestamp("2026-02-30 12:00:00"), None);
        assert_eq!(parse_sqlite_timestamp("2026-12-21 25:00:00"), None);
    }

    #[test]
    fn formats_relative_timestamp() {
        let now_seconds = parse_sqlite_timestamp("2026-12-21 12:00:00").unwrap() as u64;

        let now = UNIX_EPOCH + Duration::from_secs(now_seconds);

        assert_eq!(
            format_relative_time(Some("2026-12-21 11:58:00"), &now),
            "2m ago"
        );
    }

    #[test]
    fn future_timestamps_are_treated_as_just_now() {
        let now_seconds = parse_sqlite_timestamp("2026-12-21 12:00:00").unwrap() as u64;

        let now = UNIX_EPOCH + Duration::from_secs(now_seconds);

        assert_eq!(
            format_relative_time(Some("2026-12-21 13:00:00"), &now),
            "just now"
        );
    }

    #[test]
    fn missing_and_invalid_timestamps_display_as_dash() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);

        assert_eq!(format_relative_time(None, &now), "—");
        assert_eq!(format_relative_time(Some("invalid"), &now), "—");
    }
}
