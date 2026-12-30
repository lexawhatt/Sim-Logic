#!/usr/bin/env bash
# Allocation and semantic assertions are gates. Wall times are observations.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

cargo bench --locked --no-default-features --bench headless_runtime -- --input-only
cargo bench --locked --no-default-features --bench headless_runtime -- --overlap-only
cargo bench --locked --no-default-features --bench transition_requests
