import type { TextMonitorSnapshot } from '../../../../contract/isos/client/text-monitor.v0.2.0';
import type { ModelMonitorSnapshot } from '../../../../contract/isos/client/monitor.v0.2.0';
import { request } from './api-client';
export async function getModelMonitorSnapshot(): Promise<ModelMonitorSnapshot> {
  return request<ModelMonitorSnapshot>('/monitor/models');
}
export function getTextMonitorSnapshot(signal: AbortSignal): Promise<TextMonitorSnapshot> {
  return request<TextMonitorSnapshot>('/monitor/text', 'GET', undefined, signal);
}
