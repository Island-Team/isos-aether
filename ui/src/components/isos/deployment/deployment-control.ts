/** Shared runtime observation and command ordering across Workbench views. */
import { useSyncExternalStore } from 'react';
import {
  controlProcesses,
  getProcessStatus,
  getSystemHealth,
  subscribeRuntimeStatus,
  stopProcesses,
  type ProcessStatus,
  type RunControlReply,
  type StopControlReply,
  type SystemHealth,
} from '@/services/isos/deployment';

let epoch = 0;
let stopping: Promise<StopControlReply> | null = null;
const activeRuns = new Set<Promise<RunControlReply>>();

export function deploymentStopEpoch(): number {
  return epoch;
}

export function runDeployment(
  operation: 'run' | 'restart',
  revision: string,
): Promise<RunControlReply> {
  if (stopping) return Promise.reject(new Error('Stop is in progress.'));
  const request = controlProcesses(operation, revision);
  activeRuns.add(request);
  void request
    .finally(() => {
      activeRuns.delete(request);
    })
    .catch(() => undefined);
  return request;
}

export function stopDeploymentConverged(): Promise<StopControlReply> {
  if (stopping) return stopping;
  epoch += 1;
  const pending = [...activeRuns];
  const request = (async (): Promise<StopControlReply> => {
    let first: { ok: true; reply: StopControlReply } | { ok: false; error: unknown };
    try {
      first = { ok: true, reply: await stopProcesses() };
    } catch (error) {
      first = { ok: false, error };
    }
    if (pending.length) {
      await Promise.allSettled(pending);
      // A late Run may start even when the first Stop response was lost.
      // Its settled request requires one final owner Stop before reporting outcome.
      return stopProcesses();
    }
    if (!first.ok) throw first.error;
    return first.reply;
  })();
  stopping = request;
  void request
    .finally(() => {
      if (stopping === request) stopping = null;
    })
    .catch(() => undefined);
  return request;
}

export interface RunStopFence {
  phase: 'pending' | 'settled';
  pendingRequests: number;
  knownRuns: string[];
  sawStopped: boolean;
  confirmed: boolean;
}

function knownRun(value: string | null | undefined): value is string {
  return typeof value === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(value);
}

/** A Stop intent applies to the whole workspace, including stale page projections. */
export function beginRunStopFence(
  callerRun: string | null,
  owner: ProcessStatus | null,
  prior: RunStopFence | null = null,
): RunStopFence {
  return {
    phase: 'pending',
    pendingRequests: (prior?.phase === 'pending' ? prior.pendingRequests : 0) + 1,
    knownRuns: [
      ...new Set([...(prior?.knownRuns || []), callerRun, owner?.run_id].filter(knownRun)),
    ],
    sawStopped: false,
    confirmed: false,
  };
}

export function settleRunStopFence(
  fence: RunStopFence,
  terminalRun: string | null,
  confirmed = true,
): RunStopFence {
  return {
    ...fence,
    phase: fence.pendingRequests > 1 ? 'pending' : 'settled',
    pendingRequests: Math.max(0, fence.pendingRequests - 1),
    knownRuns: [...new Set([...fence.knownRuns, terminalRun].filter(knownRun))],
    confirmed: fence.pendingRequests > 1 ? false : confirmed,
  };
}

/** Only a fresh IsOS status read after settlement can clear a Stop fence. */
export function observeRunStopFence(
  fence: RunStopFence,
  status: ProcessStatus | null,
): RunStopFence | null {
  if (fence.phase === 'pending' || !status || status.run_id_state === 'unavailable') return fence;
  if (!fence.confirmed) return fence;
  if (status.state === 'stopped' || status.run_id_state === 'none')
    return fence.sawStopped ? fence : { ...fence, sawStopped: true };
  if (
    status.state === 'running' &&
    status.run_id_state === 'known' &&
    knownRun(status.run_id) &&
    (fence.sawStopped || (fence.knownRuns.length > 0 && !fence.knownRuns.includes(status.run_id)))
  )
    return null;
  return fence;
}

/** Used by Graph Stop to establish the workspace fence before the owner request begins. */
export async function requestRunStop<T>(
  before: ProcessStatus | null,
  onIntent: ((runId: string | null) => void) | undefined,
  request: () => Promise<T>,
): Promise<T> {
  onIntent?.(before?.run_id || null);
  return request();
}

interface WorkbenchStatus {
  process: ProcessStatus | null;
  health: SystemHealth | null;
  healthStale: boolean;
  statusError: string | null;
}

const emptyStatus: WorkbenchStatus = {
  process: null,
  health: null,
  healthStale: false,
  statusError: null,
};
let workbenchStatus = emptyStatus;
const statusListeners = new Set<() => void>();
let disconnectStatus: (() => void) | undefined;
let streaming = false;

function publishStatus(update: Partial<WorkbenchStatus>): void {
  workbenchStatus = { ...workbenchStatus, ...update };
  for (const listener of statusListeners) listener();
}

function runtimePoll<T>(
  read: (signal: AbortSignal) => Promise<T>,
  received: (value: T) => void,
  failed: (error: unknown) => void,
) {
  let pending: AbortController | undefined;
  return {
    cancel() {
      pending?.abort();
      pending = undefined;
    },
    async refresh() {
      if (pending) return;
      const request = new AbortController();
      pending = request;
      try {
        const value = await read(request.signal);
        if (!request.signal.aborted) received(value);
      } catch (error) {
        if (!request.signal.aborted) failed(error);
      } finally {
        if (pending === request) pending = undefined;
      }
    },
  };
}

const processPoll = runtimePoll(
  getProcessStatus,
  (process) => publishStatus({ process, statusError: null }),
  (error) =>
    publishStatus({ process: null, statusError: error instanceof Error ? error.message : '' }),
);
const healthPoll = runtimePoll(
  getSystemHealth,
  (health) => publishStatus({ health, healthStale: false }),
  () => publishStatus({ healthStale: true }),
);

/** A fresh command observation supersedes any older HTTP process read. */
export function setWorkbenchProcessStatus(process: ProcessStatus | null): void {
  processPoll.cancel();
  publishStatus({ process, statusError: process ? null : '' });
}

export function refreshWorkbenchStatus(): void {
  if (!statusListeners.size || streaming || document.visibilityState !== 'visible') return;
  void processPoll.refresh();
  void healthPoll.refresh();
}

function startWorkbenchStatus(): () => void {
  const unsubscribe = subscribeRuntimeStatus((snapshot) => {
    streaming = snapshot !== null;
    if (!snapshot) {
      refreshWorkbenchStatus();
      return;
    }
    processPoll.cancel();
    healthPoll.cancel();
    publishStatus({
      process: snapshot.process_status,
      health: snapshot.system_health,
      statusError: null,
      healthStale: false,
    });
  });
  refreshWorkbenchStatus();
  const timer = window.setInterval(refreshWorkbenchStatus, 1500);
  document.addEventListener('visibilitychange', refreshWorkbenchStatus);
  return () => {
    window.clearInterval(timer);
    document.removeEventListener('visibilitychange', refreshWorkbenchStatus);
    unsubscribe();
    streaming = false;
    processPoll.cancel();
    healthPoll.cancel();
  };
}

function observeWorkbenchStatus(listener: () => void): () => void {
  statusListeners.add(listener);
  disconnectStatus ??= startWorkbenchStatus();
  return () => {
    statusListeners.delete(listener);
    if (statusListeners.size) return;
    disconnectStatus?.();
    disconnectStatus = undefined;
    workbenchStatus = emptyStatus;
  };
}

const readWorkbenchStatus = () => workbenchStatus;
const readInitialStatus = () => emptyStatus;
const ignoreStatus = () => () => undefined;

export function useWorkbenchStatus(visible = true): WorkbenchStatus {
  return useSyncExternalStore(
    visible ? observeWorkbenchStatus : ignoreStatus,
    readWorkbenchStatus,
    readInitialStatus,
  );
}
