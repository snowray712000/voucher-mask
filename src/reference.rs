//! 科目參考檔：把傳票日報表裡收入（4 開頭）與支出（6 開頭）的明細，依「部門＋科目」彙整成一份 CSV，
//! 給 LLM 判斷新項目該用哪個部門、科目。
//!
//! 摘要會先把每次都不同的部分換成 `{姓名}`、`{月}` 等再去重；職稱與事由是判斷依據，保留。

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, State, multipart::MultipartError},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use regex::Regex;
use serde::Serialize;

use crate::auth::{Auth, Level, ReqInfo};
use crate::error::err;
use crate::excel::{self, Cell};
use crate::mask::{self, TextMask};

/// 一次上傳（所有檔案合計）的大小上限。
const MAX_UPLOAD: usize = 20 * 1024 * 1024;

/// 把摘要裡每次都不同的部分換成佔位字，讓同一類的摘要能併在一起。
struct Generalizer {
    transfers: TextMask,
    /// 清單上的姓名與機構名；兩份清單都沒有時是 `None`。
    listed: Option<Regex>,
    names: HashSet<String>,
    rules: Vec<(Regex, &'static str)>,
}

impl Generalizer {
    fn new(names: Option<&[u8]>, orgs: Option<&[u8]>) -> Result<Self> {
        let names = names.map(|b| mask::list_lines(b, "姓名清單")).transpose()?.unwrap_or_default();
        let orgs = orgs.map(|b| mask::list_lines(b, "機構名清單")).transpose()?.unwrap_or_default();
        let mut entries: Vec<&String> = names.iter().chain(&orgs).collect();
        // 長的排前面，理由同遮罩
        entries.sort_by_key(|e| std::cmp::Reverse(e.chars().count()));
        let listed = if entries.is_empty() {
            None
        } else {
            let pattern = entries.iter().map(|e| regex::escape(e)).collect::<Vec<_>>().join("|");
            Some(mask::list_regex(&pattern)?)
        };
        // 順序有意義：日期與金額要先於單獨的月份、長數字
        let rules = [
            (r"(?:\d{2,4}[/.-])?\d{1,2}/\d{1,2}", "{日期}"),
            (r"\d{3,4}年", "{年}年"),
            (r"(?:\d{1,2}\s*[-~～、]\s*)*\d{1,2}\s*月", "{月}月"),
            (r"\d+(\s*)(位|人|名)", "{數}${1}${2}"),
            (r"\d{1,3}(?:,\d{3})+|\d{3,}", "{號碼}"),
        ]
        .into_iter()
        .map(|(pattern, to)| Ok((Regex::new(pattern)?, to)))
        .collect::<Result<_>>()?;
        Ok(Self { transfers: TextMask::new(None, None)?, listed, names: names.into_iter().collect(), rules })
    }

    fn apply(&self, summary: &str) -> String {
        let mut text = self.transfers.apply(summary.trim());
        if let Some(listed) = &self.listed {
            text = listed
                .replace_all(&text, |found: &regex::Captures| {
                    if self.names.contains(&found[0]) { "{姓名}" } else { "{機構}" }
                })
                .into_owned();
        }
        for (rule, to) in &self.rules {
            text = rule.replace_all(&text, *to).into_owned();
        }
        // `;` 是摘要之間的分隔符號
        text.replace(';', "；").split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[derive(Default)]
struct Entry {
    account_name: String,
    count: usize,
    /// 正規化後的摘要，保留出現順序。
    summaries: Vec<String>,
    seen: HashSet<String>,
}

/// (部門編號, 科目編號)
type Key = (String, String);

/// 同一句摘要出現在兩組以上的「部門＋科目」。
#[derive(Debug, PartialEq, Serialize)]
pub struct Conflict {
    pub summary: String,
    /// 每一項是「部門/科目」。
    pub keys: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Reference {
    pub csv: String,
    /// CSV 的資料列數（部門＋科目的組數）。
    pub groups: usize,
    /// 納入的明細筆數。
    pub lines: usize,
    pub conflicts: Vec<Conflict>,
}

/// 多個試算表檔案（名稱、內容）加上可省略的姓名、機構名清單 → 參考檔。
pub fn build(files: &[(String, &[u8])], names: Option<&[u8]>, orgs: Option<&[u8]>) -> Result<Reference> {
    let generalizer = Generalizer::new(names, orgs)?;
    let mut entries = BTreeMap::new();
    for (name, bytes) in files {
        collect(bytes, &generalizer, &mut entries).with_context(|| name.clone())?;
    }
    ensure!(!entries.is_empty(), "沒有 4 或 6 開頭科目的明細");
    Ok(render(&entries))
}

fn collect(bytes: &[u8], generalizer: &Generalizer, entries: &mut BTreeMap<Key, Entry>) -> Result<()> {
    let mut found = false;
    for sheet in excel::read(bytes)? {
        let mut columns = None;
        for row in &sheet.rows {
            let column = |name: &str| row.iter().position(|c| matches!(c, Cell::Text(s) if s.trim() == name));
            if let Some(code) = column("科目編號") {
                let need = |name: &str| column(name).with_context(|| format!("明細欄名缺少「{name}」"));
                columns = Some((need("部門編號")?, code, need("科目名稱")?, need("摘要")?));
                found = true;
                continue;
            }
            let Some((department, code, account_name, summary)) = columns else { continue };
            // 空白列或下一張傳票的欄名列：這個區塊的明細結束
            if row.iter().all(|c| text_of(c).is_empty()) || column("傳票編號").is_some() {
                columns = None;
                continue;
            }
            let value = |i: usize| row.get(i).map(text_of).unwrap_or_default();
            let code = value(code);
            if !is_wanted(&code) {
                continue;
            }
            let entry = entries.entry((value(department), code)).or_default();
            entry.count += 1;
            if entry.account_name.is_empty() {
                entry.account_name = value(account_name);
            }
            let summary = generalizer.apply(&value(summary));
            if !summary.is_empty() && entry.seen.insert(summary.clone()) {
                entry.summaries.push(summary);
            }
        }
    }
    ensure!(found, "找不到「科目編號」欄");
    Ok(())
}

/// 代號欄可能是文字或數字。
fn text_of(cell: &Cell) -> String {
    match cell {
        Cell::Text(s) => s.trim().to_string(),
        Cell::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// 只收 7 位數、4 或 6 開頭的科目。
fn is_wanted(code: &str) -> bool {
    code.len() == 7 && code.starts_with(['4', '6']) && code.bytes().all(|b| b.is_ascii_digit())
}

fn render(entries: &BTreeMap<Key, Entry>) -> Reference {
    // BOM 讓 Excel 以 UTF-8 開啟
    let mut csv = String::from("\u{feff}部門編號,科目編號,科目名稱,筆數,摘要\n");
    let mut by_summary: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for ((department, code), entry) in entries {
        let fields = [department, code, &entry.account_name, &entry.count.to_string(), &entry.summaries.join(";")];
        csv.push_str(&fields.map(|f| csv_field(f)).join(","));
        csv.push('\n');
        for summary in &entry.summaries {
            by_summary.entry(summary).or_default().insert(format!("{department}/{code}"));
        }
    }
    let conflicts = by_summary
        .into_iter()
        .filter(|(_, keys)| keys.len() > 1)
        .map(|(summary, keys)| Conflict { summary: summary.into(), keys: keys.into_iter().collect() })
        .collect();
    Reference { csv, groups: entries.len(), lines: entries.values().map(|e| e.count).sum(), conflicts }
}

fn csv_field(value: &str) -> String {
    // 開頭是這些字元時，試算表軟體會當成公式
    let guard = if value.starts_with(['=', '+', '-', '@']) { " " } else { "" };
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{guard}{}\"", value.replace('"', "\"\""))
    } else {
        format!("{guard}{value}")
    }
}

/// CLI：讀 `inputs`，寫出 CSV（預設是第一個輸入檔旁的 `科目參考.csv`）。
pub fn run_cli(inputs: &[PathBuf], out: Option<PathBuf>, names: Option<PathBuf>, orgs: Option<PathBuf>) -> Result<()> {
    let out = out.unwrap_or_else(|| inputs[0].with_file_name("科目參考.csv"));
    let read = |p: &Path| std::fs::read(p).with_context(|| format!("讀取 {} 失敗", p.display()));
    let contents = inputs.iter().map(|p| read(p)).collect::<Result<Vec<_>>>()?;
    let files: Vec<(String, &[u8])> =
        inputs.iter().zip(&contents).map(|(p, b)| (p.display().to_string(), b.as_slice())).collect();
    let names = names.map(|p| read(&p)).transpose()?;
    let orgs = orgs.map(|p| read(&p)).transpose()?;
    for input in inputs {
        ensure!(!out.exists() || out.canonicalize()? != input.canonicalize()?, "輸出檔不可以是輸入檔");
    }
    let reference = build(&files, names.as_deref(), orgs.as_deref())?;
    std::fs::write(&out, &reference.csv).with_context(|| format!("寫入 {} 失敗", out.display()))?;
    println!("已輸出 {}（{} 組，{} 筆明細）", out.display(), reference.groups, reference.lines);
    if !reference.conflicts.is_empty() {
        println!("下列摘要出現在不只一組「部門/科目」，AI 可能無法分辨：");
        for c in &reference.conflicts {
            println!("  {} → {}", c.summary, c.keys.join("、"));
        }
    }
    Ok(())
}

pub fn router(auth: Arc<Auth>) -> Router {
    Router::new()
        .route("/api/reference", post(post_reference))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
        .with_state(auth)
}

#[derive(Default)]
struct Form {
    files: Vec<(String, Vec<u8>)>,
    names: Option<Vec<u8>>,
    orgs: Option<Vec<u8>>,
}

async fn read_form(mut multipart: Multipart) -> Result<Form, MultipartError> {
    let mut form = Form::default();
    while let Some(field) = multipart.next_field().await? {
        match field.name() {
            Some("file") => {
                let name = field.file_name().unwrap_or("試算表").to_string();
                form.files.push((name, field.bytes().await?.into()));
            }
            Some("names") => form.names = Some(field.bytes().await?.into()),
            Some("orgs") => form.orgs = Some(field.bytes().await?.into()),
            _ => {}
        }
    }
    Ok(form)
}

/// multipart 欄位 `file`（可重複）與可省略的 `names`、`orgs`，回傳 `Reference`；不在伺服器上存檔。
async fn post_reference(State(auth): State<Arc<Auth>>, req: ReqInfo, multipart: Multipart) -> Response {
    if let Err(e) = auth.guard(&req, Level::Admin, true).await {
        return e.into_response();
    }
    let form = match read_form(multipart).await {
        Ok(form) => form,
        Err(e) => return err(e.status(), format!("上傳失敗：{}", e.body_text())).into_response(),
    };
    if form.files.is_empty() {
        return err(StatusCode::BAD_REQUEST, "沒有收到試算表檔案").into_response();
    }
    let task = tokio::task::spawn_blocking(move || {
        let files: Vec<(String, &[u8])> = form.files.iter().map(|(n, b)| (n.clone(), b.as_slice())).collect();
        build(&files, form.names.as_deref(), form.orgs.as_deref())
    });
    match task.await {
        Ok(Ok(reference)) => Json(reference).into_response(),
        Ok(Err(e)) => err(StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
        Err(_) => err(StatusCode::INTERNAL_SERVER_ERROR, "處理檔案時發生內部錯誤").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::excel::Sheet;

    /// 以 `|` 分欄；空字串是空儲存格。
    fn book(rows: &[&str]) -> Vec<u8> {
        let cell = |s: &str| if s.is_empty() { Cell::Empty } else { Cell::Text(s.into()) };
        let rows = rows.iter().map(|r| r.split('|').map(cell).collect()).collect();
        excel::write(&[Sheet { name: "Page1".into(), start: (0, 0), rows }]).unwrap()
    }

    const DETAIL: &str = "部門編號|科目編號|科目名稱|摘要";

    #[test]
    fn generalizes_summaries() {
        let g = Generalizer::new(Some("張三\n老羅".as_bytes()), Some("道生\n範例協會".as_bytes())).unwrap();
        for (text, want) in [
            ("1月份張三傳道", "{月}月份{姓名}傳道"),
            ("12月份老羅實習傳道", "{月}月份{姓名}實習傳道"),
            ("1-3月份捐贈道生", "{月}月份捐贈{機構}"),
            ("1月份伙食費(6位)", "{月}月份伙食費({數}位)"),
            ("2025年1/15範例協會", "{年}年{日期}{機構}"),
            ("轉帳末五碼00025月定奉獻", "轉帳- *** 月定奉獻"),
            ("電話費 1,200; 3樓", "電話費 {號碼}； 3樓"),
        ] {
            assert_eq!(g.apply(text), want);
        }
    }

    #[test]
    fn groups_income_and_expense_across_files() {
        let first = book(&[
            DETAIL,
            "|1113113|活存|1月份薪資",
            "A01|6111111|薪資|1月份張三傳道",
            "A01|6111111|薪資|1月份李四傳道",
            "",
            "合計|6111111|薪資|不在明細區塊",
        ]);
        let second = book(&[
            DETAIL,
            "A01|6111111|薪資|2月份張三傳道",
            "A03|6115312|其他個人|2月份張三傳道",
            "|4112000|奉獻, 月定|",
        ]);
        let got = build(
            &[("a".into(), &first), ("b".into(), &second)],
            Some("張三\n李四".as_bytes()),
            None,
        )
        .unwrap();
        assert_eq!(
            got.csv,
            "\u{feff}部門編號,科目編號,科目名稱,筆數,摘要\n\
             ,4112000,\"奉獻, 月定\",1,\n\
             A01,6111111,薪資,3,{月}月份{姓名}傳道\n\
             A03,6115312,其他個人,1,{月}月份{姓名}傳道\n"
        );
        assert_eq!((got.groups, got.lines), (3, 5));
        assert_eq!(
            got.conflicts,
            [Conflict { summary: "{月}月份{姓名}傳道".into(), keys: vec!["A01/6111111".into(), "A03/6115312".into()] }]
        );
    }

    #[test]
    fn rejects_unusable_files() {
        for rows in [&["姓名|電話"][..], &["科目編號|摘要"][..], &[DETAIL, "|1113113|活存|轉帳"][..]] {
            assert!(build(&[("a".into(), &book(rows))], None, None).is_err(), "{rows:?}");
        }
    }
}
