use super::*;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub(super) enum DumpFormat {
    #[default]
    Excel,
    Csv,
}

impl DumpFormat {
    pub(super) fn file_extension(&self) -> &'static str {
        match self {
            DumpFormat::Excel => "xlsx",
            DumpFormat::Csv => "csv",
        }
    }

    pub(super) fn requires_sheet_name(&self) -> bool {
        matches!(self, DumpFormat::Excel)
    }

    pub(super) fn mime_type(&self) -> &'static str {
        match self {
            DumpFormat::Excel => {
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            }
            DumpFormat::Csv => "text/csv",
        }
    }

    pub(super) fn as_str(&self) -> &'static str {
        match self {
            DumpFormat::Excel => "excel",
            DumpFormat::Csv => "csv",
        }
    }
}
