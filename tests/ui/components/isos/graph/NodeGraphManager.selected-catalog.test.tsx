// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import type { NodeChange, OnConnectStartParams } from 'reactflow';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import demoGraph from '../../../../../config/graph-pool/demo-mujoco.nodes.json';
import { UiMessages, type WorkbenchNotice } from '@/components/isos/monitor/UiMessages';
import { dismissUiMessage, publishUiMessage } from '@/services/isos/ui-messages';
import { getBrowserLogs } from '@/services/isos/logs';
import { IsosApiError } from '@/services/isos/transport';
import type { GraphCatalogSnapshot, NodeGraph } from '@/services/isos/node-graph';
import type { ProcessStatus } from '@/services/isos/deployment';

const mocks = vi.hoisted(() => ({
  layout: vi.fn(),
  putLayout: vi.fn(),
  wire: vi.fn(),
  snapshot: vi.fn(),
  installed: vi.fn(),
  types: vi.fn(),
  pool: vi.fn(),
  poolEntry: vi.fn(),
  putPool: vi.fn(),
  validate: vi.fn(),
  apply: vi.fn(),
  stop: vi.fn(),
  control: vi.fn(),
  status: vi.fn(),
  readiness: vi.fn(),
  identity: vi.fn(),
  health: vi.fn(),
  sets: vi.fn(),
  options: vi.fn(),
}));
vi.mock('@/services/isos/api-client', () => ({ request: mocks.wire }));
vi.mock('reactflow', () => ({
  default: ({
    children,
    nodes,
    edges,
    onNodesChange,
    onNodeClick,
    onEdgeClick,
    onConnectStart,
    onConnectEnd,
  }: {
    children?: React.ReactNode;
    nodes?: {
      id: string;
      position: { x: number; y: number };
      data?: { compatibleHandles?: Set<string> };
    }[];
    edges?: { id: string }[];
    onNodesChange?: (changes: NodeChange[]) => void;
    onNodeClick?: (event: React.MouseEvent, node: { id: string }) => void;
    onEdgeClick?: (event: React.MouseEvent, edge: { id: string }) => void;
    onConnectStart?: (event: React.MouseEvent, start: OnConnectStartParams) => void;
    onConnectEnd?: () => void;
  }) => (
    <div className="react-flow__pane">
      {nodes?.map((node) => (
        <button
          key={node.id}
          type="button"
          data-x={node.position.x}
          data-y={node.position.y}
          data-compatible={Array.from(node.data?.compatibleHandles ?? []).join(',')}
          onMouseDown={(event) =>
            onConnectStart?.(event, { nodeId: node.id, handleId: 'out:out', handleType: 'source' })
          }
          onMouseUp={() => onConnectEnd?.()}
          onDoubleClick={() =>
            onNodesChange?.([
              { id: node.id, type: 'position', position: { x: 1234, y: 567 }, dragging: false },
            ])
          }
          onClick={(event) => onNodeClick?.(event, node)}
        >
          Select {node.id}
        </button>
      ))}
      {nodes && nodes.length > 1 && (
        <button
          type="button"
          onClick={() =>
            onNodesChange?.(nodes.map((node) => ({ id: node.id, type: 'select', selected: true })))
          }
        >
          Select multiple
        </button>
      )}
      {edges?.map((edge) => (
        <button key={edge.id} type="button" onClick={(event) => onEdgeClick?.(event, edge)}>
          Select edge
        </button>
      ))}
      {children}
    </div>
  ),
  ReactFlowProvider: ({ children }: { children?: React.ReactNode }) => <div>{children}</div>,
  Background: () => null,
  MiniMap: () => null,
  Handle: () => null,
  BackgroundVariant: { Dots: 'dots' },
  Position: { Left: 'left', Right: 'right' },
  SelectionMode: { Partial: 'partial' },
}));
vi.mock('@/services/isos/node-graph', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/node-graph')>()),
  getGraphCatalogSnapshot: mocks.snapshot,
  getNodeTypes: mocks.types,
  getGraphLayout: mocks.layout,
  putGraphLayout: mocks.putLayout,
  getGraphPool: mocks.pool,
  getGraphPoolEntry: mocks.poolEntry,
  putGraphPoolEntry: mocks.putPool,
  getNodeSets: mocks.sets,
  getNodeOptions: mocks.options,
  validateNodeGraph: mocks.validate,
  applyNodeGraph: mocks.apply,
}));
vi.mock('@/services/isos/packages', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/packages')>()),
  getInstalledPackages: mocks.installed,
}));
vi.mock('@/services/isos/deployment', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/deployment')>()),
  getProcessStatus: mocks.status,
  getCoreReadiness: mocks.readiness,
  getCoreSetupIdentity: mocks.identity,
  getSystemHealth: mocks.health,
  stopProcesses: mocks.stop,
  controlProcesses: mocks.control,
  subscribeRuntimeStatus: () => () => undefined,
}));

vi.mock('@/components/isos/packages/PackageConfigPanel', () => ({
  PackageConfigPanel: ({ onDirtyChange }: { onDirtyChange?: (dirty: boolean) => void }) => {
    const [draft, setDraft] = React.useState('');
    return (
      <label>
        Package draft
        <input
          aria-label="Package draft"
          value={draft}
          onChange={(event) => {
            setDraft(event.target.value);
            onDirtyChange?.(Boolean(event.target.value));
          }}
        />
      </label>
    );
  },
}));

const graph = {
  version: '0.2.2',
  requirements: { isos_min_inclusive: '0.2.2', isos_max_exclusive: '0.2.3', packages: {} },
  eos_instances: { primary: {} },
  robot: { id: 'test', name: 'Test' },
  cores: { isos: { layers: {} }, ei: { layers: {} }, 'eos/primary': { layers: {} } },
};
const snapshot = (revision: string): GraphCatalogSnapshot => ({
  graph: { revision, graph },
  selected: { types: [] },
  global: { types: [] },
  reason: null,
});
const status: ProcessStatus = {
  schema_version: '1.0.0',
  state: 'running',
  run_id: 'run-a',
  run_id_state: 'known',
  saved_revision: 'a'.repeat(64),
  active_revision: 'a'.repeat(64),
  processes: [],
};

afterEach(() => {
  vi.resetAllMocks();
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
  localStorage.clear();
});
beforeEach(() => {
  mocks.health.mockResolvedValue({
    service: 'isos',
    state: 'ready',
    owners: [
      { core: 'ei', state: 'idle' },
      { core: 'eos', state: 'idle' },
    ],
  });
  mocks.layout.mockResolvedValue({
    revision: '',
    layout: { schema_version: '0.1.0', positions: {}, mirrors: {} },
  });
  mocks.putLayout.mockImplementation(async (_name: string, _revision: string, layout: unknown) => ({
    revision: 'layout-saved',
    layout,
  }));
  mocks.installed.mockResolvedValue({ installed: [] });
  mocks.pool.mockResolvedValue({ graphs: [] });
  mocks.readiness.mockResolvedValue({ cores: [] });
  mocks.identity.mockResolvedValue({ path: null, version: null });
  mocks.options.mockResolvedValue({ adapter_families: [], primitive_bindings: [], targets: [] });
  mocks.putPool.mockImplementation(
    async (name: string, _revision: string, savedGraph: typeof graph) => ({
      name,
      revision: 'a'.repeat(64),
      graph: savedGraph,
    }),
  );
  mocks.apply.mockImplementation(async (name: string, revision: string) => ({
    pool_name: name,
    revision,
    graph,
  }));
  vi.stubGlobal(
    'prompt',
    vi.fn(() => 'new-graph'),
  );
});

it('starts the applied Vision graph even if the catalog refresh fails', async () => {
  const revision = 'a'.repeat(64);
  const visionGraph = {
    ...graph,
    cores: {
      ei: { layers: {} },
      'eos/primary': { layers: {} },
      isos: {
        layers: {
          ui: {
            groups: {
              monitor: {
                nodes: {
                  preview: { id: 'preview', node_type: 'isos.ui.monitor.camera@v0.2', inputs: {} },
                },
              },
            },
          },
        },
      },
    },
  };
  mocks.snapshot
    .mockResolvedValueOnce({
      graph: { revision, graph: visionGraph },
      selected: {
        types: [
          {
            id: 'isos.ui.monitor.camera@v0.2',
            core: 'isos',
            layer: 'ui',
            group: 'monitor',
            kind: 'software',
            lifecycle: 'internal',
          },
        ],
      },
      global: { types: [] },
      reason: null,
    })
    .mockRejectedValue(new Error('Catalog unavailable'));
  mocks.status
    .mockResolvedValueOnce({ ...status, state: 'stopped', run_id: null, active_revision: null })
    .mockResolvedValue(status);
  mocks.validate.mockResolvedValue({ valid: true, diagnostics: [], edges: [] });
  mocks.apply.mockResolvedValue({ revision, graph: visionGraph });
  mocks.control.mockResolvedValue({ started: ['eos'], active_revision: revision, run_id: 'run-a' });
  const openPanel = vi.fn();
  const { container, root } = await mount(openPanel);
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Save and Run')!
      .click(),
  );
  expect(mocks.putPool).toHaveBeenCalledWith('new-graph', '', visionGraph);
  expect(mocks.apply).toHaveBeenCalledWith('new-graph', revision);
  expect(mocks.snapshot).toHaveBeenCalledTimes(2);
  expect(mocks.control).toHaveBeenCalled();
  expect(container.querySelector('.node-graph-canvas')).toBeTruthy();
  expect(container.textContent).not.toContain('Node graph display failed');
  expect(openPanel).toHaveBeenCalledWith('logs');
  await act(async () => root.unmount());
});

async function openNodeLibrary(container: HTMLElement): Promise<void> {
  await act(async () =>
    container
      .querySelector<HTMLButtonElement>('[aria-controls="node-graph-library-panel"]')!
      .click(),
  );
}

async function openGraphFiles(container: HTMLElement): Promise<void> {
  const picker = container.querySelector<HTMLDetailsElement>('.node-graph-file-picker')!;
  if (!picker.open) await act(async () => picker.querySelector('summary')!.click());
}

async function openGraphPlane(
  container: HTMLElement,
  graphName: string,
  plane = 'Main',
): Promise<HTMLButtonElement> {
  await openGraphFiles(container);
  const folder = [
    ...container.querySelectorAll<HTMLDetailsElement>('.graph-pool-explorer__folder'),
  ].find((item) => item.dataset.graph === graphName)!;
  if (!folder.open) await act(async () => folder.querySelector<HTMLElement>('summary')!.click());
  const button = [...folder.querySelectorAll('button')].find((item) => item.textContent === plane)!;
  await act(async () => button.click());
  return button;
}

async function mount(
  onOpenPanel?: (name: 'logs') => void,
  onMonitorGraphChange?: (document: { graph: NodeGraph; revision: string } | null) => void,
  settings?: React.ReactNode,
  hosted = false,
) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal('requestAnimationFrame', () => 1);
  vi.stubGlobal('cancelAnimationFrame', () => undefined);
  mocks.sets.mockResolvedValue({ sets: [] });
  mocks.types.mockResolvedValue({ types: [], data_types: [] });
  const { NodeGraphManager } = await import('@/components/isos/graph/NodeGraphManager');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  function Graph() {
    const [notices, setNotices] = React.useState<WorkbenchNotice[]>([]);
    return (
      <>
        <NodeGraphManager
          lang="en"
          settings={settings}
          onOpenPanel={onOpenPanel}
          onMonitorGraphChange={onMonitorGraphChange}
          onNoticesChange={hosted ? setNotices : undefined}
        />
        {hosted && (
          <footer>
            <UiMessages notices={notices} onOpenLogs={() => onOpenPanel?.('logs')} />
          </footer>
        )}
      </>
    );
  }
  await act(async () => root.render(<Graph />));
  return { container, root };
}

it('passes the editor-selected graph to Monitor before Apply or Run', async () => {
  const camera = { id: 'front', node_type: 'isos.ui.monitor.camera@v0.2' };
  const selected = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: { layers: { ui: { groups: { monitor: { nodes: { front: camera } } } } } },
    },
  };
  const revision = 'b'.repeat(64);
  localStorage.setItem('isosui-graph-pool-last-name', 'camera-graph');
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'camera-graph', revision, version: '0.2.1' }] });
  mocks.poolEntry.mockResolvedValue({ name: 'camera-graph', revision, graph: selected });
  mocks.snapshot.mockResolvedValue(snapshot(status.saved_revision!));
  mocks.status.mockResolvedValue(status);
  const monitor = vi.fn();
  const { root } = await mount(undefined, monitor);
  expect(monitor).toHaveBeenLastCalledWith({ graph: selected, revision });
  expect(mocks.apply).not.toHaveBeenCalled();
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('shows idle owner status without manual launch controls', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  expect(container.querySelector('summary[aria-label="EI: Idle"]')).toBeTruthy();
  expect(container.querySelector('summary[aria-label="EOS: Idle"]')).toBeTruthy();
  const buttons = [...container.querySelectorAll('header button')];
  expect(
    buttons.some((button) =>
      ['Launch EI', 'Launch EOS', 'Logs'].includes(button.textContent ?? ''),
    ),
  ).toBe(false);
  const undoIcon = container.querySelector('button[aria-label="Undo"] svg');
  const redoIcon = container.querySelector('button[aria-label="Redo"] svg');
  expect(undoIcon?.getAttribute('aria-hidden')).toBe('true');
  expect(redoIcon?.querySelector('path')?.getAttribute('transform')).toContain('scale(-1 1)');
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('shows setup identity during readiness checks even while graph loading is pending', async () => {
  mocks.snapshot.mockReturnValue(new Promise(() => {}));
  mocks.readiness.mockReturnValue(new Promise(() => {}));
  mocks.identity.mockImplementation(async (core: string) => ({
    path: `/bin/${core}`,
    version: '0.2.3',
  }));
  mocks.health.mockResolvedValue({
    service: 'isos',
    state: 'ready',
    owners: [
      {
        id: 'ei',
        core: 'ei',
        state: 'idle',
        processes: [{ id: 'setup', state: 'ready', pid: 10 }],
      },
    ],
  });
  const { container, root } = await mount();
  const ei = container.querySelector('summary[aria-label="EI: Checking deployment readiness"]')!;
  expect(ei.querySelector('progress')).toBeNull();
  expect(ei.parentElement?.textContent).toContain('Version: 0.2.3');
  expect(ei.parentElement?.textContent).toContain('Binary path: /bin/ei');
  expect(mocks.readiness).toHaveBeenCalledOnce();
  await act(async () => root.unmount());
});

it('checks deployment readiness again only after a saved revision or package change', async () => {
  vi.useFakeTimers();
  const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('visible');
  try {
    mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
    mocks.status.mockResolvedValue(status);
    mocks.identity.mockResolvedValue({ path: '/bin/setup', version: '0.2.3' });
    const { root } = await mount();
    expect(mocks.readiness).toHaveBeenCalledTimes(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60000);
    });
    expect(mocks.readiness).toHaveBeenCalledTimes(1);
    expect(mocks.identity).toHaveBeenCalledTimes(2);
    mocks.status.mockResolvedValue({ ...status, saved_revision: 'b'.repeat(64) });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1500);
    });
    expect(mocks.readiness).toHaveBeenCalledTimes(2);
    await act(async () => window.dispatchEvent(new Event('isosui:packages-changed')));
    expect(mocks.readiness).toHaveBeenCalledTimes(3);
    await act(async () => root.unmount());
  } finally {
    visibility.mockRestore();
    vi.useRealTimers();
  }
});

it('shows the current process and the fraction of ready launch targets', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'starting',
    run_id: null,
    active_revision: null,
  });
  mocks.health.mockResolvedValue({
    service: 'isos',
    state: 'ready',
    owners: [
      {
        id: 'ei',
        core: 'ei',
        state: 'starting',
        current_process: 'ei-runtime',
        processes: [
          { id: 'setup', state: 'ready', pid: 10 },
          { id: 'ei-runtime', state: 'starting', pid: 11 },
        ],
      },
      {
        id: 'eos-primary',
        core: 'eos',
        state: 'starting',
        current_process: 'dispatcher:arm',
        processes: [
          { id: 'setup', state: 'ready', pid: 20 },
          { id: 'eos-runtime', state: 'ready', pid: 21 },
          { id: 'dispatcher:arm', state: 'starting' },
        ],
      },
    ],
  });
  const { container, root } = await mount();
  expect(
    container
      .querySelector('summary[aria-label="EI: Starting · EI runtime"] + div progress')
      ?.getAttribute('value'),
  ).toBe('0');
  const eos = container.querySelector('summary[aria-label="EOS: Starting · Dispatcher arm"]')!;
  expect(eos.parentElement?.querySelector('progress')?.getAttribute('value')).toBe('50');
  expect(eos.parentElement?.textContent).toContain('EOS runtime · PID 21');
  await act(async () => root.unmount());
});

it('opens the library, wiring guide and settings in the main pane', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount(undefined, undefined, <p>Workbench settings</p>);
  try {
    const header = container.querySelector('.node-graph-library-context')!;
    const sidebar = header.nextElementSibling!;
    expect(header.querySelector('[aria-label="Graph files"]')).toBeTruthy();
    expect(header.querySelector('.node-graph-control-tabs')).toBeNull();
    expect(container.textContent).not.toContain('Load current node demo');
    const content = container.querySelector('.node-graph-control-content')!;
    expect(sidebar.querySelector('[aria-label="New EOS instance ID"]')).toBeNull();
    expect(sidebar.textContent).not.toContain('Workbench settings');
    for (const id of ['node-graph-library-panel', 'node-graph-wiring', 'node-graph-settings']) {
      const button = sidebar.querySelector<HTMLButtonElement>(`[aria-controls="${id}"]`)!;
      await act(async () => button.click());
      expect(button.getAttribute('aria-pressed')).toBe('true');
      expect(content.querySelector(`#${id}`)?.closest('[hidden]')).toBeNull();
    }
    expect(content.querySelector('#node-graph-library-panel')?.closest('[hidden]')).toBeTruthy();
  } finally {
    await act(async () => root.unmount());
  }
});

it('shows a saved missing-input warning without making the graph read-only', async () => {
  const warning = {
    path: '/cores/ei/layers/bridge/groups/input/nodes/trigger/inputs/activation',
    code: 'edge_required_input',
    message: 'required input activation is not connected',
  };
  mocks.snapshot.mockResolvedValue({
    ...snapshot('a'.repeat(64)),
    graph: { revision: 'a'.repeat(64), graph, warnings: [warning] },
  });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  expect(container.textContent).toContain('Warning');
  expect(container.textContent).toContain(warning.message);
  expect(
    [...container.querySelectorAll('button')].find((button) => button.textContent === 'Apply graph')
      ?.disabled,
  ).toBe(false);
  await act(async () => root.unmount());
});

it('renders a revision checked graph while optional status and readiness are stalled', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockImplementation(() => new Promise(() => undefined));
  mocks.readiness.mockImplementation(() => new Promise(() => undefined));
  mocks.sets.mockImplementation(() => new Promise(() => undefined));
  const { container, root } = await mount();
  expect(container.querySelector('.node-graph-canvas .react-flow__pane')).toBeTruthy();
  expect(container.textContent).toContain('Saved: aaaaaaaa');
  expect(container.textContent).not.toContain('Package node sets');
  expect(mocks.sets).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('shows startup once in the Workbench footer with a direct Logs button', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'starting',
    startup_phase: 'starting_owners',
    run_id: null,
    run_id_state: 'unknown',
    active_revision: null,
  });
  const openPanel = vi.fn();
  const message = publishUiMessage('Starting deployment', 'info', false);
  const { container, root } = await mount(openPanel, undefined, undefined, true);
  const footer = container.querySelector('footer')!;
  expect(container.querySelector('main')?.textContent).not.toContain('Starting deployment');
  expect(footer.textContent?.match(/Starting deployment/g)).toHaveLength(1);
  await act(async () =>
    [...footer.querySelectorAll('button')]
      .find((button) => button.textContent === 'View Logs')
      ?.click(),
  );
  expect(openPanel).toHaveBeenCalledWith('logs');
  await act(async () => {
    if (message) dismissUiMessage(message);
  });
  await act(async () => root.unmount());
});

it('shows installed packages in the node library and refreshes inventory and catalog', async () => {
  const pkg = {
    schema_version: 2,
    id: 'cog',
    version: '1.2.0',
    source_commit: 'abc123',
    asset_sha256: 'def456',
    local_link: null,
    configurable: false,
  };
  mocks.installed.mockResolvedValue({ installed: [pkg] });
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  await openNodeLibrary(container);
  expect(
    container.querySelector('#node-graph-library-panel .node-package-library')?.closest('[hidden]'),
  ).toBeNull();
  const packageSummary = [...container.querySelectorAll('summary')].find((item) =>
    item.textContent?.includes('cog@1.2.0'),
  )!;
  await act(async () => packageSummary.click());
  expect(container.querySelector('.node-graph-side')?.textContent).toContain('abc123');
  expect(container.querySelector('.node-graph-side')?.textContent).toContain(
    'no configuration descriptor',
  );
  expect(container.textContent).toContain('contributes no definitions');
  const previousCalls = mocks.snapshot.mock.calls.length;
  await act(async () =>
    container.querySelector<HTMLButtonElement>('[aria-label="Refresh packages"]')!.click(),
  );
  expect(mocks.installed.mock.calls.length).toBeGreaterThan(1);
  expect(mocks.snapshot.mock.calls.length).toBeGreaterThan(previousCalls);
  expect(container.querySelector('.node-graph-side')?.textContent).toContain('abc123');
  await act(async () => root.unmount());
});

it('follows package, node, wire, and multi-selection while preserving the package draft', async () => {
  const pkg = {
    schema_version: 2,
    id: 'cog',
    version: '1.2.0',
    source_commit: 'abc123',
    asset_sha256: 'def456',
    local_link: null,
    configurable: true,
  };
  mocks.installed.mockResolvedValue({ installed: [pkg, { ...pkg, id: 'other' }] });
  const type = {
    id: 'isos.ui.demo@v0.2',
    core: 'isos',
    layer: 'ui',
    group: 'demo',
    kind: 'software',
    lifecycle: 'internal',
    description: 'Demo type',
    settings: [],
    inputs: [{ name: 'in' }],
    outputs: [{ name: 'out' }],
  };
  const connected = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: {
        layers: {
          ui: {
            groups: {
              demo: {
                nodes: {
                  first: { id: 'first', node_type: type.id },
                  second: {
                    id: 'second',
                    node_type: type.id,
                    inputs: { in: { node: 'isos/ui/demo/first', output: 'out' } },
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: connected },
    selected: { types: [type] },
    global: { types: [] },
    reason: null,
  });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  await openNodeLibrary(container);
  const summaries = [...container.querySelectorAll('summary')].filter((item) =>
    item.textContent?.includes('@1.2.0'),
  );
  await act(async () => summaries[0].click());
  const draft = container.querySelector<HTMLInputElement>('[aria-label="Package draft"]')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
      draft,
      'keep me',
    );
    draft.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Select isos/ui/demo/first')!
      .click(),
  );
  expect(container.querySelector('.node-graph-side .node-graph-identity')?.textContent).toBe(
    'Node pathisos/ui/demo/firstNode typeisos.ui.demo@v0.2',
  );
  const profile = container.querySelector('.node-graph-inspector')!;
  expect(profile.querySelector('header p')?.textContent).toBe('Demo type');
  const information = profile.querySelector('[aria-label="Node information"]')!;
  const settings = profile.querySelector('fieldset[aria-label="Settings"]')!;
  expect(
    information.compareDocumentPosition(settings) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  expect(container.querySelector('.node-graph-debug-details')).toBeNull();
  expect(
    container.querySelector('#node-graph-inspector .control-fieldset[data-expanded="true"]'),
  ).toBeNull();
  expect(draft.value).toBe('keep me');
  expect(draft.closest('[hidden]')).toBeTruthy();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Select multiple')!
      .click(),
  );
  expect(container.querySelector('.node-graph-multi-selection')?.textContent).toContain(
    '2 nodes selected',
  );
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Select edge')!
      .click(),
  );
  expect(container.querySelector('.node-graph-side')?.textContent).toContain('out');
  await openNodeLibrary(container);
  await act(async () => summaries[0].click());
  expect(draft.closest('[hidden]')).toBeNull();
  expect(draft.value).toBe('keep me');
  await act(async () =>
    container
      .querySelector<HTMLButtonElement>('.node-graph-catalog-browser .node-library-type')!
      .click(),
  );
  expect(container.querySelector('.node-library-type-details')?.textContent).toContain(type.id);
  await act(async () => summaries[0].click());
  expect(draft.value).toBe('keep me');
  const confirm = vi.fn(() => false);
  vi.stubGlobal('confirm', confirm);
  await act(async () =>
    [...container.querySelectorAll('summary')]
      .find((item) => item.textContent?.includes('other@1.2.0'))!
      .click(),
  );
  expect(confirm).toHaveBeenCalledTimes(1);
  expect(draft.value).toBe('keep me');
  await act(async () => root.unmount());
});

it('clears package details when refreshed inventory removes the selection', async () => {
  const pkg = {
    schema_version: 2,
    id: 'cog',
    version: '1.2.0',
    source_commit: 'abc123',
    asset_sha256: 'def456',
    local_link: null,
    configurable: false,
  };
  mocks.installed.mockResolvedValueOnce({ installed: [pkg] }).mockResolvedValue({ installed: [] });
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  await openNodeLibrary(container);
  await act(async () =>
    [...container.querySelectorAll('summary')]
      .find((item) => item.textContent?.includes('cog@1.2.0'))!
      .click(),
  );
  expect(container.querySelector('.node-graph-side')?.textContent).toContain('abc123');
  await act(async () =>
    container.querySelector<HTMLButtonElement>('[aria-label="Refresh packages"]')!.click(),
  );
  expect(container.querySelector('.node-graph-side')?.textContent).not.toContain('abc123');
  expect(container.querySelector('.node-graph-side')?.textContent).toContain(
    'No installed packages',
  );
  await act(async () => root.unmount());
});

it('keeps owner choices visible but disabled while a changed draft refreshes', async () => {
  const path = 'isos/eos_hardware/base/drive';
  const type = {
    id: 'isos.eos_hardware.base@v0.2',
    core: 'isos',
    layer: 'eos_hardware',
    group: 'base',
    kind: 'base',
    lifecycle: 'adapter',
    settings: [],
    inputs: [],
    outputs: [],
  };
  const family = {
    id: 'mock-v1',
    device_kinds: ['base'],
    compiled: true,
    available: true,
    transport: 'in_process',
    description: 'Mock',
  };
  const hardwareGraph = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: {
        layers: {
          eos_hardware: {
            groups: {
              base: {
                nodes: {
                  drive: {
                    id: 'drive',
                    node_type: type.id,
                    frame_id: 'base',
                    adapter: { type: 'mock-v1', settings: { device_id: 'base-a' } },
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  const groups = [
    {
      node_path: path,
      setting: 'adapter.type',
      selected: 'mock-v1',
      options: [
        {
          value: 'mock-v1',
          label: 'Mock',
          description: '',
          available: true,
          reason_code: null,
          reason: null,
        },
      ],
    },
    {
      node_path: path,
      setting: 'adapter.settings.device_id',
      selected: 'base-a',
      options: [
        {
          value: 'base-a',
          label: 'Base A',
          description: '',
          available: true,
          reason_code: null,
          reason: null,
        },
      ],
    },
  ];
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: hardwareGraph },
    selected: { types: [type], adapter_families: [family] },
    global: { types: [] },
    reason: null,
  });
  mocks.status.mockResolvedValue(status);
  mocks.options.mockResolvedValueOnce({
    adapter_families: [family],
    primitive_bindings: [],
    targets: [],
    setting_options: groups,
  });
  const { container, root } = await mount();
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 300));
  });
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === `Select ${path}`)!
      .click(),
  );
  expect(
    [...container.querySelectorAll('.node-graph-catalog-selector select')].some(
      (item) => !item.hasAttribute('disabled') && item.textContent?.includes('Base A'),
    ),
  ).toBe(true);
  let rejectRefresh!: (reason: Error) => void;
  mocks.options.mockImplementation(
    () =>
      new Promise((_resolve, reject) => {
        rejectRefresh = reject;
      }),
  );
  const frame = [...container.querySelectorAll('label')]
    .find((label) => label.textContent?.startsWith('frame_id'))!
    .querySelector('input')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
      frame,
      'base-new',
    );
    frame.dispatchEvent(new Event('input', { bubbles: true }));
    frame.dispatchEvent(new Event('focusout', { bubbles: true }));
  });
  expect(container.querySelector('.node-graph-inspector')?.textContent).toContain(
    'Refreshing choices',
  );
  const stale = [
    ...container.querySelectorAll<HTMLSelectElement>('.node-graph-catalog-selector select'),
  ].find((item) => item.textContent?.includes('Base A'))!;
  expect(stale.disabled).toBe(true);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 300));
    rejectRefresh(new Error('owner unavailable'));
  });
  expect(container.querySelector('.node-graph-inspector')?.textContent).toContain(
    'Choice refresh failed',
  );
  expect(stale.disabled).toBe(true);
  expect(container.querySelector<HTMLButtonElement>('.node-graph-primary-action')?.disabled).toBe(
    false,
  );
  await act(async () => root.unmount());
});

it('focuses a background field on right-click and swaps layers with Tab', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  const canvas = container.querySelector<HTMLDivElement>('[data-module="canvas"]')!;
  const details = container.querySelector<HTMLDivElement>('[data-module="details"]')!;
  expect(details.inert).toBe(true);

  const control = document.createElement('input');
  details.append(control);
  const clicked = vi.fn();
  control.addEventListener('click', clicked);
  Object.defineProperty(document, 'elementFromPoint', { value: () => control, configurable: true });
  try {
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    expect(clicked).toHaveBeenCalledOnce();
    expect(document.activeElement).toBe(control);
    expect(details.inert).toBe(false);
    expect(details.getAttribute('data-layer')).toBe('back');
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('auxclick', { button: 1, bubbles: true })),
    );
    expect(clicked).toHaveBeenCalledTimes(2);
    await act(async () =>
      control.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })),
    );
    expect(document.activeElement).toBe(canvas);
    expect(details.inert).toBe(true);
    const selector = document.createElement('select');
    selector.append(new Option('First', 'first'), new Option('Second', 'second'));
    details.append(selector);
    const changed = vi.fn();
    selector.addEventListener('change', changed);
    Object.defineProperty(document, 'elementFromPoint', {
      value: () => selector,
      configurable: true,
    });
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    const option = container.querySelectorAll<HTMLButtonElement>('[role="option"]')[1]!;
    await act(async () => option.click());
    expect(selector.value).toBe('second');
    expect(changed).toHaveBeenCalledOnce();
    selector.remove();
    const paragraph = document.createElement('p');
    paragraph.textContent = 'background text';
    details.append(paragraph);
    const text = paragraph.firstChild!;
    Object.defineProperty(document, 'elementFromPoint', {
      value: () => paragraph,
      configurable: true,
    });
    Object.defineProperty(document, 'caretPositionFromPoint', {
      value: (x: number) => ({ offsetNode: text, offset: x === 10 ? 0 : 10 }),
      configurable: true,
    });
    const click = vi.fn();
    paragraph.addEventListener('click', click);
    const pointer = (name: string, x: number, buttons: number): MouseEvent => {
      const event = new MouseEvent(name, { button: 2, buttons, clientX: x, bubbles: true });
      Object.defineProperty(event, 'pointerId', { value: 1 });
      return event;
    };
    try {
      await act(async () => {
        canvas.dispatchEvent(pointer('pointerdown', 10, 2));
        canvas.dispatchEvent(pointer('pointermove', 30, 2));
        canvas.dispatchEvent(pointer('pointerup', 30, 0));
        canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true }));
      });
      expect(document.getSelection()?.toString()).toBe('background');
      expect(click).not.toHaveBeenCalled();
      expect(details.getAttribute('data-layer')).toBe('back');
      expect(document.activeElement).toBe(details);

      control.value = 'editable text';
      vi.spyOn(control, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 100, 24));
      Object.defineProperty(document, 'elementFromPoint', {
        value: () => control,
        configurable: true,
      });
      Object.defineProperty(document, 'caretPositionFromPoint', {
        value: (x: number) => ({
          offsetNode: document.body.lastElementChild?.firstChild,
          offset: x === 10 ? 0 : 8,
        }),
        configurable: true,
      });
      await act(async () => {
        canvas.dispatchEvent(pointer('pointerdown', 10, 2));
        canvas.dispatchEvent(pointer('pointermove', 30, 2));
        canvas.dispatchEvent(pointer('pointerup', 30, 0));
      });
      expect(document.activeElement).toBe(control);
      expect(control.value.slice(control.selectionStart!, control.selectionEnd!)).toBe('editable');
    } finally {
      Reflect.deleteProperty(document, 'caretPositionFromPoint');
      document.getSelection()?.removeAllRanges();
      paragraph.remove();
    }
  } finally {
    control.remove();
    Reflect.deleteProperty(document, 'elementFromPoint');
  }
  await act(async () =>
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true })),
  );
  expect(canvas.inert).toBe(true);
  expect(details.inert).toBe(false);
  await act(async () =>
    details.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true })),
  );
  expect(details.inert).toBe(true);
  await act(async () => root.unmount());
});

it('saves a newly created empty plane without changing the graph', async () => {
  const named = graph;
  const revision = 'a'.repeat(64);
  mocks.snapshot.mockResolvedValue({
    ...snapshot(revision),
    graph: { graph: named, revision, pool_name: 'sample' },
  });
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'sample', revision, version: named.version }] });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  vi.stubGlobal(
    'prompt',
    vi.fn(() => 'survey'),
  );
  const create = container.querySelector<HTMLButtonElement>('[aria-label="New plane"]')!;
  await act(async () => create.click());
  const save = container.querySelector<HTMLButtonElement>('[aria-label="Save current graph"]')!;
  await act(async () => save.click());
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'sample',
    '',
    expect.objectContaining({
      custom_planes: ['survey'],
    }),
  );
  expect(mocks.putPool).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('reports a missing disk demo without substituting a bundled draft', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('b'.repeat(64)));
  mocks.poolEntry.mockRejectedValue(new Error('graph pool entry not found'));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'b'.repeat(64), version: '0.2.2' }],
  });
  const { container, root } = await mount();
  await openGraphPlane(container, 'demo');
  expect(mocks.poolEntry).toHaveBeenCalledWith('demo');
  expect(container.textContent).toContain('Saved: bbbbbbbb');
  expect(mocks.putPool).not.toHaveBeenCalled();
  expect(mocks.apply).not.toHaveBeenCalled();
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('opens a named pool file and saves back to that file', async () => {
  const currentRevision = 'a'.repeat(64);
  const poolRevision = 'b'.repeat(64);
  const poolGraph = {
    version: '0.2.2',
    requirements: { isos_min_inclusive: '0.2.2', isos_max_exclusive: '0.2.3', packages: {} },
    eos_instances: { primary: {} },
    robot: { id: 'test', name: 'Pool robot' },
    cores: { isos: { layers: {} } },
  };
  mocks.snapshot.mockResolvedValue(snapshot(currentRevision));
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'sample', revision: poolRevision, version: '0.3.0' }],
  });
  mocks.poolEntry.mockResolvedValue({ name: 'sample', revision: poolRevision, graph: poolGraph });
  mocks.putPool.mockResolvedValue({ name: 'sample', revision: 'c'.repeat(64), graph: poolGraph });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  const memory = await openGraphPlane(container, 'sample', 'Memory');
  expect(memory.getAttribute('aria-current')).toBe('page');
  const reads = mocks.poolEntry.mock.calls.length;
  const main = await openGraphPlane(container, 'sample');
  expect(main.getAttribute('aria-current')).toBe('page');
  expect(mocks.poolEntry).toHaveBeenCalledTimes(reads);
  expect(container.textContent).toContain('Editing: sample. Save will replace');
  expect(mocks.apply).not.toHaveBeenCalled();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save file')!
      .click(),
  );
  expect(mocks.putPool).toHaveBeenCalledWith('sample', poolRevision, poolGraph);
  expect(mocks.apply).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('rejects nested legacy graphs without offering conversion', async () => {
  const legacy = {
    version: '0.2.1',
    robot: { id: 'old', name: 'Old' },
    cores: { isos: { layers: {} }, ei: { layers: {} }, eos: { layers: {} } },
  };
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'legacy', revision: 'b'.repeat(64), version: '0.2.1' }],
  });
  mocks.poolEntry.mockResolvedValue({ name: 'legacy', revision: 'b'.repeat(64), graph: legacy });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await openGraphPlane(container, 'legacy');
  expect(
    getBrowserLogs().some((line) => line.message === 'Selected pool graph cannot be opened.'),
  ).toBe(true);
  expect(container.textContent).not.toContain('Preview conversion');
  expect(mocks.putPool).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('restores file geometry, saves moved nodes and reloads them without browser storage', async () => {
  const revision = 'a'.repeat(64);
  const nodeType = 'ei.bridge.monitor.arm_status@v0.2';
  const nodePath = 'ei/bridge/monitor/arm_status';
  const demo = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          bridge: {
            groups: {
              monitor: {
                nodes: {
                  arm_status: { id: 'arm_status', node_type: nodeType, label: 'EI bridge monitor' },
                },
              },
            },
          },
        },
      },
    },
  };
  const eiType = {
    id: nodeType,
    core: 'ei',
    layer: 'bridge',
    group: 'monitor',
    kind: 'software',
    lifecycle: 'internal',
    description: 'Read-only monitor pass',
    settings: [{ name: 'forward_rate_hz', data_type: 'number', default: 20, required: false }],
    inputs: [],
    outputs: [],
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision, graph: demo },
    selected: { types: [eiType] },
    global: { types: [] },
    reason: null,
  });
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'demo', revision, version: '0.3.0' }] });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: demo });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  mocks.layout.mockResolvedValue({
    revision: 'layout-r1',
    layout: { schema_version: '0.1.0', positions: { [nodePath]: { x: 900, y: 500 } }, mirrors: {} },
  });
  localStorage.setItem('isosui-v2-layout:test', JSON.stringify({ [nodePath]: { x: 1, y: 2 } }));
  const { container, root } = await mount();
  await openGraphPlane(container, 'demo');
  expect(container.textContent).toContain('Saved ·');
  const node = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === `Select ${nodePath}`,
  )!;
  expect(node.getAttribute('data-x')).toBe('900');
  expect(node.getAttribute('data-y')).toBe('500');
  await act(async () => node.click());
  expect(container.textContent).toContain('Read-only monitor pass');
  expect(container.textContent).toContain('forward_rate_hz');
  await act(async () => node.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  expect(container.textContent).toContain('Unsaved changes');
  mocks.putLayout.mockImplementation(async (_name: string, _revision: string, layout: unknown) => {
    const document = { revision: 'layout-r2', layout };
    mocks.layout.mockResolvedValue(document);
    return document;
  });
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save file')!
      .click(),
  );
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'demo',
    'layout-r1',
    expect.objectContaining({
      positions: expect.objectContaining({ [nodePath]: { x: 1234, y: 567 } }),
    }),
  );
  expect(container.textContent).toContain('Saved ·');
  await act(async () => root.unmount());
  localStorage.clear();
  const reopened = await mount();
  const restored = [...reopened.container.querySelectorAll('button')].find(
    (button) => button.textContent === `Select ${nodePath}`,
  )!;
  expect(restored.getAttribute('data-x')).toBe('1234');
  expect(restored.getAttribute('data-y')).toBe('567');
  await act(async () => reopened.root.unmount());
});

it('opens the last existing pool file and keeps its name in the browser', async () => {
  const revision = 'b'.repeat(64);
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool.mockResolvedValue({
    graphs: [
      { name: 'demo', revision: 'a'.repeat(64), version: '0.3.0' },
      { name: 'custom', revision, version: '0.3.0' },
    ],
  });
  mocks.poolEntry.mockImplementation(async (name: string) => ({ name, revision, graph }));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  localStorage.setItem('isosui-graph-pool-last-name', 'custom');
  const { container, root } = await mount();
  expect(mocks.poolEntry).toHaveBeenCalledWith('custom');
  expect(container.textContent).toContain('Editing: custom. Save will replace');
  expect(localStorage.getItem('isosui-graph-pool-last-name')).toBe('custom');
  await act(async () => root.unmount());
});

it('asks for a new file name when the remembered pool file is missing', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool.mockResolvedValue({ graphs: [] });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  localStorage.setItem('isosui-graph-pool-last-name', 'deleted');
  const { container, root } = await mount();
  expect(container.textContent).toContain('file is missing; Save will ask for a new name');
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save file')!
      .click(),
  );
  expect(window.prompt).toHaveBeenCalled();
  expect(mocks.putPool).toHaveBeenCalledWith('new-graph', '', graph);
  await act(async () => root.unmount());
});

it('falls back to demo when the remembered graph file is missing', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'a'.repeat(64), version: '0.3.0' }],
  });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision: 'a'.repeat(64), graph });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  localStorage.setItem('isosui-graph-pool-last-name', 'deleted');
  const { container, root } = await mount();
  expect(mocks.poolEntry).toHaveBeenCalledWith('demo');
  expect(container.textContent).toContain(
    'The last graph file “deleted” is missing. Opened “demo”.',
  );
  expect(localStorage.getItem('isosui-graph-pool-last-name')).toBe('demo');
  await act(async () => root.unmount());
});

it('explains that a saved graph file needs Apply before deployment', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.readiness.mockResolvedValue({
    cores: [
      {
        core: 'eos',
        path: '/bin/eos',
        version: '0.3.0',
        compatible: true,
        configured: true,
        graph_configured: true,
        running: false,
        ready: false,
        reason: 'pending_apply',
        action: 'Apply',
      },
    ],
  });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await act(async () => {
    await Promise.resolve();
  });
  expect(container.textContent).toContain(
    'Graph file saved; Apply to update deployment configuration',
  );
  await act(async () => root.unmount());
});

it('offers Save As when a bound file disappears during Save', async () => {
  const revision = 'b'.repeat(64);
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool
    .mockResolvedValueOnce({ graphs: [{ name: 'demo', revision, version: '0.3.0' }] })
    .mockResolvedValueOnce({ graphs: [{ name: 'demo', revision, version: '0.3.0' }] })
    .mockResolvedValue({ graphs: [] });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph });
  mocks.putPool
    .mockRejectedValueOnce(new Error('file missing'))
    .mockResolvedValueOnce({ name: 'new-graph', revision: 'c'.repeat(64), graph });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save file')!
      .click(),
  );
  expect(mocks.putPool).toHaveBeenNthCalledWith(1, 'demo', revision, graph);
  expect(mocks.putPool).toHaveBeenNthCalledWith(2, 'new-graph', '', graph);
  expect(localStorage.getItem('isosui-graph-pool-last-name')).toBe('new-graph');
  await act(async () => root.unmount());
});

it('retries Apply on the exact saved revision without checking or rewriting the graph', async () => {
  const revision = 'a'.repeat(64);
  mocks.snapshot.mockResolvedValue(snapshot(revision));
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'demo', revision, version: '0.2.2' }] });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph });
  mocks.apply
    .mockRejectedValueOnce(new Error('generated config failed'))
    .mockResolvedValue({ pool_name: 'demo', revision, graph });
  const { container, root } = await mount();
  try {
    const apply = () =>
      [...container.querySelectorAll('button')].find(
        (button) => button.textContent === 'Apply graph',
      )!;
    await act(async () => apply().click());
    await act(async () => apply().click());
    expect(mocks.apply).toHaveBeenCalledTimes(2);
    expect(mocks.apply).toHaveBeenNthCalledWith(1, 'demo', revision);
    expect(mocks.apply).toHaveBeenNthCalledWith(2, 'demo', revision);
    expect(mocks.putPool).not.toHaveBeenCalled();
    expect(mocks.putLayout).not.toHaveBeenCalled();
    expect(mocks.validate).not.toHaveBeenCalled();
  } finally {
    await act(async () => root.unmount());
  }
});

it('lets the operator edit and save a pool draft when a node type is absent from the catalog', async () => {
  const nodeType = 'ei.bridge.monitor.unknown@v0.2';
  const draft = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          bridge: {
            groups: { monitor: { nodes: { unknown: { id: 'unknown', node_type: nodeType } } } },
          },
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'other', revision: 'b'.repeat(64), version: '0.3.0' }],
  });
  mocks.poolEntry.mockResolvedValue({ name: 'other', revision: 'b'.repeat(64), graph: draft });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await openGraphPlane(container, 'other');
  expect(container.textContent).toContain(`Unsupported definition ${nodeType}`);
  expect(getBrowserLogs()).toContainEqual(
    expect.objectContaining({
      event_code: 'graph_catalog_notice',
      message: `Unsupported definition ${nodeType} at ei/bridge/monitor/unknown.`,
    }),
  );
  const button = (label: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === label)!;
  expect(button('Apply graph').disabled).toBe(false);
  await act(async () => button('Select ei/bridge/monitor/unknown').click());
  const inspector = container.querySelector('#node-graph-inspector')!;
  const toggle = (title: string) =>
    [...inspector.querySelectorAll<HTMLButtonElement>('legend button')].find((item) =>
      item.textContent?.includes(title),
    )!;
  await act(async () => toggle('Advanced').click());
  await act(async () => toggle('settings (undeclared)').click());
  const addSettings = toggle('settings (undeclared)').closest('fieldset')!;
  const field = addSettings.querySelector<HTMLInputElement>('input')!;
  const type = addSettings.querySelector<HTMLSelectElement>('select')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
      field,
      'repaired',
    );
    field.dispatchEvent(new Event('input', { bubbles: true }));
    type.value = 'boolean';
    type.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await act(async () =>
    [...addSettings.querySelectorAll('button')]
      .find((item) => item.textContent === 'Add field')!
      .click(),
  );
  const repaired = addSettings.querySelector<HTMLButtonElement>(
    '[role="switch"][aria-label$=".repaired"]',
  )!;
  await act(async () => repaired.click());
  await act(async () => button('Save file').click());
  expect(mocks.putPool).toHaveBeenCalledWith(
    'other',
    'b'.repeat(64),
    expect.objectContaining({
      cores: expect.objectContaining({
        ei: {
          layers: {
            bridge: {
              groups: {
                monitor: {
                  nodes: {
                    unknown: expect.objectContaining({ settings: { repaired: true } }),
                  },
                },
              },
            },
          },
        },
      }),
    }),
  );
  expect(mocks.apply).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('keeps the editor open when a selected owner type omits empty catalog arrays', async () => {
  const sparseType = {
    id: 'isos.ei_cognition.builder@v0.2',
    core: 'isos',
    layer: 'ei_cognition',
    group: 'context',
    kind: 'software',
    lifecycle: 'internal',
  };
  const nodePath = 'isos/ei_cognition/context/builder';
  const graphWithNode = {
    version: '0.2.2',
    requirements: { isos_min_inclusive: '0.2.2', isos_max_exclusive: '0.2.3', packages: {} },
    eos_instances: { primary: {} },
    robot: { id: 'test', name: 'Test' },
    cores: {
      isos: {
        layers: {
          ei_cognition: {
            groups: {
              context: {
                nodes: {
                  builder: {
                    id: 'builder',
                    node_type: sparseType.id,
                    label: 'Builder',
                    description: '',
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: graphWithNode },
    selected: { types: [sparseType] },
    global: { types: [] },
    reason: null,
  });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === `Select ${nodePath}`)!
      .click(),
  );
  expect(container.textContent).toContain('Capabilities');
  const labelField = [...container.querySelectorAll('.node-graph-side label')].find(
    (label) => label.textContent === 'Label',
  );
  expect(labelField?.querySelector('input')?.value).toBe('Builder');
  await act(async () => root.unmount());
});

it('keeps the workbench visible when an owner setting omits its data type', async () => {
  const nodeType = 'ei.bridge.monitor.arm_status@v0.2';
  const graphWithNode = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          bridge: {
            groups: {
              monitor: {
                nodes: {
                  arm_status: { id: 'arm_status', node_type: nodeType, label: 'EI bridge monitor' },
                },
              },
            },
          },
        },
      },
    },
  };
  const type = {
    id: nodeType,
    core: 'ei',
    layer: 'bridge',
    group: 'monitor',
    kind: 'software',
    lifecycle: 'internal',
    settings: [{ name: 'forward_rate_hz', type: 'number', default: 20, required: false }],
    inputs: [],
    outputs: [],
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: graphWithNode },
    selected: { types: [type] },
    global: { types: [] },
    reason: null,
  });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Select ei/bridge/monitor/arm_status')!
      .click(),
  );
  expect(container.textContent).toContain('forward_rate_hz');
  expect(container.querySelector('.node-graph-canvas')).toBeTruthy();
  await act(async () => root.unmount());
});

it('presents the selected catalog settings and their limits in the node configuration panel', async () => {
  const nodeType = 'ei.bridge.monitor.arm_status@v0.2';
  const node = {
    id: 'arm_status',
    node_type: nodeType,
    label: 'EI bridge monitor',
    description: '',
    settings: { model: 'previous-model', nickname: null },
  };
  const graphWithNode = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: { layers: { bridge: { groups: { monitor: { nodes: { arm_status: node } } } } } },
    },
  };
  const type = {
    id: nodeType,
    core: 'ei',
    layer: 'bridge',
    group: 'monitor',
    kind: 'software',
    lifecycle: 'internal',
    inputs: [],
    outputs: [],
    settings: [
      {
        name: 'model',
        data_type: 'string',
        required: true,
        selector: { provider: 'owner', resource: 'models' },
      },
      { name: 'nickname', data_type: 'string', required: false, default: 'fallback' },
      {
        name: 'routing',
        data_type: 'object',
        required: false,
        default: { retries: { maximum: 3 } },
      },
      {
        name: 'skills',
        data_type: 'object_array',
        required: false,
        min_items: 1,
        max_items: 4,
        items_schema: { required: ['id'] },
      },
    ],
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: graphWithNode },
    selected: { types: [type] },
    global: { types: [] },
    reason: null,
  });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  try {
    await act(async () =>
      [...container.querySelectorAll('button')]
        .find((button) => button.textContent === 'Select ei/bridge/monitor/arm_status')!
        .click(),
    );
    const panel = container.querySelector('.node-graph-inspector')!;
    const info = panel.querySelector('.node-graph-profile-info')!;
    const settings = panel.querySelector('.node-graph-profile-settings')!;
    expect(info.querySelector('input, textarea, select')).toBeNull();
    const fields = [...settings.querySelectorAll('label')];
    const model = fields.find((field) => field.textContent === 'model')!.querySelector('input')!;
    expect(model.value).toBe('previous-model');
    expect(model.disabled).toBe(true);
    expect(
      fields.find((field) => field.textContent === 'nickname')!.querySelector('input')!.value,
    ).toBe('');
    expect(panel.textContent).toContain('1…4 items');
    expect(panel.textContent).toContain('Item constraints');
    expect(
      [...settings.querySelectorAll('legend')].filter((legend) => legend.textContent === 'routing'),
    ).toHaveLength(1);
    expect(
      settings.querySelector('[aria-label="routing.retries.maximum"]')?.getAttribute('placeholder'),
    ).toBe('3');
    expect(settings.textContent).not.toContain('{"retries"');
  } finally {
    await act(async () => root.unmount());
  }
});

it('keeps the last graph visible while an explicit snapshot reload is slow', async () => {
  mocks.snapshot.mockResolvedValueOnce(snapshot('a'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  let finishReload!: (value: GraphCatalogSnapshot) => void;
  mocks.snapshot.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        finishReload = resolve;
      }),
  );
  await openGraphFiles(container);
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Reload current file')!
      .click(),
  );
  expect(container.querySelector('.node-graph-canvas .react-flow__pane')).toBeTruthy();
  expect(container.textContent).toContain('Saved: aaaaaaaa');
  await act(async () => finishReload(snapshot('b'.repeat(64))));
  expect(container.textContent).toContain('Saved: bbbbbbbb');
  await act(async () => root.unmount());
});

it('leaves Stop enabled during a pending graph validation', async () => {
  mocks.status.mockResolvedValue(status);
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  let finishValidation!: (value: {
    valid: boolean;
    diagnostics: { path: string; code: string; message: string }[];
  }) => void;
  mocks.validate.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishValidation = resolve;
      }),
  );
  mocks.stop.mockResolvedValue({
    stopped: [],
    terminal: { run_id: 'run-a', outcome: 'confirmed', reason_code: null, processes: [] },
  });
  const { container, root } = await mount();
  await openGraphFiles(container);
  const button = (text: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === text)!;
  await act(async () => button('Check graph').click());
  expect((button('Stop') as HTMLButtonElement).disabled).toBe(false);
  await act(async () => button('Stop').click());
  expect(mocks.stop).toHaveBeenCalledOnce();
  await act(async () =>
    finishValidation({
      valid: false,
      diagnostics: [
        { path: '/nodes/a', code: 'invalid', message: 'Invalid setting' },
        { path: '/nodes/b', code: 'invalid', message: 'Invalid port' },
      ],
    }),
  );
  expect(
    getBrowserLogs()
      .filter((line) => line.event_code === 'graph_validation_error')
      .slice(-2)
      .map((line) => line.message),
  ).toEqual(['/nodes/a: Invalid setting', '/nodes/b: Invalid port']);
  await act(async () => root.unmount());
});

it('does not let an old refresh overwrite a newer package catalog fence', async () => {
  mocks.status.mockResolvedValue(status);
  mocks.snapshot.mockResolvedValueOnce(snapshot('a'.repeat(64)));
  const { container, root } = await mount();
  let finishOld!: (value: GraphCatalogSnapshot) => void;
  mocks.snapshot
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishOld = resolve;
        }),
    )
    .mockResolvedValueOnce(snapshot('b'.repeat(64)));
  await openGraphFiles(container);
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Reload current file')!
      .click(),
  );
  await act(async () => window.dispatchEvent(new Event('isosui:packages-changed')));
  expect(container.textContent).toMatch(
    /Saved graph revision changed\.|Graph catalog could not be checked\./,
  );
  await act(async () => finishOld(snapshot('c'.repeat(64))));
  expect(container.textContent).toMatch(
    /Saved graph revision changed\.|Graph catalog could not be checked\./,
  );
  expect(container.textContent).not.toContain('cccccccc');
  await act(async () => root.unmount());
});

it('keeps Stop available during a launch from stopped and converges after a late Run', async () => {
  const stopped = { ...status, state: 'stopped', run_id: null, processes: [] } as ProcessStatus;
  mocks.status.mockResolvedValue(stopped);
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.validate.mockResolvedValue({ valid: true, diagnostics: [], edges: [] });
  let finishRun!: (value: ProcessStatus) => void;
  mocks.control.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishRun = resolve;
      }),
  );
  mocks.stop.mockResolvedValue({
    stopped: [],
    terminal: { run_id: 'run-a', outcome: 'confirmed', reason_code: null, processes: [] },
  });
  const { container, root } = await mount();
  const button = (text: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === text)!;
  await act(async () => button('Save and Run').click());
  expect((button('Stop') as HTMLButtonElement).disabled).toBe(false);
  await act(async () => button('Stop').click());
  expect(mocks.stop).toHaveBeenCalledOnce();
  await act(async () => finishRun(status));
  expect(mocks.stop).toHaveBeenCalledTimes(2);
  expect(container.textContent).not.toContain('Run confirmed');
  await act(async () => root.unmount());
});

it('fences Graph Run when the workspace Stop arrives from another surface', async () => {
  const stopped = { ...status, state: 'stopped', run_id: null, processes: [] } as ProcessStatus;
  mocks.status.mockResolvedValue(stopped);
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.validate.mockResolvedValue({ valid: true, diagnostics: [], edges: [] });
  let finishRun!: (value: ProcessStatus) => void;
  mocks.control.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishRun = resolve;
      }),
  );
  mocks.stop.mockResolvedValue({
    stopped: [],
    terminal: { run_id: 'run-a', outcome: 'confirmed', reason_code: null, processes: [] },
  });
  const { stopDeploymentConverged } = await import(
    '@/components/isos/deployment/deployment-control'
  );
  const { container, root } = await mount();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Save and Run')!
      .click(),
  );
  let workspaceStop!: Promise<unknown>;
  await act(async () => {
    workspaceStop = stopDeploymentConverged();
  });
  expect(mocks.stop).toHaveBeenCalledOnce();
  await act(async () => finishRun(status));
  await act(async () => {
    await workspaceStop;
  });
  expect(mocks.stop).toHaveBeenCalledTimes(2);
  expect(container.textContent).not.toContain('Run confirmed');
  await act(async () => root.unmount());
});

it('loads the disk demo and saves position changes against the layout revision', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('b'.repeat(64)));
  mocks.wire.mockResolvedValue({
    name: 'demo',
    revision: 'd'.repeat(64),
    graph: demoGraph,
  });
  const actual = await vi.importActual<typeof import('@/services/isos/node-graph')>(
    '@/services/isos/node-graph',
  );
  const document = await actual.getGraphPoolEntry('demo');
  mocks.poolEntry.mockResolvedValue(document);
  const diskPosition = { x: 1729, y: -456 };
  mocks.layout.mockResolvedValue({
    revision: 'layout-disk',
    layout: {
      schema_version: '0.1.0',
      positions: { 'ei/cognition/context/environment': diskPosition },
      mirrors: { 'ei/cognition/context/environment': true },
    },
  });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'd'.repeat(64), version: '0.2.2' }],
  });
  const { container, root } = await mount();
  await openGraphPlane(container, 'demo');
  for (const path of [
    'ei/cognition/context/environment',
    'ei/cognition/model/llama',
    'ei/bridge/command/execute',
    'eos/primary/interface/ingress/command',
  ])
    expect(container.textContent).toContain(`Select ${path}`);
  for (const pool of [
    'state_0',
    'state_1',
    'state_2',
    'state_3',
    'agent_image_0',
    'agent_image_1',
    'agent_image_2',
  ])
    expect(container.textContent).toContain(`Select eos/primary/pool/ingest/${pool}`);
  for (const camera of ['agentview-left', 'agentview-right', 'eye-in-hand', 'free'])
    expect(container.textContent).toContain(`Select eos/primary/hardware/camera/${camera}`);
  expect(container.textContent).not.toContain('Select isos/ui/button/trigger');
  expect(mocks.apply).not.toHaveBeenCalled();
  expect(mocks.control).not.toHaveBeenCalled();
  expect(mocks.putPool).not.toHaveBeenCalled();
  const node = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === 'Select ei/cognition/context/environment',
  )!;
  expect(node.getAttribute('data-x')).toBe(String(diskPosition.x));
  expect(node.getAttribute('data-y')).toBe(String(diskPosition.y));
  await act(async () => node.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'd'.repeat(64), version: document.graph.version }],
  });
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save file')!
      .click(),
  );
  expect(mocks.putPool).not.toHaveBeenCalled();
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'demo',
    'layout-disk',
    expect.objectContaining({ mirrors: { 'ei/cognition/context/environment': true } }),
  );
  expect(
    Object.entries(demoGraph.nodes).filter(
      ([, node]) => node.node_type === 'isos.ui.monitor.camera@v0.2',
    ),
  ).toHaveLength(1);
  expect(demoGraph.nodes['eos/primary/interface/egress/camera_0'].inputs.frame.node).toBe(
    'eos/primary/hardware/camera/free',
  );
  const visionPools = Object.entries(demoGraph.eos_instances.primary.pools).filter(
    ([, pool]) => pool.kind === 'vision',
  );
  expect(visionPools.map(([id]) => id).sort()).toEqual([
    'agent_image_0',
    'agent_image_1',
    'agent_image_2',
  ]);
  for (const [, pool] of visionPools) {
    expect(pool.source_node).toContain('/pool/ingest/agent_image_');
    const writer = Object.entries(demoGraph.nodes).find(([path]) => path === pool.source_node)?.[1];
    expect(writer).toEqual(
      expect.objectContaining({
        inputs: {
          data: expect.objectContaining({
            node: expect.stringMatching(
              /hardware\/camera\/(agentview-left|agentview-right|eye-in-hand)$/,
            ),
          }),
        },
      }),
    );
  }
  await act(async () => root.unmount());
});

it('creates a blank package draft even when the disk demo is conflicted', async () => {
  mocks.snapshot.mockRejectedValue(new Error('invalid demo graph: <<<<<<< HEAD'));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'New package graph')!
      .click(),
  );
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save file')!
      .click(),
  );
  const saved = mocks.putPool.mock.calls.at(-1)![2] as NodeGraph;
  expect(saved.version).toBe('0.2.2');
  expect(saved.eos_instances!.primary.pools).toBeUndefined();
  expect(Object.values(saved.cores).every((core) => Object.keys(core.layers).length === 0)).toBe(
    true,
  );
  expect(Object.keys(demoGraph.eos_instances.primary.pools)).toHaveLength(7);
  expect(mocks.apply).not.toHaveBeenCalled();
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('preserves a node moved while its file layout refresh is pending', async () => {
  const revision = 'a'.repeat(64);
  const path = 'ei/bridge/monitor/arm_status';
  const nodeType = 'ei.bridge.monitor.arm_status@v0.2';
  const current = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          bridge: {
            groups: {
              monitor: { nodes: { arm_status: { id: 'arm_status', node_type: nodeType } } },
            },
          },
        },
      },
    },
  };
  const catalog = {
    types: [
      {
        id: nodeType,
        core: 'ei',
        layer: 'bridge',
        group: 'monitor',
        kind: 'software',
        lifecycle: 'internal',
        settings: [],
        inputs: [],
        outputs: [],
      },
    ],
  };
  mocks.snapshot.mockResolvedValue({
    graph: { pool_name: 'demo', revision, graph: current },
    selected: catalog,
    global: { types: [] },
    reason: null,
  });
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'demo', revision, version: current.version }] });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: current });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  let resolveLayout!: (value: unknown) => void;
  mocks.layout.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        resolveLayout = resolve;
      }),
  );
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Reload current file')!
      .click(),
  );
  const node = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === `Select ${path}`,
  )!;
  await act(async () => node.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await act(async () =>
    resolveLayout({
      revision: 'old-layout',
      layout: { schema_version: '0.1.0', positions: { [path]: { x: 1, y: 2 } }, mirrors: {} },
    }),
  );
  const retained = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === `Select ${path}`,
  )!;
  expect(retained.getAttribute('data-x')).toBe('1234');
  expect(retained.getAttribute('data-y')).toBe('567');
  expect(container.textContent).toContain('Unsaved changes');
  await act(async () => root.unmount());
});

it('keeps a named draft editable when the active graph has a catalog failure', async () => {
  const revision = 'd'.repeat(64);
  const active = snapshot('a'.repeat(64));
  mocks.snapshot.mockResolvedValue({
    ...active,
    graph: {
      ...active.graph,
      pool_name: 'active',
      read_only: true,
      diagnostics: [
        { path: '/nodes', code: 'package_missing_file', message: 'Install the active package' },
      ],
    },
    selected: null,
    reason: 'Selected definition catalog is unavailable.',
  });
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'draft', revision, version: '0.2.1' }] });
  mocks.poolEntry.mockResolvedValue({ name: 'draft', revision, graph });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  await act(async () => window.dispatchEvent(new Event('isosui:packages-changed')));
  expect(container.textContent).toContain('Editing: draft');
  expect(container.textContent).not.toContain('Install the active package');
  expect(
    [...container.querySelectorAll('button')].find((item) => item.textContent === 'Apply graph')
      ?.disabled,
  ).toBe(false);
  await act(async () => root.unmount());
});

it('opens and saves a named layout while the package catalog is pending or unavailable', async () => {
  const revision = 'd'.repeat(64);
  const path = 'ei/bridge/monitor/external';
  const draft = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          bridge: {
            groups: {
              monitor: {
                nodes: {
                  external: {
                    id: 'external',
                    label: 'External monitor',
                    description: '',
                    node_type: 'ei.bridge.monitor.external@v0.2',
                    package: { id: 'vendor/camera', version: '1.0.0' },
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  let finishCatalog!: (snapshot: GraphCatalogSnapshot) => void;
  mocks.snapshot.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishCatalog = resolve;
      }),
  );
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'demo', revision, version: '0.2.1' }] });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: draft });
  mocks.layout.mockResolvedValue({
    revision: 'layout-r1',
    layout: { schema_version: '0.1.0', positions: { [path]: { x: 900, y: 500 } }, mirrors: {} },
  });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  const button = (label: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === label)!;
  expect(button(`Select ${path}`).getAttribute('data-x')).toBe('900');
  await act(async () =>
    finishCatalog({
      graph: {
        revision,
        graph: draft,
        pool_name: 'demo',
        read_only: true,
        diagnostics: [
          { path: '/nodes', code: 'package_missing_file', message: 'Install vendor/camera@1.0.0' },
        ],
      },
      selected: null,
      global: null,
      reason: 'Selected definition catalog is unavailable.',
    }),
  );
  expect(container.textContent).toContain('Install vendor/camera@1.0.0');
  expect(button('Apply graph').disabled).toBe(false);
  expect(button('Save and Run').disabled).toBe(false);
  expect(button('Check graph').disabled).toBe(false);
  await act(async () => button(`Select ${path}`).click());
  await act(async () =>
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', bubbles: true })),
  );
  await act(async () =>
    button(`Select ${path}`).dispatchEvent(new MouseEvent('dblclick', { bubbles: true })),
  );
  await act(async () => button('Save file').click());
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'demo',
    'layout-r1',
    expect.objectContaining({
      positions: { [path]: { x: 1234, y: 567 } },
      mirrors: { [path]: true },
    }),
  );
  expect(mocks.putPool).not.toHaveBeenCalled();
  mocks.apply.mockRejectedValueOnce(
    new IsosApiError('graph Apply rejected', 422, 'package_missing_file', undefined, {
      diagnostics: [
        {
          path: '/nodes',
          code: 'package_missing_file',
          message: 'Install the required package before Apply.',
        },
      ],
    }),
  );
  await act(async () => button('Save and Run').click());
  expect(container.textContent).toContain('Install the required package before Apply.');
  expect(mocks.putPool).not.toHaveBeenCalled();
  expect(mocks.validate).not.toHaveBeenCalled();
  expect(mocks.apply).toHaveBeenCalledWith('demo', revision);
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('reports package failures without blocking draft actions and retries until recovery', async () => {
  vi.useFakeTimers();
  try {
    const revision = 'a'.repeat(64);
    const unavailable: GraphCatalogSnapshot = {
      ...snapshot(revision),
      graph: {
        ...snapshot(revision).graph,
        read_only: true,
        diagnostics: [
          {
            path: '/nodes',
            code: 'package_missing_file',
            message: 'Reinstall or relink vendor/camera@source',
          },
        ],
      },
      selected: null,
      reason: 'Selected definition catalog is unavailable.',
    };
    mocks.snapshot.mockResolvedValue(unavailable);
    mocks.status.mockResolvedValue({
      ...status,
      state: 'stopped',
      run_id: null,
      active_revision: null,
    });
    const { container, root } = await mount();
    expect(container.querySelector('.node-graph-canvas')).toBeTruthy();
    expect(container.textContent).toContain('Reinstall or relink vendor/camera@source');
    expect(container.textContent).not.toContain('The saved graph cannot be opened.');
    const run = () =>
      [...container.querySelectorAll('button')].find(
        (button) => button.textContent === 'Save and Run',
      ) as HTMLButtonElement;
    expect(run().disabled).toBe(false);
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(1);
    visibility.mockRestore();
    let finish!: (value: GraphCatalogSnapshot) => void;
    mocks.snapshot.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    );
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(2);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(2);
    await act(async () => finish(unavailable));
    mocks.snapshot.mockResolvedValue(snapshot(revision));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(3);
    expect(container.textContent).not.toContain('Graph notice:');
    expect(run().disabled).toBe(false);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(3);
    await act(async () => root.unmount());
    await vi.advanceTimersByTimeAsync(10000);
    expect(mocks.snapshot).toHaveBeenCalledTimes(3);
  } finally {
    vi.useRealTimers();
  }
});

it('recovers a failed initial graph read automatically without sending lifecycle commands', async () => {
  vi.useFakeTimers();
  try {
    mocks.snapshot.mockRejectedValueOnce(new Error('temporarily disconnected'));
    mocks.status.mockResolvedValue({
      ...status,
      state: 'stopped',
      run_id: null,
      active_revision: null,
    });
    const { container, root } = await mount();
    expect(container.textContent).toContain('The saved graph cannot be opened.');
    mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(container.querySelector('.node-graph-canvas')).toBeTruthy();
    expect(container.textContent).not.toContain('The saved graph cannot be opened.');
    expect(mocks.control).not.toHaveBeenCalled();
    expect(mocks.apply).not.toHaveBeenCalled();
    await act(async () => root.unmount());
  } finally {
    vi.useRealTimers();
  }
});

it('retries failed draft options automatically and stops after recovery', async () => {
  vi.useFakeTimers();
  try {
    mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
    mocks.options.mockRejectedValueOnce(new Error('owner temporarily unavailable'));
    mocks.status.mockResolvedValue({
      ...status,
      state: 'stopped',
      run_id: null,
      active_revision: null,
    });
    const { root } = await mount();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(mocks.options).toHaveBeenCalledTimes(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    expect(mocks.options).toHaveBeenCalledTimes(2);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mocks.options).toHaveBeenCalledTimes(2);
    expect(mocks.apply).not.toHaveBeenCalled();
    expect(mocks.control).not.toHaveBeenCalled();
    await act(async () => root.unmount());
  } finally {
    vi.useRealTimers();
  }
});

it.each(['unavailable', 'transport'] as const)(
  'recovers %s option failures without cancelling slow reads or losing layout edits',
  async (failure) => {
    vi.useFakeTimers();
    try {
      const revision = 'a'.repeat(64);
      const path = 'eos/primary/hardware/camera/free';
      const camera = demoGraph.nodes[path];
      const current = {
        ...graph,
        cores: {
          ...graph.cores,
          'eos/primary': {
            layers: {
              hardware: { groups: { camera: { nodes: { free: { ...camera, id: 'free' } } } } },
            },
          },
        },
      };
      const type = {
        id: camera.node_type,
        core: 'eos',
        layer: 'hardware',
        group: 'camera',
        kind: 'camera',
        lifecycle: 'adapter',
        package: camera.package,
        settings: [],
        inputs: [],
        outputs: [],
      };
      mocks.snapshot.mockResolvedValue({
        graph: { revision, graph: current, pool_name: 'demo' },
        selected: { types: [type] },
        global: { types: [] },
        reason: null,
      });
      mocks.pool.mockResolvedValue({
        graphs: [{ name: 'demo', revision, version: current.version }],
      });
      mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: current });
      mocks.status.mockResolvedValue({
        ...status,
        state: 'stopped',
        run_id: null,
        active_revision: null,
      });
      const choices = [
        { setting: 'adapter.type', value: camera.adapter.type },
        {
          setting: 'adapter.settings.service_instance',
          value: camera.adapter.settings.service_instance,
        },
        {
          setting: 'adapter.settings.device_id',
          value: demoGraph.robot.hardware['camera-3'].device_id,
        },
      ];
      const repaired = {
        adapter_families: [],
        primitive_bindings: [],
        targets: [],
        setting_options: choices.map(({ setting, value }) => ({
          node_path: path,
          setting,
          selected: value,
          options: [
            {
              value,
              label: value,
              description: '',
              available: true,
              reason_code: null,
              reason: null,
            },
          ],
        })),
      };
      const unavailable = structuredClone(repaired);
      Object.assign(unavailable.setting_options[1].options[0], {
        available: false,
        reason_code: 'service_unavailable',
        reason: 'Configured assets are unavailable.',
      });
      mocks.options.mockResolvedValue(repaired);
      if (failure === 'unavailable') mocks.options.mockResolvedValueOnce(unavailable);
      else mocks.options.mockRejectedValueOnce(new Error('Configured assets are unavailable.'));
      const { container, root } = await mount();
      await act(async () => {
        await vi.advanceTimersByTimeAsync(250);
      });
      if (failure === 'unavailable')
        expect(container.textContent).toContain(
          `${path} · adapter.settings.service_instance = robocasa`,
        );
      expect(container.textContent).toContain('Configured assets are unavailable.');
      const run = () =>
        [...container.querySelectorAll('button')].find(
          (button) => button.textContent === 'Save and Run',
        ) as HTMLButtonElement;
      expect(run().disabled).toBe(false);
      const node = () =>
        [...container.querySelectorAll('button')].find(
          (button) => button.textContent === `Select ${path}`,
        )!;
      await act(async () => node().dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
      expect(container.textContent).toContain('Unsaved changes');
      let finish!: (value: typeof repaired) => void;
      mocks.options.mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            finish = resolve;
          }),
      );
      await act(async () => {
        await vi.advanceTimersByTimeAsync(5000);
      });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(250);
      });
      expect(mocks.options).toHaveBeenCalledTimes(2);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(10000);
      });
      expect(mocks.options).toHaveBeenCalledTimes(2);
      expect((mocks.options.mock.calls[1][1] as AbortSignal).aborted).toBe(false);
      expect(run().disabled).toBe(false);
      await act(async () => finish(repaired));
      expect(container.textContent).not.toContain('Catalog options for this draft are unavailable');
      expect(node().getAttribute('data-x')).toBe('1234');
      expect(container.textContent).toContain('Unsaved changes');
      expect(run().disabled).toBe(false);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(10000);
      });
      expect(mocks.options).toHaveBeenCalledTimes(2);
      expect(mocks.apply).not.toHaveBeenCalled();
      expect(mocks.control).not.toHaveBeenCalled();
      await act(async () => root.unmount());
    } finally {
      vi.useRealTimers();
    }
  },
);

it('shows quick owner health while graph readiness never resolves', async () => {
  mocks.readiness.mockImplementation(() => new Promise(() => undefined));
  const { container, root } = await mount();
  expect(container.querySelector('[aria-label="EI: Checking deployment readiness"]')).toBeTruthy();
  expect(container.querySelector('[aria-label="EOS: Checking deployment readiness"]')).toBeTruthy();
  await act(async () => root.unmount());
});

it('keeps a checked graph and its choices when browser focus or visibility returns unchanged', async () => {
  vi.useFakeTimers();
  try {
    mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
    mocks.status.mockResolvedValue(status);
    mocks.validate.mockResolvedValue({ valid: true, diagnostics: [], edges: [] });
    const { container, root } = await mount();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
    });
    await act(async () =>
      [...container.querySelectorAll('button')]
        .find((button) => button.textContent === 'Check graph')!
        .click(),
    );
    const reads = {
      catalog: mocks.snapshot.mock.calls.length,
      options: mocks.options.mock.calls.length,
    };
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
    await act(async () => document.dispatchEvent(new Event('visibilitychange')));
    visibility.mockReturnValue('visible');
    await act(async () => {
      document.dispatchEvent(new Event('visibilitychange'));
      window.dispatchEvent(new Event('focus'));
      window.dispatchEvent(new Event('focus'));
      await vi.advanceTimersByTimeAsync(10000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(reads.catalog);
    expect(mocks.options).toHaveBeenCalledTimes(reads.options);
    expect(mocks.validate).toHaveBeenCalledTimes(1);
    // A real package change must still invalidate and reload the catalog.
    await act(async () => window.dispatchEvent(new Event('isosui:packages-changed')));
    expect(mocks.snapshot).toHaveBeenCalledTimes(reads.catalog + 1);
    await act(async () => root.unmount());
    visibility.mockRestore();
  } finally {
    vi.useRealTimers();
  }
});

it('retries an unavailable catalog once on visibility and focus recovery without overlapping reads', async () => {
  const revision = 'a'.repeat(64);
  mocks.snapshot.mockResolvedValue({ ...snapshot(revision), reason: 'Owner unavailable' });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  expect(container.textContent).toContain('Graph notice:');
  let finish!: (value: GraphCatalogSnapshot) => void;
  mocks.snapshot.mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  const reads = mocks.snapshot.mock.calls.length;
  await act(async () => {
    document.dispatchEvent(new Event('visibilitychange'));
    window.dispatchEvent(new Event('focus'));
  });
  expect(mocks.snapshot).toHaveBeenCalledTimes(reads + 1);
  await act(async () => finish(snapshot(revision)));
  expect(container.textContent).not.toContain('Graph notice:');
  await act(async () => window.dispatchEvent(new Event('focus')));
  expect(mocks.snapshot).toHaveBeenCalledTimes(reads + 1);
  await act(async () => root.unmount());
});

it('highlights locally compatible handles and clears the hints at the end of a drag', async () => {
  const contract = { id: 'fixture', owner: 'isos', version: '1' };
  const type = {
    id: 'isos.ui.demo@v0.2',
    core: 'isos',
    layer: 'ui',
    group: 'demo',
    kind: 'software',
    lifecycle: 'internal',
    settings: [],
    inputs: [
      { name: 'match', data_type: 'button_activation@v0.2', contract },
      {
        name: 'wrong',
        data_type: 'button_activation@v0.2',
        contract: { ...contract, id: 'different' },
      },
    ],
    outputs: [{ name: 'out', data_type: 'button_activation@v0.2', contract }],
  };
  const graphWithPorts = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: {
        layers: {
          ui: {
            groups: {
              demo: {
                nodes: {
                  first: { id: 'first', node_type: type.id },
                  second: { id: 'second', node_type: type.id },
                  occupied: {
                    id: 'occupied',
                    node_type: type.id,
                    inputs: { match: { node: 'isos/ui/demo/second', output: 'out' } },
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'revision', graph: graphWithPorts },
    selected: { types: [type] },
    global: { types: [] },
    reason: null,
  });
  const { container, root } = await mount();
  const node = (name: string) =>
    [...container.querySelectorAll('button')].find(
      (button) => button.textContent === `Select isos/ui/demo/${name}`,
    )!;

  await act(async () =>
    node('first').dispatchEvent(new MouseEvent('mousedown', { bubbles: true })),
  );
  expect(node('first').dataset.compatible).toBe('');
  expect(node('second').dataset.compatible).toBe('in:match');
  expect(node('occupied').dataset.compatible).toBe('');
  await act(async () => node('first').dispatchEvent(new MouseEvent('mouseup', { bubbles: true })));
  expect(node('second').dataset.compatible).toBe('');

  await act(async () => root.unmount());
});

it('edits priority only against current edge validation and blocks invalid saves', async () => {
  const revision = 'a'.repeat(64);
  const nodeType = 'isos.ui.demo@v0.2';
  const source = 'isos/ui/demo/first';
  const target = 'isos/ui/demo/second';
  const connected = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: {
        layers: {
          ui: {
            groups: {
              demo: {
                nodes: {
                  first: { id: 'first', node_type: nodeType },
                  second: {
                    id: 'second',
                    node_type: nodeType,
                    inputs: { frame: { node: source, output: 'frame' } },
                  },
                },
              },
            },
          },
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision, graph: connected },
    selected: {
      types: [
        {
          id: nodeType,
          core: 'isos',
          layer: 'ui',
          group: 'demo',
          kind: 'software',
          lifecycle: 'internal',
          settings: [],
          inputs: [{ name: 'frame', data_type: 'frame' }],
          outputs: [{ name: 'frame', data_type: 'frame' }],
        },
      ],
    },
    global: { types: [] },
    reason: null,
  });
  mocks.status.mockResolvedValue(status);
  mocks.validate.mockResolvedValue({
    valid: true,
    diagnostics: [],
    edges: [
      {
        path: '/nodes/isos~1ui~1demo~1second/inputs/frame',
        source,
        output: 'frame',
        target,
        input: 'frame',
        routed: true,
        qos_eligible: true,
        fixed: false,
        priority: 0,
        route_class: 'isos_local',
        data_type: 'frame',
        transport: 'in_process',
      },
    ],
  });
  const { container, root } = await mount();
  const button = (text: string) =>
    [...container.querySelectorAll<HTMLButtonElement>('button')].find(
      (candidate) => candidate.textContent === text,
    )!;
  await act(async () => button('Select edge').click());

  const editor = container.querySelector<HTMLFieldSetElement>('.node-graph-edge-qos fieldset')!;
  expect(editor.disabled).toBe(true);
  await act(async () => button('Check graph').click());
  expect(editor.disabled).toBe(false);
  const input = editor.querySelector('input')!;
  const typePriority = async (value: string) =>
    act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, value);
      input.dispatchEvent(new Event('input', { bubbles: true }));
    });
  await typePriority('-21');
  expect(button('Save file').disabled).toBe(true);
  await act(async () => button('Select edge').click());
  expect(button('Save file').disabled).toBe(true);
  expect(mocks.putPool).not.toHaveBeenCalled();
  await typePriority('5');
  await act(async () => input.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
  expect(editor.disabled).toBe(true);
  expect(button('Save file').disabled).toBe(false);
  await act(async () => button('Check graph').click());
  expect(
    mocks.validate.mock.lastCall?.[0].cores.isos.layers.ui.groups.demo.nodes.second.inputs.frame,
  ).toEqual({ node: source, output: 'frame', priority: 5 });
  mocks.validate.mockClear();
  await act(async () => button('Apply graph').click());
  expect(mocks.validate).not.toHaveBeenCalled();
  expect(mocks.putPool).toHaveBeenCalledOnce();
  expect(mocks.apply).toHaveBeenCalledWith('new-graph', revision);
  await act(async () => root.unmount());
});
