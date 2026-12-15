---
title: "PC Hub 運用（agent-hub）"
visibility: public
---

# PC Hub 運用（agent-hub）

更新: 2026-12-15
Tier: 1

## 目的

複数ハーネスの実行履歴・現在状態・技術記憶を Tier 1 として一元管理する。
秘密値・PII・Tier 2（生活情報、`~/.agents/profile/`）は置かない。

## 収集（読み取り専用）

- `collector/` の `hub-collect` が DSH / OpenCode / Antigravity（`agy`） / T3 Code /
  `systemd --user` / 主要リポジトリ（論理名のみ）を読み取り、`state/` と `ledger/` を更新する。
- `hub-collect --render-arch --hub .`（または `scripts/gen-tier1-arch.rs`）で
  `architecture/`（`tier1-architecture.json`・`tier1-hub.d2`・`index.html`）を決定論生成する。
- PC 側の `hub-collect.timer` が毎日 05:10 頃に実行する。
- 出力に絶対パス・ホスト名・メール・トークン・プライベート IP（RFC 1918 / CGNAT）を含めない。
  書き込み前に禁止文字列を検査する（`foo@bar.service` 等の systemd テンプレートユニット名は除外）。

## Hub ツール（pc-bridge-gw）

| ツール | 種別 | `pc-bridge-gw` 状態 | 用途 |
| --- | --- | --- | --- |
| `hub.get_state` | read | allowed | `state/current.json`・`context.md`・直近 ledger |
| `hub.memory_search` | read | allowed | `memory/` の Markdown 検索（秘密行はスキップ） |
| `hub.log_event` | write | `403-gated` | `ledger/YYYY-MM.jsonl` へ 1 行追記（エッジでブロック） |
| `hub.memory_upsert` | write | `403-gated` | `memory/<slug>.md` を作成・更新（エッジでブロック） |

`hub.log_event` と `hub.memory_upsert` は Cloudflare Edge の `pc-bridge-gw` で
既定 `403-gated`（書き込みブロック）としている。ローカル `pc-bridge-mcp` 側でも
書き込みには `PC_BRIDGE_ALLOW_ACTIONS=true` が必須で、`/home/`・メール・Bearer・
`token=`・プライベート IP 等を含む入力は拒否する。サイズ上限は ledger 4KB、memory 32KB。

## 変更手順

1. 収集結果・構成図を確認し、Tier 2 や秘密値が混ざっていないことを目視する。
   構成図を更新する場合は `cargo run --manifest-path collector/Cargo.toml -- --render-arch --hub .` を実行する。
2. `bash scripts/local-gate.sh` を実行し、`betterleaks`（git / working tree）・`cargo fmt`・
   `cargo clippy`・`cargo test`・Tier 1 構成図鮮度チェックの全通過を確認する。
3. `git add -A && git commit -m "chore(hub): refresh snapshot" && git push`。

## 事象→根本原因→回避策: rustup再導入で `rust-script` 消失（2026-12-15）

- 事象: `antigravity-cli-daemon-reload.service` が `status=203/EXEC`
  （`Unable to locate executable '~/.cargo/bin/rust-script'`）で連続失敗。
  同一パスを参照するuserユニットは17件あり、潜在的な広域障害だった。
- 根本原因: `~/.cargo/bin/rust-script` は `cargo install` 済みバイナリだったが、
  rustupの再導入（minimalプロファイル）で `~/.cargo/bin` がrustupプロキシのみへ
  再作成され、`cargo install` 済みバイナリと `.crates.toml` が消失した。
- 回避策・判断: `cargo install rust-script --locked` で再インストールし、
  該当サービスを `systemctl --user start` で成功確認、`hub-collect` 再実行で
  `failed_units=0`（ledger `status: ok`）を確認した。
  rustupの再導入・toolchain切替を行うときは、事前に `~/.cargo/bin` の
  `cargo install` 済みバイナリ一覧を確認し、再導入後に再インストールする。

## 参照

- 設計: `Policy_discussion_casualconversation` の
  `notes/2026-12-11-multi-harness-unified-hub.md`
- Antigravity 運用: `memory/antigravity-cli-operations.md`
