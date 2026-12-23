//! Excel 讀寫：讀用 calamine（xlsx / xlsm / xlsb / xls / ods），寫用 rust_xlsxwriter（只寫 xlsx）。
//!
//! 寫入是**產生一個新檔**，不是修改原檔：只帶儲存格的值與位置。
//! 樣式、欄寬、合併儲存格、圖片都不會保留；公式只留下原檔存的計算結果。

// 還沒有端點或子命令使用這個模組；接上後移除這行。
#![cfg_attr(not(test), allow(dead_code))]

use std::io::Cursor;

use anyhow::{Context, Result};
use calamine::{Data, Reader, SheetType, open_workbook_auto_from_rs};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Bool(bool),
    /// 已換算成年月日（來源是 1900 或 1904 日期系統都一樣）。只有時間的值，日期是 1899-12-31。
    DateTime { year: u16, month: u8, day: u8, hour: u8, min: u8, sec: u8, milli: u16 },
    /// 時間長度，單位是「天」。
    Duration(f64),
    /// 儲存格錯誤（#DIV/0! 等）；寫出時是一般文字。
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub name: String,
    /// `rows[0][0]` 在工作表上的位置 (列, 欄)，0 起算。資料不一定從 A1 開始。
    pub start: (u32, u16),
    pub rows: Vec<Vec<Cell>>,
}

/// 讀整本活頁簿（只取一般工作表，略過圖表頁等）。格式由內容判斷，不看副檔名。
pub fn read(bytes: &[u8]) -> Result<Vec<Sheet>> {
    let mut book = open_workbook_auto_from_rs(Cursor::new(bytes)).context("無法辨識的試算表檔案")?;
    let names: Vec<String> = book
        .sheets_metadata()
        .iter()
        .filter(|s| s.typ == SheetType::WorkSheet)
        .map(|s| s.name.clone())
        .collect();

    names
        .into_iter()
        .map(|name| {
            let range = book.worksheet_range(&name).with_context(|| format!("讀取工作表「{name}」失敗"))?;
            let (row, col) = range.start().unwrap_or((0, 0));
            let rows = range.rows().map(|r| r.iter().map(cell_from).collect()).collect();
            Ok(Sheet { start: (row, u16::try_from(col)?), name, rows })
        })
        .collect()
}

fn cell_from(data: &Data) -> Cell {
    match data {
        Data::Empty => Cell::Empty,
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => Cell::Text(s.clone()),
        Data::Int(n) => Cell::Number(*n as f64),
        Data::Float(n) => Cell::Number(*n),
        Data::Bool(b) => Cell::Bool(*b),
        Data::DateTime(d) if d.is_duration() => Cell::Duration(d.as_f64()),
        Data::DateTime(d) => {
            let (year, month, day, hour, min, sec, milli) = d.to_ymd_hms_milli();
            Cell::DateTime { year, month, day, hour, min, sec, milli }
        }
        Data::Error(e) => Cell::Error(e.to_string()),
    }
}

/// 產生 xlsx 檔案內容。文字一律照文字寫入（`=` 開頭也不會變公式，前導 0 保留）。
pub fn write(sheets: &[Sheet]) -> Result<Vec<u8>> {
    let date = Format::new().set_num_format("yyyy-mm-dd");
    let time = Format::new().set_num_format("hh:mm:ss");
    let date_time = Format::new().set_num_format("yyyy-mm-dd hh:mm:ss");
    let duration = Format::new().set_num_format("[h]:mm:ss");

    let mut book = Workbook::new();
    for sheet in sheets {
        let out = book.add_worksheet();
        out.set_name(&sheet.name)?;
        for (r, row) in (sheet.start.0..).zip(&sheet.rows) {
            for (c, cell) in (sheet.start.1..).zip(row) {
                match cell {
                    Cell::Empty => {}
                    Cell::Text(s) | Cell::Error(s) => {
                        out.write_string(r, c, s)?;
                    }
                    Cell::Number(n) => {
                        out.write_number(r, c, *n)?;
                    }
                    Cell::Bool(b) => {
                        out.write_boolean(r, c, *b)?;
                    }
                    &Cell::DateTime { year, month, day, hour, min, sec, milli } => {
                        let value = ExcelDateTime::from_ymd(year, month, day)?
                            .and_hms_milli(hour.into(), min, sec, milli)?;
                        let format = if (year, month, day) == (1899, 12, 31) {
                            &time
                        } else if (hour, min, sec, milli) == (0, 0, 0, 0) {
                            &date
                        } else {
                            &date_time
                        };
                        out.write_datetime_with_format(r, c, &value, format)?;
                    }
                    Cell::Duration(days) => {
                        out.write_number_with_format(r, c, *days, &duration)?;
                    }
                }
            }
        }
    }
    Ok(book.save_to_buffer()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datetime(year: u16, month: u8, day: u8, hour: u8, min: u8) -> Cell {
        Cell::DateTime { year, month, day, hour, min, sec: 0, milli: 0 }
    }

    #[test]
    fn round_trip_keeps_values_types_and_positions() {
        let sheets = vec![
            Sheet {
                name: "傳票".into(),
                start: (2, 1),
                rows: vec![
                    vec![Cell::Text("00123".into()), Cell::Number(-1234.5), Cell::Bool(true)],
                    vec![Cell::Text("=1+1".into()), Cell::Empty, datetime(2026, 12, 23, 0, 0)],
                    vec![datetime(2026, 1, 2, 13, 45), datetime(1899, 12, 31, 8, 30), Cell::Duration(1.5)],
                ],
            },
            Sheet { name: "空白".into(), start: (0, 0), rows: vec![] },
        ];

        assert_eq!(read(&write(&sheets).unwrap()).unwrap(), sheets);
    }

    #[test]
    fn rejects_non_spreadsheet() {
        assert!(read(b"not a spreadsheet").is_err());
    }

    #[test]
    fn rejects_invalid_sheet_name() {
        let sheet = Sheet { name: "a/b".into(), start: (0, 0), rows: vec![] };
        assert!(write(&[sheet]).is_err());
    }
}
