/** Package preparation and provenance; install approval covers the full plan. */
export interface PackageCenterOrigin {
  source: string; key_id: string; revision: number;
  snapshot_sha256: string; expires_at: number;
}
export interface InstalledPackage {
  schema_version: 1 | 2; id: string; version: string;
  source_commit: string | null; asset_sha256: string | null; local_link: string | null;
  source_kind?: 'approved_catalog' | 'local_candidate' | 'local_link' | 'local_source' | null;
  source_checkout?: string | null; configurable?: boolean; center?: PackageCenterOrigin;
}
export interface PlannedPackage {
  id: string; version: string; installed: boolean; source: string | null;
}
export interface PackageInstallPlan {
  packages: PlannedPackage[]; download_bytes: number; center?: PackageCenterOrigin;
  installed_bytes: number | null; peak_bytes: number | null; approval: string;
}
export interface PackageDownloadPreview {
  id: string; version: string; publisher: string; source_url: string | null;
  url: string; size_bytes: number; sha256: string; trust: string; approval: string;
  plan?: PackageInstallPlan;
}
