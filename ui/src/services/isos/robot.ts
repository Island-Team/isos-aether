import { request } from './api-client';
import type { RobotInput } from '../../../../contract/client/robot.v0.1';
export async function robotInput(input: RobotInput, signal?: AbortSignal): Promise<Record<string, unknown>> {
  const reply = await request<Record<string, unknown>>('/nodes/robot', 'POST', input, signal);
  if (reply.run_id !== input.run_id || reply.revision !== input.active_revision) throw new Error('Robot response belongs to a different run.');
  return reply;
}
