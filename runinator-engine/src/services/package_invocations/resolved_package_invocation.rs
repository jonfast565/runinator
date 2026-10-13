#[allow(unused_imports)]
use super::*;

pub struct ResolvedPackageInvocation {
    pub version: PackageVersion,
    pub export: PackageExport,
    pub workflow_id: Uuid,
}
