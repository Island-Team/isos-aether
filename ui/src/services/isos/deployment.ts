import { request } from './api-client';
import type {
  ProcessStatus,
  SystemHealth,
  SetupStatus,
  RunControlReply,
  StopControlReply,
  CoreReadiness,
} from '../../../../contract/isos/client/isos.v0.1.9';
export type {
  ProcessStatus,
  SystemHealth,
  SetupStatus,
  RunControlReply,
  StopControlReply,
  CoreReadiness,
  OwnerServiceHealth,
  CoreReadinessEntry,
  StopTerminal,
} from '../../../../contract/isos/client/isos.v0.1.9';

export function getProcessStatus(signal?: AbortSignal): Promise<ProcessStatus> {
  return request('/runtime/process-status', 'GET', undefined, signal);
}
export function getSystemHealth(signal?: AbortSignal): Promise<SystemHealth> {
  return request('/system/health', 'GET', undefined, signal);
}
export function getSetupStatus(): Promise<SetupStatus> {
  return request('/cores/setup-status');
}
export function controlProcesses(
  operation: 'run' | 'restart',
  revision?: string,
): Promise<RunControlReply> {
  return request('/runtime/control', 'POST', {
    schema_version: '0.1.0',
    operation,
    ...(revision ? { revision } : {}),
  });
}
export function stopProcesses(): Promise<StopControlReply> {
  return request<StopControlReply>('/runtime/control', 'POST', {
    schema_version: '0.1.0',
    operation: 'stop',
  });
}
export interface CoreSetupIdentity {
  path: string | null;
  version: string | null;
  reason?: string;
}
export function getCoreSetupIdentity(core: 'ei' | 'eos'): Promise<CoreSetupIdentity> {
  return request(`/cores/setup/${core}/identity`);
}
export function getCoreReadiness(): Promise<CoreReadiness> {
  return request('/cores/readiness');
}
export async function getIsosVersion(): Promise<string> {
  const { isos_version } = await request<{ isos_version: string }>('/system/version');
  return isos_version;
}
