import type * as Api from "../commandCenterApi";
export { defaultApi } from "./default";

export type PackagesApi = Pick<
  typeof Api,
  | "deletePackageAlias"
  | "deletePackage"
  | "fetchPackageCatalog"
  | "fetchPackagePreparations"
  | "fetchPackage"
  | "fetchPackages"
  | "publishPackageVersion"
  | "restorePackage"
  | "setPackageAlias"
  | "uploadPackageArtifact"
>;
