import { afterEach, expect, it, vi } from 'vitest';

afterEach(() => {
  vi.unstubAllGlobals();
});

it('loads the graph and selected catalog, starts its revision and reads process health', async () => {
  vi.stubGlobal('ISOSUI_API_ORIGIN', 'http://127.0.0.1:17000');
  const graph = {
    version: '0.2.2',
    robot: { id: 'robot', name: 'Robot' },
    nodes: {},
    eos_instances: {},
  };
  const status = {
    schema_version: '1.0.0',
    state: 'running',
    run_id: 'run-a',
    run_id_state: 'known',
    saved_revision: 'rev-a',
    active_revision: 'rev-a',
    processes: [],
  };
  const calls: { path: string; method: string; body: unknown }[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init: RequestInit) => {
      const { pathname, search } = new URL(url);
      const path = pathname + search;
      const body: unknown = init.body ? JSON.parse(String(init.body)) : null;
      calls.push({ path, method: init.method || 'GET', body });
      const data = path.endsWith('/library/nodes')
        ? { types: [], data_types: [] }
        : path.endsWith('/graph')
          ? {
              revision: 'rev-a',
              graph,
              selected_catalog: { types: [], data_types: [] },
            }
          : path.endsWith('/runtime/process-status') || path.endsWith('/runtime/control')
            ? status
            : null;
      if (!data) throw new Error(`unexpected path ${path}`);
      return {
        ok: true,
        status: 200,
        json: async () => ({
          schema_version: '0.1.0',
          ok: true,
          data,
          error: null,
        }),
      };
    }),
  );
  const { getGraphLibrarySnapshot } = await import('@/services/isos/node-graph');
  const { getProcessStatus, controlProcesses } = await import('@/services/isos/deployment');
  const snapshot = await getGraphLibrarySnapshot();
  expect(snapshot.reason).toBeNull();
  expect(snapshot.library?.types).toEqual([]);
  expect((await getProcessStatus()).run_id).toBe('run-a');
  await controlProcesses('run', snapshot.graph.revision);
  expect(calls.map((call) => call.path)).toEqual([
    '/api/isos/v1/library/nodes',
    '/api/isos/v1/graph',
    '/api/isos/v1/runtime/process-status',
    '/api/isos/v1/runtime/control',
  ]);
  expect(calls[3]).toMatchObject({
    method: 'POST',
    body: { schema_version: '0.1.0', operation: 'run', revision: 'rev-a' },
  });
});
