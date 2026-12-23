# 2026-12-23 voucher-mask --start / --stop，已在執行時詢問重開（v0.0.4）

專案：voucher-mask。檔案：`src/launch.rs`（新）、`src/main.rs`、`start.sh`、`Cargo.toml`、`README.md`、`CLAUDE.md`、`doc/Versions.md`。

## User request
1. 安裝後在任何目錄都能啟動，不必先到原始碼資料夾：`voucher-mask --start` 等同 `./start.sh`。
2. `./start.sh` 發現 tmux 已在執行時詢問「關閉再重開 / 取消」（預設重開），再依序問各選項（都有預設），`-y` 可直接用。
3. 測試 OK 後更新文件，commit 為 0.0.4。

## Decisions & rationale
- start.sh / stop.sh 用 `include_str!` 編進執行檔，執行時寫到使用者資料目錄的 `voucher-mask/run/` 再用 bash 執行。
  安裝程式只放執行檔，所以不能依賴原始碼目錄；也沒有用 Rust 重寫一份啟動邏輯（會變成兩份要同步）。
- `--start` / `--stop` 在 clap 之前攔截、必須是第一個參數，其餘原封不動交給腳本。
- 腳本用 `VOUCHER_MASK_BIN` 取得執行檔路徑並立刻 unset，避免傳進 tmux server 影響之後的 `./start.sh`。
- `--stop` 使用者沒要求，因只裝執行檔時沒有 `./stop.sh` 可用而一起加。
- 舊服務在所有選項問完後才關，中途 Ctrl+C 服務不會停。
- 行為改變：沒有 TTY（自動 `-y`）且已在執行時，現在會重開（以前顯示訊息後結束）。

## Results
- 在 macOS 用 release 執行檔、從別的目錄、獨立的 tmux session 實測：啟動、重啟、停止、錯誤參數、
  取消（原 process 不變）、預設重開、`-y` 重開、輸入錯誤編號。
- 實測抓到 bash 3.2 把 `$NAME）` 當成變數名（unbound variable），改為 `${NAME}`。
- `cargo package --list` 含 `start.sh`、`stop.sh`。使用者回報測試 OK。

## Not done / not verified
- Linux 沒有實測；Windows 不支援 `--start` / `--stop`（顯示錯誤）。
- `script/e2e-update.sh` 在 macOS 停在 `hostname -I`（Linux 才有），端到端更新測試沒跑完。
- 沒有打 tag、push 或建立 Release。
