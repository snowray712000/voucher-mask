# 2026-12-23 移除 aws-lc-rs（v0.0.2）

專案：voucher-mask。檔案：`Cargo.toml`、`Cargo.lock`、`src/main.rs`。

## User request
拿掉依賴樹中的 aws-lc-rs（違反 CLAUDE.md「TLS 用 ring」），之後版本定為 0.0.2 並 commit。

## Decisions & rationale
- 來源是 `ureq` 預設的 `rustls` feature。改 `default-features = false`，
  開 `rustls-no-provider`、`rustls-webpki-roots`、`gzip`。
- `main()` 一開始 `ring::default_provider().install_default()`；no-provider 下少了它，HTTPS 會在執行時失敗。
  否決：每個 ureq agent 各自傳 provider（兩處，日後容易漏）。
- rustls 將 ring 標為 deprecated（無後量子演算法），依專案規定續用，該行 `#[allow(deprecated)]`。
- 版本由未發佈的 0.1.0 改為使用者指定的 0.0.2。

## Results
- `cargo tree -i aws-lc-rs --target all` 找不到套件；`Cargo.lock` 無 aws-lc。
- clippy 無警告，`cargo test` 15 passed。
- macOS 實測：`update --check` 連到 GitHub 得到「找不到正式 Release」；本機 `--https` + `trust --from` + `curl --cacert` 回 `ok`。

## Not done / not verified
- `script/e2e-update.sh` 沒跑（寫死 Linux target），發版前要在 Linux 上跑。
- 沒有 push、tag、Release。
