import type * as Api from "../commandCenterApi";
export { defaultApi } from "./default";

export type PackagesApi = Pick<
  typeof Api,
  | "deletePackageAlias"
  | "deletePackage"
  | "downloadPackageArtifact"
  | "fetchPackageCatalog"
  | "fetchPackagePreparations"
  | "fetchPackage"
  | "fetchPackages"
  | "regeneratePackageSchema"
  | "publishPackageVersion"
  | "restorePackage"
  | "setPackageAlias"
  | "uploadPackageArtifact"
>;
