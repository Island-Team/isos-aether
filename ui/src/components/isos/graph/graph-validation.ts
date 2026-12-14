import {
  applyNodeGraph,
  validateNodeGraph,
  type NodeGraph,
  type NodeGraphDocument,
  type NodeGraphDiagnostic,
  type NodeGraphValidation,
} from '@/services/isos/node-graph';
import { IsosApiError, isRecord } from '@/services/isos/transport';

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
  draftKey: string,
  generation: number,
): boolean {
  return (
    !!stamp && validationResponseIsCurrent(stamp.generation, generation) && stamp.graph === draftKey
  );
}

export type CheckedApplyResult =
  | { state: 'stale' }
  | { state: 'rejected'; validation: NodeGraphValidation }
  | { state: 'applied'; name: string; document: NodeGraphDocument };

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

type SavedRevision = { name: string; revision: string };
type ApplyInput =
  | { saved: SavedRevision }
  | { draft: NodeGraph; checked?: boolean; save: () => Promise<SavedRevision | null> };

/** Apply owns admission. A draft Check only protects the write that precedes it. */
export async function applyGraphPlan(
  input: ApplyInput,
  current: () => boolean,
  onValidation: (validation: NodeGraphValidation) => void,
): Promise<CheckedApplyResult> {
  if (!current()) return { state: 'stale' };
  let saved: SavedRevision;
  if ('saved' in input) {
    saved = input.saved;
  } else {
    if (!input.checked) {
      const validation = await validateNodeGraph(input.draft);
      if (!current()) return { state: 'stale' };
      onValidation(validation);
      if (!validation.valid) return { state: 'rejected', validation };
    }
    const written = await input.save();
    if (!written || !current()) return { state: 'stale' };
    saved = written;
  }
  const document = await applyNodeGraph(saved.name, saved.revision);
  return { state: 'applied', name: saved.name, document };
}
