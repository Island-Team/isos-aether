import { nodeInputPointers } from '@/services/isos/node-path';
import type {
  DataTypeDefinition,
  NodeGraphDiagnostic,
  PortDefinition,
} from '@/services/isos/node-graph';
import { type GraphNode } from './node-graph-edits';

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
