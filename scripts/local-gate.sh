#!/usr/bin/env bash
# agent-hub のローカルゲート（push 前に betterleaks と Rust 検証を通す）。
# GitHub Actions は Private リポジトリの課金制約があるため workflow_dispatch のみ。
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$script_dir" rev-parse --show-toplevel)"
cd "$root"

BL_ENV=(env -u BETTERLEAKS_CONFIG -u GITLEAKS_CONFIG -u BETTERLEAKS_CONFIG_TOML -u GITLEAKS_CONFIG_TOML)

echo "[local-gate] betterleaks (git)"
"${BL_ENV[@]}" betterleaks git --no-banner --redact --ignore-gitleaks-allow --exit-code 1 .

echo "[local-gate] betterleaks (working tree)"
"${BL_ENV[@]}" betterleaks dir --no-banner --redact --ignore-gitleaks-allow --exit-code 1 .

echo "[local-gate] cargo fmt"
cargo fmt --manifest-path collector/Cargo.toml --check

echo "[local-gate] cargo clippy"
cargo clippy --manifest-path collector/Cargo.toml --all-targets --locked -- -D warnings

echo "[local-gate] cargo test"
cargo test --manifest-path collector/Cargo.toml --locked

if [ -f tools/public-sync/Cargo.toml ]; then
  echo "[local-gate] public-sync fmt/clippy/test"
  cargo fmt --manifest-path tools/public-sync/Cargo.toml --check
  cargo clippy --manifest-path tools/public-sync/Cargo.toml --all-targets --locked -- -D warnings
  cargo test --manifest-path tools/public-sync/Cargo.toml --locked
else
  echo "[local-gate] tools/public-sync absent (public template); skipping public-sync checks"
fi

if [ -f state/current.json ]; then
  echo "[local-gate] tier1 architecture freshness check"
  cargo run --quiet --locked --manifest-path collector/Cargo.toml -- --render-arch --hub . --check
else
  echo "[local-gate] state/current.json absent (public template); skipping tier1 architecture freshness check"
fi

echo "[local-gate] workflow SHA pin consistency"
bash "$script_dir/check-workflow-sha-drift.sh"

echo "[local-gate] ok"
