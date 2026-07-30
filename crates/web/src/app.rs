use dow_core::{parse_answer, Parse, SavedState, Session, Weekday};
use leptos::ev;
use leptos::prelude::*;
use web_sys::KeyboardEvent;

use crate::components::{AnswerPad, HintPanel, QuestionCard, RangePicker, StatsPanel};
use crate::{storage, time};

/// All the reactive state the drill needs, bundled so it can be passed to child components as
/// a single `Copy` prop instead of threading five signals through every function signature.
#[derive(Clone, Copy)]
pub struct Store {
    pub session: RwSignal<Session>,
    /// Timestamp the current question first appeared, for measuring answer latency.
    pub question_start_ms: RwSignal<f64>,
    /// Characters typed toward the current answer, via the physical/soft keyboard.
    pub buffer: RwSignal<String>,
}

impl Store {
    /// Grade `weekday` against the current question, ignored if already answered.
    ///
    /// Mirrors `Session::answer`'s own double-submit guard, but checking here too avoids
    /// computing an elapsed time for an answer that will just be discarded.
    pub fn submit(&self, weekday: Weekday) {
        if self.session.with(|s| s.is_answered()) {
            return;
        }
        let elapsed = time::now_ms() - self.question_start_ms.get_untracked();
        self.session.update(|s| {
            s.answer(weekday, elapsed);
        });
    }

    pub fn skip(&self) {
        if self.session.with(|s| s.is_answered()) {
            return;
        }
        let elapsed = time::now_ms() - self.question_start_ms.get_untracked();
        self.session.update(|s| {
            s.skip(elapsed);
        });
    }

    pub fn hint(&self) {
        if self.session.with(|s| s.is_answered()) {
            return;
        }
        self.session.update(|s| {
            s.reveal_next_hint();
        });
    }

    /// Reveal the next worked step *after* a miss, so the user can see where it went wrong.
    ///
    /// Reuses the hint reveal rather than duplicating it: grading already banked `hints_shown`
    /// in the outcome, so stepping through the working here cannot retro-edit the attempt's
    /// stats. Only offered on a miss — after a correct answer there is nothing to explain.
    pub fn explain(&self) {
        if !self.missed() {
            return;
        }
        self.session.update(|s| {
            s.reveal_next_hint();
        });
    }

    /// Whether the current question has been graded and came out wrong.
    pub fn missed(&self) -> bool {
        self.session
            .with(|s| s.last_outcome().is_some_and(|o| !o.correct))
    }

    /// Move to a new question and reset the per-question input state.
    pub fn advance(&self) {
        self.session.update(|s| {
            s.next_question();
        });
        self.reset_input();
    }

    /// Reset typed-answer and timing state without drawing a new question.
    ///
    /// Used after `Session::set_range`/`set_mode`, which already redraw the question
    /// internally — calling `advance` there would draw twice for no reason.
    pub fn reset_input(&self) {
        self.buffer.set(String::new());
        self.question_start_ms.set(time::now_ms());
    }
}

#[component]
pub fn App() -> impl IntoView {
    let saved = storage::load();
    let session = RwSignal::new(Session::new(
        saved.range,
        saved.mode,
        saved.stats,
        time::seed_from_clock(),
    ));

    let store = Store {
        session,
        question_start_ms: RwSignal::new(time::now_ms()),
        buffer: RwSignal::new(String::new()),
    };

    // Persist on every change to the session: answers, hints, range/mode changes, and resets
    // all mutate the same signal, so one effect covers all of them.
    Effect::new(move |_| {
        session.with(|s| {
            storage::save(&SavedState {
                version: dow_core::SAVE_VERSION,
                stats: s.stats.clone(),
                range: s.range,
                mode: s.mode,
            });
        });
    });

    window_event_listener(ev::keydown, move |ev: KeyboardEvent| {
        handle_keydown(store, ev);
    });

    view! {
        <div class="app">
            <header class="app-header">
                <h1>"Day of the Week Practice"</h1>
                <p class="subtitle">"using the Doomsday Algorithm"</p>
            </header>

            <main class="app-main">
                <QuestionCard store/>
                <AnswerPad store/>
                <HintPanel store/>
            </main>

            <aside class="app-aside">
                <RangePicker store/>
                <StatsPanel store/>
            </aside>
        </div>
    }
}

/// Keys that count as "continue" once a question has been graded.
fn is_continue_key(key: &str) -> bool {
    matches!(key, "Enter" | " " | "ArrowRight" | "n" | "N")
}

fn handle_keydown(store: Store, ev: KeyboardEvent) {
    // Leave browser/OS shortcuts alone.
    if ev.ctrl_key() || ev.meta_key() || ev.alt_key() {
        return;
    }

    let key = ev.key();

    if store.session.with(|s| s.is_answered()) {
        // Same key as the hint reveal, so "?" keeps meaning "show me more working" on both
        // sides of grading instead of skipping ahead to the next date.
        if key == "?" && store.missed() {
            ev.prevent_default();
            store.explain();
            return;
        }
        if is_continue_key(&key) || key.chars().count() == 1 {
            ev.prevent_default();
            store.advance();
        }
        return;
    }

    match key.as_str() {
        "Backspace" => {
            ev.prevent_default();
            store.buffer.update(|b| {
                b.pop();
            });
            return;
        }
        "Escape" => {
            ev.prevent_default();
            store.skip();
            return;
        }
        // Not "h"/"H": that would swallow the second keystroke of "Th" (Thursday) before it
        // ever reaches the buffer below. "?" is safe since no weekday abbreviation uses it.
        "?" => {
            ev.prevent_default();
            store.hint();
            return;
        }
        _ => {}
    }

    // Only single printable alphanumeric characters build an answer.
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return;
    };
    if !c.is_ascii_alphanumeric() {
        return;
    }

    ev.prevent_default();
    store.buffer.update(|b| b.push(c));
    let attempt = store.buffer.get_untracked();
    match parse_answer(&attempt) {
        Parse::Complete(weekday) => {
            store.submit(weekday);
        }
        Parse::Pending => {}
        Parse::Invalid => store.buffer.set(String::new()),
    }
}
