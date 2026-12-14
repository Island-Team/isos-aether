import { nodeInputPointers } from '@/services/isos/node-path';
import type { NodeGraph, NodeSource, ValidatedEdge } from '@/services/isos/node-graph';
import { inputSources, nodeSlot, portInput } from './node-graph-edits';

/** IsOS addresses an object source at the input and an array source at its index. */
export function validatedSource(
  edges: ValidatedEdge[],
  target: string,
  input: string,
  index: number,
  array: boolean,
  wrapped = false,
): ValidatedEdge | undefined {
  const suffix = `${wrapped ? '/sources' : ''}${array ? `/${index}` : ''}`;
  const pointers = nodeInputPointers(target, input).map((pointer) => pointer + suffix);
  return edges.find((edge) => pointers.includes(edge.path));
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
