import type { ModelMonitorSnapshot } from '../../../../contract/isos/client/monitor.v0.2.0';
import { request } from './api-client';
export async function getModelMonitorSnapshot(): Promise<ModelMonitorSnapshot> {
  return request<ModelMonitorSnapshot>('/monitor/models');
}
