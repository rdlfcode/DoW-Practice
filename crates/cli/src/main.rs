//! Terminal drill: same `dow-core` session logic the web app uses, over stdin/stdout.
//!
//! No timing precision beyond whole seconds (no dependency on a clock crate), and no
//! persistence between runs — this exists to exercise the core crate quickly from a shell,
//! not to replace the phone app.

use std::io::{self, Write};
use std::time::Instant;

use dow_core::{parse_answer, DateRange, Parse, SelectionMode, Session, Stats};

fn main() {
    println!("DoW-Practice — terminal drill");
    println!("Answer with 1-7 (1=Mon..7=Sun, 0 also means Sunday) or a letter abbreviation (Th, Su, ...).");
    println!("Commands: 'hint', 'skip', 'stats', 'quit'.\n");

    let range = DateRange::from_years(1970, 2050).expect("default range is valid");
    let seed = Instant::now().elapsed().as_nanos() as u64 ^ 0x5DEECE66D;
    let mut session = Session::new(range, SelectionMode::Uniform, Stats::default(), seed);

    loop {
        let question = session.current();
        print!("{}  ? ", question.date.to_long_string());
        io::stdout().flush().ok();

        let mut line = String::new();
        if io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
            break; // stdin closed
        }
        let input = line.trim();
        let started = Instant::now();

        match input.to_ascii_lowercase().as_str() {
            "quit" | "exit" | "q" => break,
            "stats" => {
                print_stats(&session.stats);
                continue;
            }
            "hint" => {
                match session.reveal_next_hint() {
                    Some(stage) => println!("  {}", session.current().solution().hint_text(stage)),
                    None => println!("  no more hints for this one"),
                }
                continue;
            }
            "skip" => {
                let outcome = session.skip(started.elapsed().as_millis() as f64).unwrap();
                println!("  skipped — it was {}\n", outcome.expected);
                session.next_question();
                continue;
            }
            _ => {}
        }

        match parse_answer(input) {
            Parse::Complete(given) => {
                let elapsed = started.elapsed().as_millis() as f64;
                let outcome = session.answer(given, elapsed).unwrap();
                if outcome.correct {
                    println!("  correct! ({:.1}s)\n", elapsed / 1000.0);
                } else {
                    println!("  no — it was {}\n", outcome.expected);
                }
                session.next_question();
            }
            Parse::Pending => println!("  ambiguous, try a longer abbreviation (e.g. Th, Su)\n"),
            Parse::Invalid => println!("  not a weekday — try 1-7, or M/Tu/W/Th/F/Sa/Su\n"),
        }
    }

    print_stats(&session.stats);
    println!("bye.");
}

fn print_stats(stats: &Stats) {
    println!("--- stats ---");
    println!(
        "total: {}/{} ({:.0}%)",
        stats.total_correct,
        stats.total_attempts,
        stats.accuracy().unwrap_or(0.0) * 100.0,
    );
    if let Some(rolling) = stats.rolling_accuracy() {
        println!(
            "last {}: {:.0}%",
            stats.rolling_sample_size(),
            rolling * 100.0,
        );
    }
    println!(
        "streak: {} (best {})",
        stats.current_streak, stats.best_streak,
    );
    if let Some(median) = stats.median_time_ms() {
        println!("median unaided time: {:.1}s", median / 1000.0);
    }
    let weak = stats.weak_spots(5);
    if !weak.is_empty() {
        println!("weakest spots:");
        for spot in weak {
            println!(
                "  {} {}: {:.0}% ({}/{})",
                spot.kind,
                spot.label,
                spot.stat.accuracy().unwrap_or(0.0) * 100.0,
                spot.stat.correct,
                spot.stat.attempts,
            );
        }
    }
    println!();
}
