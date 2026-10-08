use runinator_platform::errors::to_sendable;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use runinator_data_export::data_export::{
    TableExportContext, TableExporter, csv::CsvTableExporter, excel::ExcelTableExporter,
};
use runinator_models::runs::EffectArtifact;
use runinator_platform::errors::SendableError;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::helpers::{file_size, next_available_stem};
use crate::rowset::RowSet;
use runinator_platform::strings::sanitize_file_stem;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Excel,
    Csv,
}

impl ExportFormat {
    pub fn file_extension(&self) -> &'static str {
        match self {
            ExportFormat::Excel => "xlsx",
            ExportFormat::Csv => "csv",
        }
    }

    pub fn requires_sheet_name(&self) -> bool {
        matches!(self, ExportFormat::Excel)
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            ExportFormat::Excel => {
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            }
            ExportFormat::Csv => "text/csv",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ExportFormat::Excel => "excel",
            ExportFormat::Csv => "csv",
        }
    }

    fn exporter(&self) -> Box<dyn TableExporter> {
        match self {
            ExportFormat::Excel => Box::new(ExcelTableExporter::new()),
            ExportFormat::Csv => Box::new(CsvTableExporter::new()),
        }
    }
}

/// write a row set to disk using the shared table exporters. `counts` carries dedupe state so
/// a script exporting several same-named steps does not overwrite its own files.
pub fn export_rows(
    rows: &RowSet,
    spec: &ExportSpec,
    fallback_name: &str,
    index: usize,
    counts: &mut HashMap<String, usize>,
) -> Result<ExportedFile, SendableError> {
    let folder = PathBuf::from(&spec.folder);
    fs::create_dir_all(&folder).map_err(to_sendable)?;

    let display_name = spec
        .name
        .clone()
        .unwrap_or_else(|| fallback_name.to_string());

    let stem = sanitize_file_stem(&display_name);
    let stem = if stem.is_empty() {
        format!("statement_{:02}", index + 1)
    } else {
        stem
    };
    let prefix = spec.file_prefix.as_deref().unwrap_or("");
    let unique_stem = next_available_stem(format!("{prefix}{stem}"), counts);
    let path = folder.join(format!("{unique_stem}.{}", spec.format.file_extension()));

    let table = rows.to_table_data();
    let sheet_name = spec
        .format
        .requires_sheet_name()
        .then_some(display_name.as_str());
    let context = TableExportContext { sheet_name };

    spec.format.exporter().export(&path, &table, &context)?;
    let size_bytes = file_size(&path)?;

    Ok(ExportedFile {
        name: display_name,
        rows: rows.row_count(),
        path,
        mime_type: spec.format.mime_type().to_string(),
        size_bytes,
        format: spec.format,
    })
}

mod export_spec;
pub use export_spec::ExportSpec;

mod exported_file;
pub use exported_file::ExportedFile;
