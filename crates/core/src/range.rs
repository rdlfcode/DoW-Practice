//! The span of dates a drill draws from.

use serde::{Deserialize, Serialize};

use crate::date::{Date, DateError, MAX_YEAR, MIN_YEAR};
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateRange {
    pub start: Date,
    pub end: Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeError {
    Bound(DateError),
    Inverted,
}

impl core::fmt::Display for RangeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RangeError::Bound(e) => write!(f, "{e}"),
            RangeError::Inverted => write!(f, "the start date must not be after the end date"),
        }
    }
}

impl DateRange {
    pub fn new(start: Date, end: Date) -> Result<Self, RangeError> {
        if start > end {
            return Err(RangeError::Inverted);
        }
        Ok(DateRange { start, end })
    }

    /// Build from raw components, validating both bounds and their ordering.
    pub fn from_parts(
        (sy, sm, sd): (i32, u8, u8),
        (ey, em, ed): (i32, u8, u8),
    ) -> Result<Self, RangeError> {
        let start = Date::new(sy, sm, sd).map_err(RangeError::Bound)?;
        let end = Date::new(ey, em, ed).map_err(RangeError::Bound)?;
        DateRange::new(start, end)
    }

    /// Whole years inclusive, the common case for presets.
    pub fn from_years(start_year: i32, end_year: i32) -> Result<Self, RangeError> {
        DateRange::from_parts((start_year, 1, 1), (end_year, 12, 31))
    }

    pub fn contains(&self, date: Date) -> bool {
        date >= self.start && date <= self.end
    }

    /// Number of days in the range, counting both endpoints.
    pub fn len_days(&self) -> i64 {
        self.end.days_since_epoch() - self.start.days_since_epoch() + 1
    }

    /// A uniformly random date within the range.
    pub fn sample(&self, rng: &mut Rng) -> Date {
        let offset = rng.below(self.len_days() as u64) as i64;
        Date::from_days_since_epoch(self.start.days_since_epoch() + offset)
    }

    pub fn label(&self) -> String {
        format!("{} → {}", self.start.to_iso_string(), self.end.to_iso_string())
    }
}

impl Default for DateRange {
    fn default() -> Self {
        // The user's stated example range.
        DateRange::from_years(1970, 2050).expect("default range is valid")
    }
}

/// A named range offered as a one-tap option in the UI.
pub struct Preset {
    pub name: &'static str,
    pub start_year: i32,
    pub end_year: i32,
}

/// Quick-select ranges, ordered roughly from easiest to hardest.
///
/// Single-century ranges are easier because the century anchor is constant, so the drill
/// reduces to the year and month steps.
pub const PRESETS: [Preset; 6] = [
    Preset { name: "This century", start_year: 2000, end_year: 2099 },
    Preset { name: "1900s", start_year: 1900, end_year: 1999 },
    Preset { name: "1970–2050", start_year: 1970, end_year: 2050 },
    Preset { name: "Living memory", start_year: 1925, end_year: 2035 },
    Preset { name: "1800–2199", start_year: 1800, end_year: 2199 },
    Preset { name: "Everything", start_year: MIN_YEAR, end_year: MAX_YEAR },
];

impl Preset {
    pub fn range(&self) -> DateRange {
        DateRange::from_years(self.start_year, self.end_year).expect("presets are valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_inverted_ranges() {
        assert_eq!(
            DateRange::from_years(2000, 1990),
            Err(RangeError::Inverted),
        );
        assert!(DateRange::from_years(2000, 2000).is_ok(), "single year is valid");
    }

    #[test]
    fn rejects_out_of_range_bounds() {
        assert!(matches!(
            DateRange::from_years(1500, 2000),
            Err(RangeError::Bound(_)),
        ));
    }

    #[test]
    fn length_counts_both_endpoints() {
        let single = DateRange::from_parts((2024, 3, 1), (2024, 3, 1)).unwrap();
        assert_eq!(single.len_days(), 1);
        assert_eq!(DateRange::from_years(2023, 2023).unwrap().len_days(), 365);
        assert_eq!(DateRange::from_years(2024, 2024).unwrap().len_days(), 366);
    }

    #[test]
    fn samples_land_inside_the_range() {
        let range = DateRange::from_years(1970, 2050).unwrap();
        let mut rng = Rng::new(1234);
        for _ in 0..5_000 {
            let date = range.sample(&mut rng);
            assert!(range.contains(date), "{} escaped the range", date.to_iso_string());
        }
    }

    #[test]
    fn narrow_ranges_still_sample() {
        // A single-day range must return that day rather than looping or panicking.
        let range = DateRange::from_parts((2026, 7, 26), (2026, 7, 26)).unwrap();
        let mut rng = Rng::new(5);
        for _ in 0..10 {
            assert_eq!(range.sample(&mut rng), range.start);
        }
    }

    #[test]
    fn all_presets_are_constructible() {
        for preset in PRESETS {
            let range = preset.range();
            assert!(range.len_days() > 0, "{} is empty", preset.name);
        }
    }
}
