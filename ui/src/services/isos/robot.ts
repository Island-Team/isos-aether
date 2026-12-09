import { IsosApiError, request } from './api-client';
import type { RobotInput } from '../../../../contract/client/robot.v0.1';
import type { RobotEventInput } from '../../../../contract/client/robot.v0.2';
export async function robotInput(input: RobotInput | RobotEventInput, signal?: AbortSignal): Promise<Record<string, unknown>> {
  let reply: Record<string, unknown>;
  try { reply = await request<Record<string, unknown>>('/nodes/robot', 'POST', input, signal); }
  catch (error) {
    if (error instanceof IsosApiError && error.code === 'robot_input_rejected' && error.details && typeof error.details === 'object' && 'reason' in error.details && typeof error.details.reason === 'string') {
      throw new IsosApiError(`${error.message}: ${error.details.reason}`, error.status, error.code, error.correlationId, error.details);
    }
    throw error;
  }
  if (reply.run_id !== input.run_id || reply.revision !== input.active_revision) throw new Error('Robot response belongs to a different run.');
  if (input.schema_version === 2 && reply.event_id !== input.event_id) throw new Error('Robot response belongs to a different event.');
  return reply;
}
