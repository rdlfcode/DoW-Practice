//! Parsing typed answers.
//!
//! The drill auto-submits as soon as an answer is unambiguous, so parsing has three outcomes
//! rather than two: a buffer can be a complete answer, a valid prefix that needs another
//! character, or junk. `T` and `S` are the interesting cases — each prefixes two weekdays, so
//! they must wait rather than guess.

use crate::date::Weekday;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parse {
    /// The buffer unambiguously names a weekday; grade it immediately.
    Complete(Weekday),
    /// A valid prefix of more than one weekday. Wait for another character.
    Pending,
    /// Cannot become a valid answer no matter what is typed next.
    Invalid,
}

/// Interpret an answer buffer.
///
/// Accepts either numbering convention:
/// - `1`..=`6` are Monday..Saturday, and **both** `0` and `7` mean Sunday. The ISO scheme
///   (1=Mon..7=Sun) and the Doomsday scheme (0=Sun..6=Sat) agree on 1..=6, so accepting both
///   endpoints for Sunday lets you drill in either convention with no ambiguity.
///
/// Or any unambiguous prefix of a weekday name, case-insensitively: `m`, `tu`, `w`, `th`, `f`,
/// `sa`, `su`, up to the full `wednesday`.
pub fn parse_answer(buf: &str) -> Parse {
    let buf = buf.trim();
    if buf.is_empty() {
        return Parse::Pending;
    }

    if let Some(weekday) = parse_digit(buf) {
        return weekday.map_or(Parse::Invalid, Parse::Complete);
    }

    if !buf.chars().all(|c| c.is_ascii_alphabetic()) {
        return Parse::Invalid;
    }

    // Prefix-match against the full names. Whether a prefix is unambiguous falls out of the
    // match count, so `t`/`s` need no special-casing.
    let lower = buf.to_ascii_lowercase();
    let mut matches = Weekday::ALL
        .iter()
        .filter(|w| w.name().to_ascii_lowercase().starts_with(&lower));

    match (matches.next(), matches.next()) {
        (Some(&only), None) => Parse::Complete(only),
        (Some(_), Some(_)) => Parse::Pending,
        (None, _) => Parse::Invalid,
    }
}

/// Interpret a purely numeric buffer. `None` means "not numeric"; `Some(None)` means "numeric
/// but out of range".
fn parse_digit(buf: &str) -> Option<Option<Weekday>> {
    let mut chars = buf.chars();
    let first = chars.next()?;
    if !first.is_ascii_digit() {
        return None;
    }
    // Multi-digit input is numeric but can never be a valid weekday.
    if chars.next().is_some() {
        return Some(None);
    }
    Some(match first {
        '0' | '7' => Some(Weekday::Sunday),
        '1' => Some(Weekday::Monday),
        '2' => Some(Weekday::Tuesday),
        '3' => Some(Weekday::Wednesday),
        '4' => Some(Weekday::Thursday),
        '5' => Some(Weekday::Friday),
        '6' => Some(Weekday::Saturday),
        _ => None,
    })
}

/// Whether a keystroke could contribute to an answer, used to filter keyboard events before
/// they reach the buffer.
pub fn is_answer_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_accept_both_conventions() {
        assert_eq!(parse_answer("1"), Parse::Complete(Weekday::Monday));
        assert_eq!(parse_answer("2"), Parse::Complete(Weekday::Tuesday));
        assert_eq!(parse_answer("3"), Parse::Complete(Weekday::Wednesday));
        assert_eq!(parse_answer("4"), Parse::Complete(Weekday::Thursday));
        assert_eq!(parse_answer("5"), Parse::Complete(Weekday::Friday));
        assert_eq!(parse_answer("6"), Parse::Complete(Weekday::Saturday));
        // Both ends of the week mean Sunday.
        assert_eq!(parse_answer("7"), Parse::Complete(Weekday::Sunday));
        assert_eq!(parse_answer("0"), Parse::Complete(Weekday::Sunday));
    }

    #[test]
    fn unambiguous_letters_complete_immediately() {
        assert_eq!(parse_answer("m"), Parse::Complete(Weekday::Monday));
        assert_eq!(parse_answer("w"), Parse::Complete(Weekday::Wednesday));
        assert_eq!(parse_answer("f"), Parse::Complete(Weekday::Friday));
    }

    #[test]
    fn t_and_s_wait_for_a_second_character() {
        assert_eq!(parse_answer("t"), Parse::Pending, "Tuesday or Thursday");
        assert_eq!(parse_answer("s"), Parse::Pending, "Saturday or Sunday");
        assert_eq!(parse_answer("tu"), Parse::Complete(Weekday::Tuesday));
        assert_eq!(parse_answer("th"), Parse::Complete(Weekday::Thursday));
        assert_eq!(parse_answer("sa"), Parse::Complete(Weekday::Saturday));
        assert_eq!(parse_answer("su"), Parse::Complete(Weekday::Sunday));
    }

    #[test]
    fn parsing_is_case_insensitive_and_accepts_full_names() {
        assert_eq!(parse_answer("TH"), Parse::Complete(Weekday::Thursday));
        assert_eq!(parse_answer("Th"), Parse::Complete(Weekday::Thursday));
        assert_eq!(parse_answer("thursday"), Parse::Complete(Weekday::Thursday));
        assert_eq!(parse_answer("WEDNESDAY"), Parse::Complete(Weekday::Wednesday));
        assert_eq!(parse_answer(" su "), Parse::Complete(Weekday::Sunday));
    }

    #[test]
    fn every_abbreviation_round_trips() {
        for w in Weekday::ALL {
            assert_eq!(parse_answer(w.abbrev()), Parse::Complete(w), "{}", w.abbrev());
            assert_eq!(parse_answer(w.name()), Parse::Complete(w), "{}", w.name());
            assert_eq!(
                parse_answer(&w.iso_number().to_string()),
                Parse::Complete(w),
                "iso {}",
                w.iso_number(),
            );
        }
    }

    #[test]
    fn junk_is_rejected() {
        assert_eq!(parse_answer("8"), Parse::Invalid);
        assert_eq!(parse_answer("9"), Parse::Invalid);
        assert_eq!(parse_answer("12"), Parse::Invalid, "multi-digit");
        assert_eq!(parse_answer("x"), Parse::Invalid);
        assert_eq!(parse_answer("tz"), Parse::Invalid, "valid prefix, invalid follow-up");
        assert_eq!(parse_answer("mondays"), Parse::Invalid, "past the full name");
        assert_eq!(parse_answer("!"), Parse::Invalid);
        assert_eq!(parse_answer(""), Parse::Pending, "nothing typed yet");
    }
}
