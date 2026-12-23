# 2026-12-23 啟動時列出本機位址，--host 可多選（v0.0.5）

專案：voucher-mask。檔案：`src/main.rs`、`start.sh`、`README.md`、`doc/Versions.md`、`Cargo.toml`。

## User request
1. start 時的 host 選項不要只有 127.0.0.1 / 0.0.0.0，用指令列出這台目前有的位址，並可用 1,2,3 多選（先試作）。
2. 測試 OK 後更新文件，commit 為 0.0.5。

## Decisions & rationale
- 位址清單在 `start.sh` 取得（Linux `ip`、macOS `ifconfig`），排除 loopback 與 169.254；固定保留 127.0.0.1、0.0.0.0。
  `OPTIONS` 的固定選項欄用 `@hosts` 表示動態且可多選。
- 伺服器原本只能綁一個位址：`--host` 改為 `Vec<IpAddr>`（逗號分隔或重複），所有位址用同一個 port，
  任一個被佔用就整組換下一個。
- 有 0.0.0.0 時丟掉其他 IPv4（同 port 不能重複綁）。
- TLS 全部一致：只要有一個非 loopback 就全部 HTTPS；沒做「loopback 走 http、其他走 https」
  （權限判斷的 use_tls 是全域的）。
- 存下的 IP 已不存在（DHCP 換 IP）時，在關掉舊服務之前就報錯。

## Results
- `cargo test` 26 passed（新增 hosts 去重測試）。
- macOS 實測選 `1,3,4`：三個位址的 `/api/health` 都回 ok，`lsof` 看到三個 LISTEN；
  錯誤編號、失效 IP（舊服務仍在）、沿用上次的值、0.0.0.0 混選。使用者回報測試 OK。

## Not done / not verified
- Linux 的 `ip` 分支沒實測；IPv6 位址不列在清單（可手動輸入，未測）。
- 只選區網 IP（不含 127.0.0.1）時，本機用該 IP 連線會被當成遠端、需要登入（依權限規則推得，未實測）。
- 沒有打 tag、push 或建立 Release。
