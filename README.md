# Valknut

Valknut OS is an AI‑native, distributed operating system.

## Getting started

Valknut is a Rust project. With a stable Rust toolchain (1.83+) installed:

```bash
cargo build      # compile the crate
cargo test       # run the unit tests
cargo run        # boot the demo node registry
```

Formatting and linting:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

## Layout

- `src/lib.rs` — core library: cluster membership and a minimal scheduler.
- `src/main.rs` — bootstrap binary that boots an in-memory cluster and prints its state.

## Cloud Agent environment

`.cursor/environment.json` configures the Cursor Cloud Agent environment. It fetches
dependencies and warms the build cache on install, and runs `cargo watch -x check`
in a background terminal for continuous feedback.
