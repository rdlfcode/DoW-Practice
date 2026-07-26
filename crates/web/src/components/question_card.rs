use leptos::prelude::*;

use crate::app::Store;

#[component]
pub fn QuestionCard(store: Store) -> impl IntoView {
    let session = store.session;

    let date_text = move || session.with(|s| s.current().date.to_long_string());
    let buffer_text = move || store.buffer.get();

    let is_answered = move || session.with(|s| s.is_answered());
    let feedback_class = move || {
        session.with(|s| match s.last_outcome() {
            Some(o) if o.correct => "feedback correct",
            Some(_) => "feedback incorrect",
            None => "feedback",
        })
    };
    let feedback_text = move || {
        session.with(|s| match s.last_outcome() {
            Some(o) if o.correct => {
                let secs = o.elapsed_ms.seconds();
                if o.personal_best {
                    format!("Correct! {:.1}s — new personal best", secs)
                } else {
                    format!("Correct! {:.1}s", secs)
                }
            }
            Some(o) => format!(
                "Not quite — {} was a {}",
                o.date.to_long_string(),
                o.expected
            ),
            None => String::new(),
        })
    };

    view! {
        <section class="question-card">
            <p class="question-date">{date_text}</p>

            <Show when=move || !is_answered()>
                <p class="answer-buffer" class:empty=move || buffer_text().is_empty()>
                    {move || if buffer_text().is_empty() {
                        "type or tap an answer".to_string()
                    } else {
                        buffer_text()
                    }}
                </p>
            </Show>

            <Show when=is_answered>
                <p class=feedback_class>{feedback_text}</p>
            </Show>
        </section>
    }
}
