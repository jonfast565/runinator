use std::path::Path;

use csv::WriterBuilder;
use runinator_platform::errors::SendableError;

use super::{TableData, TableExportContext, TableExporter};

#[derive(Default)]
pub struct CsvTableExporter;

impl CsvTableExporter {
    pub fn new() -> Self {
        Self
    }
}

impl TableExporter for CsvTableExporter {
    fn export(
        &self,
        path: &Path,
        table: &TableData,
        _context: &TableExportContext<'_>,
    ) -> Result<(), SendableError> {
        let mut writer = WriterBuilder::new().has_headers(true).from_path(path)?;

        writer.write_record(&table.headers)?;

        for row in &table.rows {
            writer.write_record(row)?;
        }

        writer.flush()?;
        Ok(())
    }
}
