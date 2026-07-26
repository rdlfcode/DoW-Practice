//! Wall-clock access, isolated so `dow-core` never needs to know a browser exists.

pub fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0)
}

/// Seed for the RNG. `Date.now()` is plenty of entropy for a drill game — this is not
/// cryptographic — and avoids pulling in a `getrandom` dependency just for a game seed.
pub fn seed_from_clock() -> u64 {
    js_sys::Date::now().to_bits()
}
