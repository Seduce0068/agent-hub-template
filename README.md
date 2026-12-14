# agent-hub-template

複数 AI コーディングハーネス（DSH / OpenCode / Gemini 等）のローカル状態・アーキテクチャスナップショットを集約する `agent-hub` の汎用テンプレートです。

## 構成

- `collector/`: ローカルリポジトリ・ハーネス状態を集計し、スナップショットおよびアーキテクチャ図を生成する Rust クレート（プライベート IP フィルタ付き）
- `scripts/gen-tier1-arch.rs`: アーキテクチャスナップショット生成スクリプト
- `state/current.example.json`: 状態スナップショットのスキーマ例
- `memory/` / `architecture/`: 運用ランブック・生成物配置ディレクトリ（実運用時は Private リポジトリでの利用を推奨）

## ライセンス

[AGPL-3.0-or-later](./LICENSE)
