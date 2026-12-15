import {
  nodeInputPointers,
  type DataTypeDefinition,
  type NodeGraphDiagnostic,
  type PortDefinition,
  type NodeGraph,
  type NodeSource,
} from '@/services/isos/node-graph';
import { type GraphNode, inputSources, nodeSlot, portInput } from './node-graph-edits';

export interface EdgePorts {
  source: string;
  target: string;
  outputPort?: string | null;
  inputPort?: string | null;
  inputIndex?: number;
  inputCount?: number;
}
export interface EdgeContracts {
  sourceType: string;
  targetType: string;
  sourcePort?: PortDefinition;
  targetPort?: PortDefinition;
  sourceIdl?: DataTypeDefinition;
  targetIdl?: DataTypeDefinition;
}

/** Resolve both catalog ends; mismatched graph declarations stay visible for diagnosis. */
export function edgeContracts(
  entries: GraphNode[],
  edge: EdgePorts,
  types: DataTypeDefinition[],
): EdgeContracts {
  const sourceName = edge.outputPort || '';
  const targetName = edge.inputPort || '';
  const sourcePort = entries
    .find((entry) => entry.path === edge.source)
    ?.definition?.outputs.find((port) => port.name === sourceName);
  const targetPort = entries
    .find((entry) => entry.path === edge.target)
    ?.definition?.inputs.find((port) => port.name === targetName);
  const sourceType = sourcePort?.data_type || '';
  const targetType = targetPort?.data_type || '';
  const find = (name: string): DataTypeDefinition | undefined =>
    types.find((item) => item.id === name || item.id.split('@')[0] === name);
  return {
    sourceType,
    targetType,
    sourcePort,
    targetPort,
    sourceIdl: find(sourceType),
    targetIdl: find(targetType),
  };
}

/** Match an IsOS input diagnostic to its destination port, never to live health. */
export function edgeInputDiagnostics(
  edge: EdgePorts,
  diagnostics: NodeGraphDiagnostic[],
): NodeGraphDiagnostic[] {
  const port = edge.inputPort;
  if (!port) return [];
  const prefixes = nodeInputPointers(edge.target, port);
  return diagnostics.filter(({ path }) => {
    const pointer = path.startsWith('/')
      ? path
      : `/${path.replace(/\[(\d+)\]/g, '/$1').replace(/[.]/g, '/')}`;
    const prefix = prefixes.find(
      (prefix) => pointer === prefix || pointer.startsWith(`${prefix}/`),
    );
    if (!prefix) return false;
    const suffix = pointer.slice(prefix.length).replace(/^\/sources(?=\/|$)/, '');
    const sourceIndex = /^\/(\d+)(?:\/|$)/.exec(suffix)?.[1];
    return sourceIndex === undefined
      ? (edge.inputCount ?? 1) === 1
      : Number(sourceIndex) === (edge.inputIndex ?? 0);
  });
}

export function edgeSource(
  graph: NodeGraph,
  target: string,
  input: string,
  index: number,
): { source: NodeSource; array: boolean } | null {
  const slot = nodeSlot(graph, target);
  const raw = slot?.nodes[slot.id]?.inputs?.[input];
  if (!raw) return null;
  const source = inputSources(raw)[index];
  return source ? { source, array: Array.isArray(portInput(raw).sources) } : null;
}

export function parsePriority(raw: string): number | null {
  if (!/^-?\d+$/.test(raw.trim())) return null;
  const value = Number(raw.trim());
  return Number.isSafeInteger(value) ? value : null;
}

export function updateEdgeQos(
  graph: NodeGraph,
  target: string,
  input: string,
  index: number,
  change: { priority?: number },
): NodeGraph {
  const next = structuredClone(graph);
  const slot = nodeSlot(next, target);
  const node = slot?.nodes[slot.id];
  const raw = node?.inputs?.[input];
  if (!node?.inputs || !raw) return graph;
  const list = inputSources(raw);
  const source = list[index];
  if (!source) return graph;
  if (change.priority !== undefined) source.priority = change.priority;
  node.inputs[input] =
    'sources' in raw
      ? { ...raw, sources: Array.isArray(raw.sources) ? list : source }
      : Array.isArray(raw)
        ? list
        : source;
  return next;
}
