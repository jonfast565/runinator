use std::path::Path;

use runinator_models::errors::SendableError;

use super::{TableData, TableExportContext};

pub trait TableExporter: Send + Sync {
    fn export(
        &self,
        path: &Path,
        table: &TableData,
        context: &TableExportContext<'_>,
    ) -> Result<(), SendableError>;
}
