//! Proleptic Gregorian calendar arithmetic.
//!
//! The weekday computed here is the *ground truth* the drill grades against. It uses Howard
//! Hinnant's `days_from_civil` algorithm, which is deliberately unrelated to the Doomsday
//! method in [`crate::doomsday`]. Keeping the two independent is what makes the exhaustive
//! cross-check test meaningful: two different algorithms agreeing across three centuries of
//! dates is strong evidence that both are correct.

use serde::{Deserialize, Serialize};

/// Earliest supported year.
///
/// The Doomsday century-anchor formula assumes the proleptic Gregorian calendar. Applying it to
/// Julian-calendar dates yields silently wrong answers rather than errors, so the whole tool
/// refuses to go back past the 1582 reform.
pub const MIN_YEAR: i32 = 1583;
/// Latest supported year. Arbitrary, but far enough out to be irrelevant in practice.
pub const MAX_YEAR: i32 = 4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateError {
    YearOutOfRange(i32),
    MonthOutOfRange(u8),
    DayOutOfRange { year: i32, month: u8, day: u8 },
}

impl core::fmt::Display for DateError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DateError::YearOutOfRange(y) => {
                write!(f, "year {y} outside supported range {MIN_YEAR}..={MAX_YEAR}")
            }
            DateError::MonthOutOfRange(m) => write!(f, "month {m} is not in 1..=12"),
            DateError::DayOutOfRange { year, month, day } => write!(
                f,
                "day {day} does not exist in {year}-{month:02} (has {} days)",
                days_in_month(*year, *month)
            ),
        }
    }
}

impl Date {
    /// Construct a date, validating that it actually exists on the calendar.
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, DateError> {
        if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
            return Err(DateError::YearOutOfRange(year));
        }
        if !(1..=12).contains(&month) {
            return Err(DateError::MonthOutOfRange(month));
        }
        if day < 1 || day > days_in_month(year, month) {
            return Err(DateError::DayOutOfRange { year, month, day });
        }
        Ok(Date { year, month, day })
    }

    /// The weekday this date falls on.
    pub fn weekday(self) -> Weekday {
        // 1970-01-01 (day 0) was a Thursday, which sits at index 4 in a Sunday-first week.
        Weekday::from_index((days_from_civil(self.year, self.month, self.day) + 4).rem_euclid(7) as u8)
    }

    /// Days elapsed since the Unix epoch; negative for dates before 1970-01-01.
    pub fn days_since_epoch(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// Inverse of [`Date::days_since_epoch`].
    pub fn from_days_since_epoch(days: i64) -> Self {
        civil_from_days(days)
    }

    pub fn is_leap_year(self) -> bool {
        is_leap(self.year)
    }

    /// The century this date's year belongs to, as the leading two digits: 1987 -> 19.
    ///
    /// This is the "century" the Doomsday anchor formula wants, which is the pair of leading
    /// digits, not the ordinal century (1987 is in the 20th century but has anchor digits 19).
    pub fn century(self) -> i32 {
        self.year.div_euclid(100)
    }

    /// The last two digits of the year: 1987 -> 87.
    pub fn year_of_century(self) -> i32 {
        self.year.rem_euclid(100)
    }

    pub fn month_name(self) -> &'static str {
        MONTH_NAMES[(self.month - 1) as usize]
    }

    /// Long human form, e.g. "26 July 2026".
    pub fn to_long_string(self) -> String {
        format!("{} {} {}", self.day, self.month_name(), self.year)
    }

    /// Unambiguous numeric form, e.g. "2026-07-26".
    pub fn to_iso_string(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

pub const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];

pub fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01, per Howard Hinnant's `days_from_civil`.
///
/// Works by shifting the year to start in March, which pushes the leap day to the end of the
/// year and makes the day-of-year arithmetic a single closed form with no branches.
fn days_from_civil(y: i32, m: u8, d: u8) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let m = m as i64;
    let d = d as i64;

    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]

    era * 146_097 + doe - 719_468
}

/// Inverse of [`days_from_civil`].
fn civil_from_days(z: i64) -> Date {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11], March-based
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]

    Date {
        year: (y + if m <= 2 { 1 } else { 0 }) as i32,
        month: m as u8,
        day: d as u8,
    }
}

/// A day of the week, indexed Sunday-first to match the Doomsday algorithm's conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Weekday {
    Sunday = 0,
    Monday = 1,
    Tuesday = 2,
    Wednesday = 3,
    Thursday = 4,
    Friday = 5,
    Saturday = 6,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Sunday,
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
    ];

    /// Build from a Sunday-first index, wrapping so callers can pass unreduced sums.
    pub fn from_index(i: u8) -> Self {
        Weekday::ALL[(i % 7) as usize]
    }

    /// Sunday-first index (0..=6). This is the internal convention used by the algorithm.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// ISO numbering, 1 = Monday through 7 = Sunday — the scheme the drill accepts as input.
    pub fn iso_number(self) -> u8 {
        match self {
            Weekday::Sunday => 7,
            other => other as u8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Weekday::Sunday => "Sunday",
            Weekday::Monday => "Monday",
            Weekday::Tuesday => "Tuesday",
            Weekday::Wednesday => "Wednesday",
            Weekday::Thursday => "Thursday",
            Weekday::Friday => "Friday",
            Weekday::Saturday => "Saturday",
        }
    }

    /// The two-letter abbreviation the drill accepts as typed input.
    pub fn abbrev(self) -> &'static str {
        match self {
            Weekday::Sunday => "Su",
            Weekday::Monday => "M",
            Weekday::Tuesday => "Tu",
            Weekday::Wednesday => "W",
            Weekday::Thursday => "Th",
            Weekday::Friday => "F",
            Weekday::Saturday => "Sa",
        }
    }

    /// Advance by `n` days, wrapping. Accepts negatives.
    pub fn offset(self, n: i32) -> Self {
        Weekday::from_index((self.index() as i32 + n).rem_euclid(7) as u8)
    }
}

impl core::fmt::Display for Weekday {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_weekdays() {
        // Anchors chosen because they are independently memorable and widely documented.
        let cases = [
            (1970, 1, 1, Weekday::Thursday),   // Unix epoch
            (2000, 1, 1, Weekday::Saturday),   // Y2K
            (1969, 7, 20, Weekday::Sunday),    // Apollo 11 landing
            (1776, 7, 4, Weekday::Thursday),   // US Declaration
            (1900, 1, 1, Weekday::Monday),     // non-leap century year
            (2026, 7, 26, Weekday::Sunday),    // a date in the drill's typical range
            (1583, 1, 1, Weekday::Saturday),   // earliest supported date
        ];
        for (y, m, d, expected) in cases {
            let date = Date::new(y, m, d).unwrap();
            assert_eq!(date.weekday(), expected, "{}", date.to_iso_string());
        }
    }

    #[test]
    fn leap_year_rules() {
        assert!(is_leap(2000), "divisible by 400");
        assert!(!is_leap(1900), "divisible by 100 but not 400");
        assert!(is_leap(2024), "divisible by 4");
        assert!(!is_leap(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
    }

    #[test]
    fn rejects_impossible_dates() {
        assert!(Date::new(1900, 2, 29).is_err(), "1900 is not a leap year");
        assert!(Date::new(2024, 2, 29).is_ok());
        assert!(Date::new(2024, 13, 1).is_err());
        assert!(Date::new(2024, 4, 31).is_err());
        assert!(Date::new(2024, 1, 0).is_err());
        assert!(Date::new(1582, 12, 31).is_err(), "pre-Gregorian is unsupported");
    }

    #[test]
    fn day_conversion_round_trips() {
        // Walk every day across a leap boundary and a century boundary.
        let start = Date::new(1899, 1, 1).unwrap().days_since_epoch();
        let end = Date::new(1901, 12, 31).unwrap().days_since_epoch();
        for days in start..=end {
            let date = Date::from_days_since_epoch(days);
            assert_eq!(date.days_since_epoch(), days, "round trip failed at {days}");
        }
    }

    #[test]
    fn weekdays_advance_one_per_day() {
        // Consecutive days must produce consecutive weekdays with no gaps or repeats.
        let start = Date::new(1999, 12, 1).unwrap().days_since_epoch();
        let mut expected = Date::from_days_since_epoch(start).weekday();
        for days in start..start + 400 {
            let actual = Date::from_days_since_epoch(days).weekday();
            assert_eq!(actual, expected);
            expected = expected.offset(1);
        }
    }

    #[test]
    fn weekday_numbering_conventions() {
        assert_eq!(Weekday::Monday.iso_number(), 1);
        assert_eq!(Weekday::Saturday.iso_number(), 6);
        assert_eq!(Weekday::Sunday.iso_number(), 7);
        assert_eq!(Weekday::Sunday.index(), 0);
        assert_eq!(Weekday::Wednesday.offset(-3), Weekday::Sunday);
        assert_eq!(Weekday::Friday.offset(4), Weekday::Tuesday);
    }
}
