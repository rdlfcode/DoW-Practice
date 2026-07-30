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
    // After a miss the same button keeps revealing the working, relabelled: mid-question it is a
    // hint, post-mortem it is an explanation. Same stages either way, and stepping through them
    // now costs nothing since the attempt is already graded.
    let missed = move || store.missed();
    let reveal_disabled = move || hints_remaining() == 0 || (is_answered() && !missed());

    view! {
        <section class="hint-panel">
            <div class="hint-controls">
                <button
                    class="hint-btn"
                    class:explain-btn=missed
                    disabled=reveal_disabled
                    on:click=move |_| if missed() { store.explain() } else { store.hint() }
                >
                    {move || {
                        let verb = if missed() { "Explain" } else { "Hint" };
                        format!("{verb} ({} left)", hints_remaining())
                    }}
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
