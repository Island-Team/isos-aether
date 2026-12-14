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
  WebUiGraphLayout,
  WebUiGraphLayoutDocument,
} from '../../../../contract/isos/client/web-ui-layout.v0.1.0';
export type {
  WebUiGraphLayout,
  WebUiGraphLayoutDocument,
} from '../../../../contract/isos/client/web-ui-layout.v0.1.0';
import { request } from './api-client';
import type {
  NodeExtension,
  ServiceDefinition,
  ServiceBinding,
  SettingDefinition,
  PortDefinition,
  DataSchema,
  DataTypeDefinition,
  NodeSource,
  DesiredRate,
  PortInput,
  InputBinding,
  EosPoolDefinition,
  EosResourceBinding,
  EosInstance,
  NodeInstance,
  NodeGraph,
  FlatNodeGraph,
  NodeGraphDocument,
  NodeGraphDiagnostic,
  ValidatedEdge,
  NodeGraphValidation,
  ConnectionPreviewResult,
  ProcessStatus,
  RunControlReply,
  StopTerminal,
  StopControlReply,
  NodeSetDefinition,
  NodeSetPreview,
  SetupStatus,
  LogLine,
  LogPage,
  LogLevel,
  LogScope,
  LogAnchor,
  LogDiagnosticCode,
  LogDiagnostic,
  CurrentLogPage,
  CurrentLogQuery,
  CoreReadinessEntry,
  CoreReadiness,
  LinkPreview,
  AdapterFamilyOption,
  PrimitiveBindingOption,
  HardwareTargetOption,
  SettingOption,
  SettingOptionGroup,
  NodeOptions,
  PrimitiveSpec,
  GraphPoolEntry,
  PackageConfigField,
  PackageConfigSection,
  PackageConfigDescriptor,
  PackageConfigDocument,
  PackageConfigValidation,
  UuidGraphPackageLineageBinding,
  OwnerServiceHealth,
  SystemHealth,
} from '../../../../contract/isos/client/isos.v0.1.9';
export type {
  NodeExtension,
  ServiceDefinition,
  ServiceBinding,
  SettingDefinition,
  PortDefinition,
  DataSchema,
  DataTypeDefinition,
  NodeSource,
  DesiredRate,
  PortInput,
  InputBinding,
  EosPoolDefinition,
  EosResourceBinding,
  EosInstance,
  NodeInstance,
  NodeGraph,
  NodeGraphDocument,
  NodeGraphDiagnostic,
  ValidatedEdge,
  NodeGraphValidation,
  ConnectionPreviewResult,
  ProcessStatus,
  RunControlReply,
  StopTerminal,
  StopControlReply,
  NodeSetDefinition,
  NodeSetPreview,
  SetupStatus,
  LogLine,
  LogPage,
  LogLevel,
  LogScope,
  LogAnchor,
  LogDiagnosticCode,
  LogDiagnostic,
  CurrentLogPage,
  CurrentLogQuery,
  CoreReadinessEntry,
  CoreReadiness,
  LinkPreview,
  AdapterFamilyOption,
  PrimitiveBindingOption,
  HardwareTargetOption,
  SettingOption,
  SettingOptionGroup,
  NodeOptions,
  PrimitiveSpec,
  GraphPoolEntry,
  PackageConfigField,
  PackageConfigSection,
  PackageConfigDescriptor,
  PackageConfigDocument,
  PackageConfigValidation,
  OwnerServiceHealth,
  SystemHealth,
} from '../../../../contract/isos/client/isos.v0.1.9';
/** The endpoint metadata published by the owner catalog alongside the base client model. */
export type {
  PortType,
  NodeEndpointDefinition,
  NodeTypeDefinition,
  NodeTypeCatalog,
  GraphCatalogSnapshot,
} from '../../../../contract/isos/client/isos.v0.1.9';
import type {
  NodeTypeDefinition,
  NodeTypeCatalog,
  GraphCatalogSnapshot,
} from '../../../../contract/isos/client/isos.v0.1.9';

type NodeDebugCapability = {
  name: string;
  role: string;
  op: string;
  available: boolean;
  reason: string | null;
};

export async function getNodeDebugCapabilities(
  node: string,
  runId: string,
  revision: string,
  signal: AbortSignal,
): Promise<NodeDebugCapability[]> {
  const reply = await request<{
    node: string;
    run_id: string;
    revision: string;
    active_revision: string;
    debug_capabilities: NodeDebugCapability[];
  }>('/nodes/debug', 'POST', { schema_version: 1, op: 'info', node }, signal);
  if (
    reply.node !== node ||
    reply.run_id !== runId ||
    reply.revision !== revision ||
    reply.active_revision !== revision ||
    !Array.isArray(reply.debug_capabilities)
  ) {
    throw new Error('Node debug information is unavailable for this run and revision.');
  }
  return reply.debug_capabilities;
}

export function catalogTypeKey(
  type: Pick<NodeTypeDefinition, 'core' | 'layer' | 'group' | 'id' | 'package'>,
): string {
  return JSON.stringify([
    type.core,
    type.layer,
    type.group,
    type.id,
    type.package?.id ?? null,
    type.package?.version ?? null,
  ]);
}
export const GRAPH_VERSION = '0.2.2';
type GraphWire = FlatNodeGraph;
type GraphDocumentWire = Omit<NodeGraphDocument, 'graph'> & { graph: GraphWire };
type GraphPoolEntryWire = { name: string; revision: string; graph: GraphWire };
type GraphPoolEntryDocument = Omit<GraphPoolEntryWire, 'graph'> & { graph: NodeGraph };

function fromWireGraph(graph: GraphWire): NodeGraph {
  if (
    graph.version !== GRAPH_VERSION ||
    !isObject(graph.nodes) ||
    !isObject(graph.robot) ||
    !isObject(graph.eos_instances) ||
    'robots' in graph
  )
    throw new Error('Unsupported saved graph format.');
  const { nodes, ...rest } = graph;
  const result: NodeGraph = { ...rest, cores: { isos: { layers: {} }, ei: { layers: {} } } };
  for (const [path, value] of Object.entries(nodes)) {
    const parts = path.split('/');
    const expectedLength = parts[0] === 'eos' ? 5 : 4;
    if (
      parts.length !== expectedLength ||
      parts.some((part) => !part) ||
      !isObject(value) ||
      typeof value.node_type !== 'string' ||
      'id' in value
    )
      throw new Error('Invalid saved node path or declaration.');
    const [coreId, layerId, groupId, id] =
      parts[0] === 'eos' && parts.length === 5
        ? [`eos/${parts[1]}`, parts[2], parts[3], parts[4]]
        : parts;
    const core = (result.cores[coreId] ||= { layers: {} });
    const layer = (core.layers[layerId] ||= { groups: {} });
    const group = (layer.groups[groupId] ||= { nodes: {} });
    group.nodes[id] = { ...value, id } as NodeInstance;
  }
  return result;
}
function toWireGraph(graph: NodeGraph): FlatNodeGraph {
  if (graph.version !== GRAPH_VERSION) throw new Error('Unsupported saved graph format.');
  const { cores } = graph;
  const nodes: FlatNodeGraph['nodes'] = {};
  for (const [coreId, core] of Object.entries(cores))
    for (const [layerId, layer] of Object.entries(core.layers))
      for (const [groupId, group] of Object.entries(layer.groups))
        for (const [id, node] of Object.entries(group.nodes)) {
          const { id: _id, ...value } = node;
          nodes[`${coreId}/${layerId}/${groupId}/${id}`] = value;
        }
  const packages: Record<string, string> = {};
  for (const pin of graphPackagePins(graph)) {
    if (packages[pin.id] && packages[pin.id] !== pin.version)
      throw new Error(`Package ${pin.id} selects conflicting versions; use separate profiles.`);
    packages[pin.id] = pin.version;
  }
  return {
    version: GRAPH_VERSION,
    robot: graph.robot,
    eos_instances: graph.eos_instances || {},
    nodes,
    requirements: {
      isos_min_inclusive: '0.2.2',
      isos_max_exclusive: '0.2.3',
      ...graph.requirements,
      packages,
    },
  };
}
function fromWireDocument(document: GraphDocumentWire): NodeGraphDocument {
  return { ...document, graph: fromWireGraph(document.graph) };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function isNodeSource(value: unknown): value is NodeSource {
  return isObject(value) && typeof value.node === 'string' && typeof value.output === 'string';
}
function isInputBinding(value: unknown): value is InputBinding {
  if (isObject(value) && 'sources' in value) {
    const sources = value.sources;
    const rate = value.desired_rate_hz;
    return (
      (Array.isArray(sources) ? sources.every(isNodeSource) : isNodeSource(sources)) &&
      (rate === undefined ||
        (isObject(rate) &&
          (rate.min === undefined ||
            (typeof rate.min === 'number' && Number.isFinite(rate.min) && rate.min > 0)) &&
          (rate.max === undefined ||
            (typeof rate.max === 'number' && Number.isFinite(rate.max) && rate.max > 0)) &&
          (rate.min === undefined || rate.max === undefined || rate.min <= rate.max)))
    );
  }
  return Array.isArray(value) ? value.every(isNodeSource) : isNodeSource(value);
}

function isServiceBinding(value: unknown): value is ServiceBinding {
  return (
    isObject(value) &&
    typeof value.owner === 'string' &&
    typeof value.service === 'string' &&
    typeof value.version === 'string' &&
    (value.node === undefined || typeof value.node === 'string')
  );
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === 'string');
}

/** Validate the editable graph tree before presenting controls. */
export function nodeGraphHasEditableShape(graph: unknown): graph is NodeGraph {
  if (
    !isObject(graph) ||
    typeof graph.version !== 'string' ||
    !isObject(graph.robot) ||
    typeof graph.robot.id !== 'string' ||
    typeof graph.robot.name !== 'string' ||
    !isObject(graph.cores)
  )
    return false;
  if (
    graph.version !== GRAPH_VERSION ||
    'robots' in graph ||
    !/^[A-Za-z0-9_-]{1,48}$/.test(graph.robot.id) ||
    !graph.robot.name.trim()
  )
    return false;
  if (
    graph.eos_instances !== undefined &&
    (!isObject(graph.eos_instances) ||
      Object.entries(graph.eos_instances).some(
        ([id, instance]) =>
          !/^[A-Za-z0-9_-]{1,48}$/.test(id) ||
          !isObject(instance) ||
          'robot_id' in instance ||
          (instance.pools !== undefined && !isObject(instance.pools)) ||
          (instance.pool_budget_bytes !== undefined &&
            (typeof instance.pool_budget_bytes !== 'number' ||
              !Number.isSafeInteger(instance.pool_budget_bytes) ||
              instance.pool_budget_bytes <= 0)),
      ))
  )
    return false;
  for (const [coreId, core] of Object.entries(graph.cores)) {
    if (coreId !== 'isos' && coreId !== 'ei' && !coreId.startsWith('eos/')) return false;
    if (coreId.startsWith('eos/') && !(coreId.slice(4) in (graph.eos_instances || {})))
      return false;
    if (!isObject(core) || !isObject(core.layers)) return false;
    for (const layer of Object.values(core.layers)) {
      if (!isObject(layer) || !isObject(layer.groups)) return false;
      for (const group of Object.values(layer.groups)) {
        if (!isObject(group) || !isObject(group.nodes)) return false;
        for (const node of Object.values(group.nodes)) {
          if (!isObject(node) || typeof node.id !== 'string' || typeof node.node_type !== 'string')
            return false;
          if (node.label !== undefined && typeof node.label !== 'string') return false;
          if (node.description !== undefined && typeof node.description !== 'string') return false;
          if (node.inputs !== undefined) {
            if (!isObject(node.inputs)) return false;
            for (const sources of Object.values(node.inputs)) {
              if (!isInputBinding(sources)) return false;
            }
          }
          if (
            node.service_bindings !== undefined &&
            (!isObject(node.service_bindings) ||
              Object.values(node.service_bindings).some((binding) => !isServiceBinding(binding)))
          )
            return false;
          if (
            node.resources !== undefined &&
            (!coreId.startsWith('eos') ||
              !isObject(node.resources) ||
              Object.values(node.resources).some(
                (binding) =>
                  !isObject(binding) || typeof binding.pool !== 'string' || !binding.pool,
              ))
          )
            return false;
          if (node.settings !== undefined && !isObject(node.settings)) return false;
          if (
            node.package !== undefined &&
            (!isObject(node.package) ||
              typeof node.package.id !== 'string' ||
              typeof node.package.version !== 'string')
          )
            return false;
          if (node.capabilities !== undefined && !isStringArray(node.capabilities)) return false;
          if (node.references !== undefined && !isStringArray(node.references)) return false;
          if (node.joint_names !== undefined && !isStringArray(node.joint_names)) return false;
          if (
            node.adapter !== undefined &&
            (!isObject(node.adapter) ||
              typeof node.adapter.type !== 'string' ||
              (node.adapter.settings !== undefined && !isObject(node.adapter.settings)))
          )
            return false;
          if (
            node.health_timing !== undefined &&
            (!isObject(node.health_timing) ||
              typeof node.health_timing.poll_interval_ms !== 'number' ||
              typeof node.health_timing.stale_after_ms !== 'number')
          )
            return false;
          if (
            node.observation !== undefined &&
            (!isObject(node.observation) ||
              typeof node.observation.max_rate_hz !== 'number' ||
              typeof node.observation.max_payload_bytes !== 'number')
          )
            return false;
          if (
            node.movement !== undefined &&
            (!isObject(node.movement) ||
              !isStringArray(node.movement.modes) ||
              !isObject(node.movement.limits) ||
              Object.values(node.movement.limits).some(
                (limit) => typeof limit !== 'number' || !Number.isFinite(limit),
              ))
          )
            return false;
        }
      }
    }
  }
  return true;
}

/** Describe graph format and catalog diagnostics for the client. */
export function nodeGraphReadOnlyReason(
  document: NodeGraphDocument,
  types: NodeTypeDefinition[] | null,
): string | null {
  if (document.read_only)
    return (
      document.diagnostics?.map((issue) => issue.message).join('; ') ||
      'IsOS opened this graph read-only.'
    );
  if (document.graph.version !== GRAPH_VERSION)
    return `Unsupported graph version ${document.graph.version}.`;
  if (!nodeGraphHasEditableShape(document.graph))
    return 'This graph structure cannot be edited by this IsosUI build.';
  if (!types) return 'Definition catalog is unavailable.';
  const known = new Set(types.map(catalogTypeKey));
  const issues: string[] = [];
  for (const [coreId, core] of Object.entries(document.graph.cores)) {
    for (const [layerId, layer] of Object.entries(core.layers)) {
      for (const [groupId, group] of Object.entries(layer.groups)) {
        for (const [nodeId, node] of Object.entries(group.nodes)) {
          if (
            known.has(
              catalogTypeKey({
                core: coreId.split('/')[0],
                layer: layerId,
                group: groupId,
                id: node.node_type,
                package: node.package,
              }),
            )
          )
            continue;
          const path = `${coreId}/${layerId}/${groupId}/${nodeId}`;
          issues.push(
            node.package
              ? `Definition ${node.node_type} at ${path} requires a catalog declaration from ${node.package.id}@${node.package.version} in this profile.`
              : `Unsupported definition ${node.node_type} at ${path}.`,
          );
        }
      }
    }
  }
  return issues.length ? issues.join('\n') : null;
}

/** Exact instance pins are the only package requirement the editor interprets. */
export function graphPackagePins(graph: NodeGraph): { id: string; version: string }[] {
  const pins = new Map<string, { id: string; version: string }>();
  for (const core of Object.values(graph.cores))
    for (const layer of Object.values(core.layers))
      for (const group of Object.values(layer.groups))
        for (const node of Object.values(group.nodes)) {
          if (node.package) pins.set(`${node.package.id}@${node.package.version}`, node.package);
          if (node.adapter?.package)
            pins.set(
              `${node.adapter.package.id}@${node.adapter.package.version}`,
              node.adapter.package,
            );
          const settings = node.settings || {};
          if (typeof settings.package === 'string' && typeof settings.version === 'string')
            pins.set(`${settings.package}@${settings.version}`, {
              id: settings.package,
              version: settings.version,
            });
          if (Array.isArray(settings.skill_executables))
            for (const entry of settings.skill_executables) {
              const pin = (entry as { package?: { id: string; version: string } }).package;
              if (pin) pins.set(`${pin.id}@${pin.version}`, pin);
            }
        }
  return [...pins.values()];
}

export interface GraphPackageSlot {
  id: string;
  version: string;
  binding?: UuidGraphPackageLineageBinding;
}

/** A UUID-bound graph owns the exact slots for its complete dependency closure. */
export function graphPackageSlots(graph: NodeGraph): GraphPackageSlot[] {
  const lineage = graph.requirements?.package_lineage;
  return lineage?.schema_version === '0.1.2'
    ? Object.entries(lineage.packages).map(([id, binding]) => ({
        id,
        version: binding.version,
        binding,
      }))
    : graphPackagePins(graph);
}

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

export function installedPackageLabel(entry: InstalledPackage): string {
  const pin = `${entry.id}@${entry.version}`;
  return isUuidInstalledPackage(entry)
    ? `${pin} · ${entry.center.source} · ${entry.package_uuid}`
    : pin;
}

export async function getNodeGraph(): Promise<NodeGraphDocument> {
  return fromWireDocument(await request('/graph'));
}
/** A fresh draft fenced by the current saved revision, including an obsolete graph. */
export async function getNewNodeGraph(): Promise<NodeGraphDocument> {
  return fromWireDocument(await request('/graph/new'));
}
export function getGraphPool(): Promise<{ graphs: GraphPoolEntry[] }> {
  return request('/graph-pool');
}
export async function getGraphPoolEntry(name: string): Promise<GraphPoolEntryDocument> {
  const entry = await request<GraphPoolEntryWire>(`/graph-pool/${encodeURIComponent(name)}`);
  return { ...entry, graph: fromWireGraph(entry.graph) };
}
export async function putGraphPoolEntry(
  name: string,
  revision: string,
  graph: NodeGraph,
): Promise<GraphPoolEntryDocument> {
  const entry = await request<GraphPoolEntryWire>(
    `/graph-pool/${encodeURIComponent(name)}`,
    'PUT',
    {
      schema_version: '0.1.0',
      revision,
      graph: toWireGraph(graph),
    },
  );
  return { ...entry, graph: fromWireGraph(entry.graph) };
}
export function graphCatalogReadOnlyReason(snapshot: GraphCatalogSnapshot): string | null {
  if (snapshot.graph.read_only)
    return nodeGraphReadOnlyReason(snapshot.graph, snapshot.selected?.types || null);
  return (
    snapshot.reason || nodeGraphReadOnlyReason(snapshot.graph, snapshot.selected?.types || null)
  );
}
export function getNodeTypes(): Promise<NodeTypeCatalog> {
  return request('/catalog/node-types');
}
export function getSelectedNodeTypes(): Promise<{
  graph_revision: string;
  catalog: NodeTypeCatalog;
}> {
  return request('/catalog/node-types/selected');
}
/** One bounded retry handles Apply between graph and catalog reads without returning a mismatched selected catalog. */
export async function getGraphCatalogSnapshot(): Promise<GraphCatalogSnapshot> {
  const [global, initialGraph, initialSelected] = await Promise.all([
    getNodeTypes().catch(() => null),
    getNodeGraph(),
    getSelectedNodeTypes()
      .then((response) => ({ response, failed: false as const }))
      .catch(() => ({ response: null, failed: true as const })),
  ]);
  let graph = initialGraph;
  for (let attempt = 0; attempt < 2; attempt += 1) {
    try {
      if (attempt === 0 && initialSelected.failed) throw new Error('selected catalog unavailable');
      const response = attempt === 0 ? initialSelected.response! : await getSelectedNodeTypes();
      if (response.graph_revision === graph.revision)
        return { graph, selected: response.catalog, global, reason: null };
    } catch {
      return {
        graph,
        selected: null,
        global,
        reason: 'Selected definition catalog is unavailable.',
      };
    }
    if (attempt === 0) graph = await getNodeGraph();
  }
  return {
    graph,
    selected: null,
    global,
    reason: 'Selected definition catalog revision does not match the saved graph.',
  };
}
/** Selected owner types describe the applied graph; global types remain available for package discovery. */
export function combineNodeTypeCatalogs(
  selected: NodeTypeCatalog | null,
  global: NodeTypeCatalog | null,
): NodeTypeCatalog {
  const types = new Map<string, NodeTypeDefinition>();
  // Owner catalogs may omit empty arrays. Keep the editor's array contract stable
  // before a node is selected, since selection also happens during a drag.
  const normalize = (type: NodeTypeDefinition): NodeTypeDefinition => ({
    ...type,
    capabilities: Array.isArray(type.capabilities) ? type.capabilities : [],
    settings: Array.isArray(type.settings) ? type.settings : [],
    inputs: Array.isArray(type.inputs) ? type.inputs : [],
    outputs: Array.isArray(type.outputs) ? type.outputs : [],
  });
  for (const type of global?.types || []) types.set(catalogTypeKey(type), normalize(type));
  for (const type of selected?.types || []) types.set(catalogTypeKey(type), normalize(type));
  const dataTypes = new Map<string, DataTypeDefinition>();
  for (const type of global?.data_types || []) dataTypes.set(type.id, type);
  for (const type of selected?.data_types || []) dataTypes.set(type.id, type);
  const families = new Map<string, NonNullable<NodeTypeCatalog['adapter_families']>[number]>();
  for (const family of [
    ...(global?.adapter_families || []),
    ...(selected?.adapter_families || []),
  ]) {
    families.set(
      `${family.package?.id || ''}@${family.package?.version || ''}:${family.id}`,
      family,
    );
  }
  return {
    types: [...types.values()],
    data_types: [...dataTypes.values()],
    primitive_specs: selected?.primitive_specs || global?.primitive_specs || [],
    adapter_families: [...families.values()],
  };
}
export function getNodeSets(): Promise<{ sets: NodeSetDefinition[] }> {
  return request('/catalog/node-sets');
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
  compatibility?: { required_owner_capabilities?: { owner: string; capability: string }[] };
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
export async function previewNodeSet(
  set: NodeSetDefinition,
  graph: NodeGraph,
  values: Record<string, string>,
): Promise<NodeSetPreview> {
  const preview = await request<Omit<NodeSetPreview, 'graph'> & { graph: FlatNodeGraph }>(
    '/catalog/node-sets/preview',
    'POST',
    { package: set.package, set_id: set.id, graph: toWireGraph(graph), values },
  );
  return { ...preview, graph: fromWireGraph(preview.graph) };
}
export function getProcessStatus(signal?: AbortSignal): Promise<ProcessStatus> {
  return request('/runtime/process-status', 'GET', undefined, signal);
}
export function getSystemHealth(signal?: AbortSignal): Promise<SystemHealth> {
  return request('/system/health', 'GET', undefined, signal);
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
export function getSetupStatus(): Promise<SetupStatus> {
  return request('/cores/setup-status');
}
export function controlProcesses(
  operation: 'run' | 'restart',
  revision?: string,
): Promise<RunControlReply> {
  return request('/runtime/control', 'POST', {
    schema_version: '0.1.0',
    operation,
    ...(revision ? { revision } : {}),
  });
}
export function stopProcesses(): Promise<StopControlReply> {
  return request<StopControlReply>('/runtime/control', 'POST', {
    schema_version: '0.1.0',
    operation: 'stop',
  });
}
export interface CoreSetupIdentity {
  path: string | null;
  version: string | null;
  reason?: string;
}
export function getCoreSetupIdentity(core: 'ei' | 'eos'): Promise<CoreSetupIdentity> {
  return request(`/cores/setup/${core}/identity`);
}
export function getCoreReadiness(): Promise<CoreReadiness> {
  return request('/cores/readiness');
}
export function previewBackendLink(path: string, manifest?: string): Promise<LinkPreview> {
  return request('/packages/preview-link', 'POST', { path, ...(manifest ? { manifest } : {}) });
}
export function getNodeOptions(graph: NodeGraph, signal?: AbortSignal): Promise<NodeOptions> {
  const body = { schema_version: '0.1.0', graph: toWireGraph(graph) };
  return signal
    ? request('/catalog/node-options', 'POST', body, signal)
    : request('/catalog/node-options', 'POST', body);
}
export async function getCurrentLogPage(
  query: CurrentLogQuery,
  signal?: AbortSignal,
): Promise<CurrentLogPage> {
  const { source, level, node_path, correlation_id, cursor, limit = 100 } = query;
  const params = new URLSearchParams({
    view: 'current',
    source,
    level,
    limit: String(Math.max(1, Math.min(200, Math.floor(limit)))),
  });
  if (node_path) params.set('node_path', node_path);
  if (correlation_id) params.set('correlation_id', correlation_id);
  if (cursor) params.set('cursor', cursor);
  const page = await request<unknown>(
    `/runtime/logs?${params.toString()}`,
    'GET',
    undefined,
    signal,
  );
  if (isCurrentLogPage(page)) return page;
  throw new Error('IsOS returned an invalid current log page.');
}
function isLogLine(value: unknown): value is LogLine {
  return (
    isObject(value) &&
    typeof value.timestamp === 'string' &&
    typeof value.level === 'string' &&
    typeof value.source === 'string' &&
    typeof value.message === 'string'
  );
}
export function isCurrentLogPage(page: unknown): page is CurrentLogPage {
  if (
    !isObject(page) ||
    !isObject(page.scope) ||
    !isObject(page.anchor) ||
    !Array.isArray(page.lines) ||
    !Array.isArray(page.diagnostics)
  )
    return false;
  const scope = page.scope;
  const anchor = page.anchor;
  if (
    !['manager_session', 'deployment_run'].includes(String(scope.kind)) ||
    typeof scope.run_id !== 'string' ||
    !/^[A-Za-z0-9_-]{1,64}$/.test(scope.run_id) ||
    (scope.active_revision !== null && typeof scope.active_revision !== 'string')
  )
    return false;
  if (
    !['first_prelaunch_failure', 'first_ready_or_failure'].includes(String(anchor.kind)) ||
    !['pending', 'found', 'unavailable'].includes(String(anchor.state))
  )
    return false;
  if (
    (anchor.state === 'found') !==
    (isLogLine(anchor.event) && anchor.event.run_id === scope.run_id)
  )
    return false;
  if (anchor.state !== 'found' && anchor.event !== null) return false;
  if (
    !page.lines.every(
      (line: unknown) =>
        isLogLine(line) &&
        (line.run_id === scope.run_id ||
          (line.fields?.log_scope === 'manager_initialization' &&
            (line.run_id == null || /^m[A-Za-z0-9_-]{1,63}$/.test(line.run_id)) &&
            (line.core === 'isos' || line.core === 'ei' || line.core === 'eos') &&
            line.source.startsWith(`${line.core}.`)) ||
          (scope.kind === 'manager_session' &&
            (line.core === 'eos' || line.core === 'ei') &&
            line.source.startsWith(`${line.core}.`))),
    )
  )
    return false;
  if (
    typeof page.next_cursor !== 'string' ||
    page.next_cursor.length > 4096 ||
    !/^[\x21-\x7E]*$/.test(page.next_cursor) ||
    typeof page.rotated !== 'boolean'
  )
    return false;
  const codes = [
    'log_run_changed',
    'log_cursor_expired',
    'log_collector_gap',
    'log_anchor_unavailable',
  ];
  return page.diagnostics.every(
    (item: unknown) =>
      isObject(item) &&
      codes.includes(String(item.code)) &&
      (item.count === null || (Number.isSafeInteger(item.count) && Number(item.count) >= 0)),
  );
}
export function validateNodeGraph(graph: NodeGraph): Promise<NodeGraphValidation> {
  return request('/graph/validate', 'POST', { schema_version: '0.1.0', graph: toWireGraph(graph) });
}
export function validateConnection(
  graph: NodeGraph,
  source: string,
  output: string,
  target: string,
  input: string,
): Promise<ConnectionPreviewResult> {
  return request('/graph/connection', 'POST', {
    schema_version: '0.1.0',
    graph: toWireGraph(graph),
    source,
    output,
    target,
    input,
  });
}
export async function applyNodeGraph(
  poolName: string,
  revision: string,
): Promise<NodeGraphDocument> {
  return fromWireDocument(
    await request('/graph', 'PUT', { schema_version: '0.1.0', pool_name: poolName, revision }),
  );
}

export function getGraphLayout(name: string): Promise<WebUiGraphLayoutDocument> {
  return request(`/graph-pool/${encodeURIComponent(name)}/layout`);
}
export function putGraphLayout(
  name: string,
  revision: string,
  layout: WebUiGraphLayout,
): Promise<WebUiGraphLayoutDocument> {
  return request(`/graph-pool/${encodeURIComponent(name)}/layout`, 'PUT', {
    schema_version: '0.1.0',
    revision,
    layout,
  });
}

export async function getIsosVersion(): Promise<string> {
  const { isos_version } = await request<{ isos_version: string }>('/system/version');
  return isos_version;
}
