import {
  applyNodeGraph,
  putGraphPoolEntry,
  validateNodeGraph,
  type NodeGraph,
  type NodeGraphDocument,
  type NodeGraphValidation,
} from '@/services/isos/node-graph';

/** A validation result belongs to one draft and one edit generation. */
export interface DraftValidationStamp {
  graph: string;
  generation: number;
}

export function draftValidationStamp(graph: unknown, generation: number): DraftValidationStamp {
  return { graph: JSON.stringify(graph), generation };
}

export function validationResponseIsCurrent(
  requestGeneration: number,
  currentGeneration: number,
): boolean {
  return requestGeneration === currentGeneration;
}

export function validationDisplayIsCurrent(
  stamp: DraftValidationStamp | null,
  graph: unknown,
  generation: number,
): boolean {
  return (
    !!stamp &&
    validationResponseIsCurrent(stamp.generation, generation) &&
    stamp.graph === JSON.stringify(graph)
  );
}

export type CheckedApplyResult =
  | { state: 'stale' }
  | { state: 'rejected'; validation: NodeGraphValidation }
  | { state: 'applied'; validation: NodeGraphValidation; document: NodeGraphDocument };

/** Keep the UI's draft fence between exact IsOS Validate and revision checked Apply. */
export async function validatedApply(
  graph: NodeGraph,
  poolName: string,
  poolRevision: string,
  current: () => boolean,
  onValidation: (validation: NodeGraphValidation) => void,
): Promise<CheckedApplyResult> {
  const validation = await validateNodeGraph(graph);
  if (!current()) return { state: 'stale' };
  onValidation(validation);
  if (!validation.valid) return { state: 'rejected', validation };
  const saved = await putGraphPoolEntry(poolName, poolRevision, graph);
  const document = await applyNodeGraph(poolName, saved.revision);
  return { state: 'applied', validation, document };
}
