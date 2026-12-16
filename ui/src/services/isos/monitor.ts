import { isRecord } from './transport';
import type { ArmMonitorSnapshot } from '../../../../contract/isos/client/isos.v0.1.10';
export type {
  ArmMonitorObservation,
  ArmMonitorSnapshot,
} from '../../../../contract/isos/client/isos.v0.1.10';
import type { TextMonitorSnapshot } from '../../../../contract/isos/client/text-monitor.v0.2.0';
import type { ModelRequestTrace } from '../../../../contract/isos/client/model-request-trace.v0.1.0';
import type { ModelMonitorSnapshot } from '../../../../contract/isos/client/monitor.v0.2.0';
import { request } from './api-client';

export type ModelMonitorView = Omit<ModelMonitorSnapshot, 'monitors'> & {
  monitors: (ModelMonitorSnapshot['monitors'][number] & { request?: ModelRequestTrace | null })[];
};

let pendingModelSnapshot: Promise<ModelMonitorView> | undefined;

export function getModelMonitorSnapshot(
  trace?: { monitorPath: string; requestId: string },
  signal?: AbortSignal,
): Promise<ModelMonitorView> {
  if (trace) {
    const query = new URLSearchParams({
      trace_monitor: trace.monitorPath,
      request_id: trace.requestId,
    });
    return request<ModelMonitorView>('/monitor/models?' + query, 'GET', undefined, signal);
  }
  pendingModelSnapshot ??= request<ModelMonitorView>('/monitor/models').finally(() => {
    pendingModelSnapshot = undefined;
  });
  return pendingModelSnapshot;
}

export function getTextMonitorSnapshot(signal: AbortSignal): Promise<TextMonitorSnapshot> {
  return request<TextMonitorSnapshot>('/monitor/text', 'GET', undefined, signal);
}

const sixNames = (value: unknown): value is string[] =>
  Array.isArray(value) &&
  value.length === 6 &&
  value.every((name) => typeof name === 'string' && !!name);
const sixPositions = (value: unknown): value is number[] =>
  Array.isArray(value) &&
  value.length === 6 &&
  value.every((position) => typeof position === 'number' && Number.isFinite(position));
export const DEFAULT_MONITOR_REFRESH_HZ = 5;

export function decodeArmMonitor(value: unknown): ArmMonitorSnapshot {
  if (!isRecord(value) || value.data_type !== 'arm_monitor_state@v0.2')
    throw new Error('Invalid arm monitor response.');
  if (
    value.state === 'stopped' &&
    value.run_id === null &&
    value.active_revision === null &&
    value.observation === null
  )
    return value as unknown as ArmMonitorSnapshot;
  if (
    value.state !== 'running' ||
    typeof value.run_id !== 'string' ||
    !value.run_id ||
    typeof value.active_revision !== 'string' ||
    !/^[0-9a-f]{64}$/.test(value.active_revision) ||
    !isRecord(value.observation)
  )
    throw new Error('Invalid arm monitor fence.');
  const observation = value.observation;
  if (
    observation.run_id !== value.run_id ||
    observation.revision !== value.active_revision ||
    !['eos/hardware/mock/arm', 'eos/hardware/mock/arm_observer'].includes(
      String(observation.source_node),
    ) ||
    !Number.isSafeInteger(observation.sequence) ||
    Number(observation.sequence) < 0 ||
    typeof observation.sampled_at_monotonic_ns !== 'number' ||
    !Number.isFinite(observation.sampled_at_monotonic_ns) ||
    !Number.isInteger(observation.sampled_at_monotonic_ns) ||
    observation.sampled_at_monotonic_ns < 0 ||
    !sixNames(observation.joint_names) ||
    !(observation.joint_positions_rad === null || sixPositions(observation.joint_positions_rad)) ||
    !['ready', 'degraded', 'stale', 'stopped'].includes(String(observation.state)) ||
    !(observation.reason_code === null || typeof observation.reason_code === 'string')
  )
    throw new Error('Invalid arm monitor observation.');
  return value as unknown as ArmMonitorSnapshot;
}

export async function getArmMonitor(signal?: AbortSignal): Promise<ArmMonitorSnapshot> {
  return decodeArmMonitor(await request<unknown>('/nodes/monitor', 'GET', undefined, signal));
}
