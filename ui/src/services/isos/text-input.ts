import { IsosApiError, request } from './api-client';
import type { TextInput } from '../../../../contract/isos/client/text-input.v0.1';
export async function sendTextInput(input: TextInput, signal?: AbortSignal): Promise<Record<string, unknown>> {
  if (new TextEncoder().encode(JSON.stringify(input)).length > 65_536) {
    throw new IsosApiError('Text input exceeds the 65536-byte request limit.', 413);
  }
  let reply: Record<string, unknown>;
  try { reply = await request<Record<string, unknown>>('/nodes/text', 'POST', input, signal); }
  catch (error) {
    if (error instanceof IsosApiError && error.code === 'text_input_rejected' && error.details && typeof error.details === 'object' && 'reason' in error.details && typeof error.details.reason === 'string') {
      throw new IsosApiError(`${error.message}: ${error.details.reason}`, error.status, error.code, error.correlationId, error.details);
    }
    throw error;
  }
  if (reply.run_id !== input.run_id || reply.revision !== input.active_revision) throw new Error('Text response belongs to a different run.');
  if (reply.event_id !== input.event_id) throw new Error('Text response belongs to a different event.');
  return reply;
}
