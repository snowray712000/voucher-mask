# Versions

## 0.0.4（未發佈）

- 新增 `voucher-mask --start` / `--stop`：在任何目錄都能於 tmux 背景啟動、停止（Linux / macOS）。
- 啟動時若已在執行，詢問要重開或取消（預設重開）；`-y` 直接重開。

## 0.0.3（未發佈）

- 新增科目參考檔（網頁與 `voucher-mask reference` 指令）：依部門＋科目彙整收入與支出摘要，給 AI 判斷科目。
- 網頁各功能旁加「?」說明視窗。
- 遮罩緊接在「轉帳」後的「○○號」號碼。
- 網頁的版本號可點開更新紀錄。

## 0.0.2（未發佈）

- 從 voucher-mask 建立。
- 新增 Excel 讀寫模組（calamine 讀、rust_xlsxwriter 寫）。
- 移除 aws-lc-rs 相依，TLS 只用 ring。
- 新增傳票日報表遮罩（網頁與 `voucher-mask mask` 指令）：版面欄位、轉帳資訊、姓名清單（含職稱）、機構名清單。
