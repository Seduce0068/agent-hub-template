#!/usr/bin/env bash
# agent-hub のローカルゲート（push 前に betterleaks と Rust 検証を通す）。
# GitHub Actions は Private リポジトリの課金制約があるため workflow_dispatch のみ。
set -euo pipefail

root=$(git rev-parse --show-toplevel)
cd "$root"

echo "[local-gate] betterleaks (git)"
betterleaks git --no-banner --redact --exit-code 1 .

echo "[local-gate] betterleaks (working tree)"
betterleaks dir --no-banner --redact --exit-code 1 .

echo "[local-gate] cargo fmt"
cargo fmt --manifest-path collector/Cargo.toml --check

echo "[local-gate] cargo clippy"
cargo clippy --manifest-path collector/Cargo.toml --all-targets -- -D warnings

echo "[local-gate] cargo test"
cargo test --manifest-path collector/Cargo.toml

echo "[local-gate] collect snapshot"
cargo run --quiet --locked --manifest-path collector/Cargo.toml

echo "[local-gate] tier1 architecture freshness check"
cargo run --quiet --locked --manifest-path collector/Cargo.toml -- --render-arch --hub . --check

echo "[local-gate] ok"
