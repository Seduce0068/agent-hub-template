---
title: "DSH の Claude Code フックブリッジを本体と同版に揃える"
visibility: public
---

## DSH の Claude Code フックブリッジを本体と同版に揃える

更新: 2026-12-15
Tier: 1

### 決定・事実

- DSH は `@deepseek-ai/dsh-hooks-claude-code` の読み込み時に、プラグインの
  `engines.dsh` または `peerDependencies` を見て本体バージョンと照合する。
  不一致の行は `dsh: disabling profile plugin row "<id>": ... is incompatible with dsh ...`
  として無効化され、PreToolUse フック（policy-guard 等）は登録されない。
- 0.2.3-alpha.3 固定の旧ブリッジは DSH 0.3.0-rc.2 で拒否されるが、パッケージ自体は
  新 DSH と同版（0.3.0-rc.2）で publish されている。バージョン除外より同版導入が正規の復旧。
- プロファイルの `pnpm-workspace.yaml` は `autoInstallPeers: false` のため、ブリッジの
  実行時依存 `@deepseek-ai/dsh-hook-protocol` も明示的に追加する。`@deepseek-ai/dsh-*`
  の本体側パッケージは DSH インストールから解決される。
- プロファイルの `node_modules` に置いた版がグローバル配置の旧版より優先される。
  プロファイル側の `package.json` と `pnpm-lock.yaml` を更新すればよい。
- プラグイン構成はプロセス起動時に読まれる。稼働中の DSH Web へ反映するには
  再起動が必要で、検証は別プロファイル（headless 等）で先にできる。

### 手順

1. 実行中 DSH の版とプロファイルが解決するブリッジ版を確認する。

   ```bash
   dsh --version
   node -e "console.log(require('./node_modules/@deepseek-ai/dsh-hooks-claude-code/package.json').version)"
   ```

2. プロファイルへ DSH と同版のブリッジとプロトコルを入れる。

   ```bash
   dsh plugin --profile <profile> add --save-exact \
     @deepseek-ai/dsh-hooks-claude-code@<version> \
     @deepseek-ai/dsh-hook-protocol@<version>
   ```

3. 合成設定の健全性を確認する。

   ```bash
   dsh --profile <profile> --dump-config >/dev/null
   ```

4. 起動ログに `disabling profile plugin row` が残らないことを確認する。

   ```bash
   journalctl --user -u <dsh-web-unit> -n 80 --no-pager | grep -E 'disabling profile plugin row|hooks-claude-code'
   ```

5. 切替前に隔離プロファイルで PreToolUse を実機確認する。headless のセッションログに
   `hook/invoked`（`point: PreToolUse`, `matcher: bash`）と `hook/result`
   （`decision: pass` / `ask` / `deny`）が出れば、ブリッジが実際に発火している。

### 参照

- 2026-12-15 検証: DSH 0.3.0-rc.2 + hooks-claude-code 0.3.0-rc.2 で、`echo` は `pass`、
  `git reset --hard` は `ask` になり、`--approval-policy never` では承認拒否されることを確認。
- 既存の運用メモ: `memory/dsh-opencode-troubleshooting.md`
