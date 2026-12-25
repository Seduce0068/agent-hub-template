---
title: "SMART 監視は /dev/sdX の名前ではなくシリアルで同定する"
visibility: public
---

## SMART 監視は /dev/sdX の名前ではなくシリアルで同定する

更新: 2026-12-15
Tier: 1

### 決定・事実

- USB と SATA が混在する Linux では、再起動ごとの列挙順で `/dev/sda` と `/dev/sdb` の
  割り当てが入れ替わることがある。2026-12-13 の再起動をまたいだ TOSHIBA DT01ACA100
  （シリアル <serial>）は、ある起動では `sdb`、次の起動では `sda` として現れた。
- health レポートの「disk pending sectors」もこの影響を受けた。同じ物理ディスクの
  8 pending sectors が、ある期間は `/dev/sdb(8)`、再起動後は `/dev/sda(8)` と表示された。
  2 台のディスクが同時に警告したのではない。
- smartd はモデル・シリアル単位で状態を保存している。
  `/var/lib/smartmontools/smartd.<model>-<serial>.ata.state` と
  `attrlog.<model>-<serial>.ata.csv` は通常 root:root 644 で読めるため、
  `smartctl` に root 権限が無くても過去値と増減を確認できる。
- 現物の同定は `/dev/disk/by-id/` を使う。上記 TOSHIBA は
  `ata-TOSHIBA_DT01ACA100_<serial>`、バックアップ用 USB ディスクは
  `ata-BUFFALO_...` で、再起動しても名前が変わらない。
- USB ブリッジが smartctl に自動認識されない機種は `-d sat` の指定と root 権限が要る。
  smartd の DEVICESCAN でも取りこぼす場合があり、そのディスクは attrlog/state が
  作られない。今回 BUFFALO 側はその状態で、別途 `smartctl -d sat -a` の確認が必要だった。

### 手順

1. デバイス名とモデル・シリアルの対応を by-id で確認する。

   ```bash
   ls -l /dev/disk/by-id/ | grep -E 'sda|sdb'
   ```

2. 読み取り権限内では smartd の状態と attrlog を使う。

   ```bash
   ls -l /var/lib/smartmontools/
   tail -n 5 /var/lib/smartmontools/attrlog.<model>-<serial>.ata.csv
   ```

3. root が必要な直接確認は by-id パスで行う。

   ```bash
   sudo smartctl -a /dev/disk/by-id/ata-<MODEL>_<SERIAL>
   sudo smartctl -d sat -a /dev/disk/by-id/ata-<USB_MODEL>_<SERIAL>
   ```

4. 前回値と比較するときは、`/dev/sdX` ではなくモデル・シリアルをキーにする。

### 参照

- 2026-12-15 の attrlog: 197 Current_Pending_Sector=8 は 2026-04-12 から一定、
  5 Reallocated_Sector_Ct=0、199 UDMA_CRC_Error_Count=0、9 Power_On_Hours=34255、
  198 Offline_Uncorrectable は 0 と 8 を間欠的に往復（当日 11:07 に 8、11:37 に 0）。
