use leptos::prelude::*;

use crate::app::Store;

#[component]
pub fn HintPanel(store: Store) -> impl IntoView {
    let session = store.session;

    let revealed = move || {
        session.with(|s| {
            let solution = s.current().solution();
            s.current()
                .revealed_hints()
                .map(|stage| solution.hint_text(stage))
                .collect::<Vec<_>>()
        })
    };

    let hints_remaining = move || session.with(|s| s.current().hints_remaining());
    let is_answered = move || session.with(|s| s.is_answered());
    let hint_disabled = move || is_answered() || hints_remaining() == 0;

    view! {
        <section class="hint-panel">
            <div class="hint-controls">
                <button
                    class="hint-btn"
                    disabled=hint_disabled
                    on:click=move |_| store.hint()
                >
                    {move || format!("Hint ({} left)", hints_remaining())}
                </button>
                <button
                    class="skip-btn"
                    disabled=is_answered
                    on:click=move |_| store.skip()
                >
                    "Skip"
                </button>
            </div>

            <ol class="hint-list">
                {move || revealed()
                    .into_iter()
                    .map(|text| view! { <li class="hint-item">{text}</li> })
                    .collect_view()}
            </ol>
        </section>
    }
}
