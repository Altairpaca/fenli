//! Bill file importers for Heliya.
//!
//! Supports Alipay (App/Web CSV), WeChat Pay (CSV/XLSX), and generic CSV/XLSX with
//! recognizable headers. All parsing is local and deterministic; no network access.

use std::collections::HashMap;
use std::io::Cursor;

use calamine::{open_workbook_auto_from_rs, Reader};
use chrono::NaiveDate;
use encoding_rs::GB18030;
use heliya_core::parse_decimal_to_minor;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("无法读取文件: {0}")]
    Io(String),
    #[error("无法识别账单格式：未找到包含「交易时间/金额/收（支）」的表头")]
    HeaderNotFound,
    #[error("账单解析失败: {0}")]
    Parse(String),
    #[error("表格解析失败: {0}")]
    Workbook(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportedKind {
    Expense,
    Income,
    Refund,
}

impl ImportedKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Expense => "expense",
            Self::Income => "income",
            Self::Refund => "refund",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedTransaction {
    pub occurred_on: NaiveDate,
    pub kind: ImportedKind,
    /// Always a positive amount in minor units. Direction is carried by kind.
    pub amount_minor: i64,
    pub currency: String,
    pub payee: Option<String>,
    pub item: Option<String>,
    pub payment_method: Option<String>,
    pub status: Option<String>,
    pub external_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedBill {
    pub source: String,
    pub transactions: Vec<ImportedTransaction>,
    pub skipped_neutral: usize,
    pub skipped_failed: usize,
    pub warnings: Vec<String>,
}

fn extract_rows(filename: Option<&str>, bytes: &[u8]) -> Result<Vec<Vec<String>>, ImportError> {
    let lower = filename.unwrap_or("").to_ascii_lowercase();
    let looks_xlsx =
        lower.ends_with(".xlsx") || lower.ends_with(".xls") || bytes.starts_with(b"PK\x03\x04");
    if looks_xlsx {
        let cursor = Cursor::new(bytes.to_vec());
        let mut workbook =
            open_workbook_auto_from_rs(cursor).map_err(|e| ImportError::Workbook(e.to_string()))?;
        let sheets = workbook.sheet_names().to_vec();
        let first = sheets
            .first()
            .ok_or_else(|| ImportError::Workbook("工作簿中没有工作表".into()))?;
        let range = workbook
            .worksheet_range(first)
            .map_err(|e| ImportError::Workbook(e.to_string()))?;
        let mut rows = Vec::new();
        for row in range.rows() {
            let cells: Vec<String> = row
                .iter()
                .map(|cell| match cell {
                    calamine::Data::Empty => String::new(),
                    calamine::Data::String(s) => s.trim().to_string(),
                    other => other.to_string().trim().to_string(),
                })
                .collect();
            if cells.iter().any(|c| !c.is_empty()) {
                rows.push(cells);
            }
        }
        return Ok(rows);
    }

    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let (decoded, _, had_errors) = GB18030.decode(bytes);
            if had_errors {
                // Fall back to lossy UTF-8; the header check below will produce a helpful error.
                String::from_utf8_lossy(bytes).to_string()
            } else {
                decoded.to_string()
            }
        }
    };
    let text = text.trim_start_matches('\u{feff}');
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| ImportError::Parse(e.to_string()))?;
        let cells: Vec<String> = record.iter().map(|s| s.trim().to_string()).collect();
        if cells.iter().any(|c| !c.is_empty()) {
            rows.push(cells);
        }
    }
    Ok(rows)
}

fn norm_header(value: &str) -> String {
    value
        .trim()
        .trim_start_matches('\u{feff}')
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{3000}' && *c != ':' && *c != '：')
        .collect::<String>()
        .replace('（', "(")
        .replace('）', ")")
}

fn find_header(rows: &[Vec<String>]) -> Option<usize> {
    for (idx, row) in rows.iter().enumerate() {
        let norm: Vec<String> = row.iter().map(|c| norm_header(c)).collect();
        let has_time = norm.iter().any(|h| {
            h.contains("交易时间") || h.contains("交易创建时间") || h == "日期" || h == "时间"
        });
        let has_amount = norm.iter().any(|h| h.contains("金额"));
        let has_direction = norm.iter().any(|h| {
            h == "收/支" || h == "收支" || h == "收/付款" || h.contains("收支类型") || h == "类型"
        });
        if has_time && has_amount && has_direction {
            return Some(idx);
        }
    }
    None
}

fn find_col(headers: &[String], candidates: &[&str]) -> Option<usize> {
    for cand in candidates {
        let cand_n = norm_header(cand);
        if let Some(idx) = headers.iter().position(|h| h == &cand_n) {
            return Some(idx);
        }
    }
    for cand in candidates {
        let cand_n = norm_header(cand);
        if let Some(idx) = headers.iter().position(|h| h.contains(&cand_n)) {
            return Some(idx);
        }
    }
    None
}

fn cell<'a>(row: &'a [String], headers: &[String], candidates: &[&str]) -> Option<&'a str> {
    find_col(headers, candidates)
        .and_then(|idx| row.get(idx))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
}

fn clean_amount(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect()
}

fn parse_date(raw: &str) -> Option<NaiveDate> {
    let s = raw.trim().replace('/', "-");
    if s.len() < 10 {
        return None;
    }
    let date = &s[..10];
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}

/// Parse a bill file, auto-detecting Alipay, WeChat Pay or generic format.
pub fn parse_auto(
    filename: Option<&str>,
    bytes: &[u8],
    currency: &str,
) -> Result<ParsedBill, ImportError> {
    let rows = extract_rows(filename, bytes)?;
    let header_idx = find_header(&rows).ok_or(ImportError::HeaderNotFound)?;
    let headers: Vec<String> = rows[header_idx].iter().map(|c| norm_header(c)).collect();
    let all_header_text = headers.join(",");
    let preamble = rows[..header_idx]
        .iter()
        .flat_map(|r| r.iter())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let is_wechat = all_header_text.contains("交易单号")
        || all_header_text.contains("微信支付")
        || preamble.contains("微信支付账单");
    let is_alipay = all_header_text.contains("交易订单号")
        || all_header_text.contains("交易号")
        || all_header_text.contains("支付宝")
        || preamble.contains("支付宝");

    let source = if is_wechat {
        "wechat"
    } else if is_alipay {
        "alipay"
    } else {
        "generic"
    };
    let mut transactions = Vec::new();
    let mut skipped_neutral = 0usize;
    let mut skipped_failed = 0usize;
    let mut warnings = Vec::new();

    for (row_index, row) in rows.iter().enumerate().skip(header_idx + 1) {
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let time_raw = cell(
            row,
            &headers,
            &["交易时间", "交易创建时间", "付款时间", "日期", "时间"],
        );
        let Some(time_raw) = time_raw else {
            warnings.push(format!("第 {} 行缺少交易时间，已跳过", row_index + 1));
            continue;
        };
        let Some(occurred_on) = parse_date(time_raw) else {
            warnings.push(format!(
                "第 {} 行时间无法解析「{}」，已跳过",
                row_index + 1,
                time_raw
            ));
            continue;
        };
        let Some(amount_raw) = cell(row, &headers, &["金额(元)", "金额（元）", "金额"])
        else {
            skipped_neutral += 1;
            continue;
        };
        let cleaned = clean_amount(amount_raw);
        if cleaned.is_empty() {
            skipped_neutral += 1;
            continue;
        }
        let amount_minor = match parse_decimal_to_minor(&cleaned, currency) {
            Ok(v) if v != 0 => v.abs(),
            _ => {
                warnings.push(format!(
                    "第 {} 行金额无法解析「{}」，已跳过",
                    row_index + 1,
                    amount_raw
                ));
                continue;
            }
        };

        let direction_raw =
            cell(row, &headers, &["收/支", "收支", "收支类型", "收/付款"]).unwrap_or("");
        let direction = direction_raw.replace(' ', "");
        let txn_type = cell(row, &headers, &["交易类型", "类型", "交易分类"]).unwrap_or("");
        let status =
            cell(row, &headers, &["当前状态", "交易状态", "状态", "资金状态"]).unwrap_or("");

        let failed = [
            "交易关闭",
            "已关闭",
            "支付失败",
            "已撤销",
            "已取消",
            "等待付款",
            "等待支付",
            "未付款",
            "失败",
        ]
        .iter()
        .any(|k| status.contains(k));
        if failed {
            skipped_failed += 1;
            continue;
        }

        let is_refund = txn_type.contains("退款")
            || status.contains("退款")
            || cell(row, &headers, &["交易分类"]).is_some_and(|v| v.contains("退款"));
        let kind = if is_refund {
            ImportedKind::Refund
        } else if direction.contains("支出") || direction == "支" {
            ImportedKind::Expense
        } else if direction.contains("收入") || direction == "收" {
            ImportedKind::Income
        } else if direction.contains("不计收支")
            || direction.is_empty()
            || direction == "/"
            || direction == "中性"
        {
            skipped_neutral += 1;
            continue;
        } else if source == "generic" {
            if txn_type.contains("支出") || txn_type.contains("expense") {
                ImportedKind::Expense
            } else if txn_type.contains("收入") || txn_type.contains("income") {
                ImportedKind::Income
            } else {
                skipped_neutral += 1;
                continue;
            }
        } else {
            skipped_neutral += 1;
            continue;
        };

        let payee = cell(
            row,
            &headers,
            &["交易对方", "对方", "商户", "收/付款方", "payee"],
        )
        .map(str::to_string);
        let item = cell(
            row,
            &headers,
            &[
                "商品说明",
                "商品名称",
                "商品",
                "摘要",
                "item",
                "description",
            ],
        )
        .map(str::to_string);
        let payment_method = cell(
            row,
            &headers,
            &["收/付款方式", "支付方式", "付款方式", "payment_method"],
        )
        .map(str::to_string);
        let external_id = cell(
            row,
            &headers,
            &[
                "交易订单号",
                "交易单号",
                "交易号",
                "商户单号",
                "订单号",
                "交易流水号",
                "external_id",
                "id",
            ],
        )
        .map(str::to_string);
        let note_raw = cell(row, &headers, &["备注", "note", "memo"]);
        let mut note_parts: Vec<String> = Vec::new();
        if let Some(n) = note_raw {
            note_parts.push(n.to_string());
        }
        if let Some(t) = cell(row, &headers, &["交易分类", "交易类型"]) {
            if !t.is_empty() {
                note_parts.push(t.to_string());
            }
        }
        let note = if note_parts.is_empty() {
            None
        } else {
            Some(note_parts.join(" · "))
        };

        transactions.push(ImportedTransaction {
            occurred_on,
            kind,
            amount_minor,
            currency: currency.to_string(),
            payee,
            item,
            payment_method,
            status: if status.is_empty() {
                None
            } else {
                Some(status.to_string())
            },
            external_id,
            note,
        });
    }

    Ok(ParsedBill {
        source: source.to_string(),
        transactions,
        skipped_neutral,
        skipped_failed,
        warnings,
    })
}

/// Simple helper for tests / CLI: summarize counts by kind.
pub fn count_by_kind(bill: &ParsedBill) -> HashMap<&'static str, usize> {
    let mut map = HashMap::new();
    for t in &bill.transactions {
        *map.entry(t.kind.as_str()).or_insert(0) += 1;
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_alipay_csv_with_preamble() {
        let csv = "支付宝交易流水明细,,,,,,,,,,,\n导出时间：2026-12-16,,,,,,,,,,,\n交易时间,交易分类,交易对方,对方账号,商品说明,收/支,金额,收/付款方式,交易状态,交易订单号,商家订单号,备注\n2026-12-01 08:30:00,餐饮美食,早餐店,a***@x.com,豆浆油条,支出,12.50,余额宝,交易成功,20261201001,M001,早餐\n2026-12-02 09:00:00,转账红包,张三,z***@x.com,红包,收入,88.00,余额,交易成功,20261202001,M002,\n2026-12-03 10:00:00,转账,自己,,余额宝转入,不计收支,100.00,余额宝,交易成功,20261203001,M003,\n2026-12-04 11:00:00,购物,某店,,衣服,支出,99.00,花呗,交易关闭,20261204001,M004,\n2026-12-05 12:00:00,退款,某店,,衣服退款,收入,50.00,余额,退款成功,20261205001,M005,部分退款\n";
        let bill = parse_auto(Some("alipay_2026_12.csv"), csv.as_bytes(), "CNY").unwrap();
        assert_eq!(bill.source, "alipay");
        assert_eq!(bill.transactions.len(), 3);
        assert_eq!(bill.skipped_neutral, 1);
        assert_eq!(bill.skipped_failed, 1);
        assert_eq!(bill.transactions[0].kind, ImportedKind::Expense);
        assert_eq!(bill.transactions[0].amount_minor, 1250);
        assert_eq!(
            bill.transactions[0].occurred_on,
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
        );
        assert_eq!(bill.transactions[0].payee.as_deref(), Some("早餐店"));
        assert_eq!(
            bill.transactions[0].external_id.as_deref(),
            Some("20261201001")
        );
        assert_eq!(
            bill.transactions[0].payment_method.as_deref(),
            Some("余额宝")
        );
        assert_eq!(bill.transactions[1].kind, ImportedKind::Income);
        assert_eq!(bill.transactions[1].amount_minor, 8800);
        assert_eq!(bill.transactions[2].kind, ImportedKind::Refund);
        assert_eq!(bill.transactions[2].amount_minor, 5000);
    }

    #[test]
    fn parses_wechat_csv() {
        let csv = "微信支付账单明细,,,,,,,,,,\n微信昵称：[测试],,,,,,,,,,\n交易时间,交易类型,交易对方,商品,收/支,金额(元),支付方式,当前状态,交易单号,商户单号,备注\n2026-12-02 12:00:00,商户消费,美团,午餐,支出,¥25.00,零钱,支付成功,4200001,M0001,\n2026-12-03 13:00:00,微信红包,李四,/,收入,¥66.60,零钱,已存入零钱,4200002,,红包\n2026-12-04 14:00:00,零钱提现,/,/,/,¥100.00,零钱,提现成功,4200003,,/\n";
        let bill = parse_auto(Some("wechat_2026_12.csv"), csv.as_bytes(), "CNY").unwrap();
        assert_eq!(bill.source, "wechat");
        assert_eq!(bill.transactions.len(), 2);
        assert_eq!(bill.skipped_neutral, 1);
        assert_eq!(bill.transactions[0].kind, ImportedKind::Expense);
        assert_eq!(bill.transactions[0].amount_minor, 2500);
        assert_eq!(bill.transactions[0].payment_method.as_deref(), Some("零钱"));
        assert_eq!(bill.transactions[1].kind, ImportedKind::Income);
        assert_eq!(bill.transactions[1].amount_minor, 6660);
    }

    #[test]
    fn falls_back_to_generic_csv() {
        let csv = "日期,金额,收/支,交易对方,备注\n2026-12-06,18.80,支出,咖啡店,拿铁\n2026-12-07,2000,收入,公司,报销\n";
        let bill = parse_auto(Some("custom.csv"), csv.as_bytes(), "CNY").unwrap();
        assert_eq!(bill.source, "generic");
        assert_eq!(bill.transactions.len(), 2);
        assert_eq!(bill.transactions[0].amount_minor, 1880);
        assert_eq!(bill.transactions[1].amount_minor, 200000);
    }

    #[test]
    fn rejects_unknown_files() {
        let err = parse_auto(Some("x.csv"), b"foo,bar\n1,2\n", "CNY").unwrap_err();
        assert!(matches!(err, ImportError::HeaderNotFound));
    }
}
