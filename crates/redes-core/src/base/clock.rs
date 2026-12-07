//! The clock the caller hands in (F15-08b, D61): the core never reads the time itself, as it reads
//! no environment (D43). The CLI and the app give each project they open a [`Clock::Source`]
//! with the system's time; a project without one stamps nothing (`cuando` and the remarks' dates
//! stay empty, `importado_en` is blank), and a test gives a [`Clock::Fixed`] one.

/// Where a project takes the time from when it stamps the journal, a remark or an import.
#[derive(Clone, Copy, Debug, Default)]
pub enum Clock {
    /// No time at all.
    #[default]
    Stopped,
    /// Always this many seconds since 1970-01-01 UTC.
    Fixed(u64),
    /// Seconds since 1970-01-01 UTC as the caller reads them, or `None` if it cannot.
    Source(fn() -> Option<u64>),
}

impl Clock {
    /// Seconds since 1970-01-01 UTC, if the clock gives them.
    pub fn seconds(self) -> Option<u64> {
        match self {
            Clock::Stopped => None,
            Clock::Fixed(secs) => Some(secs),
            Clock::Source(read) => read(),
        }
    }

    /// `YYYY-MM-DDTHH:MM:SSZ`, if the clock gives the time.
    pub fn utc_timestamp(self) -> Option<String> {
        self.seconds().map(utc_timestamp)
    }

    /// `YYYY-MM-DD` in UTC, if the clock gives the time.
    pub fn utc_date(self) -> Option<String> {
        self.seconds()
            .map(|secs| civil_date(secs / 86_400).to_string())
    }
}

/// A day of the Gregorian calendar.
struct CivilDate {
    year: i64,
    month: usize,
    day: u64,
}

impl std::fmt::Display for CivilDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The calendar day `days` after 1970-01-01.
fn civil_date(mut days: u64) -> CivilDate {
    let mut year = 1970i64;
    loop {
        let length = if is_leap(year) { 366 } else { 365 };
        if days < length {
            break;
        }
        days -= length;
        year += 1;
    }
    let february = if is_leap(year) { 29 } else { 28 };
    let months = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 0;
    while month < 12 && days >= months[month] {
        days -= months[month];
        month += 1;
    }
    CivilDate {
        year,
        month: month + 1,
        day: days + 1,
    }
}

fn utc_timestamp(secs: u64) -> String {
    let rest = secs % 86_400;
    let (h, m, s) = (rest / 3600, (rest % 3600) / 60, rest % 60);
    format!("{}T{h:02}:{m:02}:{s:02}Z", civil_date(secs / 86_400))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_clock_gives_its_date_and_time_in_utc() {
        // 2026-12-07T13:45:09Z
        let clock = Clock::Fixed(1_796_651_109);
        assert_eq!(clock.utc_timestamp().unwrap(), "2026-12-07T13:45:09Z");
        assert_eq!(clock.utc_date().unwrap(), "2026-12-07");
    }

    #[test]
    fn leap_days_and_year_ends_fall_where_the_calendar_puts_them() {
        let day = |d: u64| Clock::Fixed(d * 86_400).utc_date().unwrap();
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(364), "1970-12-31");
        assert_eq!(day(365), "1971-01-01");
        // 2000 is a leap year (divisible by 400); 2100 is not (by 100).
        assert_eq!(day(11_016), "2000-02-29");
        assert_eq!(day(11_017), "2000-03-01");
        assert_eq!(day(47_540), "2100-02-28");
        assert_eq!(day(47_541), "2100-03-01");
        assert_eq!(
            Clock::Fixed(86_399).utc_timestamp().unwrap(),
            "1970-01-01T23:59:59Z"
        );
    }

    #[test]
    fn a_stopped_clock_or_a_failing_source_gives_no_time() {
        assert_eq!(Clock::Stopped.utc_timestamp(), None);
        assert_eq!(Clock::default().utc_date(), None);
        assert_eq!(Clock::Source(|| None).utc_timestamp(), None);
        assert_eq!(
            Clock::Source(|| Some(60)).utc_timestamp().unwrap(),
            "1970-01-01T00:01:00Z"
        );
    }
}
