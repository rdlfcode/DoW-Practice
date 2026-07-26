use dow_core::{DateRange, SelectionMode, PRESETS};
use leptos::html::Input;
use leptos::prelude::*;

use crate::app::Store;

#[component]
pub fn RangePicker(store: Store) -> impl IntoView {
    let session = store.session;
    let range_label = move || session.with(|s| s.range.label());
    let is_adaptive = move || session.with(|s| s.mode == SelectionMode::Adaptive);

    let start_ref = NodeRef::<Input>::new();
    let end_ref = NodeRef::<Input>::new();
    let custom_error = RwSignal::new(String::new());

    let apply_custom = move |_| {
        let (Some(start), Some(end)) = (start_ref.get(), end_ref.get()) else {
            return;
        };
        match (parse_iso_date(&start.value()), parse_iso_date(&end.value())) {
            (Some(start), Some(end)) => match DateRange::from_parts(start, end) {
                Ok(range) => {
                    custom_error.set(String::new());
                    session.update(|s| s.set_range(range));
                    store.reset_input();
                }
                Err(e) => custom_error.set(e.to_string()),
            },
            _ => custom_error.set("enter both dates as YYYY-MM-DD".to_string()),
        }
    };

    view! {
        <section class="range-picker">
            <h2>"Date range"</h2>
            <p class="range-label">{range_label}</p>

            <div class="preset-list">
                {PRESETS
                    .into_iter()
                    .map(|preset| {
                        view! {
                            <button
                                class="preset-btn"
                                on:click=move |_| {
                                    session.update(|s| s.set_range(preset.range()));
                                    store.reset_input();
                                }
                            >
                                {preset.name}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>

            <div class="custom-range">
                <input type="date" node_ref=start_ref/>
                <span>"→"</span>
                <input type="date" node_ref=end_ref/>
                <button class="apply-btn" on:click=apply_custom>
                    "Apply"
                </button>
            </div>
            <Show when=move || !custom_error.get().is_empty()>
                <p class="range-error">{move || custom_error.get()}</p>
            </Show>

            <label class="mode-toggle">
                <input
                    type="checkbox"
                    prop:checked=is_adaptive
                    on:change=move |_| {
                        let next = if is_adaptive() {
                            SelectionMode::Uniform
                        } else {
                            SelectionMode::Adaptive
                        };
                        session.update(|s| s.set_mode(next));
                    }
                />
                " Adaptive (favor weak spots)"
            </label>
        </section>
    }
}

/// Parse an `<input type="date">` value, which is always `YYYY-MM-DD` per the HTML spec.
fn parse_iso_date(value: &str) -> Option<(i32, u8, u8)> {
    let mut parts = value.split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((year, month, day))
}
