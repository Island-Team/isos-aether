import { IsosApiError, request } from './api-client';
import type { RobotEventInput } from '../../../../contract/isos/client/robot.v0.2';
export async function robotInput(input: RobotEventInput, signal?: AbortSignal): Promise<Record<string, unknown>> {
  if (new TextEncoder().encode(JSON.stringify(input)).length > 65_536) {
    throw new IsosApiError('Robot input exceeds the 65536-byte request limit.', 413);
  }
  let reply: Record<string, unknown>;
  try { reply = await request<Record<string, unknown>>('/nodes/robot', 'POST', input, signal); }
  catch (error) {
    if (error instanceof IsosApiError && error.code === 'robot_input_rejected' && error.details && typeof error.details === 'object' && 'reason' in error.details && typeof error.details.reason === 'string') {
      throw new IsosApiError(`${error.message}: ${error.details.reason}`, error.status, error.code, error.correlationId, error.details);
    }
    throw error;
  }
  if (reply.run_id !== input.run_id || reply.revision !== input.active_revision) throw new Error('Robot response belongs to a different run.');
  if (reply.event_id !== input.event_id) throw new Error('Robot response belongs to a different event.');
  return reply;
}
