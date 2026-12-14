import type {
  ButtonActivation,
  ButtonActivationResult,
  ButtonResultQuery,
} from '../../../../contract/isos/client/isos.v0.1.9';
export type {
  ButtonActivation,
  ButtonActivationResult,
  ButtonResultQuery,
} from '../../../../contract/isos/client/isos.v0.1.9';
import { request } from './api-client';

function decodeButtonResult(value: unknown, eventId: string): ButtonActivationResult {
  if (!value || typeof value !== 'object' || Array.isArray(value))
    throw new Error('IsOS returned an invalid button result.');
  const result = value as Record<string, unknown>;
  if (
    result.event_id !== eventId ||
    typeof result.command_id !== 'string' ||
    !result.command_id ||
    !['accepted', 'running', 'succeeded', 'failed', 'cancelled', 'outcome_unknown'].includes(
      String(result.status),
    ) ||
    (result.status === 'succeeded' &&
      (!Array.isArray(result.joint_positions_rad) ||
        result.joint_positions_rad.length !== 6 ||
        !result.joint_positions_rad.every(
          (joint) => typeof joint === 'number' && Number.isFinite(joint),
        )))
  ) {
    throw new Error('IsOS returned an invalid or uncorrelated button result.');
  }
  return result as unknown as ButtonActivationResult;
}

export async function sendButtonActivation(
  input: ButtonActivation,
): Promise<ButtonActivationResult> {
  return decodeButtonResult(
    await request<unknown>('/nodes/events', 'POST', input),
    input.payload.event_id,
  );
}

export async function getButtonActivationResult(
  query: ButtonResultQuery,
  signal?: AbortSignal,
): Promise<ButtonActivationResult> {
  return decodeButtonResult(
    await request<unknown>('/nodes/events/result', 'POST', query, signal),
    query.event_id,
  );
}
