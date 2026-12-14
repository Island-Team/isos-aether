import { isPositiveFinite, isRecord } from './transport';
import { subscribeRuntimeStatus } from './deployment';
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
  ServiceBinding,
  NodeTypeDefinition,
  NodeTypeCatalog,
  GraphCatalogSnapshot,
  DataTypeDefinition,
  NodeSource,
  InputBinding,
  NodeInstance,
  NodeGraph,
  FlatNodeGraph,
  NodeGraphDocument,
  NodeGraphValidation,
  ConnectionPreviewResult,
  NodeSetDefinition,
  NodeSetPreview,
  NodeOptions,
  GraphPoolEntry,
  UuidGraphPackageLineageBinding,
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
  NodeSetDefinition,
  NodeSetPreview,
  AdapterFamilyOption,
  PrimitiveBindingOption,
  HardwareTargetOption,
  SettingOption,
  SettingOptionGroup,
  NodeOptions,
  PrimitiveSpec,
  GraphPoolEntry,
} from '../../../../contract/isos/client/isos.v0.1.9';
/** The endpoint metadata published by the owner catalog alongside the base client model. */
export type {
  PortType,
  NodeEndpointDefinition,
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
/** Split a current graph path into its editor tree coordinates. */
export function nodePathParts(path: string): [string, string, string, string] | undefined {
  const [core, first, second, third, fourth, ...extra] = path.split('/');
  if (!first || !second || !third || extra.length) return;
  if (core === 'eos') {
    if (fourth) return [`eos/${first}`, second, third, fourth];
  } else if ((core === 'isos' || core === 'ei') && fourth === undefined) {
    return [core, first, second, third];
  }
}

const escapePointer = (value: string): string => value.replace(/~/g, '~0').replace(/\//g, '~1');

/** Graph validation can report paths in the saved graph or the owner projection. */
export function nodeInputPointers(path: string, input: string): string[] {
  const parts = nodePathParts(path);
  if (!parts) return [];
  const [core, layer, group, id] = parts.map(escapePointer);
  const port = escapePointer(input);
  return [
    `/nodes/${escapePointer(path)}/inputs/${port}`,
    `/cores/${core}/layers/${layer}/groups/${group}/nodes/${id}/inputs/${port}`,
  ];
}

export const GRAPH_VERSION = '0.2.2';
type GraphPoolEntryDocument = { name: string; revision: string; graph: NodeGraph };
type GraphWireDocument<Document = NodeGraphDocument> = Omit<Document, 'graph'> & {
  graph: FlatNodeGraph;
};

function fromWireGraph(graph: FlatNodeGraph): NodeGraph {
  if (
    graph.version !== GRAPH_VERSION ||
    !isRecord(graph.nodes) ||
    !isRecord(graph.robot) ||
    !isRecord(graph.eos_instances) ||
    'robots' in graph
  )
    throw new Error('Unsupported saved graph format.');
  const { nodes, ...rest } = graph;
  const result: NodeGraph = { ...rest, cores: { isos: { layers: {} }, ei: { layers: {} } } };
  for (const [path, value] of Object.entries(nodes)) {
    const parts = nodePathParts(path);
    if (!parts || !isRecord(value) || typeof value.node_type !== 'string' || 'id' in value)
      throw new Error('Invalid saved node path or declaration.');
    const [coreId, layerId, groupId, id] = parts;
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
function fromWireDocument<Document extends { graph: FlatNodeGraph }>(
  document: Document,
): Omit<Document, 'graph'> & { graph: NodeGraph } {
  return { ...document, graph: fromWireGraph(document.graph) };
}

function isNodeSource(value: unknown): value is NodeSource {
  return isRecord(value) && typeof value.node === 'string' && typeof value.output === 'string';
}
function isInputBinding(value: unknown): value is InputBinding {
  if (isRecord(value) && 'sources' in value) {
    const sources = value.sources;
    const rate = value.desired_rate_hz;
    return (
      (Array.isArray(sources) ? sources.every(isNodeSource) : isNodeSource(sources)) &&
      (rate === undefined ||
        (isRecord(rate) &&
          (rate.min === undefined || isPositiveFinite(rate.min)) &&
          (rate.max === undefined || isPositiveFinite(rate.max)) &&
          (rate.min === undefined || rate.max === undefined || rate.min <= rate.max)))
    );
  }
  return Array.isArray(value) ? value.every(isNodeSource) : isNodeSource(value);
}

function isServiceBinding(value: unknown): value is ServiceBinding {
  return (
    isRecord(value) &&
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
    !isRecord(graph) ||
    graph.version !== GRAPH_VERSION ||
    !isRecord(graph.robot) ||
    typeof graph.robot.id !== 'string' ||
    typeof graph.robot.name !== 'string' ||
    !isRecord(graph.cores)
  )
    return false;
  if (
    'robots' in graph ||
    !/^[A-Za-z0-9_-]{1,48}$/.test(graph.robot.id) ||
    !graph.robot.name.trim()
  )
    return false;
  if (
    graph.eos_instances !== undefined &&
    (!isRecord(graph.eos_instances) ||
      Object.entries(graph.eos_instances).some(
        ([id, instance]) =>
          !/^[A-Za-z0-9_-]{1,48}$/.test(id) ||
          !isRecord(instance) ||
          'robot_id' in instance ||
          (instance.pools !== undefined && !isRecord(instance.pools)) ||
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
    if (!isRecord(core) || !isRecord(core.layers)) return false;
    for (const layer of Object.values(core.layers)) {
      if (!isRecord(layer) || !isRecord(layer.groups)) return false;
      for (const group of Object.values(layer.groups)) {
        if (!isRecord(group) || !isRecord(group.nodes)) return false;
        for (const node of Object.values(group.nodes)) {
          if (!isRecord(node) || typeof node.id !== 'string' || typeof node.node_type !== 'string')
            return false;
          if (node.label !== undefined && typeof node.label !== 'string') return false;
          if (node.description !== undefined && typeof node.description !== 'string') return false;
          if (node.inputs !== undefined) {
            if (!isRecord(node.inputs)) return false;
            for (const sources of Object.values(node.inputs)) {
              if (!isInputBinding(sources)) return false;
            }
          }
          if (
            node.service_bindings !== undefined &&
            (!isRecord(node.service_bindings) ||
              Object.values(node.service_bindings).some((binding) => !isServiceBinding(binding)))
          )
            return false;
          if (
            node.resources !== undefined &&
            (!coreId.startsWith('eos') ||
              !isRecord(node.resources) ||
              Object.values(node.resources).some(
                (binding) =>
                  !isRecord(binding) || typeof binding.pool !== 'string' || !binding.pool,
              ))
          )
            return false;
          if (node.settings !== undefined && !isRecord(node.settings)) return false;
          if (
            node.package !== undefined &&
            (!isRecord(node.package) ||
              typeof node.package.id !== 'string' ||
              typeof node.package.version !== 'string')
          )
            return false;
          if (node.capabilities !== undefined && !isStringArray(node.capabilities)) return false;
          if (node.references !== undefined && !isStringArray(node.references)) return false;
          if (node.joint_names !== undefined && !isStringArray(node.joint_names)) return false;
          if (
            node.adapter !== undefined &&
            (!isRecord(node.adapter) ||
              typeof node.adapter.type !== 'string' ||
              (node.adapter.settings !== undefined && !isRecord(node.adapter.settings)))
          )
            return false;
          if (
            node.health_timing !== undefined &&
            (!isRecord(node.health_timing) ||
              typeof node.health_timing.poll_interval_ms !== 'number' ||
              typeof node.health_timing.stale_after_ms !== 'number')
          )
            return false;
          if (
            node.observation !== undefined &&
            (!isRecord(node.observation) ||
              typeof node.observation.max_rate_hz !== 'number' ||
              typeof node.observation.max_payload_bytes !== 'number')
          )
            return false;
          if (
            node.movement !== undefined &&
            (!isRecord(node.movement) ||
              !isStringArray(node.movement.modes) ||
              !isRecord(node.movement.limits) ||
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

export async function getNodeGraph(): Promise<NodeGraphDocument> {
  return fromWireDocument(await request<GraphWireDocument>('/graph'));
}
/** Read the configured starter draft and its replacement fence. */
export async function getNewNodeGraph(): Promise<NodeGraphDocument> {
  return fromWireDocument(await request<GraphWireDocument>('/graph/new'));
}
export function getGraphPool(): Promise<{ graphs: GraphPoolEntry[] }> {
  return request('/graph-pool');
}
export async function getGraphPoolEntry(name: string): Promise<GraphPoolEntryDocument> {
  const entry = await request<GraphWireDocument<GraphPoolEntryDocument>>(
    `/graph-pool/${encodeURIComponent(name)}`,
  );
  return fromWireDocument(entry);
}
export async function putGraphPoolEntry(
  name: string,
  revision: string,
  graph: NodeGraph,
): Promise<GraphPoolEntryDocument> {
  const entry = await request<GraphWireDocument<GraphPoolEntryDocument>>(
    `/graph-pool/${encodeURIComponent(name)}`,
    'PUT',
    {
      schema_version: '0.1.0',
      revision,
      graph: toWireGraph(graph),
    },
  );
  return fromWireDocument(entry);
}
export function graphCatalogReadOnlyReason(snapshot: GraphCatalogSnapshot): string | null {
  return (
    (!snapshot.graph.read_only && snapshot.reason) ||
    nodeGraphReadOnlyReason(snapshot.graph, snapshot.selected?.types || null)
  );
}

/** A catalog snapshot may describe an active graph other than the opened pool file. */
export function catalogSnapshotMatches(
  snapshot: GraphCatalogSnapshot,
  poolName: string,
  revision: string,
): boolean {
  const { graph } = snapshot;
  return graph.revision === revision && (!graph.pool_name || graph.pool_name === poolName);
}
export function getNodeTypes(): Promise<NodeTypeCatalog> {
  return request('/catalog/node-types');
}
interface CatalogGraphRead {
  graph: NodeGraphDocument;
  selected: NodeTypeCatalog | null;
}

let catalogGraphInFlight: Promise<CatalogGraphRead> | undefined;

function readCatalogGraph(): Promise<CatalogGraphRead> {
  const current = request<GraphWireDocument & { selected_catalog: NodeTypeCatalog | null }>(
    '/graph?include_catalog=true',
  ).then(({ selected_catalog, ...document }) => ({
    graph: fromWireDocument(document),
    selected: selected_catalog ?? null,
  }));
  catalogGraphInFlight = current;
  const clear = () => {
    if (catalogGraphInFlight === current) catalogGraphInFlight = undefined;
  };
  void current.then(clear, clear);
  return current;
}

/** The manager returns selected definitions from the same graph read and admission. */
export async function getGraphCatalogSnapshot(
  globalCatalog = getNodeTypes().catch(() => null),
): Promise<GraphCatalogSnapshot> {
  const [{ graph, selected }, global] = await Promise.all([readCatalogGraph(), globalCatalog]);
  return {
    graph,
    selected,
    global,
    reason: selected ? null : 'Selected definition catalog is unavailable.',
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
export function getNodeOptions(graph: NodeGraph, signal?: AbortSignal): Promise<NodeOptions> {
  const body = { schema_version: '0.1.0', graph: toWireGraph(graph) };
  return signal
    ? request('/catalog/node-options', 'POST', body, signal)
    : request('/catalog/node-options', 'POST', body);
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
    await request<GraphWireDocument>('/graph', 'PUT', {
      schema_version: '0.1.0',
      pool_name: poolName,
      revision,
    }),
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

/** Keep the shell's saved graph current without revalidating on every tab return. */
export function subscribeSavedGraph(
  listener: (document: { revision: string; graph: NodeGraph } | null) => void,
): () => void {
  let disposed = false;
  let request = 0;
  let savedRevision = '';
  let graphAvailable = false;
  let requestedRevision = '';
  let expectedRevision = '';
  let streamConnected = false;
  const refresh = async (): Promise<void> => {
    const current = ++request;
    try {
      const pending =
        !expectedRevision || expectedRevision === savedRevision ? catalogGraphInFlight : undefined;
      // A status event announcing a newer revision starts its own fresh graph read.
      const document = pending ? (await pending).graph : await getNodeGraph();
      if (!disposed && current === request) {
        graphAvailable = true;
        savedRevision = document.revision;
        requestedRevision = document.revision;
        listener({ revision: document.revision, graph: document.graph });
      }
    } catch {
      if (!disposed && current === request) {
        graphAvailable = false;
        requestedRevision = '';
        listener(null);
      }
    }
  };
  void refresh();
  const unsubscribe = subscribeRuntimeStatus((snapshot) => {
    streamConnected = snapshot !== null;
    const revision = snapshot?.process_status.saved_revision;
    if (revision) expectedRevision = revision;
    if (revision && revision !== savedRevision && revision !== requestedRevision) {
      requestedRevision = revision;
      void refresh();
    }
  });
  const needsRefresh = (): boolean =>
    !streamConnected || (!!expectedRevision && expectedRevision !== savedRevision);
  const timer = window.setInterval(() => {
    if (document.visibilityState === 'visible' && needsRefresh()) void refresh();
  }, 30_000);
  const onVisible = (): void => {
    if (
      document.visibilityState === 'visible' &&
      (!graphAvailable || (!!expectedRevision && expectedRevision !== savedRevision))
    )
      void refresh();
  };
  document.addEventListener('visibilitychange', onVisible);
  return () => {
    disposed = true;
    unsubscribe();
    window.clearInterval(timer);
    document.removeEventListener('visibilitychange', onVisible);
  };
}
