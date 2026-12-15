import { type NodeGraphDiagnostic, nodePathParts } from '@/services/isos/node-graph';
import { IsosApiError, isRecord } from '@/services/isos/transport';

export function graphApplyDiagnostics(error: unknown): NodeGraphDiagnostic[] {
  if (!(error instanceof IsosApiError) || !isRecord(error.details)) return [];
  const diagnostics = error.details.diagnostics;
  if (!Array.isArray(diagnostics)) return [];
  return diagnostics.filter(
    (item): item is NodeGraphDiagnostic =>
      isRecord(item) &&
      typeof item.path === 'string' &&
      typeof item.message === 'string' &&
      (item.code === undefined || typeof item.code === 'string'),
  );
}

export function diagnosticTargetsNode(diagnostic: NodeGraphDiagnostic, path: string): boolean {
  const escape = (segment: string) => segment.replace(/~/g, '~0').replace(/\//g, '~1');
  const parts = nodePathParts(path)?.map(escape);
  if (!parts) return false;
  const [core, layer, group, id] = parts;
  const prefixes = [
    `/nodes/${escape(path)}`,
    `/cores/${core}/layers/${layer}/groups/${group}/nodes/${id}`,
  ];
  return prefixes.some(
    (prefix) => diagnostic.path === prefix || diagnostic.path.startsWith(`${prefix}/`),
  );
}
