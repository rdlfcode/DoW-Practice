# DoW Practice

Practice recalling the day of the week for any date, using Conway's Doomsday algorithm.
Answer with a number (`1`=Monday..`6`=Saturday, `0` or `7`=Sunday) or a letter abbreviation
(`M`, `Tu`, `W`, `Th`, `F`, `Sa`, `Su`). Progressive hints walk through the algorithm step by
step. Runs as an installable offline-capable PWA.

## Layout

- `crates/core` (`dow-core`) — date math, the Doomsday algorithm, answer parsing, scoring, and
  question selection. Pure Rust, no browser dependency, exhaustively tested.
- `crates/web` (`dow-web`) — the Leptos UI, compiled to WebAssembly via Trunk.
- `crates/cli` (`dow-cli`) — a terminal drill over the same core, for quick practice from a shell.

## Setup

Requires a Rust toolchain with the `wasm32-unknown-unknown` target, plus
[Trunk](https://trunkrs.dev/):

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
```

## Running

```bash
cargo test --workspace --exclude dow-web   # dow-web only builds for wasm

cargo run -p dow-cli                        # terminal drill

cd crates/web && trunk serve                 # web app at http://127.0.0.1:8080
# add --address 0.0.0.0 to reach it from a phone on the same WiFi network
```

## Deploying

Pushing to `main` builds and deploys `crates/web` to GitHub Pages via
`.github/workflows/deploy.yml`. **Enable Pages once, manually**: repo Settings → Pages →
Source → "GitHub Actions".

The production build passes `--public-url /DoW-Practice/` since Pages serves this repo under
that subpath; `trunk serve` for local development does not need it.
