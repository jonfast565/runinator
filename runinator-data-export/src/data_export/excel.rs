use std::path::Path;

use runinator_platform::errors::SendableError;
use rust_xlsxwriter::{Workbook, Worksheet, XlsxError};

use super::{TableData, TableExportContext, TableExporter};

#[derive(Default)]
pub struct ExcelTableExporter;

impl ExcelTableExporter {
    pub fn new() -> Self {
        Self
    }
}

impl TableExporter for ExcelTableExporter {
    fn export(
        &self,
        path: &Path,
        table: &TableData,
        context: &TableExportContext<'_>,
    ) -> Result<(), SendableError> {
        let mut workbook = Workbook::new();
        let worksheet = workbook.add_worksheet();

        let sheet_name = context.sheet_name.unwrap_or("Sheet1");
        let sanitized_sheet = sanitize_sheet_name(sheet_name);
        worksheet.set_name(&sanitized_sheet)?;

        write_row(worksheet, 0, &table.headers)?;

        for (row_idx, row) in table.rows.iter().enumerate() {
            write_row(worksheet, (row_idx + 1) as u32, row)?;
        }

        workbook.save(path)?;
        Ok(())
    }
}

fn write_row(worksheet: &mut Worksheet, row_idx: u32, values: &[String]) -> Result<(), XlsxError> {
    for (col_idx, value) in values.iter().enumerate() {
        worksheet.write_string(row_idx, col_idx as u16, value)?;
    }
    Ok(())
}

fn sanitize_sheet_name(name: &str) -> String {
    let mut sanitized = name
        .chars()
        .map(|ch| match ch {
            ':' | '\\' | '/' | '?' | '*' | '[' | ']' => '_',
            _ if ch.is_control() => '_',
            _ => ch,
        })
        .collect::<String>();

    sanitized = sanitized.trim().trim_matches('\'').to_string();

    if sanitized.is_empty() {
        return "Sheet1".to_string();
    }

    if sanitized.len() > 31 {
        sanitized.truncate(31);
    }

    sanitized
}

#[cfg(test)]
#[path = "excel_tests.rs"]
mod excel_tests;
