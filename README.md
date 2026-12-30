# agent-hub-template

複数 AI コーディングハーネス（DSH / OpenCode / Gemini 等）のローカル状態・アーキテクチャスナップショットを集約する `agent-hub` の汎用テンプレートです。
コントリビュータ・AI エージェント向け規約は [AGENTS.md](AGENTS.md) を参照してください。

## 構成

- `collector/`: ローカルリポジトリ・ハーネス状態を集計し、スナップショットおよびアーキテクチャ図を生成する Rust クレート（プライベート IP フィルタ付き）
- `scripts/gen-tier1-arch.rs`: アーキテクチャスナップショット生成スクリプト
- `scripts/local-gate.sh` / `scripts/local-gate.rs` / `.githooks/pre-push`: ローカル検証ゲート（`betterleaks --ignore-gitleaks-allow` / `fmt` / `clippy` / `test` / architecture freshness / workflow SHA pin 整合）
- `scripts/check-workflow-sha-drift.sh` / `scripts/check-workflow-sha-drift.rs`: `.github/workflows/*.yml` 内の `Seduce0068/workflows` SHA pin 整合・ドリフト検証スクリプト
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

# ローカル収集（ホスト環境の状態を取得して state/current.json と architecture/ を更新）
cargo run --manifest-path collector/Cargo.toml -- --hub .

# ローカルゲート（betterleaks / fmt / clippy / test / architecture freshness / workflow SHA pin）
bash scripts/local-gate.sh
```

日次実行は systemd user のタイマーで担う（PC側で設定）。

### CI が検証するものとローカルで実行するもの

| 処理 | 実行場所 | 内容 |
| --- | --- | --- |
| `collector` 実行（`--hub .`） | ローカルホスト（手動 / systemd timer） | ローカルの systemd・リポジトリ・ハーネス状態を読み取り専用で収集し、`state/current.json` と `architecture/` を更新する。CI runner 上では実行しない |
| `arch-freshness`（`--render-arch --hub . --check`） | CI（`.github/workflows/rust-gates.yml`）およびローカルゲート | コミット済み `state/current.json` に対して `architecture/` が最新かを read-only 検証する。公開テンプレート単体など `state/current.json` 未配置時はスキップする |
| `workflow-sha-drift` | CI（`.github/workflows/repo-hygiene.yml` の `ci-drift-guard`）およびローカルゲート | `.github/workflows/*.yml` 内の `Seduce0068/workflows` SHA pin の一貫性・上流ドリフトを検証する |

## 同期対象マトリクス（正本 `Seduce0068/agent-hub` との関係）

本リポジトリは Private 正本 `Seduce0068/agent-hub` からサニタイズして公開しているテンプレートです。正本・テンプレート間の同期区分と意図的差分は以下のとおりです。

| 対象パス / 項目 | 区分 | 正本（`Seduce0068/agent-hub`） | テンプレート（本リポジトリ） |
| --- | --- | --- | --- |
| `collector/`, `schemas/`, `bindings.example.toml`, `state/current.example.json` | 同期対象（正本優先） | 正本管理 | サニタイズ同期で一致を維持 |
| `scripts/local-gate.{sh,rs}`, `scripts/check-workflow-sha-drift.{sh,rs}`, `scripts/gen-tier1-arch.rs` | 同期対象（正本優先） | 正本管理 | 同等の検証条件（`BL_ENV`・`--ignore-gitleaks-allow`・SHA pin 検証）を維持 |
| `.github/workflows/{repo-hygiene,rust-gates,secret-scan}.yml` | 意図的差分あり | `runs-on: self-hosted`、`workflow_dispatch` 中心（Private 課金回避）、`public-sync` ジョブあり | `runs-on: ubuntu-latest` / `ubuntu-26.04`、`push` / `pull_request` トリガーあり、`lint-gates` は `repo-hygiene` 経由の PR 時のみ、`public-sync` なし、`arch-freshness` は read-only check のみ |
| `tools/public-sync/` | 非同梱（意図的差分） | 公開同期ツール正本 | 非同梱（`local-gate` は未存在時にスキップ） |
| `state/current.json`, `state/context.md`, `ledger/*.jsonl`, `memory/*.md`（実機運用データ） | 非同梱（生成物・実運用データ） | ホスト収集・運用記録を保持 | 非同梱（スキーマ・例示・README のみ配置） |

## ライセンス

[MIT](./LICENSE)

## 秘密情報の置き方

- 論理名と注入方式の契約は `bindings.example.toml` を参照してください。
- Memory MCP トークンは fnox 等の秘密管理を推奨します。systemd から渡す場合は `EnvironmentFile=` でリポジトリ外のファイル（0600）を参照してください。
- リポジトリ内にトークンや `.env` を置かないでください。平文 `.env` フォールバックは緊急用とし、通常は使わないでください。
