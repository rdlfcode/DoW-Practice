//! Conway's Doomsday algorithm — the method being taught.
//!
//! The idea: within any given year, a set of easily-memorised dates (4/4, 6/6, 8/8, 10/10,
//! 12/12, and so on) all fall on the same weekday, called that year's *doomsday*. Find the
//! year's doomsday, find the nearest doomsday date in the target month, then count the offset.
//!
//! [`solve`] returns a full worked trace rather than a bare answer, because the hint system
//! renders each stage directly from it. That also means the hints can never drift out of sync
//! with the computation.

use crate::date::{is_leap, Date, Weekday};

/// The anchor weekday for a century, e.g. the 1900s anchor is Wednesday.
///
/// `century` is the pair of leading digits (1987 -> 19), not the ordinal century.
pub fn century_anchor(century: i32) -> Weekday {
    // The Gregorian calendar repeats every 400 years, so only the century mod 4 matters.
    // Successive centuries shift the anchor back by 5 days: Tue, Sun, Fri, Wed, repeat.
    Weekday::from_index(((5 * century.rem_euclid(4) + 2) % 7) as u8)
}

/// A human-readable justification for a century's anchor day.
pub fn century_anchor_mnemonic(century: i32) -> &'static str {
    match century.rem_euclid(4) {
        0 => "centuries ending 00, 400, 800... anchor on Tuesday (2000s)",
        1 => "centuries ending 100, 500, 900... anchor on Sunday (2100s)",
        2 => "centuries ending 200, 600, 1000... anchor on Friday (1800s)",
        _ => "centuries ending 300, 700, 1100... anchor on Wednesday (1900s)",
    }
}

/// The intermediate arithmetic that turns a century anchor into a year's doomsday.
///
/// The standard "odd + 11" alternatives exist, but this is the classic
/// dozens/remainder/quarters decomposition, which is the easiest to narrate as a hint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearStep {
    /// Last two digits of the year.
    pub year_of_century: i32,
    /// How many whole dozens fit into those two digits.
    pub dozens: i32,
    /// What is left over after removing the dozens.
    pub remainder: i32,
    /// How many whole fours fit into the remainder.
    pub quarters: i32,
    /// `dozens + remainder + quarters`, the total shift from the century anchor.
    pub sum: i32,
}

impl YearStep {
    fn compute(year: i32) -> Self {
        let year_of_century = year.rem_euclid(100);
        let dozens = year_of_century / 12;
        let remainder = year_of_century % 12;
        let quarters = remainder / 4;
        YearStep {
            year_of_century,
            dozens,
            remainder,
            quarters,
            sum: dozens + remainder + quarters,
        }
    }
}

/// The weekday that every doomsday date in `year` falls on.
pub fn year_doomsday(year: i32) -> Weekday {
    century_anchor(year.div_euclid(100)).offset(YearStep::compute(year).sum)
}

/// The memorable doomsday date within a month, as a day number.
///
/// January and February shift by one in leap years, which is the algorithm's only real
/// special case and a common source of mistakes.
pub fn month_doomsday(year: i32, month: u8) -> u8 {
    let leap = is_leap(year);
    match month {
        1 => if leap { 4 } else { 3 },
        2 => if leap { 29 } else { 28 },
        3 => 14,
        4 => 4,
        5 => 9,
        6 => 6,
        7 => 11,
        8 => 8,
        9 => 5,
        10 => 10,
        11 => 7,
        12 => 12,
        _ => 0,
    }
}

/// Why that day is the month's doomsday — the mnemonic to internalise.
pub fn month_doomsday_mnemonic(year: i32, month: u8) -> &'static str {
    match month {
        1 => {
            if is_leap(year) {
                "January 4th in leap years (\"4 years in a leap\")"
            } else {
                "January 3rd in common years (\"the 3rd 3 years in 4\")"
            }
        }
        2 => {
            if is_leap(year) {
                "the last day of February, the 29th in a leap year"
            } else {
                "the last day of February, the 28th in a common year"
            }
        }
        3 => "\"March 0\", i.e. the last day of February — remembered as Pi Day, March 14th",
        4 | 6 | 8 | 10 | 12 => "even months pair with themselves: 4/4, 6/6, 8/8, 10/10, 12/12",
        5 | 7 | 9 | 11 => "\"I work 9-5 at the 7-11\": 9/5, 5/9, 7/11, 11/7",
        _ => "",
    }
}

/// A fully worked solution, carrying every intermediate value the hint system displays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solution {
    pub date: Date,
    /// Leading two digits of the year, e.g. 19 for 1987.
    pub century: i32,
    pub century_anchor: Weekday,
    pub year_step: YearStep,
    pub year_doomsday: Weekday,
    /// Day-of-month of the nearest memorable doomsday date.
    pub month_doomsday: u8,
    /// Raw difference between the target day and the month's doomsday.
    pub raw_offset: i32,
    /// `raw_offset` reduced into 0..=6.
    pub offset: i32,
    pub answer: Weekday,
}

/// Work through the Doomsday algorithm for `date`, recording every step.
pub fn solve(date: Date) -> Solution {
    let century = date.year.div_euclid(100);
    let century_anchor = century_anchor(century);
    let year_step = YearStep::compute(date.year);
    let year_doomsday = century_anchor.offset(year_step.sum);

    let month_doomsday = month_doomsday(date.year, date.month);
    let raw_offset = date.day as i32 - month_doomsday as i32;
    let offset = raw_offset.rem_euclid(7);

    Solution {
        date,
        century,
        century_anchor,
        year_step,
        year_doomsday,
        month_doomsday,
        raw_offset,
        offset,
        answer: year_doomsday.offset(offset),
    }
}

/// One step of the progressive hint reveal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HintStage {
    CenturyAnchor,
    YearDoomsday,
    MonthDoomsday,
    Offset,
    Answer,
}

impl HintStage {
    pub const ALL: [HintStage; 5] = [
        HintStage::CenturyAnchor,
        HintStage::YearDoomsday,
        HintStage::MonthDoomsday,
        HintStage::Offset,
        HintStage::Answer,
    ];

    /// Total number of stages, i.e. the maximum useful hint count.
    pub const COUNT: u8 = 5;

    pub fn from_index(i: u8) -> Option<Self> {
        HintStage::ALL.get(i as usize).copied()
    }

    pub fn title(self) -> &'static str {
        match self {
            HintStage::CenturyAnchor => "1. Century anchor",
            HintStage::YearDoomsday => "2. This year's doomsday",
            HintStage::MonthDoomsday => "3. The month's doomsday",
            HintStage::Offset => "4. Offset from the doomsday",
            HintStage::Answer => "5. Answer",
        }
    }
}

impl Solution {
    /// Render one hint stage as prose, using only values already computed.
    pub fn hint_text(&self, stage: HintStage) -> String {
        let s = &self.year_step;
        match stage {
            HintStage::CenturyAnchor => format!(
                "The {}00s anchor on {}.\n({})",
                self.century,
                self.century_anchor,
                century_anchor_mnemonic(self.century),
            ),
            HintStage::YearDoomsday => format!(
                "Year {:02}: {} ÷ 12 = {} dozens, remainder {}, and {} ÷ 4 = {}.\n\
                 {} + {} + {} = {}, so shift {} forward {} day{} → doomsday is {}.",
                s.year_of_century,
                s.year_of_century,
                s.dozens,
                s.remainder,
                s.remainder,
                s.quarters,
                s.dozens,
                s.remainder,
                s.quarters,
                s.sum,
                self.century_anchor,
                s.sum,
                if s.sum == 1 { "" } else { "s" },
                self.year_doomsday,
            ),
            HintStage::MonthDoomsday => format!(
                "In {} {}, the doomsday date is the {}{} — so {} {} is a {}.\n({})",
                self.date.month_name(),
                self.date.year,
                self.month_doomsday,
                ordinal_suffix(self.month_doomsday),
                self.date.month_name(),
                self.month_doomsday,
                self.year_doomsday,
                month_doomsday_mnemonic(self.date.year, self.date.month),
            ),
            HintStage::Offset => format!(
                "{} − {} = {}{}, so count {} day{} on from {}.",
                self.date.day,
                self.month_doomsday,
                self.raw_offset,
                if self.raw_offset == self.offset {
                    String::new()
                } else {
                    format!(", which is {} mod 7", self.offset)
                },
                self.offset,
                if self.offset == 1 { "" } else { "s" },
                self.year_doomsday,
            ),
            HintStage::Answer => format!(
                "{} falls on a {}.",
                self.date.to_long_string(),
                self.answer,
            ),
        }
    }
}

fn ordinal_suffix(n: u8) -> &'static str {
    match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::{days_in_month, MAX_YEAR, MIN_YEAR};

    #[test]
    fn century_anchors_match_published_values() {
        assert_eq!(century_anchor(18), Weekday::Friday, "1800s");
        assert_eq!(century_anchor(19), Weekday::Wednesday, "1900s");
        assert_eq!(century_anchor(20), Weekday::Tuesday, "2000s");
        assert_eq!(century_anchor(21), Weekday::Sunday, "2100s");
        // The cycle has period 4.
        assert_eq!(century_anchor(16), century_anchor(20));
        assert_eq!(century_anchor(24), century_anchor(20));
    }

    #[test]
    fn year_doomsdays_match_published_values() {
        assert_eq!(year_doomsday(2000), Weekday::Tuesday);
        assert_eq!(year_doomsday(2026), Weekday::Saturday);
        assert_eq!(year_doomsday(1985), Weekday::Thursday);
        assert_eq!(year_doomsday(1900), Weekday::Wednesday);
    }

    #[test]
    fn doomsday_dates_all_share_the_year_doomsday() {
        // The defining property: every memorable doomsday date in a year falls on the same day.
        for year in [1583, 1900, 1999, 2000, 2024, 2026, 2100] {
            let expected = year_doomsday(year);
            for month in 1..=12u8 {
                let day = month_doomsday(year, month);
                let date = Date::new(year, month, day).unwrap();
                assert_eq!(
                    date.weekday(),
                    expected,
                    "{} should be the year's doomsday {expected}",
                    date.to_iso_string(),
                );
            }
        }
    }

    #[test]
    fn leap_years_shift_january_and_february() {
        assert_eq!(month_doomsday(2024, 1), 4);
        assert_eq!(month_doomsday(2023, 1), 3);
        assert_eq!(month_doomsday(2024, 2), 29);
        assert_eq!(month_doomsday(2023, 2), 28);
        // 1900 is divisible by 100 but not 400, so it is *not* a leap year.
        assert_eq!(month_doomsday(1900, 1), 3);
        assert_eq!(month_doomsday(1900, 2), 28);
    }

    #[test]
    fn solution_trace_is_internally_consistent() {
        let date = Date::new(2026, 7, 26).unwrap();
        let s = solve(date);
        assert_eq!(s.century_anchor, Weekday::Tuesday);
        assert_eq!(s.year_step.year_of_century, 26);
        assert_eq!(s.year_step.dozens, 2);
        assert_eq!(s.year_step.remainder, 2);
        assert_eq!(s.year_step.quarters, 0);
        assert_eq!(s.year_step.sum, 4);
        assert_eq!(s.year_doomsday, Weekday::Saturday);
        assert_eq!(s.month_doomsday, 11);
        assert_eq!(s.raw_offset, 15);
        assert_eq!(s.offset, 1);
        assert_eq!(s.answer, Weekday::Sunday);
        assert_eq!(s.answer, date.weekday());
    }

    #[test]
    fn every_hint_stage_renders_without_panicking() {
        for date in [
            Date::new(2024, 1, 1).unwrap(),   // leap-year January edge
            Date::new(1900, 2, 28).unwrap(),  // non-leap February edge
            Date::new(2026, 7, 11).unwrap(),  // offset of exactly zero
            Date::new(1987, 3, 1).unwrap(),   // negative raw offset
        ] {
            let s = solve(date);
            for stage in HintStage::ALL {
                assert!(!s.hint_text(stage).is_empty(), "{stage:?} produced no text");
            }
        }
    }

    /// The headline correctness gate.
    ///
    /// Doomsday and `days_from_civil` share no code and derive from different insights, so
    /// agreement across every date in the supported range is strong evidence both are right.
    #[test]
    fn doomsday_agrees_with_ground_truth_over_full_range() {
        let mut checked = 0u32;
        for year in MIN_YEAR..=MAX_YEAR {
            for month in 1..=12u8 {
                for day in 1..=days_in_month(year, month) {
                    let date = Date::new(year, month, day).unwrap();
                    assert_eq!(
                        solve(date).answer,
                        date.weekday(),
                        "mismatch at {}",
                        date.to_iso_string(),
                    );
                    checked += 1;
                }
            }
        }
        // Sanity-check that the loop actually ran over the range we think it did.
        assert!(checked > 800_000, "only checked {checked} dates");
    }
}
