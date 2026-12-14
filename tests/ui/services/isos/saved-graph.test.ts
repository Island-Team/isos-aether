// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { FlatNodeGraph } from '../../../../contract/isos/client/isos.v0.1.9';
import type { RuntimeStatusListener, RuntimeStatusSnapshot } from '@/services/isos/deployment';
import { getGraphCatalogSnapshot, subscribeSavedGraph } from '@/services/isos/node-graph';

const mocks = vi.hoisted(() => ({ graph: vi.fn(), subscribe: vi.fn(), unsubscribe: vi.fn() }));
vi.mock('@/services/isos/api-client', () => ({ request: mocks.graph }));
vi.mock('@/services/isos/deployment', () => ({
  subscribeRuntimeStatus: mocks.subscribe,
}));

const wireGraph: FlatNodeGraph = {
  version: '0.2.2',
  robot: { id: 'r', name: 'R' },
  eos_instances: {},
  nodes: {},
  requirements: { isos_min_inclusive: '0.2.2', isos_max_exclusive: '0.2.3', packages: {} },
};
const { nodes: _nodes, ...metadata } = wireGraph;
const graph = { ...metadata, cores: { isos: { layers: {} }, ei: { layers: {} } } };
const documentFor = (revision: string) => ({ revision, graph: wireGraph });
let statusListener: RuntimeStatusListener;
const statusFor = (revision: string): RuntimeStatusSnapshot => ({
  process_status: {
    schema_version: '0.1.0',
    state: 'stopped',
    saved_revision: revision,
    processes: [],
  },
  system_health: { service: 'isos', state: 'ready', owners: [] },
});
const flush = async (): Promise<void> => {
  await Promise.resolve();
  await Promise.resolve();
};

beforeEach(() => {
  vi.useFakeTimers();
  mocks.graph.mockResolvedValue(documentFor('a'));
  mocks.subscribe.mockImplementation((listener: RuntimeStatusListener) => {
    statusListener = listener;
    listener(null);
    return mocks.unsubscribe;
  });
});
afterEach(() => {
  vi.useRealTimers();
  vi.resetAllMocks();
  vi.restoreAllMocks();
});

it.each(['a', ''])(
  'waits for the reconnected status revision instead of rereading unchanged revision %s on tab return',
  async (revision) => {
    mocks.graph.mockResolvedValue(documentFor(revision));
    const changed = vi.fn();
    const stop = subscribeSavedGraph(changed);
    await flush();
    statusListener(statusFor(revision));
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
    document.dispatchEvent(new Event('visibilitychange'));
    statusListener(null);
    visibility.mockReturnValue('visible');
    document.dispatchEvent(new Event('visibilitychange'));
    document.dispatchEvent(new Event('visibilitychange'));
    await flush();
    expect(mocks.graph).toHaveBeenCalledOnce();
    statusListener(statusFor(revision));
    await vi.advanceTimersByTimeAsync(30000);
    expect(mocks.graph).toHaveBeenCalledOnce();
    expect(changed).toHaveBeenLastCalledWith({ revision, graph });
    stop();
  },
);

it('rereads a changed saved revision once and ignores duplicate status snapshots', async () => {
  const changed = vi.fn();
  const stop = subscribeSavedGraph(changed);
  await flush();
  let finish!: (value: ReturnType<typeof documentFor>) => void;
  mocks.graph.mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  statusListener(statusFor('b'));
  statusListener(statusFor('b'));
  expect(mocks.graph).toHaveBeenCalledTimes(2);
  finish(documentFor('b'));
  await flush();
  expect(changed).toHaveBeenLastCalledWith({ revision: 'b', graph });
  stop();
});

it('recovers a failed initial graph read on visibility and retains periodic offline checks', async () => {
  mocks.graph.mockRejectedValueOnce(new Error('offline'));
  const changed = vi.fn();
  const stop = subscribeSavedGraph(changed);
  await flush();
  expect(changed).toHaveBeenLastCalledWith(null);
  document.dispatchEvent(new Event('visibilitychange'));
  await flush();
  expect(mocks.graph).toHaveBeenCalledTimes(2);
  expect(changed).toHaveBeenLastCalledWith({ revision: 'a', graph });
  await vi.advanceTimersByTimeAsync(30000);
  expect(mocks.graph).toHaveBeenCalledTimes(3);
  stop();
  await vi.advanceTimersByTimeAsync(30000);
  expect(mocks.graph).toHaveBeenCalledTimes(3);
  expect(mocks.unsubscribe).toHaveBeenCalledOnce();
});

it('joins a pending catalog snapshot for initial state but reads a newly announced revision', async () => {
  const changed = vi.fn();
  const catalog = { types: [] };
  let finish!: (value: unknown) => void;
  mocks.graph.mockImplementation((path) => {
    if (path === '/graph?include_catalog=true')
      return new Promise((resolve) => {
        finish = resolve;
      });
    if (path === '/graph') return Promise.resolve(documentFor('b'));
    throw new Error(path);
  });
  const pending = getGraphCatalogSnapshot(Promise.resolve(catalog));
  const stop = subscribeSavedGraph(changed);
  try {
    expect(mocks.graph.mock.calls).toEqual([['/graph?include_catalog=true']]);
    statusListener(statusFor('b'));
    await flush();
    expect(changed).toHaveBeenLastCalledWith({ revision: 'b', graph });
    finish({ ...documentFor('a'), selected_catalog: catalog });
    await pending;
    expect(changed).toHaveBeenCalledOnce();
    expect(mocks.graph.mock.calls).toEqual([['/graph?include_catalog=true'], ['/graph']]);
  } finally {
    stop();
  }
});
