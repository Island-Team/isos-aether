import type { ModelMonitorSnapshot } from '../../../../contract/client/monitor.v0.1.0';
import { request } from './api-client';
export async function getModelMonitorSnapshot(): Promise<ModelMonitorSnapshot> {
  return request<ModelMonitorSnapshot>('/monitor/models');
}
