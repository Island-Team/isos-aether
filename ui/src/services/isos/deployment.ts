import { request, resolveIsosApiOrigin } from './api-client';
import { isRecord, isosSocketUrl } from './transport';
import type {
  ProcessStatus,
  SystemHealth,
  SetupStatus,
  RunControlReply,
  StopControlReply,
  CoreReadiness,
  RuntimeStatusSnapshot,
} from '../../../../contract/isos/client/isos.v0.1.10';
export type {
  ProcessStatus,
  SystemHealth,
  SetupStatus,
  RunControlReply,
  StopControlReply,
  CoreReadiness,
  RuntimeStatusSnapshot,
  OwnerServiceHealth,
  CoreReadinessEntry,
  StopTerminal,
} from '../../../../contract/isos/client/isos.v0.1.10';

export interface GraphRunIdentity {
  runId: string;
  revision: string;
}

/** Match a saved graph to its run. Monitor sessions can follow admitted degraded runs. */
export function graphRunForRevision(
  status: ProcessStatus | null,
  revision: string | null | undefined,
  purpose: 'monitor' | 'interaction',
): GraphRunIdentity | null {
  if (
    !revision ||
    !status?.run_id ||
    status.run_id_state !== 'known' ||
    status.saved_revision !== revision ||
    status.active_revision !== revision
  )
    return null;
  const observingDegraded =
    purpose === 'monitor' && status.state === 'degraded' && status.data_admission_open === true;
  return status.state === 'running' || observingDegraded
    ? { runId: status.run_id, revision }
    : null;
}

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

export type RuntimeStatusListener = (snapshot: RuntimeStatusSnapshot | null) => void;

export function decodeRuntimeStatusSnapshot(raw: unknown): RuntimeStatusSnapshot | null {
  if (
    !isRecord(raw) ||
    raw.type !== 'snapshot' ||
    !Number.isSafeInteger(raw.sequence) ||
    !isRecord(raw.process_status) ||
    !isRecord(raw.system_health)
  )
    return null;
  const process = raw.process_status;
  const health = raw.system_health;
  if (
    process.schema_version !== '0.1.0' ||
    !Array.isArray(process.processes) ||
    health.service !== 'isos' ||
    health.state !== 'ready' ||
    !Array.isArray(health.owners)
  )
    return null;
  return {
    process_status: process as unknown as ProcessStatus,
    system_health: health as unknown as SystemHealth,
  };
}

const listeners = new Set<RuntimeStatusListener>();
let socket: WebSocket | null = null;
let connecting = false;
let retry: number | null = null;
let retryDelay = 500;
let current: RuntimeStatusSnapshot | null = null;
let lastSequence = -1;

function publish(snapshot: RuntimeStatusSnapshot | null): void {
  current = snapshot;
  for (const listener of listeners) listener(snapshot);
}

function scheduleReconnect(): void {
  if (!listeners.size || document.visibilityState !== 'visible' || retry !== null) return;
  retry = window.setTimeout(() => {
    retry = null;
    void connect();
  }, retryDelay);
  retryDelay = Math.min(retryDelay * 2, 10_000);
}

async function connect(): Promise<void> {
  if (
    !listeners.size ||
    document.visibilityState !== 'visible' ||
    socket ||
    connecting ||
    typeof WebSocket === 'undefined'
  )
    return;
  connecting = true;
  try {
    const apiOrigin = await resolveIsosApiOrigin(true);
    if (!listeners.size || document.visibilityState !== 'visible' || socket) return;
    const next = new WebSocket(isosSocketUrl(apiOrigin, '/runtime/status/ws').href);
    socket = next;
    next.onmessage = (event) => {
      let raw: unknown;
      try {
        raw = JSON.parse(String(event.data));
      } catch {
        next.close();
        return;
      }
      const snapshot = decodeRuntimeStatusSnapshot(raw);
      const sequence = isRecord(raw) ? raw.sequence : undefined;
      if (!snapshot || typeof sequence !== 'number') {
        next.close();
        return;
      }
      if (sequence <= lastSequence) return;
      lastSequence = sequence;
      retryDelay = 500;
      publish(snapshot);
    };
    next.onclose = () => {
      if (socket !== next) return;
      socket = null;
      lastSequence = -1;
      publish(null);
      scheduleReconnect();
    };
    next.onerror = () => next.close();
  } catch {
    scheduleReconnect();
  } finally {
    connecting = false;
  }
}

function onVisibilityChange(): void {
  if (document.visibilityState === 'visible') {
    void connect();
    return;
  }
  socket?.close();
}

/** One shared status socket for visible IsOS views; null means use HTTP fallback. */
export function subscribeRuntimeStatus(listener: RuntimeStatusListener): () => void {
  if (!listeners.size) document.addEventListener('visibilitychange', onVisibilityChange);
  listeners.add(listener);
  listener(current);
  connect();
  return () => {
    listeners.delete(listener);
    if (listeners.size) return;
    document.removeEventListener('visibilitychange', onVisibilityChange);
    if (retry !== null) {
      window.clearTimeout(retry);
      retry = null;
    }
    socket?.close();
    socket = null;
    lastSequence = -1;
    current = null;
  };
}
