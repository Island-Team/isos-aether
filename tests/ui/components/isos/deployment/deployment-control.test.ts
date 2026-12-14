// @vitest-environment jsdom
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { RunControlReply, StopControlReply } from '@/services/isos/deployment';

const mocks = vi.hoisted(() => ({
  run: vi.fn(),
  stop: vi.fn(),
  process: vi.fn(),
  health: vi.fn(),
  stream: vi.fn(),
}));
vi.mock('@/services/isos/deployment', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/deployment')>()),
  controlProcesses: mocks.run,
  stopProcesses: mocks.stop,
  getProcessStatus: mocks.process,
  getSystemHealth: mocks.health,
  subscribeRuntimeStatus: mocks.stream,
}));

const runB: RunControlReply = { started: ['eos'], active_revision: 'a'.repeat(64), run_id: 'B' };
const stoppedB: StopControlReply = {
  stopped: ['eos'],
  terminal: {
    run_id: 'B',
    outcome: 'confirmed',
    reason_code: null,
    processes: [{ id: 'eos', outcome: 'confirmed', reason_code: null }],
  },
};

afterEach(() => {
  vi.clearAllMocks();
});

it('sends a final Stop for late Run B even if the first Stop transport fails', async () => {
  const { runDeployment, stopDeploymentConverged } = await import(
    '@/components/isos/deployment/deployment-control'
  );
  let finishRun!: (status: RunControlReply) => void;
  mocks.run.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishRun = resolve;
      }),
  );
  mocks.stop.mockRejectedValueOnce(new Error('connection lost')).mockResolvedValueOnce(stoppedB);
  const run = runDeployment('run', 'a'.repeat(64));
  const stop = stopDeploymentConverged();
  await Promise.resolve();
  expect(mocks.stop).toHaveBeenCalledTimes(1);
  finishRun(runB);
  expect(await run).toEqual(runB);
  expect(await stop).toEqual(stoppedB);
  expect(mocks.stop).toHaveBeenCalledTimes(2);
});

it('uses the final Stop for Run B after the first Stop observed no run', async () => {
  const { runDeployment, stopDeploymentConverged } = await import(
    '@/components/isos/deployment/deployment-control'
  );
  let finishRun!: (status: RunControlReply) => void;
  mocks.run.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishRun = resolve;
      }),
  );
  mocks.stop.mockResolvedValueOnce({ stopped: [], terminal: null }).mockResolvedValueOnce(stoppedB);
  const run = runDeployment('run', 'a'.repeat(64));
  const stop = stopDeploymentConverged();
  expect(mocks.stop).toHaveBeenCalledTimes(1);
  finishRun(runB);
  await run;
  expect(await stop).toEqual(stoppedB);
  expect(mocks.stop).toHaveBeenCalledTimes(2);
});

it('does not replay an uncertain standalone Stop with no pending Run', async () => {
  const { stopDeploymentConverged } = await import(
    '@/components/isos/deployment/deployment-control'
  );
  mocks.stop.mockRejectedValueOnce(new Error('connection lost'));
  await expect(stopDeploymentConverged()).rejects.toThrow('connection lost');
  expect(mocks.stop).toHaveBeenCalledTimes(1);
});

it('shares routine reads and ignores an HTTP result superseded by the stream', async () => {
  const { useWorkbenchStatus } = await import('@/components/isos/deployment/deployment-control');
  type Stream = Parameters<typeof import('@/services/isos/deployment').subscribeRuntimeStatus>[0];
  let stream!: Stream;
  let finishHttp!: (value: unknown) => void;
  const disconnect = vi.fn();
  const process = { schema_version: '0.1.0', state: 'running', processes: [] } as const;
  const health = { service: 'isos', state: 'ready', owners: [] } as const;
  mocks.stream.mockImplementation((listener: Stream) => {
    stream = listener;
    listener(null);
    return disconnect;
  });
  mocks.process
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishHttp = resolve;
        }),
    )
    .mockResolvedValue({ ...process, state: 'stopped' });
  mocks.health.mockResolvedValue(health);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  const host = document.createElement('div');
  const root = createRoot(host);
  function View() {
    const { process } = useWorkbenchStatus();
    return createElement('span', null, process?.state || 'unknown');
  }
  try {
    await act(async () =>
      root.render(createElement('div', null, createElement(View), createElement(View))),
    );
    expect(mocks.stream).toHaveBeenCalledTimes(1);
    expect(mocks.process).toHaveBeenCalledTimes(1);
    expect(mocks.health).toHaveBeenCalledTimes(1);
    await act(async () => {
      stream({
        process_status: { ...process, processes: [] },
        system_health: { ...health, owners: [] },
      });
      finishHttp({ ...process, state: 'stopped' });
      await vi.advanceTimersByTimeAsync(3000);
    });
    expect(host.textContent).toBe('runningrunning');
    expect(mocks.process).toHaveBeenCalledTimes(1);
    await act(async () => stream(null));
    expect(host.textContent).toBe('stoppedstopped');
    expect(mocks.process).toHaveBeenCalledTimes(2);
    expect(mocks.health).toHaveBeenCalledTimes(2);
  } finally {
    await act(async () => root.unmount());
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
  expect(disconnect).toHaveBeenCalledTimes(1);
});
