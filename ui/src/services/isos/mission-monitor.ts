import type { MissionMonitorSnapshot } from '../../../../contract/isos/client/mission-monitor.v0.1.0';
import { request } from './api-client';

export type {
  MissionMonitorEvent,
  MissionMonitorRun,
  MissionMonitorSnapshot,
} from '../../../../contract/isos/client/mission-monitor.v0.1.0';

export interface MissionMonitorQuery {
  run_id?: string;
  runs_before?: number;
  tasks_before?: number;
  history_before?: number;
  sequence?: number;
  dispatch_id?: string;
}

export function getMissionMonitor(
  query: MissionMonitorQuery,
  signal: AbortSignal,
): Promise<MissionMonitorSnapshot> {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined) params.set(key, String(value));
  }
  return request<MissionMonitorSnapshot>(
    '/monitor/mission' + (params.size ? '?' + params.toString() : ''),
    'GET',
    undefined,
    signal,
  );
}
