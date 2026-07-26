//! Core logic for the DoW-Practice drill: calendar arithmetic, Conway's Doomsday algorithm,
//! answer parsing, scoring, and question selection.
//!
//! Everything here is platform-free — no clock, no storage, no DOM. Callers supply elapsed
//! times and an RNG seed, which is what lets the whole crate be tested natively in
//! milliseconds instead of through a browser.

pub mod date;
pub mod doomsday;
pub mod parse;
pub mod range;
pub mod rng;
pub mod session;
pub mod stats;

pub use date::{Date, Weekday};
pub use doomsday::{HintStage, Solution};
pub use parse::{parse_answer, Parse};
pub use range::{DateRange, Preset, PRESETS};
pub use session::{Outcome, Question, SelectionMode, Session};
pub use stats::Stats;

use serde::{Deserialize, Serialize};

/// Schema version of the persisted blob.
///
/// Bump when a change cannot be absorbed by serde defaults; [`SavedState::load`] discards
/// anything it does not recognise rather than trying to migrate.
pub const SAVE_VERSION: u32 = 1;

/// Everything that survives a page reload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedState {
    pub version: u32,
    pub stats: Stats,
    pub range: DateRange,
    pub mode: SelectionMode,
}

impl Default for SavedState {
    fn default() -> Self {
        SavedState {
            version: SAVE_VERSION,
            stats: Stats::default(),
            range: DateRange::default(),
            mode: SelectionMode::default(),
        }
    }
}

impl SavedState {
    /// Parse a stored blob, falling back to defaults on anything unusable.
    ///
    /// A corrupt or stale value must never keep the app from starting — losing practice
    /// history is a far smaller cost than a blank screen with no way to recover.
    pub fn load(raw: &str) -> Self {
        match serde_json::from_str::<SavedState>(raw) {
            Ok(state) if state.version == SAVE_VERSION => state,
            _ => SavedState::default(),
        }
    }

    pub fn save(&self) -> String {
        serde_json::to_string(self).expect("SavedState is always serialisable")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_round_trips() {
        let mut state = SavedState::default();
        state.mode = SelectionMode::Adaptive;
        state.range = DateRange::from_years(1900, 1999).unwrap();
        state
            .stats
            .record(Date::new(1987, 3, 14).unwrap(), true, 2_000.0, 0);

        let restored = SavedState::load(&state.save());
        assert_eq!(restored.mode, SelectionMode::Adaptive);
        assert_eq!(restored.range, state.range);
        assert_eq!(restored.stats.total_attempts, 1);
        assert_eq!(restored.stats.best_streak, 1);
    }

    #[test]
    fn unusable_blobs_fall_back_to_defaults() {
        for raw in [
            "",
            "not json at all",
            "{",
            "null",
            "[1, 2, 3]",
            r#"{"version": 999, "stats": {}}"#, // a future schema we cannot read
        ] {
            let state = SavedState::load(raw);
            assert_eq!(state.version, SAVE_VERSION, "failed to recover from {raw:?}");
            assert_eq!(state.stats.total_attempts, 0);
            assert_eq!(state.range, DateRange::default());
        }
    }

    #[test]
    fn partial_blobs_keep_what_they_can() {
        let raw = format!(r#"{{"version": {SAVE_VERSION}, "stats": {{"total_attempts": 12}}}}"#);
        let state = SavedState::load(&raw);
        assert_eq!(state.stats.total_attempts, 12);
        assert_eq!(state.range, DateRange::default(), "missing range defaults");
    }

    /// End-to-end: play a short drill the way the UI would, then confirm the numbers add up.
    #[test]
    fn a_short_drill_scores_as_expected() {
        let mut session = Session::new(
            DateRange::from_years(1970, 2050).unwrap(),
            SelectionMode::Uniform,
            Stats::default(),
            2026,
        );

        for i in 0..10 {
            let truth = session.current().date.weekday();
            // Answer the way a user would: type an abbreviation and parse it.
            let typed = if i % 3 == 0 { truth.offset(1) } else { truth };
            let parsed = parse_answer(typed.abbrev());
            let Parse::Complete(given) = parsed else {
                panic!("abbreviation {} did not parse", typed.abbrev());
            };
            session.answer(given, 1_500.0);
            session.next_question();
        }

        assert_eq!(session.stats.total_attempts, 10);
        assert_eq!(session.stats.total_correct, 6, "every third answer was wrong");
        assert_eq!(session.stats.rolling_sample_size(), 10);
        assert_eq!(session.stats.best_streak, 2);
    }
}
