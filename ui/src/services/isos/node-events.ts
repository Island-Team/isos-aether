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
import { IsosApiError, request } from './api-client';
import type { TextInput } from '../../../../contract/isos/client/text-input.v0.1';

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

/** Generate a root in the shared Foundation indexed identity format. */
export function newEventId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return `id1_${Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('')}`;
}

export async function sendTextInput(
  input: TextInput,
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  if (new TextEncoder().encode(JSON.stringify(input)).length > 65_536) {
    throw new IsosApiError('Text input exceeds the 65536-byte request limit.', 413);
  }
  let reply: Record<string, unknown>;
  try {
    reply = await request<Record<string, unknown>>('/nodes/text', 'POST', input, signal);
  } catch (error) {
    if (
      error instanceof IsosApiError &&
      error.code === 'text_input_rejected' &&
      error.details &&
      typeof error.details === 'object' &&
      'reason' in error.details &&
      typeof error.details.reason === 'string'
    ) {
      throw new IsosApiError(
        `${error.message}: ${error.details.reason}`,
        error.status,
        error.code,
        error.correlationId,
        error.details,
      );
    }
    throw error;
  }
  if (reply.run_id !== input.run_id || reply.revision !== input.active_revision)
    throw new Error('Text response belongs to a different run.');
  if (reply.event_id !== input.event_id)
    throw new Error('Text response belongs to a different event.');
  return reply;
}
