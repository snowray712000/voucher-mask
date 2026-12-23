# ai-log index

說「更新文件」時新增；每條一份 log，新的加在最後。

- [2026/s4/261223a_excel_read_write_v002.md](2026/s4/261223a_excel_read_write_v002.md) — 新增 Excel 讀寫模組，尚未接到介面（v0.0.2）。
  Keywords: src/excel.rs, read, write, Sheet, Cell, calamine, rust_xlsxwriter, xlsx, 日期 1904
- [2026/s4/261223b_remove_aws_lc_rs_v002.md](2026/s4/261223b_remove_aws_lc_rs_v002.md) — 移除 aws-lc-rs，TLS 只用 ring（v0.0.2）。
  Keywords: ureq, rustls-no-provider, install_default, aws-lc-rs, ring deprecated, src/main.rs
- [2026/s4/261223c_voucher_mask_name_lists_v002.md](2026/s4/261223c_voucher_mask_name_lists_v002.md) — 傳票遮罩加姓名（含職稱）、機構名清單與轉帳規則（v0.0.2）。
  Keywords: src/mask.rs, TextMask, /api/mask, multipart, regex, 姓名清單, 職稱, 機構名, 轉帳, 奉獻, --names, --orgs
- [2026/s4/261223d_changelog_dialog_v003.md](2026/s4/261223d_changelog_dialog_v003.md) — 網頁版本號可點開更新紀錄，「細節」勾選顯示偶數版本（v0.0.3）。
  Keywords: /api/changelog, doc/Versions.md, include_str, parseChangelog, changelog-dialog, web/src/main.ts, 細節, 奇數, 偶數
- [2026/s4/261223e_start_stop_flags_v004.md](2026/s4/261223e_start_stop_flags_v004.md) — `voucher-mask --start` / `--stop`（腳本編進執行檔）；已在執行時詢問重開或取消（v0.0.4）。
  Keywords: src/launch.rs, start.sh, stop.sh, include_str, VOUCHER_MASK_BIN, tmux, --restart, -y, bash 3.2, unbound variable, hostname -I, e2e-update.sh
- [2026/s4/261223f_multi_host_select_v005.md](2026/s4/261223f_multi_host_select_v005.md) — 啟動時列出本機位址、編號多選；`--host` 支援多個（v0.0.5）。
  Keywords: --host, value_delimiter, normalize_hosts, bind_all, JoinSet, start.sh, @hosts, pick_hosts, list_ips, check_hosts, ifconfig, ip addr, HTTPS
