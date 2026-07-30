use leptos::prelude::*;

use crate::app::Store;
use crate::storage;

fn pct(v: Option<f64>) -> String {
    v.map(|v| format!("{:.0}%", v * 100.0))
        .unwrap_or_else(|| "—".to_string())
}

#[component]
pub fn StatsPanel(store: Store) -> impl IntoView {
    let session = store.session;
    let confirming_reset = RwSignal::new(false);

    let total_line = move || {
        session.with(|s| {
            format!(
                "{} / {} ({})",
                s.stats.total_correct,
                s.stats.total_attempts,
                pct(s.stats.accuracy()),
            )
        })
    };
    let rolling_line = move || {
        session.with(|s| {
            format!(
                "last {}: {}",
                s.stats.rolling_sample_size(),
                pct(s.stats.rolling_accuracy()),
            )
        })
    };
    let unaided_line = move || session.with(|s| pct(s.stats.unaided_accuracy()));
    let streak_line = move || {
        session.with(|s| format!("{} (best {})", s.stats.current_streak, s.stats.best_streak))
    };
    let median_line = move || {
        session.with(|s| {
            s.stats
                .median_time_ms()
                .map(|ms| format!("{:.1}s", ms / 1_000.0))
                .unwrap_or_else(|| "—".to_string())
        })
    };
    let best_time_line = move || {
        session.with(|s| {
            s.stats
                .best_time_ms
                .map(|ms| format!("{:.1}s", ms / 1_000.0))
                .unwrap_or_else(|| "—".to_string())
        })
    };

    let weak_spots = move || session.with(|s| s.stats.weak_spots(5));

    let request_reset = move |_| {
        if confirming_reset.get() {
            session.update(|s| s.stats.reset());
            storage::clear();
            confirming_reset.set(false);
        } else {
            confirming_reset.set(true);
        }
    };

    view! {
        <section class="stats-panel">
            <h2>"Stats"</h2>
            <dl class="stats-grid">
                <dt>"Total"</dt>
                <dd>{total_line}</dd>
                <dt>"Rolling"</dt>
                <dd>{rolling_line}</dd>
                <dt>"Unaided accuracy"</dt>
                <dd>{unaided_line}</dd>
                <dt>"Streak"</dt>
                <dd>{streak_line}</dd>
                <dt>"Median time"</dt>
                <dd>{median_line}</dd>
                <dt>"Best time"</dt>
                <dd>{best_time_line}</dd>
            </dl>

            <h3>"Weak spots"</h3>
            <Show
                when=move || !weak_spots().is_empty()
                fallback=|| view! { <p class="weak-spots-empty">"Not enough data yet."</p> }
            >
                <ul class="weak-spots">
                    {move || weak_spots()
                        .into_iter()
                        .map(|spot| {
                            let pct_text = pct(spot.stat.accuracy());
                            view! {
                                <li>
                                    <span class="weak-spot-label">{spot.kind}" "{spot.label}</span>
                                    <span class="weak-spot-value">
                                        {pct_text}" ("{spot.stat.correct}"/"{spot.stat.attempts}")"
                                    </span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </Show>

            <button
                class="reset-btn"
                class:armed=move || confirming_reset.get()
                on:click=request_reset
            >
                {move || if confirming_reset.get() { "Tap again to confirm" } else { "Reset stats" }}
            </button>
        </section>
    }
}
