#!/usr/bin/env bash
# Run host stub checks for os/kernel (Phase 0 / CI).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT/os/kernel"
cargo test
cargo run --quiet --bin valknut-kernel-stub
