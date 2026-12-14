import {
  catalogTypeKey,
  type ConnectionPreviewResult,
  type DesiredRate,
  type DataTypeDefinition,
  type EosPoolDefinition,
  type PortDefinition,
  type InputBinding,
  type NodeGraph,
  type NodeInstance,
  type NodeSource,
  type NodeTypeDefinition,
} from '../../services/isos/node-graph';

export function isMultiDispatcher(type: string): boolean {
  return type === 'eos.dispatcher.parts.control_event@v0.2';
}

export interface GraphNode {
  path: string;
  node: NodeInstance;
  definition?: NodeTypeDefinition;
}
export interface PartBinding {
  hardware_node: string;
  hardware_input: string;
  input_mode?: 'direct' | 'delta';
  directions?: Record<string, 1 | -1>;
}
export interface DispatcherPart extends PartBinding {
  port: string;
}
export const poolWriterType = 'eos.pool.ingest.writer@v0.2';
export const partNodeType = 'eos.dispatcher.parts.part@v0.2';
export function dispatcherBindings(entry: GraphNode): DispatcherPart[] {
  if (entry.node.node_type === partNodeType)
    return [
      {
        port: 'command',
        hardware_node: String(entry.node.settings?.hardware_node || ''),
        hardware_input: String(entry.node.settings?.hardware_input || ''),
        input_mode: entry.node.settings?.input_mode as PartBinding['input_mode'],
        directions: entry.node.settings?.directions as PartBinding['directions'],
      },
    ];
  return isMultiDispatcher(entry.node.node_type) && Array.isArray(entry.node.settings?.parts)
    ? (entry.node.settings.parts as DispatcherPart[])
    : [];
}
export function sameEosInstance(left: string, right: string): boolean {
  const scope = (path: string): string => canonicalNodePath(path).split('/').slice(0, -3).join('/');
  return scope(left) === scope(right) && scope(left).startsWith('eos');
}
/** Start a package draft without inheriting the built-in demo's execution chain. */
export function packageGraphDraft(
  starter: NodeGraph = {
    version: '0.2.2',
    requirements: { isos_min_inclusive: '0.2.2', isos_max_exclusive: '0.2.3', packages: {} },
    robot: { id: 'default', name: 'Robot' },
    eos_instances: { primary: {} },
    cores: { isos: { layers: {} }, ei: { layers: {} }, 'eos/primary': { layers: {} } },
  },
): NodeGraph {
  return {
    ...starter,
    ...(starter.eos_instances
      ? {
          eos_instances: Object.fromEntries(
            Object.entries(starter.eos_instances).map(([id, { pools: _pools, ...instance }]) => [
              id,
              instance,
            ]),
          ),
        }
      : {}),
    cores: Object.fromEntries(
      Object.entries(starter.cores).map(([core]) => [core, { layers: {} }]),
    ),
  };
}
export function addableTypes(types: NodeTypeDefinition[]): NodeTypeDefinition[] {
  return types.filter((type) => !type.deprecated);
}
export const nodeIdPattern = /^[a-z][a-z0-9_-]{0,47}$/;

/** Normalize node paths to the four-segment graph form. */
export function canonicalNodePath(path: string): string {
  const parts = path.split('/');
  if (
    parts.length === 8 &&
    parts[0] === 'cores' &&
    parts[2] === 'layers' &&
    parts[4] === 'groups' &&
    parts[6] === 'nodes'
  )
    return `${parts[1]}/${parts[3]}/${parts[5]}/${parts[7]}`;
  return path;
}
export function sameNodePath(left: string, right: string): boolean {
  return canonicalNodePath(left) === canonicalNodePath(right);
}
export function portInput(source: InputBinding): {
  sources: NodeSource | NodeSource[];
  desired_rate_hz?: DesiredRate;
} {
  return !Array.isArray(source) && 'sources' in source
    ? (source as { sources: NodeSource | NodeSource[]; desired_rate_hz?: DesiredRate })
    : { sources: source as NodeSource | NodeSource[] };
}
export function inputSources(source: InputBinding): NodeSource[] {
  const raw = portInput(source).sources;
  return Array.isArray(raw) ? raw : [raw];
}
function replaceSources(binding: InputBinding, sources: NodeSource[]): InputBinding {
  const raw = portInput(binding).sources;
  const next = Array.isArray(raw) ? sources : sources[0];
  return 'sources' in binding ? { ...binding, sources: next } : next;
}
export function updateDesiredRate(
  graph: NodeGraph,
  target: string,
  input: string,
  rate: DesiredRate,
): NodeGraph {
  const next = graphCopy(graph);
  const slot = nodeSlot(next, target);
  const node = slot?.nodes[slot.id];
  const current = node?.inputs?.[input];
  if (!node?.inputs || !current) return graph;
  node.inputs[input] = {
    sources: portInput(current).sources,
    ...(Object.keys(rate).length ? { desired_rate_hz: rate } : {}),
  };
  return next;
}

/** Choose a stable type-and-index default without colliding with any graph node. */
export function nextNodeId(graph: NodeGraph, definition: NodeTypeDefinition): string {
  const hardware =
    definition.core === 'eos' &&
    definition.layer === 'hardware' &&
    definition.lifecycle === 'adapter';
  const type = hardware
    ? definition.kind === 'manipulator'
      ? 'arm'
      : definition.kind
    : definition.id
        .split('@')[0]
        .split('.')
        .pop()
        ?.replace(/[^a-z0-9-]/g, '-') || 'node';
  const used = new Set(graphNodes(graph, []).map((entry) => entry.node.id));
  for (let index = hardware ? 0 : 1; index < 100000; index += 1) {
    const suffix = `${hardware ? '-' : '_'}${index}`;
    const candidate = `${type.slice(0, 48 - suffix.length)}${suffix}`;
    if (!used.has(candidate)) return candidate;
  }
  throw new Error('No available node ID.');
}

export function nodePath(
  definition: Pick<NodeTypeDefinition, 'core' | 'layer' | 'group'>,
  id: string,
  eosInstance?: string,
): string {
  return `${definition.core}${definition.core === 'eos' && eosInstance ? `/${eosInstance}` : ''}/${definition.layer}/${definition.group}/${id}`;
}

export function graphNodes(graph: NodeGraph, types: NodeTypeDefinition[]): GraphNode[] {
  const definitions = new Map(types.map((type) => [catalogTypeKey(type), type]));
  const entries = Object.entries(graph.cores).flatMap(([coreId, core]) =>
    Object.entries(core.layers).flatMap(([layerId, layer]) =>
      Object.entries(layer.groups).flatMap(([groupId, group]) =>
        Object.entries(group.nodes).map(([id, node]) => ({
          path: `${coreId}/${layerId}/${groupId}/${id}`,
          node,
          definition: definitions.get(
            catalogTypeKey({
              core: coreId.split('/')[0],
              layer: layerId,
              group: groupId,
              id: node.node_type,
              package: node.package,
            }),
          ),
        })),
      ),
    ),
  );
  const byPath = new Map(entries.map((entry) => [entry.path, entry]));
  const writerPort = (entry: GraphNode, seen = new Set<string>()): PortDefinition | undefined => {
    if (seen.has(entry.path)) return;
    seen.add(entry.path);
    const bindings = entry.node.inputs || {};
    if (Object.keys(bindings).length !== 1 || !bindings.data) return;
    const sources = inputSources(bindings.data);
    if (sources.length !== 1 || !sameEosInstance(entry.path, sources[0].node)) return;
    const source = byPath.get(canonicalNodePath(sources[0].node));
    if (!source) return;
    const port =
      source.node.node_type === poolWriterType && sources[0].output === 'data'
        ? writerPort(source, seen)
        : source.definition?.outputs.find((port) => port.name === sources[0].output);
    if (
      !port ||
      !['image', 'observation', 'state', 'event'].includes(port.data_class || '') ||
      port.transport !== 'in_process' ||
      port.delivery_mode === 'declaration' ||
      !port.contract
    )
      return;
    return { ...port, name: 'data', required: true, cardinality: 'one' };
  };
  return entries.map((entry) => {
    if (entry.definition && entry.node.node_type === poolWriterType) {
      const port = writerPort(entry);
      return {
        ...entry,
        definition: {
          ...entry.definition,
          inputs: port
            ? [port]
            : [{ name: 'data', data_type: '', required: true, cardinality: 'one' as const }],
          outputs: port ? [{ ...port, required: false }] : [],
        },
      };
    }
    if (
      !entry.definition ||
      !(isMultiDispatcher(entry.node.node_type) || entry.node.node_type === partNodeType)
    )
      return entry;
    const bindings = dispatcherBindings(entry);
    const outputs = bindings.flatMap((part) => {
      const hardware = byPath.get(canonicalNodePath(part.hardware_node));
      const command = sameEosInstance(entry.path, part.hardware_node)
        ? hardware?.definition?.inputs.find(
            (port) => port.name === part.hardware_input && port.data_class === 'command',
          )
        : undefined;
      return command ? [{ ...command, name: part.port, required: false }] : [];
    });
    const inputs = outputs.map((port) => {
      const part = bindings.find((binding) => binding.port === port.name);
      return part?.input_mode === 'delta'
        ? {
            ...port,
            data_type: 'joint_delta_command@v0.2',
            contract: { owner: 'isos', id: 'joint_delta_command@v0.2', version: '1.0' },
          }
        : port;
    });
    const merge = (declared: PortDefinition[], derived: PortDefinition[]): PortDefinition[] => [
      ...declared.filter((port) => !derived.some((item) => item.name === port.name)),
      ...derived,
    ];
    return {
      ...entry,
      definition: {
        ...entry.definition,
        inputs: merge(entry.definition.inputs, inputs),
        outputs: merge(entry.definition.outputs, outputs),
      },
    };
  });
}

/** Package previews may add nodes but must never remove existing graph nodes. */
export function removedNodePaths(current: NodeGraph, preview: NodeGraph): string[] {
  const nextPaths = new Set(graphNodes(preview, []).map((entry) => entry.path));
  return graphNodes(current, [])
    .map((entry) => entry.path)
    .filter((path) => !nextPaths.has(path));
}

function graphCopy(graph: NodeGraph): NodeGraph {
  return structuredClone(graph);
}

function nodeSlot(
  graph: NodeGraph,
  path: string,
): { nodes: Record<string, NodeInstance>; id: string } | undefined {
  const parts = canonicalNodePath(path).split('/');
  if (parts.length !== 4 && (parts.length !== 5 || parts[0] !== 'eos')) return;
  const [core, layer, group, id] =
    parts.length === 5 ? [`eos/${parts[1]}`, parts[2], parts[3], parts[4]] : parts;
  const nodes = graph.cores[core]?.layers[layer]?.groups[group]?.nodes;
  return nodes ? { nodes, id } : undefined;
}

export function makeNode(id: string, definition: NodeTypeDefinition): NodeInstance {
  const node: NodeInstance = { id, node_type: definition.id, label: id, description: '' };
  if (definition.package) node.package = { ...definition.package };
  // Target types receive required values from the operator or a verified node set.
  if (definition.id.endsWith('@v0.2')) return node;
  node.capabilities = [];
  node.settings = {};
  node.inputs = {};
  if (definition.lifecycle === 'adapter') {
    node.frame_id = `${id}_frame`;
    node.adapter = { type: 'mock-cxx' };
    node.health_timing = { poll_interval_ms: 100, stale_after_ms: 500 };
    node.observation = {
      max_rate_hz: 30,
      max_payload_bytes: definition.kind === 'camera' ? 8388608 : 4096,
    };
    node.capabilities = definition.kind === 'camera' ? ['rgb8'] : [definition.capabilities[0]];
    if (definition.kind === 'manipulator') node.joint_names = ['joint1'];
    if (definition.kind === 'base')
      node.movement = {
        modes: ['body_velocity'],
        limits: {
          max_linear_m_s: 1,
          max_angular_rad_s: 1,
          max_velocity_lease_ms: 500,
          max_translation_m: 5,
          max_rotation_rad: 3.14,
        },
      };
    if (definition.kind === 'manipulator')
      node.movement = {
        modes: ['joint_positions'],
        limits: {
          max_joint_position_rad: 3.14,
          max_joint_speed_rad_s: 1,
          max_end_effector_speed_m_s: 0.2,
          max_end_effector_translation_m: 1,
        },
      };
  }
  return node;
}

export function eosNodeInstance(graph: NodeGraph): string {
  const instances = Object.keys(graph.eos_instances || {});
  if (instances.length > 1) throw new Error('This graph declares more than one EOS instance.');
  return instances[0] ?? 'primary';
}

export function addNode(
  graph: NodeGraph,
  definition: NodeTypeDefinition,
  id: string,
  eosInstance?: string,
): NodeGraph {
  if (!nodeIdPattern.test(id)) throw new Error('Invalid node ID.');
  const selectedInstance =
    definition.core === 'eos' ? (eosInstance ?? eosNodeInstance(graph)) : undefined;
  if (selectedInstance && eosInstance && !(selectedInstance in (graph.eos_instances || {})))
    throw new Error('Choose an EOS instance.');
  if (
    graphNodes(graph, []).some((entry) => entry.path === nodePath(definition, id, selectedInstance))
  )
    throw new Error('A node with this ID already exists in this group.');
  const next = graphCopy(graph);
  if (selectedInstance) (next.eos_instances ??= {})[selectedInstance] ??= {};
  const core = (next.cores[
    definition.core === 'eos' && selectedInstance ? `eos/${selectedInstance}` : definition.core
  ] ||= { layers: {} });
  const layer = (core.layers[definition.layer] ||= { groups: {} });
  const group = (layer.groups[definition.group] ||= { nodes: {} });
  group.nodes[id] = makeNode(id, definition);
  return next;
}

export function updateNode(
  graph: NodeGraph,
  path: string,
  update: Partial<NodeInstance>,
): NodeGraph {
  const next = graphCopy(graph);
  const slot = nodeSlot(next, path);
  if (!slot || !slot.nodes[slot.id]) return graph;
  slot.nodes[slot.id] = {
    ...slot.nodes[slot.id],
    ...update,
    id: slot.id,
    node_type: slot.nodes[slot.id].node_type,
  };
  return next;
}

/** Validate ownership before changing bindings, then update both ends atomically. */
function applyDispatcherBindings(
  graph: NodeGraph,
  dispatcherPath: string,
  parts: DispatcherPart[],
  types: NodeTypeDefinition[],
): NodeGraph {
  const entries = graphNodes(graph, types);
  const selected = entries.find((entry) => sameNodePath(entry.path, dispatcherPath));
  if (
    !selected ||
    !(isMultiDispatcher(selected.node.node_type) || selected.node.node_type === partNodeType)
  )
    return graph;
  const oldParts = dispatcherBindings(selected);
  const oldHardwareInputs = new Map(
    oldParts.flatMap((part) => {
      const hardware = entries.find((entry) => sameNodePath(entry.path, part.hardware_node));
      const input = hardware?.node.inputs?.[part.hardware_input];
      return input
        ? [[`${canonicalNodePath(part.hardware_node)}:${part.hardware_input}`, input] as const]
        : [];
    }),
  );
  const claimed = new Set(
    entries
      .filter((entry) => !sameNodePath(entry.path, dispatcherPath))
      .flatMap(dispatcherBindings)
      .map((part) => canonicalNodePath(part.hardware_node)),
  );
  const used = new Set<string>();
  for (const part of parts) {
    if (selected.node.node_type !== partNodeType && ['request', 'receipt'].includes(part.port))
      throw new Error('Request and receipt are reserved Dispatcher control ports.');
    if (!part.hardware_node) continue;
    const path = canonicalNodePath(part.hardware_node);
    const hardware = entries.find((entry) => entry.path === path);
    if (!sameEosInstance(dispatcherPath, path) || !hardware || !path.includes('/hardware/'))
      throw new Error('Choose hardware in the same EOS instance.');
    if (claimed.has(path) || used.has(path))
      throw new Error('Hardware already belongs to another part.');
    used.add(path);
    if (part.input_mode && !['direct', 'delta'].includes(part.input_mode))
      throw new Error('Unsupported part input mode.');
    if (Object.values(part.directions || {}).some((value) => value !== 1 && value !== -1))
      throw new Error('Directions must be +1 or -1.');
    const command = hardware.definition?.inputs.find(
      (port) => port.name === part.hardware_input && port.data_class === 'command',
    );
    if (types.length && !command) throw new Error('Choose a hardware command input.');
    if (
      (part.input_mode === 'delta' || Object.keys(part.directions || {}).length > 0) &&
      (hardware.node.node_type !== 'eos.hardware.mock.arm@v0.2' ||
        !!hardware.node.package ||
        command?.data_type !== 'joint_position_command@v0.2')
    )
      throw new Error('Delta and direction conversion require mock-arm joint-position hardware.');
    const occupied = hardware.node.inputs?.[part.hardware_input];
    if (
      occupied &&
      inputSources(occupied).some((source) => !sameNodePath(source.node, dispatcherPath))
    )
      throw new Error('Hardware command input already has a provider.');
  }
  const next = graphCopy(graph);
  const slot = nodeSlot(next, dispatcherPath)!;
  const dispatcher = slot.nodes[slot.id];
  for (const part of oldParts) {
    const hardwareSlot = nodeSlot(next, part.hardware_node);
    const hardware = hardwareSlot?.nodes[hardwareSlot.id];
    const binding = hardware?.inputs?.[part.hardware_input];
    if (
      binding &&
      inputSources(binding).some(
        (source) => sameNodePath(source.node, dispatcherPath) && source.output === part.port,
      )
    )
      delete hardware?.inputs?.[part.hardware_input];
  }
  const previousInputs = dispatcher.inputs || {};
  dispatcher.settings =
    selected.node.node_type === partNodeType
      ? { ...dispatcher.settings, ...parts[0] }
      : { ...dispatcher.settings, parts };
  if (selected.node.node_type === partNodeType) delete dispatcher.settings.port;
  dispatcher.inputs = {
    ...(selected.node.node_type !== partNodeType && previousInputs.request
      ? { request: previousInputs.request }
      : {}),
    ...Object.fromEntries(
      parts.flatMap((part) => {
        // Preserve a connection only when its exact hardware binding and input mode survive.
        const previous = oldParts.find(
          (old) =>
            sameNodePath(old.hardware_node, part.hardware_node) &&
            old.hardware_input === part.hardware_input &&
            (old.input_mode || 'direct') === (part.input_mode || 'direct'),
        );
        const source = previous && previousInputs[previous.port];
        return source ? [[part.port, source]] : [];
      }),
    ),
  };
  for (const part of parts) {
    const hardwareSlot = nodeSlot(next, part.hardware_node);
    const hardware = hardwareSlot?.nodes[hardwareSlot.id];
    if (hardware) {
      const previous = oldHardwareInputs.get(
        `${canonicalNodePath(part.hardware_node)}:${part.hardware_input}`,
      );
      const route = previous
        ? replaceSources(
            previous,
            inputSources(previous).map((source) => ({ ...source, output: part.port })),
          )
        : { node: canonicalNodePath(dispatcherPath), output: part.port };
      hardware.inputs = { ...hardware.inputs, [part.hardware_input]: route };
    }
  }
  return next;
}
export function setDispatcherParts(
  graph: NodeGraph,
  dispatcherPath: string,
  parts: DispatcherPart[],
  types: NodeTypeDefinition[] = [],
): NodeGraph {
  return applyDispatcherBindings(graph, dispatcherPath, parts, types);
}
export function setPartBinding(
  graph: NodeGraph,
  dispatcherPath: string,
  binding: PartBinding,
  types: NodeTypeDefinition[],
): NodeGraph {
  return applyDispatcherBindings(graph, dispatcherPath, [{ ...binding, port: 'command' }], types);
}

export function removeNode(graph: NodeGraph, path: string): NodeGraph {
  const next = graphCopy(graph);
  const slot = nodeSlot(next, path);
  if (!slot || !slot.nodes[slot.id]) return graph;
  delete slot.nodes[slot.id];
  for (const instance of Object.values(next.eos_instances || {}))
    for (const [id, pool] of Object.entries(instance.pools || {}))
      if (sameNodePath(pool.source_node, path)) {
        delete instance.pools![id];
        for (const reader of graphNodes(next, []))
          if (sameEosInstance(reader.path, path))
            for (const [resource, binding] of Object.entries(reader.node.resources || {}))
              if (binding.pool === id) delete reader.node.resources![resource];
      }
  for (const entry of graphNodes(next, [])) {
    entry.node.inputs = Object.fromEntries(
      Object.entries(entry.node.inputs || {}).flatMap(([input, source]) => {
        const remaining = inputSources(source).filter((item) => !sameNodePath(item.node, path));
        return remaining.length ? [[input, replaceSources(source, remaining)]] : [];
      }),
    );
    if (
      entry.node.node_type === partNodeType &&
      typeof entry.node.settings?.hardware_node === 'string' &&
      sameNodePath(entry.node.settings.hardware_node, path)
    ) {
      entry.node.settings = {
        ...entry.node.settings,
        hardware_node: '',
        hardware_input: '',
        directions: {},
      };
      entry.node.inputs = {};
    }
    entry.node.references = entry.node.references?.filter(
      (reference) => !sameNodePath(reference, path),
    );
    if (entry.node.service_bindings)
      entry.node.service_bindings = Object.fromEntries(
        Object.entries(entry.node.service_bindings).filter(
          ([, binding]) => !binding.node || !sameNodePath(binding.node, path),
        ),
      );
    if (isMultiDispatcher(entry.node.node_type) && Array.isArray(entry.node.settings?.parts)) {
      entry.node.settings.parts = entry.node.settings.parts.filter(
        (part: unknown) =>
          !!part &&
          typeof part === 'object' &&
          !sameNodePath((part as { hardware_node?: string }).hardware_node || '', path),
      );
    }
  }
  const parts = canonicalNodePath(path).split('/');
  const [coreId, layerId, groupId] =
    parts.length === 5 ? [`eos/${parts[1]}`, parts[2], parts[3]] : parts;
  const core = next.cores[coreId];
  const layer = core.layers[layerId];
  const group = layer.groups[groupId];
  if (!Object.keys(group.nodes).length) delete layer.groups[groupId];
  if (!Object.keys(layer.groups).length) delete core.layers[layerId];
  // Core identity is part of the graph even when its last node is removed.
  return next;
}

export function renameNode(graph: NodeGraph, path: string, id: string): NodeGraph {
  if (!nodeIdPattern.test(id)) throw new Error('Invalid node ID.');
  const next = graphCopy(graph);
  const slot = nodeSlot(next, path);
  if (!slot || !slot.nodes[slot.id]) return graph;
  if (slot.nodes[id] && id !== slot.id)
    throw new Error('A node with this ID already exists in this group.');
  const old = slot.nodes[slot.id];
  delete slot.nodes[slot.id];
  slot.nodes[id] = { ...old, id };
  const newPath = `${canonicalNodePath(path).slice(0, canonicalNodePath(path).lastIndexOf('/') + 1)}${id}`;
  for (const instance of Object.values(next.eos_instances || {}))
    for (const pool of Object.values(instance.pools || {}))
      if (sameNodePath(pool.source_node, path)) pool.source_node = newPath;
  for (const entry of graphNodes(next, [])) {
    for (const value of Object.values(entry.node.inputs || {}))
      for (const source of inputSources(value))
        if (sameNodePath(source.node, path)) source.node = newPath;
    entry.node.references = entry.node.references?.map((reference) =>
      sameNodePath(reference, path) ? newPath : reference,
    );
    for (const binding of Object.values(entry.node.service_bindings || {}))
      if (binding.node && sameNodePath(binding.node, path)) binding.node = newPath;
    if (isMultiDispatcher(entry.node.node_type) && Array.isArray(entry.node.settings?.parts)) {
      entry.node.settings.parts = entry.node.settings.parts.map((part: unknown) =>
        part &&
        typeof part === 'object' &&
        sameNodePath((part as { hardware_node?: string }).hardware_node || '', path)
          ? { ...part, hardware_node: newPath }
          : part,
      );
    }
    if (
      entry.node.node_type === partNodeType &&
      typeof entry.node.settings?.hardware_node === 'string' &&
      sameNodePath(entry.node.settings.hardware_node, path)
    )
      entry.node.settings = { ...entry.node.settings, hardware_node: newPath };
    if (
      entry.node.node_type === 'isos.eos_control.manual@v0.2' ||
      entry.node.node_type === 'isos.eos_control.primitive@v0.2'
    ) {
      if (
        typeof entry.node.settings?.target === 'string' &&
        sameNodePath(entry.node.settings.target, path)
      )
        entry.node.settings = { ...entry.node.settings, target: newPath };
    }
  }
  return next;
}

/** Local preview rules shared by drag hints and graph edits. The manager still admits the route. */
export function connectionPorts(
  provider: GraphNode,
  output: string,
  consumer: GraphNode,
  input: string,
) {
  if (sameNodePath(provider.path, consumer.path)) throw new Error('Choose two different nodes.');
  const outputPort = provider.definition?.outputs.find((port) => port.name === output);
  const outputType = outputPort?.data_type;
  const inputPort =
    consumer.node.node_type === poolWriterType &&
    input === 'data' &&
    outputPort &&
    sameEosInstance(provider.path, consumer.path) &&
    ['image', 'observation', 'state', 'event'].includes(outputPort.data_class || '') &&
    outputPort.transport === 'in_process' &&
    outputPort.delivery_mode !== 'declaration'
      ? { ...outputPort, name: 'data', cardinality: 'one' as const }
      : consumer.definition?.inputs.find((port) => port.name === input);
  const inputType = inputPort?.data_type;
  if (!outputType || !inputType || outputType !== inputType)
    throw new Error('Ports must have the same data type.');
  if ((outputPort?.transport || 'in_process') !== (inputPort.transport || 'in_process'))
    throw new Error('Ports must use the same transport or an explicit bridge node.');
  if (
    outputPort?.delivery_mode &&
    inputPort.delivery_mode &&
    outputPort.delivery_mode !== inputPort.delivery_mode
  )
    throw new Error('Ports must have the same delivery mode.');
  const declaration =
    outputPort?.delivery_mode === 'declaration' && inputPort.delivery_mode === 'declaration';
  if (declaration && (outputPort.transport !== 'none' || inputPort.transport !== 'none'))
    throw new Error('Static ports require the none channel.');
  if (
    !declaration &&
    (!outputPort?.contract ||
      !inputPort.contract ||
      outputPort.contract.owner !== inputPort.contract.owner ||
      outputPort.contract.id !== inputPort.contract.id ||
      outputPort.contract.version !== inputPort.contract.version)
  )
    throw new Error('Ports must have the same protocol contract.');
  if (
    provider.definition?.core !== consumer.definition?.core &&
    (outputPort?.transport || 'in_process') === 'in_process'
  )
    throw new Error('Cross-core edges need a declared transport and bridge.');
  const existing = consumer.node.inputs?.[input];
  if (existing && inputPort?.cardinality !== 'many')
    throw new Error('This input already has a provider.');
  if (
    existing &&
    inputSources(existing).some(
      (item) => sameNodePath(item.node, provider.path) && item.output === output,
    )
  )
    throw new Error('This connection already exists.');
  return { inputPort, existing };
}

export function connectNodes(
  graph: NodeGraph,
  types: NodeTypeDefinition[],
  providerPath: string,
  output: string,
  consumerPath: string,
  input: string,
): NodeGraph {
  const nodes = graphNodes(graph, types);
  const provider = nodes.find((entry) => sameNodePath(entry.path, providerPath));
  const consumer = nodes.find((entry) => sameNodePath(entry.path, consumerPath));
  if (!provider || !consumer) throw new Error('Choose two different nodes.');
  const { inputPort, existing } = connectionPorts(provider, output, consumer, input);
  const next = graphCopy(graph);
  const slot = nodeSlot(next, consumerPath)!;
  const target = slot.nodes[slot.id];
  const source: NodeSource = { node: canonicalNodePath(providerPath), output };
  target.inputs = {
    ...target.inputs,
    [input]:
      inputPort?.cardinality === 'many'
        ? existing
          ? replaceSources(existing, [...inputSources(existing), source])
          : [source]
        : source,
  };
  return next;
}

/** Only a matching edge in the authoritative IsOS result can authorize a live draft wire. */
export function admittedConnection(
  result: ConnectionPreviewResult,
  providerPath: string,
  output: string,
  consumerPath: string,
  input: string,
): boolean {
  const edge = result.edge;
  return (
    !!result.allowed &&
    !!edge &&
    sameNodePath(edge.source, providerPath) &&
    edge.output === output &&
    sameNodePath(edge.target, consumerPath) &&
    edge.input === input &&
    edge.route_class !== 'design_only'
  );
}

export function disconnectInput(
  graph: NodeGraph,
  consumerPath: string,
  input: string,
  providerPath?: string,
  output?: string,
): NodeGraph {
  const next = graphCopy(graph);
  const slot = nodeSlot(next, consumerPath);
  if (!slot || !slot.nodes[slot.id]?.inputs?.[input]) return graph;
  const current = slot.nodes[slot.id].inputs![input];
  if (providerPath) {
    const remaining = inputSources(current).filter(
      (item) => !(sameNodePath(item.node, providerPath) && (!output || item.output === output)),
    );
    if (remaining.length === inputSources(current).length) return graph;
    if (remaining.length) slot.nodes[slot.id].inputs![input] = replaceSources(current, remaining);
    else delete slot.nodes[slot.id].inputs![input];
  } else delete slot.nodes[slot.id].inputs![input];
  return next;
}

/** A primitive binding commands one device; changing its target rewires only that binding. */
export function bindPrimitiveTarget(
  graph: NodeGraph,
  types: NodeTypeDefinition[],
  bindingPath: string,
  targetPath: string,
): NodeGraph {
  const binding = graphNodes(graph, types).find((entry) => sameNodePath(entry.path, bindingPath));
  if (!binding || !binding.node.node_type.startsWith('isos.eos_dispatcher.primitive_'))
    throw new Error('Choose a primitive binding.');
  let next = graphCopy(graph);
  for (const entry of graphNodes(next, types)) {
    const value = entry.node.inputs?.command;
    if (value && inputSources(value).some((source) => sameNodePath(source.node, bindingPath)))
      next = disconnectInput(next, entry.path, 'command', bindingPath, 'command');
  }
  return targetPath
    ? connectNodes(next, types, bindingPath, 'command', targetPath, 'command')
    : next;
}

/** Pool destinations live exclusively in EOS resource declarations. */
export interface WriterPoolLimits {
  max_sample_bytes: number;
  capacity_bytes: number;
  pool_budget_bytes: number;
}
export function setWriterPool(
  graph: NodeGraph,
  path: string,
  poolId: string,
  types: NodeTypeDefinition[],
  dataTypes: DataTypeDefinition[],
  limits?: WriterPoolLimits,
): NodeGraph {
  if (!nodeIdPattern.test(poolId))
    throw new Error('Choose a valid pool ID in a robot-bound graph.');
  const entry = graphNodes(graph, types).find((entry) => sameNodePath(entry.path, path));
  const port = entry?.definition?.outputs.find((port) => port.name === 'data');
  const data = dataTypes.find((data) => data.id === port?.data_type);
  if (
    entry?.node.node_type !== poolWriterType ||
    !port ||
    !data ||
    !Number.isSafeInteger(data.max_payload_bytes) ||
    data.max_payload_bytes < 1
  )
    throw new Error('Connect a registered data source first.');
  const owner = path.split('/')[1];
  const instance = graph.eos_instances?.[owner];
  if (!instance) throw new Error('Missing EOS instance.');
  const existing = instance.pools?.[poolId];
  if (
    existing &&
    (!sameNodePath(existing.source_node, path) ||
      existing.source_port !== 'data' ||
      existing.type_id !== data.id)
  )
    throw new Error('Pool is already bound to another producer or type.');
  const next = graphCopy(graph);
  const target = next.eos_instances![owner];
  const pools = (target.pools ||= {});
  const kind: EosPoolDefinition['kind'] =
    data.id === 'image_frame@v0.2'
      ? 'vision'
      : data.id === 'point_cloud@v0.2'
        ? 'point_cloud'
        : ['observation', 'state'].includes(port.data_class || '')
          ? 'status'
          : 'custom';
  const sampleBytes =
    limits?.max_sample_bytes ?? existing?.max_sample_bytes ?? data.max_payload_bytes;
  const capacityBytes = limits?.capacity_bytes ?? existing?.capacity_bytes ?? sampleBytes * 2;
  const budgetBytes = limits?.pool_budget_bytes ?? target.pool_budget_bytes ?? 1024 * 1024 * 1024;
  if (
    ![sampleBytes, capacityBytes, budgetBytes].every(
      (value) => Number.isSafeInteger(value) && value > 0,
    ) ||
    capacityBytes < sampleBytes * 2 + (existing?.history?.max_bytes || 0) ||
    capacityBytes > budgetBytes
  )
    throw new Error(
      'Use finite positive byte limits; capacity must cover staging, latest and history within the EOS budget.',
    );
  if (data.id !== 'image_frame@v0.2' && sampleBytes > data.max_payload_bytes)
    throw new Error('Sample limit exceeds the registered payload bound.');
  pools[poolId] = {
    ...(existing || { kind, source_node: path, source_port: 'data', type_id: data.id }),
    max_sample_bytes: sampleBytes,
    capacity_bytes: capacityBytes,
  };
  if (limits) target.pool_budget_bytes = budgetBytes;
  return next;
}
