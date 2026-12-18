# AGENTS.md

Guidelines for AI coding agents and contributors working in `agent-hub-template`.

## Repository Purpose

Sanitized public template of `agent-hub` — a Rust collector (`collector/`), schema/layout blueprint, and deterministic Tier 1 architecture snapshot generator for multi-harness AI workflows.

## Tier 0 Sanitization Rules (Mandatory)

This is a **public template repository**. Never commit:

- Generated runtime snapshots (`state/current.json`, `state/context.md`, `ledger/*.jsonl`, `architecture/tier1-*`, `architecture/index.html`) — keep these gitignored in the public template
- Personal usernames, home paths (outside synthetic `/home/user/...` unit-test fixtures in `collector/src/filter.rs`), hostnames, private domains, or LAN/Tailscale IPs
- Secrets, tokens, `.env` files, or Tier 2 personal/life data (`profile/`, `memory/private/`, `memory/tier2/`)

## Upstream Sync & Drift Prevention

- Upstream private source: `Seduce0068/agent-hub` (synced via `public-sync`).
- Keep `state/current.example.json` and `README.md` schema descriptions aligned with `collector/src/model.rs`.
- Pin reusable workflows in `.github/workflows/*.yml` to full 40-char commit SHAs of `Seduce0068/workflows` and keep public GitHub-hosted runners.

## Verification Before Opening a PR

```bash
bash scripts/local-gate.sh
```

Or individually:

```bash
cargo fmt --manifest-path collector/Cargo.toml --check
cargo clippy --manifest-path collector/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path collector/Cargo.toml --locked
bash -n scripts/local-gate.sh .githooks/pre-push
jq empty state/current.example.json
betterleaks dir .
```
