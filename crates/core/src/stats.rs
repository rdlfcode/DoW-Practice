//! Score tracking: totals, a rolling window, streaks, timings, and weak-spot buckets.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::date::{Date, Weekday, MONTH_NAMES};

/// How many recent answers feed the rolling accuracy figure.
pub const ROLLING_WINDOW: usize = 20;
/// How many recent timings are kept for the median.
pub const TIMING_WINDOW: usize = 100;
/// Attempts needed in a bucket before its accuracy is treated as meaningful.
pub const MIN_BUCKET_SAMPLES: u32 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketStat {
    pub attempts: u32,
    pub correct: u32,
}

impl BucketStat {
    fn record(&mut self, correct: bool) {
        self.attempts += 1;
        self.correct += u32::from(correct);
    }

    pub fn accuracy(&self) -> Option<f64> {
        (self.attempts > 0).then(|| self.correct as f64 / self.attempts as f64)
    }

    /// Error rate used to weight adaptive selection.
    ///
    /// Thinly-sampled buckets report 0.5 rather than an extreme value, so a single early miss
    /// cannot dominate the sampler before there is real evidence.
    pub fn error_weight(&self) -> f64 {
        if self.attempts < MIN_BUCKET_SAMPLES {
            return 0.5;
        }
        1.0 - (self.correct as f64 / self.attempts as f64)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub total_attempts: u32,
    pub total_correct: u32,
    /// Attempts answered without revealing any hint — the honest measure of recall.
    pub unaided_attempts: u32,
    pub unaided_correct: u32,
    pub current_streak: u32,
    pub best_streak: u32,
    /// Most recent results, newest last, capped at [`ROLLING_WINDOW`].
    pub recent: VecDeque<bool>,
    /// Times for recent *correct, unaided* answers, capped at [`TIMING_WINDOW`].
    pub recent_times_ms: VecDeque<f64>,
    pub best_time_ms: Option<f64>,
    pub by_century: BTreeMap<i32, BucketStat>,
    pub by_month: BTreeMap<u8, BucketStat>,
    pub by_weekday: BTreeMap<u8, BucketStat>,
}

impl Stats {
    /// Fold one answered question into the running totals.
    pub fn record(&mut self, date: Date, correct: bool, elapsed_ms: f64, hints_shown: u8) {
        self.total_attempts += 1;
        self.total_correct += u32::from(correct);

        let unaided = hints_shown == 0;
        if unaided {
            self.unaided_attempts += 1;
            self.unaided_correct += u32::from(correct);
        }

        if correct {
            self.current_streak += 1;
            self.best_streak = self.best_streak.max(self.current_streak);
        } else {
            self.current_streak = 0;
        }

        push_capped(&mut self.recent, correct, ROLLING_WINDOW);

        // Only unaided correct answers time you on recall; a hinted or wrong answer says
        // nothing useful about speed.
        if correct && unaided && elapsed_ms > 0.0 {
            push_capped(&mut self.recent_times_ms, elapsed_ms, TIMING_WINDOW);
            self.best_time_ms = Some(match self.best_time_ms {
                Some(best) => best.min(elapsed_ms),
                None => elapsed_ms,
            });
        }

        self.by_century.entry(date.century()).or_default().record(correct);
        self.by_month.entry(date.month).or_default().record(correct);
        self.by_weekday
            .entry(date.weekday().index())
            .or_default()
            .record(correct);
    }

    pub fn accuracy(&self) -> Option<f64> {
        (self.total_attempts > 0).then(|| self.total_correct as f64 / self.total_attempts as f64)
    }

    pub fn unaided_accuracy(&self) -> Option<f64> {
        (self.unaided_attempts > 0)
            .then(|| self.unaided_correct as f64 / self.unaided_attempts as f64)
    }

    /// Accuracy over the last [`ROLLING_WINDOW`] answers.
    pub fn rolling_accuracy(&self) -> Option<f64> {
        if self.recent.is_empty() {
            return None;
        }
        let hits = self.recent.iter().filter(|&&c| c).count();
        Some(hits as f64 / self.recent.len() as f64)
    }

    pub fn rolling_sample_size(&self) -> usize {
        self.recent.len()
    }

    /// Median of recent unaided correct answers. Median rather than mean because a single
    /// interrupted question would otherwise skew the figure badly.
    pub fn median_time_ms(&self) -> Option<f64> {
        if self.recent_times_ms.is_empty() {
            return None;
        }
        let mut sorted: Vec<f64> = self.recent_times_ms.iter().copied().collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).expect("timings are never NaN"));
        let mid = sorted.len() / 2;
        Some(if sorted.len().is_multiple_of(2) {
            (sorted[mid - 1] + sorted[mid]) / 2.0
        } else {
            sorted[mid]
        })
    }

    /// Combined difficulty weight for a date, in `0.0..=1.0`.
    ///
    /// Averages the error rates of the three buckets the date belongs to, so a date that is
    /// awkward on multiple axes outranks one that is merely in a weak century.
    pub fn difficulty_weight(&self, date: Date) -> f64 {
        let century = self.by_century.get(&date.century()).copied().unwrap_or_default();
        let month = self.by_month.get(&date.month).copied().unwrap_or_default();
        let weekday = self
            .by_weekday
            .get(&date.weekday().index())
            .copied()
            .unwrap_or_default();
        (century.error_weight() + month.error_weight() + weekday.error_weight()) / 3.0
    }

    /// Buckets sorted worst-accuracy-first, for the weak-spot table. Thinly-sampled buckets are
    /// excluded so the table reflects habits rather than noise.
    pub fn weak_spots(&self, limit: usize) -> Vec<WeakSpot> {
        let mut spots: Vec<WeakSpot> = Vec::new();

        let labelled = self
            .by_century
            .iter()
            .map(|(k, v)| (format!("{k}00s"), "Century", *v))
            .chain(
                self.by_month
                    .iter()
                    .filter(|(m, _)| (1..=12).contains(*m))
                    .map(|(m, v)| (MONTH_NAMES[(*m - 1) as usize].to_string(), "Month", *v)),
            )
            .chain(
                self.by_weekday
                    .iter()
                    .filter(|(d, _)| **d < 7)
                    .map(|(d, v)| (Weekday::from_index(*d).name().to_string(), "Weekday", *v)),
            );

        for (label, kind, stat) in labelled {
            if stat.attempts >= MIN_BUCKET_SAMPLES {
                spots.push(WeakSpot { label, kind, stat });
            }
        }

        spots.sort_by(|a, b| {
            let acc = a
                .stat
                .accuracy()
                .partial_cmp(&b.stat.accuracy())
                .expect("accuracies are never NaN");
            // Break ties toward the better-evidenced bucket.
            acc.then(b.stat.attempts.cmp(&a.stat.attempts))
        });
        spots.truncate(limit);
        spots
    }

    /// Wipe all history. The UI confirms before calling this.
    pub fn reset(&mut self) {
        *self = Stats::default();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeakSpot {
    pub label: String,
    /// Which axis this bucket measures: "Century", "Month", or "Weekday".
    pub kind: &'static str,
    pub stat: BucketStat,
}

fn push_capped<T>(queue: &mut VecDeque<T>, value: T, cap: usize) {
    queue.push_back(value);
    while queue.len() > cap {
        queue.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u8, d: u8) -> Date {
        Date::new(y, m, d).unwrap()
    }

    #[test]
    fn totals_and_accuracy_track_answers() {
        let mut stats = Stats::default();
        stats.record(date(2000, 1, 1), true, 1_000.0, 0);
        stats.record(date(2000, 1, 2), false, 2_000.0, 0);
        stats.record(date(2000, 1, 3), true, 1_500.0, 0);

        assert_eq!(stats.total_attempts, 3);
        assert_eq!(stats.total_correct, 2);
        assert!((stats.accuracy().unwrap() - 2.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn streaks_extend_and_reset() {
        let mut stats = Stats::default();
        for _ in 0..5 {
            stats.record(date(2000, 1, 1), true, 500.0, 0);
        }
        assert_eq!(stats.current_streak, 5);
        assert_eq!(stats.best_streak, 5);

        stats.record(date(2000, 1, 1), false, 500.0, 0);
        assert_eq!(stats.current_streak, 0, "a miss breaks the streak");
        assert_eq!(stats.best_streak, 5, "but the best is remembered");

        stats.record(date(2000, 1, 1), true, 500.0, 0);
        assert_eq!(stats.current_streak, 1);
        assert_eq!(stats.best_streak, 5);
    }

    #[test]
    fn rolling_window_forgets_old_answers() {
        let mut stats = Stats::default();
        // 20 misses, then 20 hits: the window should have fully turned over.
        for _ in 0..ROLLING_WINDOW {
            stats.record(date(2000, 1, 1), false, 500.0, 0);
        }
        assert_eq!(stats.rolling_accuracy(), Some(0.0));

        for _ in 0..ROLLING_WINDOW {
            stats.record(date(2000, 1, 1), true, 500.0, 0);
        }
        assert_eq!(stats.rolling_accuracy(), Some(1.0));
        assert_eq!(stats.recent.len(), ROLLING_WINDOW, "window stays capped");
        // The lifetime figure still remembers everything.
        assert_eq!(stats.accuracy(), Some(0.5));
    }

    #[test]
    fn hinted_answers_are_excluded_from_unaided_stats_and_timings() {
        let mut stats = Stats::default();
        stats.record(date(2000, 1, 1), true, 900.0, 2);

        assert_eq!(stats.total_attempts, 1, "still counts as an attempt");
        assert_eq!(stats.unaided_attempts, 0, "but not as an unaided one");
        assert_eq!(stats.best_time_ms, None, "hinted answers set no records");
        assert!(stats.median_time_ms().is_none());
    }

    #[test]
    fn wrong_answers_do_not_set_time_records() {
        let mut stats = Stats::default();
        stats.record(date(2000, 1, 1), false, 10.0, 0);
        assert_eq!(stats.best_time_ms, None, "a fast wrong answer is not a record");
    }

    #[test]
    fn median_time_handles_both_parities() {
        let mut stats = Stats::default();
        for ms in [3_000.0, 1_000.0, 2_000.0] {
            stats.record(date(2000, 1, 1), true, ms, 0);
        }
        assert_eq!(stats.median_time_ms(), Some(2_000.0));

        stats.record(date(2000, 1, 1), true, 4_000.0, 0);
        assert_eq!(stats.median_time_ms(), Some(2_500.0));
        assert_eq!(stats.best_time_ms, Some(1_000.0));
    }

    #[test]
    fn unsampled_buckets_report_neutral_difficulty() {
        let stats = Stats::default();
        // With no history at all, every date should be equally likely to be picked.
        assert!((stats.difficulty_weight(date(1987, 3, 14)) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn repeated_misses_raise_a_bucket_difficulty() {
        let mut stats = Stats::default();
        let hard = date(1887, 3, 14);
        for _ in 0..10 {
            stats.record(hard, false, 500.0, 0);
        }
        let easy = date(2001, 8, 8);
        for _ in 0..10 {
            stats.record(easy, true, 500.0, 0);
        }
        assert!(
            stats.difficulty_weight(hard) > stats.difficulty_weight(easy),
            "missed buckets must outweigh mastered ones",
        );
    }

    #[test]
    fn weak_spots_are_worst_first_and_ignore_thin_samples() {
        let mut stats = Stats::default();
        for _ in 0..MIN_BUCKET_SAMPLES {
            stats.record(date(1887, 3, 1), false, 500.0, 0);
        }
        for _ in 0..MIN_BUCKET_SAMPLES {
            stats.record(date(2001, 8, 1), true, 500.0, 0);
        }
        // One lonely attempt: below the sampling threshold, so it must not appear.
        stats.record(date(1650, 5, 1), false, 500.0, 0);

        let spots = stats.weak_spots(20);
        assert!(!spots.is_empty());
        let first = spots[0].stat.accuracy().unwrap();
        let last = spots.last().unwrap().stat.accuracy().unwrap();
        assert!(first <= last, "weak spots must be sorted worst-first");
        assert!(
            !spots.iter().any(|s| s.label == "1600s"),
            "thinly-sampled buckets should be withheld",
        );
    }

    #[test]
    fn stats_survive_a_json_round_trip() {
        let mut stats = Stats::default();
        stats.record(date(1987, 3, 14), true, 1_234.0, 0);
        stats.record(date(2024, 2, 29), false, 5_000.0, 1);

        let json = serde_json::to_string(&stats).unwrap();
        let restored: Stats = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.total_attempts, stats.total_attempts);
        assert_eq!(restored.total_correct, stats.total_correct);
        assert_eq!(restored.best_streak, stats.best_streak);
        assert_eq!(restored.recent, stats.recent);
        assert_eq!(restored.by_century, stats.by_century);
        assert_eq!(restored.by_month, stats.by_month);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        // Guards forward compatibility: an older saved blob must still load.
        let restored: Stats = serde_json::from_str(r#"{"total_attempts": 7}"#).unwrap();
        assert_eq!(restored.total_attempts, 7);
        assert_eq!(restored.total_correct, 0);
        assert!(restored.recent.is_empty());
    }
}
