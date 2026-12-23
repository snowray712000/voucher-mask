# 2026-12-23 網頁版本號可點開更新紀錄（v0.0.3）

專案：voucher-mask。檔案：`src/main.rs`、`web/`、`doc/Versions.md`、`Cargo.toml`、`README.md`、`CLAUDE.md`。

## User request
1. UI 的版本號可以點，列出更新資訊；有「細節」選項：勾了顯示 `*.偶數.*` 的內容，沒勾只顯示 `*.奇數.*`。
2. 更新文件，commit 為 0.0.3。

## Decisions & rationale
- 「奇偶」指版本號中間碼。勾「細節」解讀為全部顯示（奇數 + 偶數），不是只顯示偶數。
- 內容來源用既有的 `doc/Versions.md`，`include_str!` 編進執行檔，唯讀 `GET /api/changelog`；前端解析與過濾。
- 沒用 Vite `?raw` 匯入：那樣每次改版本紀錄都要重建並 commit `web/dist`。
- 0.0.3 的紀錄一併列入 0.0.2 之後已 commit 的功能（科目參考檔、說明鈕、轉帳號碼）。

## Results
- 前端建置成功、`cargo test` 25 passed。
- 無頭 Chrome 點版本號與「細節」：視窗開啟，沒勾顯示提示文字，勾了列出 0.0.2（當時尚無 0.0.3 條目）。

## Not done / not verified
- 目前版本中間碼都是偶數（0.0.x），沒勾「細節」時看不到任何版本。
- 沒有打 tag、push 或建立 Release。
