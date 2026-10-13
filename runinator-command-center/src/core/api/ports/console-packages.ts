import type * as Api from "../commandCenterApi";
export { defaultApi } from "./default";

export type ConsolePackagesApi = Pick<
  typeof Api,
  | "deletePackageAlias"
  | "deletePackage"
  | "fetchPackageCatalog"
  | "fetchPackage"
  | "fetchPackages"
  | "invokePackage"
  | "restorePackage"
  | "setPackageAlias"
>;
