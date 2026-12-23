# 2026-12-23 傳票遮罩：姓名 / 機構名清單與轉帳規則（v0.0.2）

專案：voucher-mask。檔案：`src/mask.rs`、`src/main.rs`、`web/`、`Cargo.toml`、`README.md`、`doc/Versions.md`。

## User request
1. 可上傳人名 `.txt`，Excel 中出現的姓名（多在摘要）換成 `***`；後面的職稱也一起遮。
2. 「轉帳…五碼12345」遮五碼；「轉帳…○○奉獻」變成 `轉帳- *** ○○奉獻`。
3. 之後追加：機構名清單也要遮。

## Decisions & rationale
- 套用在所有文字儲存格，不只摘要；版面遮罩（傳票日報表欄位）之後再套。「取摘要」仍回原文。
- 兩條轉帳規則重疊時，奉獻規則優先（整段遮掉）。
- 姓名與機構名合成一個 regex，長的排前面；只有姓名會連職稱一起遮。
- 職稱清單除使用者給的以外，加了「幹事」（範例有，不加會剩職稱）與「初級幹事」（原文「初級幹級」保留）。
- 清單限 UTF-8（含 BOM 可），Big5 回錯誤訊息。
- `/api/mask` 由原始 body 改成 multipart：`file`、`names`、`orgs`。CLI：`-n`、`-g`。
- 新套件 `regex`；axum 開 `multipart` feature。
- `sample/` 含清單與試算表，不 commit。

## Results
- `cargo test` 22 passed；clippy 無警告；前端建置成功。
- 範例檔經 CLI 與暫時啟動的伺服器 API 驗證：姓名、機構名、轉帳奉獻皆遮掉。
- 使用者自行測試回報 OK。

## Not done / not verified
- 「轉帳…五碼」無奉獻字樣的情況只有單元測試。
- 清單以外的人名、機構名不會遮；短名稱（一般詞彙）會到處被遮。
- 本次 commit 也包含 session 開始前已在工作目錄、尚未 commit 的基本版面遮罩與「取摘要」，沒有另寫 log。
