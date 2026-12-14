import { nodeInputPointers } from '@/services/isos/node-path';
import {
  type DataTypeDefinition,
  type NodeGraphDiagnostic,
  type PortDefinition,
  type NodeGraph,
  type NodeSource,
  type ValidatedEdge,
} from '@/services/isos/node-graph';
import { type GraphNode, inputSources, nodeSlot, portInput } from './node-graph-edits';

export interface EdgePorts {
  source: string;
  target: string;
  sourceHandle?: string | null;
  targetHandle?: string | null;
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
  const sourceName = edge.sourceHandle?.replace(/^out:/, '') || '';
  const targetName = edge.targetHandle?.replace(/^in:/, '') || '';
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
  const port = edge.targetHandle?.replace(/^in:/, '');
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

/** Owner edge records can share an input path. Resolve the exact pair of ports. */
export function validatedSource(
  edges: ValidatedEdge[],
  target: string,
  input: string,
  source: Pick<NodeSource, 'node' | 'output'>,
): ValidatedEdge | undefined {
  return edges.find(
    (edge) =>
      edge.target === target &&
      edge.input === input &&
      edge.source === source.node &&
      edge.output === source.output,
  );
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
  return Number.isInteger(value) && value >= -20 && value <= 19 ? value : null;
}

export function parseFrequency(raw: string): number | null | undefined {
  if (!raw.trim()) return undefined;
  const value = Number(raw.trim());
  return Number.isFinite(value) && value > 0 ? value : null;
}

/** Copy only the addressed source. Preserve its shape, siblings, and unknown fields. */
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
