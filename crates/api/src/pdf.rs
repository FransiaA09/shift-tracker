//! `GET /api/months/{YYYY-MM}/pdf` (T4.3): a Hebrew RTL monthly report built from **live** data
//! (owner scope 2026-12-17: no monthly close). Shifts, hours and gross per workplace, bonuses,
//! travel and the combined net estimate, every amount labelled an estimate (הערכה).
//!
//! Rendering: Typst as a library (ADR-0005, spike T2.8). The compiler sees exactly one template
//! (`assets/month_report.typ`), one data file (`data.json`) and four embedded OFL fonts; no disk,
//! no network, no clock, so the same data always gives the same bytes. User text reaches the
//! template only as JSON data, never as markup. Figures come from `crates/rules` through the
//! same path as `/api/estimate` (combined model); this module only formats them.

#![allow(clippy::missing_errors_doc)]

use std::collections::BTreeMap;
use std::sync::OnceLock;

use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use shift_rules::Date;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::auth::handlers::ApiError;
use crate::time::{format_date, local_midnight, parse_month, zone};
use crate::{AppState, estimate};

const TEMPLATE: &str = include_str!("../assets/month_report.typ");
const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/NotoSansHebrew-Regular.ttf"),
    include_bytes!("../assets/fonts/NotoSansHebrew-Bold.ttf"),
    include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../assets/fonts/NotoSans-Bold.ttf"),
];

/// `₪1,234.50`, `-₪120.00` from integer agorot (no floats).
#[must_use]
pub fn shekels(agorot: i64) -> String {
    let sign = if agorot < 0 { "-" } else { "" };
    let abs = agorot.unsigned_abs();
    let whole = (abs / 100).to_string();
    let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{sign}₪{grouped}.{:02}", abs % 100)
}

/// `8:30` from minutes.
#[must_use]
pub fn hours(minutes: i64) -> String {
    let sign = if minutes < 0 { "-" } else { "" };
    let m = minutes.unsigned_abs();
    format!("{sign}{}:{:02}", m / 60, m % 60)
}

fn vfile(p: &str) -> Option<FileId> {
    Some(FileId::new(RootedPath::new(
        VirtualRoot::Project,
        VirtualPath::new(p).ok()?,
    )))
}

struct Fonts {
    book: LazyHash<FontBook>,
    list: Vec<Font>,
    library: LazyHash<Library>,
}

fn fonts() -> &'static Fonts {
    static FONTS_CELL: OnceLock<Fonts> = OnceLock::new();
    FONTS_CELL.get_or_init(|| {
        let fonts: Vec<Font> = FONTS
            .iter()
            .flat_map(|b| Font::iter(Bytes::new(*b)))
            .collect();
        Fonts {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            list: fonts,
            library: LazyHash::new(Library::builder().build()),
        }
    })
}

/// Only two files exist for the compiler: the template and the data.
struct ReportWorld {
    shared: &'static Fonts,
    main: Source,
    data_id: FileId,
    data: Bytes,
}

impl World for ReportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.shared.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.shared.book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.data_id {
            Ok(self.data.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.shared.list.get(index).cloned()
    }
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None // deterministic: no clock inside the template
    }
}

/// Renders the report for `data` (the JSON the template reads). Synchronous and CPU-bound.
///
/// # Errors
/// A message when the template fails to compile or the PDF cannot be written.
pub fn render(data: &Value) -> Result<Vec<u8>, String> {
    let main_id = vfile("/month_report.typ").ok_or("template path")?;
    let world = ReportWorld {
        shared: fonts(),
        main: Source::new(main_id, TEMPLATE.to_owned()),
        data_id: vfile("/data.json").ok_or("data path")?,
        data: Bytes::new(data.to_string().into_bytes()),
    };
    let doc: PagedDocument = typst::compile(&world)
        .output
        .map_err(|e| format!("compile: {e:?}"))?;
    typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default()).map_err(|e| format!("pdf: {e:?}"))
}

fn local(secs: i64) -> Result<jiff::civil::DateTime, ApiError> {
    jiff::Timestamp::from_second(secs)
        .map(|t| t.to_zoned_datetime(zone()).datetime())
        .map_err(|_| ApiError::Internal)
}

fn dmy(d: Date) -> String {
    format!("{:02}/{:02}/{:04}", d.day(), d.month(), d.year())
}

/// Gathers the month's live data into the template's JSON.
#[allow(clippy::too_many_lines)] // one flat gather -> format pipeline
pub(crate) async fn month_data(state: &AppState, first: Date) -> Result<Value, ApiError> {
    let next = first
        .last_of_month()
        .tomorrow()
        .map_err(|_| ApiError::Internal)?;
    let lo = local_midnight(first).ok_or(ApiError::Internal)?;
    let hi = local_midnight(next).ok_or(ApiError::Internal)?;
    let names: BTreeMap<i64, String> = sqlx::query_as("SELECT id, name FROM workplace")
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .collect();
    let name = |id: Option<i64>| id.and_then(|i| names.get(&i).cloned()).unwrap_or_default();

    let rows: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT workplace_id, start_utc, end_utc, break_minutes FROM shift \
         WHERE deleted_at IS NULL AND end_utc IS NOT NULL AND start_utc >= ?1 AND start_utc < ?2 \
         ORDER BY start_utc, id",
    )
    .bind(lo)
    .bind(hi)
    .fetch_all(&state.pool)
    .await?;
    let mut shifts = Vec::with_capacity(rows.len());
    let mut total_minutes = 0_i64;
    for (wp, start, end, brk) in rows {
        let (s, e) = (local(start)?, local(end)?);
        let worked = (end - start) / 60 - brk;
        total_minutes = total_minutes
            .checked_add(worked)
            .ok_or(ApiError::Internal)?;
        let end_label = if e.date() == s.date() {
            format!("{:02}:{:02}", e.hour(), e.minute())
        } else {
            format!("{:02}:{:02} +1", e.hour(), e.minute())
        };
        shifts.push(json!({
            "date": dmy(s.date()),
            "weekday": s.date().weekday().to_sunday_zero_offset(),
            "workplace": name(Some(wp)),
            "start": format!("{:02}:{:02}", s.hour(), s.minute()),
            "end": end_label,
            "break": hours(brk),
            "hours": hours(worked),
        }));
    }

    let data = estimate::month_data(state, first).await?;
    let mut workplaces = Vec::with_capacity(data.inputs.len());
    for (i, w) in data.inputs.iter().enumerate() {
        let gross = [w.hours_gross.0, w.bonuses.0, w.travel_amount.0]
            .into_iter()
            .try_fold(0_i64, i64::checked_add)
            .ok_or(ApiError::Internal)?;
        workplaces.push(json!({
            "name": name(Some(w.workplace_id)),
            "hours": hours(*data.worked_minutes.get(i).ok_or(ApiError::Internal)?),
            "wages": shekels(w.hours_gross.0),
            "bonuses": shekels(w.bonuses.0),
            "travel": shekels(w.travel_amount.0),
            "gross": shekels(gross),
        }));
    }

    let mut unverified = data.unverified.clone();
    let est = match estimate::credit_points(state, first.year()).await? {
        None => Value::Null,
        Some(h) => {
            let e = estimate::combined(&data, estimate::points(h)?)?;
            estimate::merge(&mut unverified, &e.unverified_params);
            json!({
                "gross": shekels(e.gross.0),
                "income_tax": shekels(e.income_tax.0),
                "national_insurance": shekels(e.national_insurance.0),
                "health_tax": shekels(e.health_tax.0),
                "total_deductions": shekels(e.total_deductions.0),
                "net": shekels(e.net.0),
                "credit_points": format!("{}.{:02}", h / 100, h % 100),
            })
        }
    };

    let marks: Vec<(String, Option<i64>, String, Option<String>)> = sqlx::query_as(
        "SELECT date, workplace_id, kind, note FROM day_mark WHERE deleted_at IS NULL \
         AND date BETWEEN ?1 AND ?2 ORDER BY date, ifnull(workplace_id, 0), id",
    )
    .bind(format_date(first))
    .bind(format_date(first.last_of_month()))
    .fetch_all(&state.pool)
    .await?;
    let day_marks: Vec<Value> = marks
        .into_iter()
        .map(|(date, wp, kind, note)| {
            let shown = crate::time::parse_date(&date).map_or(date, dmy);
            json!({ "date": shown, "workplace": name(wp), "kind": kind,
                    "note": note.unwrap_or_default() })
        })
        .collect();

    Ok(json!({
        "year": first.year(),
        "month": first.month(),
        "month_label": format!("{:02}/{:04}", first.month(), first.year()),
        "params_version": estimate::params_version()?,
        "unverified": !unverified.is_empty(),
        "shifts": shifts,
        "total_hours": hours(total_minutes),
        "workplaces": workplaces,
        "estimate": est,
        "day_marks": day_marks,
    }))
}

/// `GET /api/months/{month}/pdf` → `application/pdf` (attachment `shifts-YYYY-MM.pdf`).
/// 422 `invalid_month`; 500 `pdf_failed` if rendering fails.
pub async fn month(
    State(state): State<AppState>,
    Path(raw): Path<String>,
) -> Result<Response, ApiError> {
    let first = parse_month(&raw)
        .filter(|d| (2000..=2100).contains(&d.year()))
        .ok_or(ApiError::InvalidInput("invalid_month"))?;
    let data = month_data(&state, first).await?;
    let pdf = tokio::task::spawn_blocking(move || render(&data))
        .await
        .map_err(|_| ApiError::Internal)?
        .map_err(|err| {
            tracing::error!(error = %err, "pdf render failed");
            ApiError::Internal
        })?;
    let file = format!(
        "attachment; filename=\"shifts-{:04}-{:02}.pdf\"",
        first.year(),
        first.month()
    );
    Ok((
        [
            (CONTENT_TYPE, "application/pdf".to_owned()),
            (CONTENT_DISPOSITION, file),
            (CACHE_CONTROL, "no-store".to_owned()),
        ],
        pdf,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::{hours, shekels};

    #[test]
    fn formats_money_and_hours() {
        assert_eq!(shekels(0), "₪0.00");
        assert_eq!(shekels(123_450), "₪1,234.50");
        assert_eq!(shekels(-12_000), "-₪120.00");
        assert_eq!(shekels(100_000_000), "₪1,000,000.00");
        assert_eq!(hours(510), "8:30");
        assert_eq!(hours(5), "0:05");
    }
}
