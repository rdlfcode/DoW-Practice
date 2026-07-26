use dow_core::Weekday;
use leptos::prelude::*;

use crate::app::Store;

/// Display order, Monday-first, since that is how a paper week planner reads. The internal
/// `Weekday` enum is Sunday-first because that is the convention Doomsday hints use.
const PAD_ORDER: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

#[component]
pub fn AnswerPad(store: Store) -> impl IntoView {
    let is_answered = move || store.session.with(|s| s.is_answered());

    view! {
        <Show
            when=is_answered
            fallback=move || view! {
                <div class="answer-pad">
                    {PAD_ORDER
                        .into_iter()
                        .map(|weekday| {
                            view! {
                                <button
                                    class="answer-pad-btn"
                                    on:click=move |_| store.submit(weekday)
                                >
                                    {weekday.abbrev()}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            }
        >
            <button class="next-btn" on:click=move |_| store.advance()>
                "Next →"
            </button>
        </Show>
    }
}
