//! 傳票日報表遮罩：把不重要的資訊換成 `***`。金額、科目、摘要等保留，
//! 但文字裡的轉帳資訊、
//! 姓名清單上的人名（含後面的職稱）與機構名清單上的名稱會遮掉。
//!
//! 版面是一張傳票一個區塊：傳票欄名列、傳票資料列、明細欄名列、明細列…，區塊間空白列。
//! 靠欄名找位置，不寫死儲存格位址。遇到認不得的列就失敗，避免輸出漏遮的檔案。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartError},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use regex::{Regex, RegexBuilder};
use serde_json::json;

use crate::auth::{Auth, Level, ReqInfo};
use crate::error::err;
use crate::excel::{self, Cell, Sheet};

/// 上傳檔案大小上限。
const MAX_UPLOAD: usize = 20 * 1024 * 1024;
const XLSX_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const MASK: &str = "***";
/// 第一張傳票之前，只有報表名稱保留（其餘是單位名稱等）。
const REPORT_TITLE: &str = "傳票日報表";
/// 傳票資料列要遮的欄。
const VOUCHER_COLUMNS: [&str; 8] =
    ["製單人員", "記賬人員", "會計主管", "覆核人員", "單據張數", "單據狀態", "歸檔", "轉入"];

/// 姓名後面緊接的職稱，跟姓名一起遮掉。「初級幹級」是需求原文，一併保留。
const JOB_TITLES: &str = "牧師|教師|傳道|實習傳道|實習幹事|初級幹級|初級幹事|中級幹事|高級幹事|幹事";
/// 「○○奉獻」的種類。
const OFFERINGS: &str = "特別|感恩|月定|宣教|愛心|什一|建堂|新據點|主日|太保雙福";

/// 對文字內容的遮罩規則（跟版面無關，每個文字儲存格都套用）。
pub struct TextMask {
    /// 「轉帳…○○奉獻」：中間整段遮掉。
    offering: Regex,
    /// 「轉帳…五碼12345」：五碼遮掉。
    account: Regex,
    /// 「轉帳-12號」：緊接在「轉帳」後的號碼遮掉。
    number: Regex,
    /// 清單上的姓名（加上可能的職稱）與機構名。兩份清單都沒有時是 `None`。
    listed: Option<Regex>,
}

impl TextMask {
    /// `names`、`orgs` 是清單的檔案內容：UTF-8，一行一個。只有姓名會連職稱一起遮。
    pub fn new(names: Option<&[u8]>, orgs: Option<&[u8]>) -> Result<Self> {
        let title = format!(r"(?:\s*(?:{JOB_TITLES}))?");
        let mut entries = Vec::new();
        for (bytes, label, suffix) in [(names, "姓名清單", title.as_str()), (orgs, "機構名清單", "")] {
            let Some(bytes) = bytes else { continue };
            for line in list_lines(bytes, label)? {
                entries.push((line.chars().count(), regex::escape(&line) + suffix));
            }
        }
        // 長的排前面，「王小明」才不會只被「王小」吃掉一部分
        entries.sort_by_key(|(length, _)| std::cmp::Reverse(*length));
        let listed = if entries.is_empty() {
            None
        } else {
            let pattern = entries.into_iter().map(|(_, p)| p).collect::<Vec<_>>().join("|");
            Some(list_regex(&pattern)?)
        };
        Ok(Self {
            offering: Regex::new(&format!("轉帳.+?((?:{OFFERINGS})奉獻)"))?,
            account: Regex::new(r"(轉帳.*?五碼\D*?)\d{5}")?,
            // 只容許空白與標點相隔，「轉帳房租中山路100號」這類地址不會遮
            number: Regex::new(r"(轉帳[\s\-－—–_:：#＃]*)\d+(\s*號)")?,
            listed,
        })
    }

    pub fn apply(&self, text: &str) -> String {
        // 奉獻規則會吃掉整段（含五碼與姓名），所以先做
        let text = self.offering.replace_all(text, format!("轉帳- {MASK} ${{1}}"));
        let text = self.account.replace_all(&text, format!("${{1}}{MASK}"));
        let text = self.number.replace_all(&text, format!("${{1}}{MASK}${{2}}"));
        match &self.listed {
            Some(listed) => listed.replace_all(&text, MASK).into_owned(),
            None => text.into_owned(),
        }
    }
}

/// 清單檔案內容（UTF-8，一行一個）→ 去掉空白列的各行。
pub fn list_lines(bytes: &[u8], label: &str) -> Result<Vec<String>> {
    let text = std::str::from_utf8(bytes).with_context(|| format!("{label}請存成 UTF-8 的文字檔"))?;
    let lines: Vec<String> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    ensure!(!lines.is_empty(), "{label}是空的");
    Ok(lines)
}

pub fn list_regex(pattern: &str) -> Result<Regex> {
    RegexBuilder::new(pattern).size_limit(50 << 20).build().context("清單太大")
}

#[derive(Clone)]
enum Section {
    Title,
    Voucher(Vec<usize>),
    DetailHeader,
    Detail(Vec<usize>),
    Gap,
}

/// CLI：讀 `input`，遮罩後寫到 `out`（預設是同資料夾的 `<檔名>-masked.xlsx`）。
pub fn run_cli(input: &Path, out: Option<PathBuf>, names: Option<PathBuf>, orgs: Option<PathBuf>) -> Result<()> {
    let out = out.unwrap_or_else(|| {
        let mut name = input.file_stem().unwrap_or_default().to_os_string();
        name.push("-masked.xlsx");
        input.with_file_name(name)
    });
    let bytes = std::fs::read(input).with_context(|| format!("讀取 {} 失敗", input.display()))?;
    ensure!(
        !out.exists() || out.canonicalize()? != input.canonicalize()?,
        "輸出檔不可以是輸入檔"
    );
    let read = |p: PathBuf| std::fs::read(&p).with_context(|| format!("讀取 {} 失敗", p.display()));
    let names = names.map(read).transpose()?;
    let orgs = orgs.map(read).transpose()?;
    std::fs::write(&out, process(&bytes, names.as_deref(), orgs.as_deref())?).with_context(|| format!("寫入 {} 失敗", out.display()))?;
    println!("已輸出 {}", out.display());
    Ok(())
}

/// 試算表檔案內容（加上可省略的姓名、機構名清單）→ 遮罩後的 xlsx 內容。
pub fn process(bytes: &[u8], names: Option<&[u8]>, orgs: Option<&[u8]>) -> Result<Vec<u8>> {
    let text_mask = TextMask::new(names, orgs)?;
    let mut sheets = excel::read(bytes)?;
    for sheet in &mut sheets {
        mask(sheet)?;
        for cell in sheet.rows.iter_mut().flatten() {
            if let Cell::Text(s) = cell {
                *s = text_mask.apply(s);
            }
        }
    }
    excel::write(&sheets)
}

/// 所有明細列的「摘要」，去掉空白與重複，保留出現順序。
pub fn summaries(bytes: &[u8]) -> Result<Vec<String>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut found = false;
    for sheet in excel::read(bytes)? {
        let mut column = None;
        for row in &sheet.rows {
            if let Some(i) = find(row, "摘要") {
                column = Some(i);
                found = true;
            } else if row.iter().all(is_blank) {
                column = None;
            } else if let Some(Cell::Text(s)) = column.and_then(|i| row.get(i)) {
                let s = s.trim();
                if !s.is_empty() && seen.insert(s.to_string()) {
                    out.push(s.to_string());
                }
            }
        }
    }
    ensure!(found, "找不到「摘要」欄");
    Ok(out)
}

pub fn router(auth: Arc<Auth>) -> Router {
    Router::new()
        .route("/api/mask", post(post_mask))
        .route("/api/summaries", post(post_summaries))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
        .with_state(auth)
}

/// multipart 欄位 `file`（試算表）與可省略的 `names`（姓名清單）、`orgs`（機構名清單），回傳遮罩後的 xlsx；
/// 不在伺服器上存檔。
async fn post_mask(State(auth): State<Arc<Auth>>, req: ReqInfo, form: Multipart) -> Response {
    if let Err(e) = auth.guard(&req, Level::Admin, true).await {
        return e.into_response();
    }
    let (file, names, orgs) = match read_form(form).await {
        Ok(parts) => parts,
        Err(e) => return err(e.status(), format!("上傳失敗：{}", e.body_text())).into_response(),
    };
    let Some(file) = file else {
        return err(StatusCode::BAD_REQUEST, "沒有收到試算表檔案").into_response();
    };
    match tokio::task::spawn_blocking(move || process(&file, names.as_deref(), orgs.as_deref())).await {
        Ok(Ok(xlsx)) => ([(header::CONTENT_TYPE, XLSX_TYPE)], xlsx).into_response(),
        Ok(Err(e)) => err(StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "處理檔案時發生內部錯誤").into_response(),
    }
}

type Parts = (Option<Bytes>, Option<Bytes>, Option<Bytes>);

async fn read_form(mut form: Multipart) -> Result<Parts, MultipartError> {
    let (mut file, mut names, mut orgs) = (None, None, None);
    while let Some(field) = form.next_field().await? {
        match field.name() {
            Some("file") => file = Some(field.bytes().await?),
            Some("names") => names = Some(field.bytes().await?),
            Some("orgs") => orgs = Some(field.bytes().await?),
            _ => {}
        }
    }
    Ok((file, names, orgs))
}

/// 請求 body 就是檔案內容，回傳 `{ count, text }`。
async fn post_summaries(State(auth): State<Arc<Auth>>, req: ReqInfo, body: Bytes) -> Response {
    if let Err(e) = auth.guard(&req, Level::Admin, true).await {
        return e.into_response();
    }
    match tokio::task::spawn_blocking(move || summaries(&body)).await {
        Ok(Ok(list)) => Json(json!({ "count": list.len(), "text": list.join("；") })).into_response(),
        Ok(Err(e)) => err(StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "處理檔案時發生內部錯誤").into_response(),
    }
}

pub fn mask(sheet: &mut Sheet) -> Result<()> {
    let mut state = Section::Title;
    let mut vouchers = 0;
    for (number, row) in (sheet.start.0 + 1..).zip(&mut sheet.rows) {
        let fail = |why: &str| format!("工作表「{}」第 {number} 列：{why}", sheet.name);
        if row.iter().all(is_blank) {
            match state {
                Section::Title | Section::Gap => {}
                Section::Detail(_) => state = Section::Gap,
                _ => bail!(fail("傳票區塊不完整")),
            }
            continue;
        }
        if find(row, "製單人員").is_some() && find(row, "傳票編號").is_some() {
            ensure!(matches!(state, Section::Title | Section::Gap | Section::Detail(_)), fail("傳票區塊不完整"));
            state = Section::Voucher(VOUCHER_COLUMNS.iter().filter_map(|n| find(row, n)).collect());
            vouchers += 1;
            continue;
        }
        state = match state {
            Section::Title => {
                for cell in row.iter_mut() {
                    if !matches!(cell, Cell::Text(s) if s.trim() == REPORT_TITLE) {
                        hide(cell);
                    }
                }
                Section::Title
            }
            Section::Voucher(columns) => {
                columns.iter().for_each(|&i| hide(&mut row[i]));
                Section::DetailHeader
            }
            Section::DetailHeader => {
                let column = |name: &str| find(row, name).with_context(|| fail(&format!("明細欄名缺少「{name}」")));
                // 「序號」到「借貸金額」整段遮掉（中間另有一個「借方金額」，所以不能只用欄名）
                let mut columns: Vec<usize> = (column("序號")?..=column("借貸金額")?).collect();
                columns.push(column("傳票編號")?);
                Section::Detail(columns)
            }
            Section::Detail(columns) => {
                columns.iter().for_each(|&i| hide(&mut row[i]));
                Section::Detail(columns)
            }
            Section::Gap => bail!(fail("認不得的內容")),
        };
    }
    ensure!(
        matches!(state, Section::Detail(_) | Section::Gap) || (vouchers == 0 && sheet.rows.is_empty()),
        "工作表「{}」不是傳票日報表的格式",
        sheet.name
    );
    Ok(())
}

fn find(row: &[Cell], name: &str) -> Option<usize> {
    row.iter().position(|c| matches!(c, Cell::Text(s) if s.trim() == name))
}

/// 沒有值，或是空字串（原始檔的空欄常是空字串）。
fn is_blank(cell: &Cell) -> bool {
    matches!(cell, Cell::Empty) || matches!(cell, Cell::Text(s) if s.is_empty())
}

/// 空儲存格維持空白。
fn hide(cell: &mut Cell) {
    if !is_blank(cell) {
        *cell = Cell::Text(MASK.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 以 `|` 分欄；空字串是空儲存格。
    fn sheet(rows: &[&str]) -> Sheet {
        let cell = |s: &str| if s.is_empty() { Cell::Empty } else { Cell::Text(s.into()) };
        let width = rows.iter().map(|r| r.split('|').count()).max().unwrap_or(0);
        let rows = rows
            .iter()
            .map(|r| {
                let mut row: Vec<Cell> = r.split('|').map(cell).collect();
                row.resize(width, Cell::Empty);
                row
            })
            .collect();
        Sheet { name: "Page1".into(), start: (1, 0), rows }
    }

    const VOUCHER: &str = "製單人員|記賬人員|傳票編號|覆核人員|轉入";
    const DETAIL: &str = "借方金額|傳票編號|科目名稱|序號|借方金額|借貸金額|摘要";

    #[test]
    fn masks_by_column_name() {
        let mut got = sheet(&[
            "範例教會",
            "傳票日報表",
            VOUCHER,
            "李七||ZZ01|小強|原生傳票",
            DETAIL,
            "100|ZZ01|薪資|3|100|100|1月份張三",
            "",
            VOUCHER,
            "李七||ZZ02||",
            DETAIL,
            "5|ZZ02|郵電費| |5|5|手續費",
        ]);
        mask(&mut got).unwrap();
        let want = sheet(&[
            "***",
            "傳票日報表",
            VOUCHER,
            "***||ZZ01|***|***",
            DETAIL,
            "100|***|薪資|***|***|***|1月份張三",
            "",
            VOUCHER,
            "***||ZZ02||",
            DETAIL,
            "5|***|郵電費|***|***|***|手續費",
        ]);
        assert_eq!(got, want);
    }

    #[test]
    fn keeps_empty_strings_empty() {
        let mut got = sheet(&[VOUCHER, "李七||ZZ01", DETAIL, "1|ZZ01"]);
        got.rows[1][1] = Cell::Text(String::new());
        mask(&mut got).unwrap();
        assert_eq!(got.rows[1][1], Cell::Text(String::new()));
    }

    #[test]
    fn masks_names_with_titles() {
        let list = "\u{feff}張三\r\n老羅\r\n 志平 \r\n\r\n小銘\r\n小瑜\r\n王五\r\n王五明\r\n";
        let m = TextMask::new(Some(list.as_bytes()), None).unwrap();
        for (text, want) in [
            ("1月份張三牧師", "1月份***"),
            ("1月份老羅實習傳道", "1月份***"),
            ("1月份志平幹事", "1月份***"),
            ("張三 高級幹事薪資", "***薪資"),
            ("捐贈校園為小銘/小瑜", "捐贈校園為***/***"),
            ("匯王五明奉獻", "匯***奉獻"),
            ("牧師館租金", "牧師館租金"),
        ] {
            assert_eq!(m.apply(text), want);
        }
    }

    #[test]
    fn masks_orgs() {
        let m = TextMask::new(Some("雷一".as_bytes()), Some("校園\n雷一基金會\n道生".as_bytes())).unwrap();
        for (text, want) in [
            ("捐贈校園", "捐贈***"),
            ("匯雷一基金會", "匯***"),
            ("道生傳道", "***傳道"),
            ("雷一傳道", "***"),
        ] {
            assert_eq!(m.apply(text), want);
        }
    }

    #[test]
    fn masks_transfers() {
        let m = TextMask::new(None, None).unwrap();
        for (text, want) in [
            ("轉帳末五碼00025月定奉獻", "轉帳- *** 月定奉獻"),
            ("轉帳張三太保雙福奉獻", "轉帳- *** 太保雙福奉獻"),
            ("轉帳- *** 什一奉獻", "轉帳- *** 什一奉獻"),
            ("轉帳末五碼00025房租", "轉帳末五碼***房租"),
            ("轉帳後五碼：12345", "轉帳後五碼：***"),
            ("月定奉獻/什一奉獻", "月定奉獻/什一奉獻"),
            ("轉帳", "轉帳"),
            ("轉帳-12號房租", "轉帳-***號房租"),
            ("轉帳 １２ 號", "轉帳 *** 號"),
            ("轉帳：7號、8月份", "轉帳：***號、8月份"),
            ("轉帳-12號什一奉獻", "轉帳- *** 什一奉獻"),
            ("轉帳房租中山路100號", "轉帳房租中山路100號"),
        ] {
            assert_eq!(m.apply(text), want);
        }
    }

    #[test]
    fn rejects_bad_name_list() {
        assert!(TextMask::new(Some(b"\r\n \r\n"), None).is_err());
        assert!(TextMask::new(None, Some(&[0xb1, 0x69])).is_err());
        assert!(TextMask::new(Some("張三".as_bytes()), Some(b"")).is_err());
    }

    #[test]
    fn refuses_unknown_layout() {
        for rows in [
            &["姓名|電話", "張三|0912"][..],
            &[VOUCHER, "李七||ZZ01", DETAIL, "1|ZZ01", "", "合計|100"][..],
            &[VOUCHER, "李七||ZZ01", "借方金額|摘要"][..],
            &[VOUCHER, "", "李七"][..],
        ] {
            assert!(mask(&mut sheet(rows)).is_err(), "{rows:?}");
        }
    }
}
