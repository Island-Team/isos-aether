/** Package preparation and provenance. Approval covers the full plan and storage mode. */
export interface PackageCenterOrigin {
  source: string; key_id: string; revision: number;
  snapshot_sha256: string; expires_at: number;
}
export interface PackageReceipt {
  id: string; version: string;
  source_commit: string | null; asset_sha256: string | null; local_link: string | null;
  source_kind?: 'approved_catalog' | 'local_candidate' | 'local_link' | 'local_source' | null;
  source_checkout?: string | null; configurable?: boolean; center?: PackageCenterOrigin;
  package_uuid?: string; release_sha256?: string; payload_sha256?: string;
}
export interface NamedInstalledPackage extends PackageReceipt { schema_version: 1 | 2 }
export interface UuidPackageReceipt extends PackageReceipt {
  package_uuid: string; center: PackageCenterOrigin;
  asset_sha256: string; release_sha256: string; payload_sha256: string; configurable: boolean;
}
export interface PublishedUuidInstalledPackage extends UuidPackageReceipt {
  schema_version: 3;
  /** Declared dependency names redirected to canonical manifest names. */
  dependency_aliases?: Record<string, string>;
}
export interface HistoricalUuidInstalledPackage extends UuidPackageReceipt {
  schema_version: 4; historical_attestation_sha256: string;
}
export type UuidInstalledPackage = PublishedUuidInstalledPackage | HistoricalUuidInstalledPackage;
export type InstalledPackage = NamedInstalledPackage | UuidInstalledPackage;
export interface PackageInventory { installed: NamedInstalledPackage[]; uuid_installed?: UuidInstalledPackage[] }
export interface PlannedPackage {
  id: string; version: string; installed: boolean; source: string | null;
  /** Declared dependency names redirected to canonical manifest names. */
  dependency_aliases?: Record<string, string>;
}
export interface PackageInstallPlan {
  packages: PlannedPackage[]; download_bytes: number; center?: PackageCenterOrigin; uuid_store?: true;
  installed_bytes: number | null; peak_bytes: number | null; approval: string;
}
export interface PackageDownloadPreview {
  id: string; version: string; publisher: string; source_url: string | null;
  url: string; size_bytes: number; sha256: string; trust: string; approval: string;
  plan?: PackageInstallPlan; package_uuid?: string;
}
export interface PackageUninstallSelection {
  id: string; version: string; package_uuid?: string;
}
export interface PackageUninstallRequest extends PackageUninstallSelection { approval: string }
export interface PackageUninstallPreview extends PackageUninstallRequest { receipt_sha256: string }
export interface PackageUninstallResult { removed: true }
