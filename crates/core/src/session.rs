//! Drill state: which date is being asked, what happened to the last answer, and how the next
//! date gets chosen.
//!
//! This module is deliberately free of any timing or storage calls. The caller measures elapsed
//! time and supplies the RNG seed, which keeps the whole crate testable without a browser.

use serde::{Deserialize, Serialize};

use crate::date::{Date, Weekday};
use crate::doomsday::{self, HintStage, Solution};
use crate::range::DateRange;
use crate::rng::Rng;
use crate::stats::Stats;

/// How the next date is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SelectionMode {
    /// Every date in the range is equally likely.
    #[default]
    Uniform,
    /// Dates in weak buckets come up more often.
    Adaptive,
}

impl SelectionMode {
    pub fn label(self) -> &'static str {
        match self {
            SelectionMode::Uniform => "Uniform",
            SelectionMode::Adaptive => "Adaptive",
        }
    }
}

/// Minimum chance that any given candidate date is accepted in adaptive mode.
///
/// Without a floor, mastered buckets would stop appearing entirely and quietly decay.
const ADAPTIVE_FLOOR: f64 = 0.2;
/// Give up biasing after this many rejections and take whatever came up.
///
/// Bounds the worst case so a pathological weight distribution cannot hang the UI.
const ADAPTIVE_MAX_TRIES: u32 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub date: Date,
    /// How many hint stages have been revealed for this question so far.
    pub hints_shown: u8,
}

impl Question {
    pub fn solution(&self) -> Solution {
        doomsday::solve(self.date)
    }

    /// Hint stages revealed so far, in order.
    pub fn revealed_hints(&self) -> impl Iterator<Item = HintStage> {
        (0..self.hints_shown).filter_map(HintStage::from_index)
    }

    pub fn hints_remaining(&self) -> u8 {
        HintStage::COUNT.saturating_sub(self.hints_shown)
    }
}

/// The result of grading one answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub date: Date,
    pub given: Weekday,
    pub expected: Weekday,
    pub correct: bool,
    pub hints_shown: u8,
    /// Milliseconds from the question appearing to the answer being submitted.
    pub elapsed_ms: OrderedMs,
    /// Set when this answer beat the previous best time.
    pub personal_best: bool,
    /// The full worked solution, always available so the UI can explain a miss.
    pub solution: Solution,
}

/// Wrapper giving elapsed times `Eq`, which `Outcome` needs and `f64` cannot provide.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct OrderedMs(pub f64);

impl Eq for OrderedMs {}

impl OrderedMs {
    pub fn seconds(self) -> f64 {
        self.0 / 1_000.0
    }
}

pub struct Session {
    pub range: DateRange,
    pub mode: SelectionMode,
    pub stats: Stats,
    rng: Rng,
    current: Question,
    /// `Some` once the current question has been graded; cleared by [`Session::next_question`].
    last_outcome: Option<Outcome>,
}

impl Session {
    /// Start a drill. `seed` supplies entropy; the caller decides where it comes from.
    pub fn new(range: DateRange, mode: SelectionMode, stats: Stats, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let date = pick_date(&range, mode, &stats, &mut rng);
        Session {
            range,
            mode,
            stats,
            rng,
            current: Question { date, hints_shown: 0 },
            last_outcome: None,
        }
    }

    pub fn current(&self) -> &Question {
        &self.current
    }

    pub fn last_outcome(&self) -> Option<&Outcome> {
        self.last_outcome.as_ref()
    }

    /// Whether the current question has already been graded and is showing feedback.
    pub fn is_answered(&self) -> bool {
        self.last_outcome.is_some()
    }

    /// Grade an answer against the current question.
    ///
    /// Returns `None` if the question was already answered, so a double keypress during the
    /// feedback pause cannot record a second attempt.
    pub fn answer(&mut self, given: Weekday, elapsed_ms: f64) -> Option<&Outcome> {
        if self.last_outcome.is_some() {
            return None;
        }

        let solution = self.current.solution();
        let correct = given == solution.answer;
        let hints_shown = self.current.hints_shown;

        let previous_best = self.stats.best_time_ms;
        self.stats
            .record(self.current.date, correct, elapsed_ms, hints_shown);
        let personal_best = correct
            && hints_shown == 0
            && self.stats.best_time_ms == Some(elapsed_ms)
            && previous_best.is_some_and(|best| elapsed_ms < best);

        self.last_outcome = Some(Outcome {
            date: self.current.date,
            given,
            expected: solution.answer,
            correct,
            hints_shown,
            elapsed_ms: OrderedMs(elapsed_ms),
            personal_best,
            solution,
        });
        self.last_outcome.as_ref()
    }

    /// Give up on the current question, recording it as a miss.
    ///
    /// Skipping has to cost something, otherwise it becomes a free way to dodge hard dates and
    /// the weak-spot data stops meaning anything.
    pub fn skip(&mut self, elapsed_ms: f64) -> Option<&Outcome> {
        if self.last_outcome.is_some() {
            return None;
        }
        let solution = self.current.solution();
        // Record the answer as the day *before* the truth so it can never read as correct.
        self.answer(solution.answer.offset(-1), elapsed_ms)
    }

    /// Advance to a freshly chosen date and clear the feedback state.
    pub fn next_question(&mut self) -> &Question {
        let date = pick_date(&self.range, self.mode, &self.stats, &mut self.rng);
        self.current = Question { date, hints_shown: 0 };
        self.last_outcome = None;
        &self.current
    }

    /// Reveal one more hint stage, or `None` when the answer is already showing.
    pub fn reveal_next_hint(&mut self) -> Option<HintStage> {
        let stage = HintStage::from_index(self.current.hints_shown)?;
        self.current.hints_shown += 1;
        Some(stage)
    }

    /// Swap the date range, which also re-rolls the current question so the drill never sits on
    /// a date outside the new range.
    pub fn set_range(&mut self, range: DateRange) {
        self.range = range;
        self.next_question();
    }

    pub fn set_mode(&mut self, mode: SelectionMode) {
        self.mode = mode;
    }
}

/// Choose the next date, biasing toward weak buckets in adaptive mode.
///
/// Uses rejection sampling rather than building a weighted distribution: a range can span
/// hundreds of thousands of days, and materialising a weight per day would be absurd for what
/// amounts to a nudge in the odds.
fn pick_date(range: &DateRange, mode: SelectionMode, stats: &Stats, rng: &mut Rng) -> Date {
    match mode {
        SelectionMode::Uniform => range.sample(rng),
        SelectionMode::Adaptive => {
            for _ in 0..ADAPTIVE_MAX_TRIES {
                let candidate = range.sample(rng);
                let weight = stats.difficulty_weight(candidate);
                let accept = ADAPTIVE_FLOOR + (1.0 - ADAPTIVE_FLOOR) * weight;
                if rng.next_f64() < accept {
                    return candidate;
                }
            }
            range.sample(rng)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        Session::new(
            DateRange::from_years(1970, 2050).unwrap(),
            SelectionMode::Uniform,
            Stats::default(),
            42,
        )
    }

    #[test]
    fn starts_on_a_date_inside_the_range() {
        let s = session();
        assert!(s.range.contains(s.current().date));
        assert_eq!(s.current().hints_shown, 0);
        assert!(!s.is_answered());
    }

    #[test]
    fn grades_against_the_true_weekday() {
        let mut s = session();
        let truth = s.current().date.weekday();

        let outcome = s.answer(truth, 1_500.0).unwrap().clone();
        assert!(outcome.correct);
        assert_eq!(outcome.expected, truth);
        assert_eq!(s.stats.total_correct, 1);

        s.next_question();
        let truth = s.current().date.weekday();
        let outcome = s.answer(truth.offset(1), 1_500.0).unwrap().clone();
        assert!(!outcome.correct);
        assert_eq!(outcome.expected, truth);
        assert_eq!(s.stats.total_attempts, 2);
        assert_eq!(s.stats.total_correct, 1);
    }

    #[test]
    fn a_second_answer_is_ignored_until_the_next_question() {
        let mut s = session();
        let truth = s.current().date.weekday();
        assert!(s.answer(truth, 1_000.0).is_some());
        assert!(s.answer(truth, 1_000.0).is_none(), "double-submit must not count");
        assert_eq!(s.stats.total_attempts, 1);

        s.next_question();
        assert!(!s.is_answered(), "feedback state clears on advance");
        assert!(s.answer(s.current().date.weekday(), 1_000.0).is_some());
        assert_eq!(s.stats.total_attempts, 2);
    }

    #[test]
    fn hints_reveal_in_order_then_run_out() {
        let mut s = session();
        let expected = HintStage::ALL;
        for (i, stage) in expected.iter().enumerate() {
            assert_eq!(s.reveal_next_hint(), Some(*stage));
            assert_eq!(s.current().hints_shown as usize, i + 1);
        }
        assert_eq!(s.reveal_next_hint(), None, "no sixth stage exists");
        assert_eq!(s.current().hints_remaining(), 0);
    }

    #[test]
    fn hints_revealed_after_grading_do_not_rewrite_the_attempt() {
        // What the web UI's "Explain" button does: walk the working after a miss. The attempt is
        // already banked, so the extra reveals must not retroactively mark it as hinted.
        let mut s = session();
        let truth = s.current().date.weekday();
        s.answer(truth.offset(1), 2_000.0);
        assert_eq!(s.stats.unaided_attempts, 1);

        for _ in 0..HintStage::COUNT {
            assert!(s.reveal_next_hint().is_some());
        }
        assert_eq!(s.last_outcome().unwrap().hints_shown, 0);
        assert_eq!(s.stats.unaided_attempts, 1, "explaining is not a hint");
        assert_eq!(s.stats.total_attempts, 1);
    }

    #[test]
    fn hint_count_resets_with_each_question() {
        let mut s = session();
        s.reveal_next_hint();
        s.reveal_next_hint();
        assert_eq!(s.current().hints_shown, 2);
        s.next_question();
        assert_eq!(s.current().hints_shown, 0);
    }

    #[test]
    fn hinted_answers_are_flagged_in_the_outcome() {
        let mut s = session();
        s.reveal_next_hint();
        let truth = s.current().date.weekday();
        let outcome = s.answer(truth, 800.0).unwrap();
        assert!(outcome.correct);
        assert_eq!(outcome.hints_shown, 1);
        assert_eq!(s.stats.unaided_attempts, 0, "hinted answers are not unaided");
    }

    #[test]
    fn skipping_counts_as_a_miss_and_reveals_the_answer() {
        let mut s = session();
        let truth = s.current().date.weekday();
        let outcome = s.skip(9_000.0).unwrap().clone();

        assert!(!outcome.correct, "a skip must never grade as correct");
        assert_eq!(outcome.expected, truth);
        assert_eq!(outcome.solution.answer, truth);
        assert_eq!(s.stats.total_attempts, 1);
        assert_eq!(s.stats.current_streak, 0);
    }

    #[test]
    fn personal_best_needs_a_previous_best_to_beat() {
        let mut s = session();
        let truth = s.current().date.weekday();
        let first = s.answer(truth, 5_000.0).unwrap().clone();
        assert!(!first.personal_best, "the very first time sets no record");

        s.next_question();
        let truth = s.current().date.weekday();
        let faster = s.answer(truth, 1_000.0).unwrap().clone();
        assert!(faster.personal_best);

        s.next_question();
        let truth = s.current().date.weekday();
        let slower = s.answer(truth, 4_000.0).unwrap().clone();
        assert!(!slower.personal_best);
    }

    #[test]
    fn changing_range_moves_the_question_into_it() {
        let mut s = session();
        let narrow = DateRange::from_years(1800, 1801).unwrap();
        s.set_range(narrow);
        assert!(narrow.contains(s.current().date));
    }

    #[test]
    fn every_question_lands_in_range_over_a_long_run() {
        for mode in [SelectionMode::Uniform, SelectionMode::Adaptive] {
            let mut s = Session::new(
                DateRange::from_years(1583, 4000).unwrap(),
                mode,
                Stats::default(),
                7,
            );
            for _ in 0..2_000 {
                let truth = s.current().date.weekday();
                s.answer(truth, 1_000.0);
                let date = s.next_question().date;
                assert!(s.range.contains(date), "{mode:?} escaped the range");
            }
        }
    }

    #[test]
    fn adaptive_mode_favours_the_months_being_missed() {
        // Miss every question in the first half of the year, ace the second half, then check
        // the sampler responds. Ranges are whole years so months are equally available.
        let range = DateRange::from_years(1900, 2000).unwrap();
        let mut stats = Stats::default();
        for month in 1..=12u8 {
            let date = Date::new(1950, month, 10).unwrap();
            for _ in 0..20 {
                stats.record(date, month > 6, 1_000.0, 0);
            }
        }

        let mut rng = Rng::new(2024);
        let mut weak_half = 0;
        const DRAWS: usize = 4_000;
        for _ in 0..DRAWS {
            let date = pick_date(&range, SelectionMode::Adaptive, &stats, &mut rng);
            if date.month <= 6 {
                weak_half += 1;
            }
        }

        // Uniform sampling would give roughly half. The bias is a nudge, not a guarantee, so
        // this asserts a clear majority rather than a precise ratio.
        assert!(
            weak_half > DRAWS * 55 / 100,
            "adaptive mode drew the weak half only {weak_half}/{DRAWS} times",
        );
    }

    #[test]
    fn uniform_mode_ignores_weak_spots() {
        let range = DateRange::from_years(1900, 2000).unwrap();
        let mut stats = Stats::default();
        for month in 1..=12u8 {
            let date = Date::new(1950, month, 10).unwrap();
            for _ in 0..20 {
                stats.record(date, month > 6, 1_000.0, 0);
            }
        }

        let mut rng = Rng::new(2024);
        let mut weak_half = 0;
        const DRAWS: usize = 4_000;
        for _ in 0..DRAWS {
            let date = pick_date(&range, SelectionMode::Uniform, &stats, &mut rng);
            if date.month <= 6 {
                weak_half += 1;
            }
        }

        let ratio = weak_half as f64 / DRAWS as f64;
        assert!(
            (0.45..0.55).contains(&ratio),
            "uniform mode should stay near 50%, got {ratio:.3}",
        );
    }
}
