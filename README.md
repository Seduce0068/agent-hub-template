# agent-hub-template

複数 AI コーディングハーネス（DSH / OpenCode / Gemini 等）のローカル状態・アーキテクチャスナップショットを集約する `agent-hub` の汎用テンプレートです。
コントリビュータ・AI エージェント向け規約は [AGENTS.md](AGENTS.md) を参照してください。

## 構成

- `collector/`: ローカルリポジトリ・ハーネス状態を集計し、スナップショットおよびアーキテクチャ図を生成する Rust クレート（プライベート IP フィルタ付き）
- `scripts/gen-tier1-arch.rs`: アーキテクチャスナップショット生成スクリプト
- `scripts/local-gate.sh` / `.githooks/pre-push`: ローカル検証ゲート（betterleaks / fmt / clippy / test / architecture freshness）
- `state/current.example.json`: 状態スナップショットのスキーマ例
- `schemas/`: 機械検証用の JSON Schema（Draft 2020-12）群
  - `schemas/state-current.schema.json`: `state/current.json`（`collector/src/model.rs` の `Snapshot` 準拠）
  - `schemas/ledger-event.schema.json`: `ledger/YYYY-MM.jsonl`（1行1イベント、RFC 3339 オフセット必須）
  - `schemas/inbound-signal.schema.json`: 本番エラー・受け入れ失敗・テレメトリ等の後半工程から前半ハーネスへ戻す最小フィードバック信号契約（PII・生ログ非同梱）
- `bindings.example.toml`: シークレット・エンドポイントの論理名・用途・注入方式だけを宣言するベンダー非依存契約
- `memory/`（[memory/README.md](memory/README.md)） / `architecture/`（[architecture/README.md](architecture/README.md)）: 運用ランブック・生成物配置ディレクトリ（実運用時は Private リポジトリでの利用を推奨）

## 機密ティアの境界

| ティア | 内容 | 扱い |
| --- | --- | --- |
| Tier 0（Public） | 共通行動規範・共通スキル・MCP テンプレート | 別リポジトリ（`Seduce0068/agents-template`）が公開テンプレート正本。ここには置かない |
| Tier 1（Private） | 実行履歴・進行中タスク・技術/運用記憶 | 実運用する Private リポジトリ側が正本。秘密値と PII は禁止 |
| Tier 2（Restricted） | 氏名・居住地・家族・健康・食事・家計などの生活情報 | 一切置かない・同期しない |

- トークン・API キー・Cookie・パスワード・`.env` の内容・個人特定情報を書かない。
- ローカル絶対パス・ホスト名・プライベート IP を書かない。リポジトリは論理名で表す。

## 実運用での構成

| パス | 内容 |
| --- | --- |
| `ledger/YYYY-MM.jsonl` | 実行履歴の追記ログ（1行1イベント、追記専用） |
| `state/current.json` | 現在のスナップショット（ハーネス稼働・systemd・主要リポ・Memory MCP鮮度） |
| `state/context.md` | 人間とAIが共用する現在状況サマリ（生成器が更新） |
| `schemas/` | `state/current.json` / `ledger/YYYY-MM.jsonl` / フィードバック信号の JSON Schema |
| `bindings.example.toml` | 自社シークレット管理・環境変数へマッピングするための論理バインディング例 |
| `memory/` | Tier 1 の共有ナレッジ（1トピック1Markdown） |
| `architecture/` | 決定論構成図（生成物） |
| `collector/` | 読み取り専用のRust日次コレクタ・構成図生成器 |
| `scripts/` | ローカルゲートおよび構成図生成ラッパー |

## スキーマ概要

- `ledger/YYYY-MM.jsonl`: 1行1JSON。必須キー `ts` / `harness` / `repo` / `action` / `status` / `summary` / `ref`。
  `ts` はRFC 3339でオフセット必須（`Z` は使わない）。スキーマは `schemas/ledger-event.schema.json`。
- `state/current.json`: `generated_at`、`harnesses`（name/unit_active/version/data_files/data_bytes/latest_mtime）、
  `systemd`（failed_units/active_timers）、`repos`（name/branch/dirty/ahead/behind/head）、
  `memory_mcp`（reachable/entities/relations/last_updated/checked_at）。具体例は `state/current.example.json`、
  スキーマは `schemas/state-current.schema.json` を参照。
- フィードバック信号（Inbound Signal）: 外部監視・E2E・受け入れテストの失敗を前半の修正・規約更新へ戻す際の最小 JSON 契約（`schemas/inbound-signal.schema.json`）。`evidence_uri` は参照ポインタのみとし、生ログや PII は入れない。

## 運用手順

```bash
# 初回のみ: pre-push ローカルゲートを有効化
git config core.hooksPath .githooks

# ローカル収集（読み取り専用）
cargo run --manifest-path collector/Cargo.toml -- --hub .

# ローカルゲート（betterleaks / fmt / clippy / test / architecture freshness）
bash scripts/local-gate.sh
```

日次実行は systemd user のタイマーで担う（PC側で設定）。

## ライセンス

[AGPL-3.0-or-later](./LICENSE)

## 秘密情報の置き方

- 論理名と注入方式の契約は `bindings.example.toml` を参照してください。
- Memory MCP トークンは fnox 等の秘密管理を推奨します。systemd から渡す場合は `EnvironmentFile=` でリポジトリ外のファイル（0600）を参照してください。
- リポジトリ内にトークンや `.env` を置かないでください。平文 `.env` フォールバックは緊急用とし、通常は使わないでください。
