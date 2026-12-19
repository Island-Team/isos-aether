import { request } from './api-client';
import type { GraphPackageSlot } from './node-graph';
import type {
  InstalledPackage,
  PackageDownloadPreview,
  PackageInventory,
  PackageUninstallPreview,
  PackageUninstallResult,
  UuidInstalledPackage,
} from '../../../../contract/isos/client/packages.v0.1.5';
export type {
  InstalledPackage,
  PackageDownloadPreview,
} from '../../../../contract/isos/client/packages.v0.1.5';
import type {
  PackageConfigDocument,
  PackageConfigValidation,
  LinkPreview,
} from '../../../../contract/isos/client/isos.v0.1.10';
export type {
  PackageConfigDocument,
  PackageConfigValidation,
  LinkPreview,
  PackageConfigField,
  PackageConfigSection,
  PackageConfigDescriptor,
} from '../../../../contract/isos/client/isos.v0.1.10';

export function isUuidInstalledPackage(entry: InstalledPackage): entry is UuidInstalledPackage {
  return entry.schema_version === 3 || entry.schema_version === 4;
}

/** Match immutable slot bytes before asking IsOS to verify a saved selection. */
export function installedPackageSelectionCandidate(
  entry: InstalledPackage,
  slot: GraphPackageSlot,
): boolean {
  if (entry.id !== slot.id || entry.version !== slot.version) return false;
  const { binding } = slot;
  if (!binding) return !isUuidInstalledPackage(entry);
  return (
    isUuidInstalledPackage(entry) &&
    entry.package_uuid === binding.uuid &&
    entry.asset_sha256 === binding.asset_sha256 &&
    entry.release_sha256 === binding.release_sha256 &&
    entry.payload_sha256 === binding.payload_sha256
  );
}

export function installedPackageMatches(entry: InstalledPackage, slot: GraphPackageSlot): boolean {
  return (
    installedPackageSelectionCandidate(entry, slot) &&
    (!slot.binding ||
      (isUuidInstalledPackage(entry) &&
        entry.center.source === slot.binding.center.source &&
        entry.center.key_id === slot.binding.center.key_id))
  );
}

export function installedPackageKey(entry: InstalledPackage): string {
  return `${isUuidInstalledPackage(entry) ? entry.package_uuid : entry.id}@${entry.version}`;
}

export function formatPackagePin({ id, version }: CatalogPin): string {
  return `${id}@${version}`;
}

export function installedPackageLabel(entry: InstalledPackage): string {
  const pin = formatPackagePin(entry);
  return isUuidInstalledPackage(entry)
    ? `${pin} · ${entry.center.source} · ${entry.package_uuid}`
    : pin;
}

export async function getInstalledPackages(
  includeUuidStore = false,
): Promise<{ installed: InstalledPackage[] }> {
  const inventory = await request<PackageInventory>(
    includeUuidStore ? '/packages?include_uuid_store=true&include_historical=true' : '/packages',
  );
  return {
    installed: [
      ...inventory.installed,
      ...(includeUuidStore ? inventory.uuid_installed || [] : []),
    ],
  };
}
export type CatalogOwner = 'isos' | 'ei' | 'eos';
export type CatalogContribution = 'node' | 'type' | 'service' | 'adapter' | 'graph';
export interface CatalogFilters {
  owner?: CatalogOwner;
  contribution?: CatalogContribution;
  compatible_only?: boolean;
}
export interface CatalogHostAvailability {
  state: 'compatible' | 'incompatible' | 'unknown';
  reason?: string;
}
export interface CatalogPin {
  id: string;
  version: string;
}
export interface SignedPackageUpdateCandidate extends CatalogPin {
  release_sha256: string;
}
export interface SignedPackageUpdate extends CatalogPin {
  source: string;
  key_id: string;
  package_uuid?: string;
  uuid_store: boolean;
  status: 'available' | 'current' | 'index_unavailable' | 'authority_changed' | 'unsupported';
  candidate?: SignedPackageUpdateCandidate;
  profiles: string[];
}
export function getSignedPackageUpdates(
  signal?: AbortSignal,
): Promise<{ rows: SignedPackageUpdate[] }> {
  return request('/packages/updates/signed', 'GET', undefined, signal);
}
export interface CatalogRelease extends CatalogPin {
  description?: string | null;
  publisher?: string;
  owners?: CatalogOwner[];
  contributions?: CatalogContribution[];
  availability?: CatalogHostAvailability;
  assets?: { os: string; arch: string; libc?: string; gpu?: string; ros?: string }[];
  dependencies?: (CatalogPin & { uuid?: string })[];
  source_url?: string;
  release_url?: string;
  compatibility?: {
    required_owner_capabilities?: { owner: string; capability: string }[];
    python_versions?: string[];
    python_tested_versions?: string[];
    system_profiles?: string[];
  };
  node_contributions?: {
    node_types?: { id: string }[];
    data_types?: { id: string; version?: string }[];
  };
}
export interface CatalogReleaseDetails {
  release: CatalogRelease;
  index?: PackageCatalogIndex;
  discovery?: CatalogRelease;
  versions?: CatalogPin[];
}
export interface PackageCatalogIndex {
  source: string;
  revision: number;
  generated_at: number;
  expires_at: number;
  expired: boolean;
  stale: boolean;
  last_attempt_succeeded?: boolean | null;
  last_success_at?: number | null;
  age_seconds?: number;
}
export interface PackageIndexRefreshOutcome {
  source: string;
  status: 'refreshed' | 'failed';
  index: PackageCatalogIndex | null;
  error?: { code: string; message: string };
}
export interface PackageCatalogPage {
  items: CatalogRelease[];
  next_offset: number | null;
  index?: PackageCatalogIndex;
}
export function searchPackageCatalog(
  query: string,
  offset: number,
  signal?: AbortSignal,
): Promise<PackageCatalogPage> {
  const params = new URLSearchParams({ q: query, offset: String(offset), limit: '20' });
  return request(`/packages/catalog?${params}`, 'GET', undefined, signal);
}
export function getCatalogRelease(
  id: string,
  version: string,
  signal?: AbortSignal,
): Promise<CatalogRelease> {
  const params = new URLSearchParams({ id, version });
  return request(`/packages/catalog/release?${params}`, 'GET', undefined, signal);
}
export interface PackageCenterSource {
  id: string;
  url: string;
  public_key: string;
  namespaces: string[];
  enabled: boolean;
  index_schema: number;
  refresh_interval_seconds: number;
  mirror?: string;
  rotation_proof_file?: string;
}
export function getPackageCenterSourceSettings(
  signal?: AbortSignal,
): Promise<{ sources: PackageCenterSource[] }> {
  return request('/packages/sources', 'GET', undefined, signal);
}
export function addPackageCenterSource(
  source: Pick<PackageCenterSource, 'id' | 'url' | 'public_key' | 'namespaces' | 'index_schema'>,
): Promise<PackageCenterSource> {
  return request('/packages/sources', 'POST', source);
}
export function removePackageCenterSource(id: string): Promise<PackageCenterSource> {
  return request(`/packages/sources/${encodeURIComponent(id)}`, 'DELETE');
}
export function getPackageCatalogSources(signal?: AbortSignal): Promise<{ sources: string[] }> {
  return request('/packages/index/sources', 'GET', undefined, signal);
}
export function searchPackageCatalogIndex(
  source: string,
  query: string,
  offset: number,
  signal?: AbortSignal,
  revalidate = true,
  filters?: CatalogFilters,
): Promise<PackageCatalogPage> {
  const params = new URLSearchParams({ source, q: query, offset: String(offset), limit: '20' });
  if (revalidate) params.set('revalidate', 'true');
  if (filters?.owner) params.set('owner', filters.owner);
  if (filters?.contribution) params.set('contribution', filters.contribution);
  if (filters?.compatible_only) params.set('compatible_only', 'true');
  return request(`/packages/index?${params}`, 'GET', undefined, signal);
}
export function getCatalogIndexRelease(
  source: string,
  id: string,
  version: string,
  signal?: AbortSignal,
): Promise<CatalogReleaseDetails> {
  const params = new URLSearchParams({ source, id, version });
  return request(`/packages/index/release?${params}`, 'GET', undefined, signal);
}
export function refreshPackageCatalogIndex(source: string, signal?: AbortSignal): Promise<unknown> {
  return request('/packages/index/refresh', 'POST', { source }, signal);
}
export function refreshAllPackageCatalogIndices(
  signal?: AbortSignal,
): Promise<{ sources: PackageIndexRefreshOutcome[] }> {
  return request('/packages/index/refresh', 'POST', {}, signal);
}
function packageConfigQuery(id: string, version: string): string {
  return `/packages/config?${new URLSearchParams({ id, version }).toString()}`;
}
export function getPackageConfig(id: string, version: string): Promise<PackageConfigDocument> {
  return request(packageConfigQuery(id, version));
}
export type PackageConfigUpdate = { toml: string } | { values: Record<string, unknown> };
export interface PackageConfigCheck extends PackageConfigValidation {
  package_check: { state: string; message?: string; path?: string; reason?: string };
}
export interface PackageCheckSelection {
  revision: string;
  graph?: string;
}
export interface PackageConfigCheckStatus {
  state: 'checked' | 'unchecked' | 'not_declared';
  graph_revision: string;
  config_revision: string;
}
export interface PackageCheckHistoryEntry {
  timestamp: string;
  scope: 'draft' | 'selection';
  state: 'passed' | 'rejected' | 'failed' | 'skipped';
  message?: string;
  reason?: string;
  correlation_id?: string;
}
export function getPackageCheckHistory(
  id: string,
  version: string,
  signal?: AbortSignal,
): Promise<{ entries: PackageCheckHistoryEntry[] }> {
  const query = new URLSearchParams({ id, version });
  return request(`/packages/config/check-history?${query}`, 'GET', undefined, signal);
}
function packageCheckQuery(selection: PackageCheckSelection): URLSearchParams {
  const query = new URLSearchParams({ graph_revision: selection.revision });
  if (selection.graph) query.set('graph', selection.graph);
  return query;
}
export function getPackageCheckStatus(
  id: string,
  version: string,
  selection: PackageCheckSelection,
): Promise<PackageConfigCheckStatus> {
  const query = packageCheckQuery(selection);
  query.set('id', id);
  query.set('version', version);
  return request(`/packages/config/check-status?${query}`);
}
export function checkPackageConfig(
  id: string,
  version: string,
  update: PackageConfigUpdate,
  selection?: PackageCheckSelection,
): Promise<PackageConfigCheck> {
  const path = selection
    ? `/packages/config/check?${packageCheckQuery(selection)}`
    : '/packages/config/check';
  return request(path, 'POST', { schema_version: '0.1.0', id, version, ...update });
}
export function validatePackageConfig(
  id: string,
  version: string,
  update: PackageConfigUpdate,
): Promise<PackageConfigValidation> {
  return request('/packages/config/validate', 'POST', {
    schema_version: '0.1.0',
    id,
    version,
    ...update,
  });
}
export function putPackageConfig(
  id: string,
  version: string,
  revision: string,
  update: PackageConfigUpdate,
): Promise<{ revision: string; toml: string }> {
  return request(packageConfigQuery(id, version), 'PUT', {
    schema_version: '0.1.0',
    id,
    version,
    revision,
    ...update,
  });
}
export interface PackagePreviewIdentity {
  manifestId: string;
  keyId: string;
  releaseSha256: string;
  uuid?: string;
}
export async function previewPackageDownload(
  id: string,
  version: string,
  center?: string,
  uuidStore = false,
  expected?: PackagePreviewIdentity,
): Promise<{ preview: PackageDownloadPreview }> {
  const result = await request<{ preview: PackageDownloadPreview & { release_sha256?: string } }>(
    '/packages/preview-download',
    'POST',
    { id, version, ...(center ? { center } : {}), ...(uuidStore ? { uuid_store: true } : {}) },
  );
  const preview = result?.preview;
  const source = preview?.plan?.center?.source;
  if (
    !preview ||
    preview.id !== (expected?.manifestId ?? id) ||
    preview.version !== version ||
    source !== center ||
    Boolean(preview.plan?.uuid_store) !== uuidStore ||
    (uuidStore && !preview.package_uuid) ||
    (expected &&
      (preview.plan?.center?.key_id !== expected.keyId ||
        !/^[a-f0-9]{64}$/.test(expected.releaseSha256) ||
        preview.release_sha256 !== expected.releaseSha256)) ||
    (expected?.uuid && preview.package_uuid !== expected.uuid)
  ) {
    throw new Error('The package preview does not match the selected release and source.');
  }
  return result;
}
export function installBackend(
  id: string,
  version: string,
  approval: string,
  center?: string,
  uuidStore = false,
): Promise<unknown> {
  return request('/packages/install', 'POST', {
    id,
    version,
    approval,
    ...(center ? { center } : {}),
    ...(uuidStore ? { uuid_store: true } : {}),
  });
}
export async function previewPackageUninstall(
  entry: InstalledPackage,
): Promise<PackageUninstallPreview> {
  const { id, version } = entry;
  const uuidStore = isUuidInstalledPackage(entry);
  const package_uuid = uuidStore ? entry.package_uuid : undefined;
  if (uuidStore && !package_uuid)
    throw new Error('The selected UUID installation has no package UUID.');
  const selection = { id, version, ...(uuidStore ? { package_uuid } : {}) };
  const preview = await request<PackageUninstallPreview>(
    '/packages/uninstall-preview',
    'POST',
    selection,
  );
  if (
    preview?.id !== id ||
    preview.version !== version ||
    preview.package_uuid !== package_uuid ||
    typeof preview.receipt_sha256 !== 'string' ||
    !/^[a-f0-9]{64}$/.test(preview.receipt_sha256) ||
    typeof preview.approval !== 'string' ||
    !preview.approval
  ) {
    throw new Error('The uninstall preview does not match the selected installed package.');
  }
  return preview;
}
export function uninstallBackend({
  id,
  version,
  package_uuid,
  approval,
}: PackageUninstallPreview): Promise<PackageUninstallResult> {
  return request('/packages/uninstall', 'POST', {
    id,
    version,
    approval,
    ...(package_uuid ? { package_uuid } : {}),
  });
}
export function linkBackend(
  id: string,
  version: string,
  path: string,
  manifest?: string,
): Promise<unknown> {
  return request('/packages/link', 'POST', {
    id,
    version,
    path,
    ...(manifest ? { manifest } : {}),
  });
}
export function previewBackendLink(path: string, manifest?: string): Promise<LinkPreview> {
  return request('/packages/preview-link', 'POST', { path, ...(manifest ? { manifest } : {}) });
}
