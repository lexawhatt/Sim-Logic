#!/usr/bin/env bash
# Exercise both the framework and a consumer with no direct Engine dependency.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

python3 scripts/check-docs.py --catalog
cargo tree --locked --no-default-features -i sim-engine
cargo test --locked --no-default-features
cargo test --manifest-path tests/consumers/budget_api/Cargo.toml --target-dir "${CARGO_TARGET_DIR:-target}"
