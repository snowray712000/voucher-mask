# voucher-mask

voucher-mask 專案，用 Rust（axum + tokio）寫成，內嵌網頁介面（Vite + TypeScript），**單一執行檔**。
啟動後用瀏覽器開網址即可，像 Python 的 Flask 一樣；適合在沒有畫面的 Ubuntu（ssh）上跑。

> 目前是專案骨架：伺服器、管理者權限、HTTPS、自動發佈與線上更新都已就緒，專案自己的功能接下來加入。
> 傳票日報表遮罩：開網頁上傳 Excel、下載結果，或用指令 `voucher-mask mask`（見下）。從別台機器用網頁需要先登入。

## 安裝

Linux / macOS：

```bash
curl -fsSL https://github.com/snowray712000/voucher-mask/releases/latest/download/install.sh | sh
```

Windows（PowerShell）：

```powershell
irm https://github.com/snowray712000/voucher-mask/releases/latest/download/install.ps1 | iex
```

cargo binstall（下載預編譯檔，不需編譯）：

```bash
cargo binstall voucher-mask
```

（尚未發佈到 crates.io 前，請用 `cargo binstall --git https://github.com/snowray712000/voucher-mask voucher-mask`）

- `install.sh` 預設裝到 `~/.local/bin`（`INSTALL_DIR=...` 可改），不在 PATH 時會印提示，不會改你的 shell 設定檔。
- `install.ps1` 裝到 `%LOCALAPPDATA%\voucher-mask` 並加進使用者 PATH（不需系統管理員）。
- 指定版本：`VERSION=v0.0.2`（兩者皆可用）。
- 支援平台：Linux x86_64 / aarch64（musl 靜態連結）、Windows x86_64 / aarch64、macOS x86_64 / aarch64。

## 使用

```bash
voucher-mask                       # http://localhost:11001（只有本機）
voucher-mask --host 0.0.0.0        # 給區網用，自動啟用 HTTPS，會印出區網網址與 CA 指紋
voucher-mask --start               # 在 tmux 背景啟動（任何目錄都可以，見下）
voucher-mask --stop
voucher-mask --help
```

| 參數 | 說明 |
|---|---|
| `--host` | 預設 `127.0.0.1`（只有本機）。要給區網用才明確指定；`0.0.0.0` 是全部介面，也可指定多個：`--host 127.0.0.1,192.168.1.5`（只要有一個非本機位址，全部都走 HTTPS） |
| `--port` | 預設 **11001**（release）/ **11000**（debug 建置），開發版與已安裝的穩定版可同時跑。被佔用時往上找最多 20 個，都不行讓 OS 分配 |
| `--https` / `--http` | 強制開 / 關 HTTPS（預設：host 非 loopback 時自動開） |
| `--cert` / `--key` | 自備伺服器憑證 |
| `--san` | 額外寫入伺服器憑證的名稱或 IP（可重複） |
| `--no-trust-loopback` | 連本機也要登入（共用主機、反向代理的情境） |

子命令：

```bash
voucher-mask trust                 # 產生本機 CA 與憑證，印出路徑、SAN、指紋與各 OS 匯入說明
voucher-mask trust --install       # 把 CA 匯入這台機器（Windows / macOS；Linux 只印說明）
voucher-mask trust --from https://192.168.1.5:11001 --fingerprint <sha256>   # 從別台下載 CA 並比對指紋
voucher-mask update --check        # 只查詢有沒有新版
voucher-mask update                # 下載並替換執行檔（不重啟）
voucher-mask mask 傳票.xlsx          # 遮罩後另存 傳票-masked.xlsx（-o 可指定輸出檔）
voucher-mask mask 傳票.xlsx -n 姓名.txt   # 連姓名清單上的人名一起遮
voucher-mask mask 傳票.xlsx -g 機構.txt   # 連機構名清單上的名稱一起遮
voucher-mask reference 1月.xlsx 2月.xlsx -n 姓名.txt -g 機構.txt   # 產生 科目參考.csv
```

`mask` 只認「傳票日報表」版面，遇到認不得的列會停止、不輸出。換成 `***` 的內容：

- 報表名稱以外的表頭（單位名稱）
- 製單人員、記賬人員、會計主管、覆核人員、單據張數、單據狀態、歸檔、轉入
- 明細列的傳票編號，以及「序號」到「借貸金額」各欄

金額（借方 / 貸方）、科目、部門、摘要等照舊，但文字儲存格裡的下列內容會遮掉：

- 姓名清單（網頁上傳或 `-n`；UTF-8 文字檔，一行一個姓名）上的人名，連同緊接的職稱：牧師、教師、傳道、實習傳道、實習幹事、初級 / 中級 / 高級幹事、幹事
- 機構名清單（網頁上傳或 `-g`；格式同上）上的名稱，不含後面的文字
- `轉帳…○○奉獻`（特別、感恩、月定、宣教、愛心、什一、建堂、新據點、主日、太保雙福）→ `轉帳- *** ○○奉獻`
- 其他 `轉帳…五碼12345` 的五碼 → `***`
- 緊接在「轉帳」後（只隔空白或標點）的 `○○號`：`轉帳-12號` → `轉帳-***號`

清單以外的人名、機構名**不會**遮。
輸出只帶儲存格的值，不保留樣式、欄寬、合併儲存格。

### 科目參考檔（給 AI 判斷科目）

`reference`（或網頁的「科目參考檔」）把 4、6 開頭科目的明細依「部門＋科目」彙整成
`部門編號,科目編號,科目名稱,筆數,摘要`，摘要去重後以 `;` 串接。通常就是把 `mask` 的結果再上傳一次；
改用原始檔加上兩份清單的話，摘要會保留職稱（已遮罩的檔案裡姓名連職稱都是 `***`），AI 的判斷依據較多。

摘要裡的月份、日期、年份、金額與長號碼換成 `{月}`、`{日期}`、`{年}`、`{號碼}`，清單上的姓名換成 `{姓名}`
（職稱保留）、機構名換成 `{機構}`。清單以外的名字原樣保留。同一批明細重複匯入會重複計算筆數。

搭配的提示詞範例（信心程度由 AI 在回答時給，不存在檔案裡）：

```text
附檔是過去的分錄彙整。請判斷下面每個項目的部門編號與科目編號，只能從附檔裡的組合挑。
信心：高＝摘要和某組例子幾乎相同；中＝沒有相同例子，但符合科目名稱的意思；
低＝兩組以上都說得通或都不像，請列出前 2～3 個候選與理由。
```

### 用 tmux 在背景跑（--start、--stop）

ubuntu、mac；需要 tmux。安裝後在任何目錄：

```bash
voucher-mask --start               # 同 ./start.sh，後面接一樣的選項
voucher-mask --start --restart -y
voucher-mask --stop                # 同 ./stop.sh
```

`--start` / `--stop` 要放在第一個。腳本編在執行檔裡，上次的輸入存在使用者資料目錄的 `voucher-mask/run/.start.env`
（Linux `~/.local/share/`、macOS `~/Library/Application Support/`），和原始碼目錄的 `.start.env` 各記各的。

從原始碼目錄也可以直接執行：

```bash
./start.sh                         # 互動模式：每項顯示預設值，Enter 採用；可設定管理密碼
./start.sh -y                      # 全用預設或上次的值（沒有 TTY 時自動視為 -y）
./start.sh --host 0.0.0.0 --port 11001 -y
START_HOST=0.0.0.0 ./start.sh -y   # 也可用環境變數
./start.sh --restart               # 已在執行時直接重開，不詢問
./stop.sh                          # 先送 Ctrl+C，5 秒內沒結束才關 session
tmux attach -t voucher-mask        # 看畫面（Ctrl+b 再按 d 離開）
```

- `./start.sh` 執行 `target/release/voucher-mask`，不存在就用 `cargo run --release`。
- 互動模式的監聽位址會列出本機目前的 IPv4（Linux 用 `ip`、macOS 用 `ifconfig`），可多選（`1,3`）。
- 已在執行時，互動模式會先問「關閉再重開 / 取消」（預設重開）；`-y` 或沒有 TTY 時直接重開。
- 上次的輸入存在 `.start.env`（不入版控，不含密碼）。
- 程式異常結束時 session 會保留畫面，方便看錯誤；`./stop.sh` 負責清掉。
- 新增啟動參數：只改 `start.sh` 上方的 `OPTIONS` 清單。

## 管理者權限

這是個人工具：**本機使用者就是主人，不設限制**；只有從別台機器連進來的人才分一般 / 管理。

| 級別 | 內容 | 誰可以 |
|---|---|---|
| 一般 | 唯讀瀏覽、檢視、查詢新版 | 任何人 |
| 管理 | 會改變狀態的操作（例如線上更新） | 本機，或已登入者 |
| 僅本機 | 會改這台機器系統設定的操作（目前沒有） | 只有本機 |

- **本機** = 連線來源是 loopback **且** Host 是 `localhost` / `127.0.0.1` / `[::1]`。
- **`ssh -L` 隧道進來的連線視為本機**（能 ssh 進來就是主人）。
- 只有一組管理密碼。第一次執行的預設密碼是 `admin`；用 `voucher-mask --start`（或 `./start.sh`）互動模式設定新密碼
  （經環境變數 `VOUCHER_MASK_ADMIN_PASSWORD` 交給 server，不出現在命令列，也不寫進任何檔案）。
  server 只存 argon2 雜湊：`~/.config/voucher-mask/admin.json`（Linux；其他 OS 為對應的設定目錄）。
- 使用預設密碼又監聽非 loopback 時，啟動會印出明顯警告。
- 遠端登入一律走 HTTPS。連續失敗 5 次，該 IP 鎖 1 分鐘。session 閒置 12 小時逾時。

遠端呼叫 API：

```bash
# 指令稿：每次帶 Bearer（不需先登入，也不需 X-Voucher-Mask-Requested）
curl --cacert ~/voucher-mask-ca.crt -X POST -H "Authorization: Bearer <密碼>" https://192.168.1.5:11001/api/update

# 瀏覽器：POST /api/login（JSON body 帶密碼）→ session cookie；之後寫入操作要帶標頭
curl ... -c jar -X POST -H 'X-Voucher-Mask-Requested: 1' -H 'Content-Type: application/json' \
     -d '{"password":"<密碼>"}' https://192.168.1.5:11001/api/login
```

寫入操作（POST）一律要帶 `X-Voucher-Mask-Requested: 1`（防 CSRF，本機也要），Bearer 除外。
失敗回應：未登入 401、級別不夠或缺標頭 403、嘗試太多次 429，內容為 `{ "error": "訊息" }`。

## HTTPS 與憑證

WebGPU、剪貼簿、相機等 API 只在 secure context（localhost 或 https）可用，`http://192.168.x.x` 不行。
因此 `--host` 非 loopback 時自動啟用 HTTPS：程式自己產生一個**本機 CA**，再用它簽發伺服器憑證。
CA 只需在每台裝置匯入一次，之後 IP 變動、伺服器憑證重簽都不用再處理。

- 存放：`~/.local/share/voucher-mask/tls/`（`dirs::data_local_dir()`），私鑰 chmod 600；`ca.key` 不會離開本機。
- 效期：CA 10 年；伺服器憑證 365 天，超過 300 天或 SAN 改變時自動重簽。
- 其他裝置：開 `https://<IP>:<port>/trust`，下載 `/ca.crt`，依頁面上各 OS 步驟匯入，並比對 SHA-256 指紋
  （server 啟動時也會印出）。
- 沒有畫面的 Linux 機器：`voucher-mask trust --from https://<IP>:<port> --fingerprint <指紋>`，
  或照 `/trust` 頁面的 `curl -k` + `openssl` 步驟。

**常見坑**

- 匯入 CA 後要**完全**重開瀏覽器（所有視窗）。
- macOS 鑰匙圈要選「**系統**」，不要選「登入」或「本機項目」，並設為「永遠信任」。
- CA 重新產生（例如刪掉 tls 目錄）後，**所有裝置都要重新匯入**。

**替代方案**：不用 HTTPS，從自己的電腦開 ssh 隧道：

```bash
ssh -L 11001:localhost:11001 <server>
```

然後在本機開 http://localhost:11001（視為本機連線，不需登入）。

## 線上更新

網頁右上角的版本號可點開更新紀錄（內容是 [doc/Versions.md](doc/Versions.md)，編進執行檔）：
預設只顯示中間碼為奇數的版本（`x.奇數.y`），勾「細節」才連偶數版本一起顯示。

版本號旁有更新按鈕；有新版時變綠色「⬆ 有新版 vX」。具管理權限者按「更新」後，
程式從 GitHub Release 下載新版、驗證 sha256、試跑 `--version`，換掉自己並以相同參數重啟（同一個 port），
頁面自動 reload。SSH 到 server 時可用 `voucher-mask update`。只支援公開 repo。

## 開發

```bash
cargo run                          # 後端（debug，port 11000）
cd web && npm install && npm run dev   # Vite（HMR），/api 代理到後端
DEV_API=http://127.0.0.1:11002 npm run dev   # 後端換了 port 時
cd web && npm run build            # 發佈前：型別檢查 + 輸出 web/dist，然後一起 commit
cargo test
script/test-install.sh             # install.sh 的 JSON 解析測試（真實的 releases/latest 回應）
script/e2e-update.sh               # 端到端：假 release server + 權限 + 線上更新 + install.sh
```

- 前端 `web/dist` **要 commit**：CI 與 `cargo install` 的安裝端都不需要 Node.js。
- debug build 時 rust-embed 直接讀磁碟，改前端只要重新 `npm run build`，不必重編 Rust。
- 版本號只放在 `Cargo.toml`。

API：

| 路徑 | 說明 |
|---|---|
| `GET /api/health` | 回 `ok` |
| `GET /api/version` | 回版本號 |
| `GET /api/auth` | 目前的權限狀態 |
| `POST /api/login` / `POST /api/logout` | 登入 / 登出 |
| `GET /api/update` | 查詢新版：`{current, latest, hasUpdate, canApply, url}` |
| `POST /api/update` | 下載、替換、重啟（管理） |
| `POST /api/mask` | 上傳試算表，回傳遮罩後的 xlsx（管理） |
| `POST /api/summaries` | 取得不重複的摘要（管理） |
| `POST /api/reference` | 上傳一或多個試算表，回傳科目參考檔（管理） |
| `GET /ca.crt`、`GET /trust` | CA 憑證、匯入說明（HTTPS 時） |

## Excel 讀寫（`src/excel.rs`）

- 讀（calamine）：xlsx / xlsm / xlsb / xls / ods。寫（rust_xlsxwriter）：只寫 xlsx。
- 寫入是**產生新檔**，不是修改原檔：保留值與位置；樣式、欄寬、合併儲存格、圖片不保留，公式只留計算結果。

## 發佈

1. 改 `Cargo.toml` 的 `version`，更新 `doc/Versions.md`，commit。
2. `git tag v<版本> && git push origin v<版本>` → GitHub Actions 建置 6 個平台並發佈 Release
   （含 `.sha256`、`install.sh`、`install.ps1`）。
