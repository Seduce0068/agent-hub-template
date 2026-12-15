# memory（Tier 1 共有ナレッジ）

このディレクトリには **Tier 1 の技術・運用記憶だけ**を置く。1 トピック 1 ファイル。

## 置いてよいもの

- ハーネス・PC ハブ・MCP・systemd・リポジトリ運用の決定と手順
- 再現性のある障害の原因と対処（秘密値は除く）
- 横断タスクの進行状況（個人情報を含まない範囲）

## 置いてはいけないもの（Tier 2 / 秘密）

- 氏名・住所・家族・健康・食事・家計・趣味などの生活情報
- トークン・API キー・Cookie・パスワード・`.env` の内容
- `~/.agents/profile/` 由来の内容、個人を特定できるメール・電話・URL
- ローカル絶対パス（`/home/<user>/...`）やホスト名
- 各 AI のネイティブ記憶（Gemini / Muse 等）や Memory MCP の生データ全件ダンプ

## 形式

```markdown
# タイトル

更新: YYYY-MM-DD
Tier: 1

## 決定・事実

## 手順

## 参照
```

## パブリックテンプレートへの条件付き自動同期（Fail-Closed）

`public-sync` は `memory/*.md` に対して `public-notes` と同じ **Fail-Closed** 方式を適用する。

- 先頭の YAML フロントマターに `visibility: public` が明記されたファイルのみ、サニタイズ＋禁止パターン 0-hit＋`betterleaks` 検証を経て公開テンプレート（`agent-hub-template`）へ自動同期される。
- フロントマター未指定または `visibility: private` のファイルは**デフォルト拒否（非公開のまま）**とする。
- Tier 2（個人情報・生活情報）や各 AI ネイティブ記憶の生データは引き続き同期対象外に固定する。

```yaml
---
title: 汎用的な技術記憶のタイトル
visibility: public
---
```

## 判定に迷った場合

書き込まない（公開可否に迷う場合は `visibility: public` を付けない）。Tier 1 かどうかは「他人に公開されても生活・安全・認証に影響しないか」で判断する。
