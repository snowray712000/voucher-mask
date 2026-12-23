# 2026-12-23 Excel 讀寫模組（v0.0.2）

專案：voucher-mask。檔案：`src/excel.rs`（新）、`src/main.rs`（`mod excel`）、`Cargo.toml`。

## User request
支援 Excel 讀取（calamine），需要時寫入（rust_xlsxwriter）：效能較好、不易踩坑。

## Decisions & rationale
- calamine 0.40 讀（xlsx/xlsm/xlsb/xls/ods），rust_xlsxwriter 0.107 寫（xlsx）。套件為使用者指定。
- 專案仍是骨架，只做模組 `read(bytes)` / `write(sheets)`，不自行設計 API、指令或畫面；
  因此暫時有 `allow(dead_code)`，接上後移除。
- `Sheet.start` 記錄資料左上角位置（否決：從 A1 補滿空格，多佔記憶體）。
- 日期讀成年月日時分秒（避開 1900/1904 序號差異）；文字一律 `write_string`（保留前導 0、不變公式）。

## Results
- `cargo test` 15 passed（含 3 個 excel：讀回一致、非試算表、不合法工作表名稱）；release 建置成功。

## Not done / not verified
- 沒有接到任何端點、指令或前端。
- 沒用真實 Excel 檔測；1904 日期系統、xls/xlsb/ods 讀取未實測。
- 寫入是產生新檔：樣式、欄寬、合併儲存格、圖片、公式不保留。若要「長得跟原檔一樣」需另想做法。
- 未限制極大使用範圍的檔案（之後開放上傳時要考慮記憶體）。
