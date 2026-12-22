# Tier 1 Unified PC Hub Architecture

`hub-collect`（`collector/src/arch.rs`）が `state/current.json` と同一トランザクションで決定論的に生成する Tier 1（Private）完全版アーキテクチャ群です。

```bash
# state/current.json から architecture/ のみ再生成
cargo run --quiet --locked --manifest-path collector/Cargo.toml -- --render-arch --hub .

# 鮮度チェック（scripts/local-gate.sh でも自動実行）
cargo run --quiet --locked --manifest-path collector/Cargo.toml -- --render-arch --hub . --check

# 互換ラッパー経由
rust-script scripts/gen-tier1-arch.rs --hub-root . --check

# D2 -> SVG レンダリング
d2 --layout=elk --theme=200 architecture/tier1-hub.d2 architecture/tier1-hub.svg
# SVG は手動レンダリングの生成物であり、リポジトリでは管理対象外（鮮度チェック対象は json / d2 / index.html）
```
