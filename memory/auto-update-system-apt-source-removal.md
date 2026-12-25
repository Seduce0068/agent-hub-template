---
title: "auto-update-system の apt-update 失敗は削除済み外部 apt リポジトリが原因"
visibility: public
---

## auto-update-system の apt-update 失敗は削除済み外部 apt リポジトリが原因

更新: 2026-12-15
Tier: 1

### 決定・事実

- `auto-update-system.service` が exit 1 でも、`journalctl -u auto-update-system.service` には
  `status=1/FAILURE` しか残らないことがある。本体は標準出力を
  `/var/log/auto-update-system.log` に書き、終了理由を `/var/lib/auto-update-system.status`
  に残す。原因調査はまずこの 2 つを見る。
- 2026-12-15 02:31 の失敗は `.status` の `failures=1` と `apt-update` で特定できた。
  ログの該当行は `END apt-update: FAIL` と、サードパーティ apt リポジトリ
  `https://yksr-melt.github.io/Meltype/apt` の `stable Release` ファイル消失を指す
  `E:` 行だった。後続の `apt-dist-upgrade` や snap/flatpak/fwupd は成功していた。
- 直接原因は配布元のメタデータ削除であり、更新スクリプトの不具合ではない。
  `/etc/apt/sources.list.d/meltype.sources` を無効化または削除すれば `apt-get update` は戻る。
- system scope の設定変更には root 権限が必要。読み取りだけで原因特定できるので、
  まずログ確認、次に `sudo` で sources を無効化する順にする。

### 手順

1. ユニット状態・本体ログ・ステータスファイルを読む（読み取りのみ）。

   ```bash
   systemctl status auto-update-system.service --no-pager
   tail -n 80 /var/log/auto-update-system.log
   cat /var/lib/auto-update-system.status
   ```

2. ログで `END <step>: FAIL` を探し、その直前の `OUTPUT` から失敗ステップと原因を特定する。

3. 不要になった外部リポジトリの sources を無効化する（例）。

   ```bash
   sudo mv /etc/apt/sources.list.d/meltype.sources /etc/apt/sources.list.d/meltype.sources.disabled
   sudo apt-get update
   ```

4. サービスを再実行して結果を確認する。

   ```bash
   sudo systemctl start auto-update-system.service
   systemctl status auto-update-system.service --no-pager
   ```

### 参照

- 2026-12-15 実行ログ: `END apt-update: FAIL`、
  `E: リポジトリ https://yksr-melt.github.io/Meltype/apt stable Release には Release ファイルがなくなっています。`
- `/var/lib/auto-update-system.status`: `failures=1` / `apt-update`
