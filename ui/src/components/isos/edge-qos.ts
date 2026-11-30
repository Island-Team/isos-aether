import type { NodeGraph, NodeSource, ValidatedEdge } from '@/services/isos/node-graph';
import { canonicalNodePath, inputSources, portInput } from './node-graph-edits';

const escapePointer = (value: string): string => value.replace(/~/g, '~0').replace(/\//g, '~1');

/** IsOS addresses an object source at the input and an array source at its index. */
export function sourcePointer(target: string, input: string, index: number, array: boolean, wrapped = false): string {
  const parts = canonicalNodePath(target).split('/');
  if (parts.length !== 4 && (parts.length !== 5 || parts[0] !== 'eos')) return '';
  const base = parts.length === 5
    ? `/nodes/${escapePointer(parts.join('/'))}/inputs/${escapePointer(input)}`
    : `/cores/${escapePointer(parts[0])}/layers/${escapePointer(parts[1])}/groups/${escapePointer(parts[2])}/nodes/${escapePointer(parts[3])}/inputs/${escapePointer(input)}`;
  const sourceBase = wrapped ? `${base}/sources` : base;
  return array ? `${sourceBase}/${index}` : sourceBase;
}

export function validatedSource(edges: ValidatedEdge[], target: string, input: string, index: number, array: boolean, wrapped = false): ValidatedEdge | undefined {
  const pointer = sourcePointer(target, input, index, array, wrapped);
  return edges.find((edge) => edge.path === pointer);
}

export function edgeSource(graph: NodeGraph, target: string, input: string, index: number): { source: NodeSource; array: boolean } | null {
  const parts = canonicalNodePath(target).split('/');
  const [core, layer, group, id] = parts.length === 5 && parts[0] === 'eos' ? [`eos/${parts[1]}`, parts[2], parts[3], parts[4]] : parts;
  const raw = graph.cores[core]?.layers[layer]?.groups[group]?.nodes[id]?.inputs?.[input];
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
export function updateEdgeQos(graph: NodeGraph, target: string, input: string, index: number, change: { priority?: number }): NodeGraph {
  const next = structuredClone(graph);
  const parts = canonicalNodePath(target).split('/');
  const [core, layer, group, id] = parts.length === 5 && parts[0] === 'eos' ? [`eos/${parts[1]}`, parts[2], parts[3], parts[4]] : parts;
  const node = next.cores[core]?.layers[layer]?.groups[group]?.nodes[id];
  const raw = node?.inputs?.[input];
  if (!node?.inputs || !raw) return graph;
  const list = inputSources(raw);
  const source = list[index];
  if (!source) return graph;
  if (change.priority !== undefined) source.priority = change.priority;
  node.inputs[input] = 'sources' in raw ? { ...raw, sources: Array.isArray(raw.sources) ? list : source } : Array.isArray(raw) ? list : source;
  return next;
}
