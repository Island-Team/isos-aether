// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import type { NodeChange, OnConnectStartParams, ReactFlowInstance } from 'reactflow';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { passageProfiles } from '../../../fixtures/passage-profiles';
import demoGraph from '../../../../../data/graph-pool/demo-mujoco.nodes.json';
import { priorityColor } from '@/components/isos/graph/node-visuals';
import { UiMessages, type WorkbenchNotice } from '@/components/isos/monitor/UiMessages';
import { dismissUiMessage, getUiMessages, publishUiMessage } from '@/services/isos/ui-messages';
import { getBrowserLogs } from '@/services/isos/logs';
import { IsosApiError } from '@/services/isos/transport';
import type { GraphLibrarySnapshot, NodeGraph } from '@/services/isos/node-graph';
import type { ProcessStatus } from '@/services/isos/deployment';

const mocks = vi.hoisted(() => ({
  layout: vi.fn(),
  putLayout: vi.fn(),
  wire: vi.fn(),
  snapshot: vi.fn(),
  installed: vi.fn(),
  types: vi.fn(),
  profile: vi.fn(),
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
  flowInstance: vi.fn<() => ReactFlowInstance | undefined>(),
  requestFrame: vi.fn((_callback: FrameRequestCallback) => 1),
}));

function MockFlowInit({ onInit }: { onInit?: (instance: ReactFlowInstance) => void }) {
  React.useEffect(() => {
    const instance = mocks.flowInstance();
    if (instance) onInit?.(instance);
  }, []);
  return null;
}

vi.mock('@/services/isos/api-client', () => ({ request: mocks.wire }));
vi.mock('reactflow', () => ({
  default: ({
    children,
    nodes,
    edges,
    onInit,
    onNodesChange,
    onNodeClick,
    onEdgeClick,
    onConnectStart,
    onConnectEnd,
    onConnect,
    selectionOnDrag,
    selectionKeyCode,
    autoPanOnNodeDrag,
    autoPanOnConnect,
  }: {
    children?: React.ReactNode;
    selectionOnDrag?: boolean;
    selectionKeyCode?: string;
    autoPanOnNodeDrag?: boolean;
    autoPanOnConnect?: boolean;
    onInit?: (instance: ReactFlowInstance) => void;
    nodes?: {
      id: string;
      position: { x: number; y: number };
      data?: { compatiblePorts?: Set<string>; error?: boolean };
    }[];
    edges?: {
      id: string;
      source: string;
      target: string;
      targetHandle?: string;
      label?: string;
      type?: string;
      style?: React.CSSProperties;
    }[];
    onNodesChange?: (changes: NodeChange[]) => void;
    onNodeClick?: (event: React.MouseEvent, node: { id: string }) => void;
    onEdgeClick?: (event: React.MouseEvent, edge: { id: string }) => void;
    onConnectStart?: (event: React.MouseEvent, start: OnConnectStartParams) => void;
    onConnectEnd?: () => void;
    onConnect?: (connection: import('reactflow').Connection) => void;
  }) => (
    <div
      className="react-flow__pane"
      data-selection-on-drag={selectionOnDrag}
      data-selection-key={selectionKeyCode}
      data-node-autopan={autoPanOnNodeDrag}
      data-wire-autopan={autoPanOnConnect}
    >
      <MockFlowInit onInit={onInit} />
      {nodes?.map((node) => (
        <button
          key={node.id}
          type="button"
          data-x={node.position.x}
          data-y={node.position.y}
          data-error={node.data?.error}
          data-compatible={Array.from(node.data?.compatiblePorts ?? []).join(',')}
          onMouseDown={(event) =>
            onConnectStart?.(event, {
              nodeId: node.id,
              handleId: 'out:out',
              handleType: 'source',
            })
          }
          onMouseUp={() => onConnectEnd?.()}
          onDoubleClick={() =>
            onNodesChange?.([
              {
                id: node.id,
                type: 'position',
                position: { x: 1234, y: 567 },
                dragging: false,
              },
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
            onNodesChange?.(
              nodes.map((node) => ({
                id: node.id,
                type: 'select',
                selected: true,
              })),
            )
          }
        >
          Select multiple
        </button>
      )}
      {nodes?.some((node) => node.id === 'isos/ui/demo/first') && (
        <button
          type="button"
          onClick={() =>
            onConnect?.({
              source: 'isos/ui/demo/first',
              sourceHandle: 'out:out',
              target: 'isos/ui/demo/second',
              targetHandle: 'in:wrong',
            })
          }
        >
          Wire mismatched ports
        </button>
      )}
      {edges?.map((edge) => (
        <button
          key={edge.id}
          type="button"
          data-source={edge.source}
          data-target={edge.target}
          data-input-port={edge.targetHandle}
          data-label={edge.label}
          data-edge-type={edge.type}
          style={edge.style}
          onClick={(event) => onEdgeClick?.(event, edge)}
        >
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
  getGraphLibrarySnapshot: mocks.snapshot,
  getNodeTypes: mocks.types,
  getNodeProfile: mocks.profile,
  getGraphLayout: mocks.layout,
  putGraphLayout: mocks.putLayout,
  getGraphPool: mocks.pool,
  getGraphPoolEntry: mocks.poolEntry,
  putGraphPoolEntry: mocks.putPool,
  getNodeSets: mocks.sets,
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
  requirements: {
    isos_min_inclusive: '0.2.2',
    isos_max_exclusive: '0.2.3',
    packages: {},
  },
  eos_instances: { primary: {} },
  robot: { id: 'test', name: 'Test' },
  cores: {
    isos: { layers: {} },
    ei: { layers: {} },
    'eos/primary': { layers: {} },
  },
};
const snapshot = (revision: string): GraphLibrarySnapshot => ({
  graph: { revision, graph },
  library: { types: [] },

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
  mocks.poolEntry.mockImplementation(async (name: string) => ({
    name,
    revision: 'a'.repeat(64),
    graph,
  }));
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
  mocks.options.mockResolvedValue({
    adapter_families: [],
    primitive_bindings: [],
    targets: [],
  });
  mocks.putPool.mockImplementation(
    async (name: string, revision: string, savedGraph: typeof graph) => ({
      name,
      revision: revision || 'a'.repeat(64),
      graph: savedGraph,
    }),
  );
  mocks.apply.mockImplementation(async (name: string, revision: string, draft: NodeGraph) => ({
    pool_name: name,
    revision: revision || 'a'.repeat(64),
    graph: draft,
  }));
  vi.stubGlobal(
    'prompt',
    vi.fn(() => 'new-graph'),
  );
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
  vi.stubGlobal('requestAnimationFrame', mocks.requestFrame);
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

it('fits each opened graph once all nodes on its visible plane are measured', async () => {
  const names = ['first', 'second'];
  const revision = 'b'.repeat(64);
  const savedGraph: NodeGraph = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: {
        layers: {
          ui: {
            groups: {
              demo: {
                nodes: Object.fromEntries(
                  names.map((id) => [
                    id,
                    { id, node_type: 'isos.ui.demo.test@v0.2', label: id, description: '' },
                  ]),
                ),
              },
            },
          },
        },
      },
    },
  };
  mocks.pool.mockResolvedValue({
    graphs: ['demo', 'other'].map((name) => ({ name, revision, version: '0.2.2' })),
  });
  mocks.poolEntry.mockImplementation(async (name: string) => ({
    name,
    revision,
    graph: savedGraph,
  }));
  mocks.snapshot.mockResolvedValue(snapshot(revision));
  const nodes = names.map((name) => ({
    id: `isos/ui/demo/${name}`,
    width: 200,
    height: 100,
  }));
  const getNodes = vi.fn().mockReturnValue([nodes[0], { id: nodes[1].id }]);
  const fitView = vi.fn().mockReturnValueOnce(false).mockReturnValue(true);
  mocks.flowInstance.mockReturnValue({ getNodes, fitView } as unknown as ReactFlowInstance);
  const { container, root } = await mount();
  const canvas = container.querySelector('.node-graph-canvas')!;
  Object.defineProperties(canvas, {
    clientWidth: { value: 800 },
    clientHeight: { value: 600 },
  });
  const nextFrame = async () => {
    const [callback] = mocks.requestFrame.mock.lastCall!;
    await act(async () => callback(0));
  };

  try {
    await nextFrame();
    expect(fitView).not.toHaveBeenCalled();
    getNodes.mockReturnValue(nodes);
    await nextFrame();
    await nextFrame();
    expect(fitView).toHaveBeenCalledTimes(2);

    await openGraphPlane(container, 'other');
    await nextFrame();
    expect(fitView).toHaveBeenCalledTimes(3);
    expect(fitView).toHaveBeenLastCalledWith({ padding: 0.15 });
  } finally {
    await act(async () => root.unmount());
  }
});

it('passes the editor-selected graph to Monitor before Apply or Run', async () => {
  const camera = { id: 'front', node_type: 'isos.ui.monitor.camera@v0.2' };
  const selected = {
    ...graph,
    cores: {
      ...graph.cores,
      isos: {
        layers: { ui: { groups: { monitor: { nodes: { front: camera } } } } },
      },
    },
  };
  const revision = 'b'.repeat(64);
  localStorage.setItem('isosui-graph-pool-last-name', 'camera-graph');
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'camera-graph', revision, version: '0.2.1' }],
  });
  mocks.poolEntry.mockResolvedValue({
    name: 'camera-graph',
    revision,
    graph: selected,
  });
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
    mocks.status.mockResolvedValue({
      ...status,
      saved_revision: 'b'.repeat(64),
    });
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
    path: '/cores/ei/layers/system/groups/transfer/nodes/trigger/inputs/activation',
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

it('switches the available package declarations with the saved graph revision', async () => {
  const id = 'vendor/shared';
  const releases = [
    { version: '1.0.0', revision: 'a'.repeat(64), name: 'first' },
    { version: '1.1.0', revision: 'b'.repeat(64), name: 'second' },
  ];
  const library = {
    types: releases.map(({ version }) => ({
      id: 'ei.cognition.example.sample@v0.2',
      core: 'ei',
      layer: 'cognition',
      group: 'example',
      kind: 'software',
      lifecycle: 'internal',
      package: { id, version },
      settings: [],
      inputs: [],
      outputs: [],
    })),
    graph_packages: Object.fromEntries(
      releases.map(({ revision, version }) => [
        revision,
        [{ id, version, receipt_sha256: 'c'.repeat(64) }],
      ]),
    ),
  };
  mocks.pool.mockResolvedValue({
    graphs: releases.map(({ name, revision }) => ({
      name,
      revision,
      version: graph.version,
    })),
  });
  mocks.poolEntry.mockImplementation(async (name: string) => ({
    ...releases.find((release) => release.name === name),
    graph,
  }));
  mocks.snapshot.mockResolvedValue({
    ...snapshot(releases[0].revision),
    library,
  });
  mocks.installed.mockResolvedValue({
    installed: releases.map(({ version }) => ({
      schema_version: 2,
      id,
      version,
    })),
  });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  mocks.types.mockResolvedValue(library);
  const addable = (version: string) =>
    [...container.querySelectorAll('.node-package-library__entry')]
      .find((row) => row.querySelector('summary')?.textContent?.includes(`${id}@${version}`))
      ?.querySelector('.node-library-type');

  await openGraphPlane(container, 'first');
  await openNodeLibrary(container);
  expect(addable('1.0.0')).toBeTruthy();
  expect(addable('1.1.0')).toBeNull();

  await openGraphPlane(container, 'second');
  await openNodeLibrary(container);
  expect(addable('1.0.0')).toBeNull();
  expect(addable('1.1.0')).toBeTruthy();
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
  mocks.installed.mockResolvedValue({
    installed: [pkg, { ...pkg, id: 'other' }],
  });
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
                    inputs: {
                      in: { node: 'isos/ui/demo/first', output: 'out' },
                    },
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
    library: { types: [type] },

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

it('reveals the back layer before routing a right-click and swaps layers with Tab', async () => {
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
  Object.defineProperty(document, 'elementFromPoint', {
    value: () => control,
    configurable: true,
  });
  try {
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    expect(document.activeElement).toBe(details);
    expect(clicked).not.toHaveBeenCalled();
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
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    const option = container.querySelectorAll<HTMLButtonElement>('[role="option"]')[1]!;
    await act(async () => option.click());
    expect(selector.value).toBe('second');
    expect(changed).toHaveBeenCalledOnce();
    selector.remove();
    // Removing the focused field returns focus to the document and hides the layer.
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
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
      const event = new MouseEvent(name, {
        button: 2,
        buttons,
        clientX: x,
        bubbles: true,
      });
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
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'sample', revision, version: named.version }],
  });
  mocks.status.mockResolvedValue(status);
  const { container, root } = await mount();
  vi.stubGlobal(
    'prompt',
    vi.fn(() => 'survey'),
  );
  const create = container.querySelector<HTMLButtonElement>('[aria-label="New plane"]')!;
  await act(async () => create.click());
  const save = container.querySelector<HTMLButtonElement>('[title="Apply graph"]')!;
  await act(async () => save.click());
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'sample',
    '',
    expect.objectContaining({
      custom_planes: ['survey'],
    }),
  );
  expect(mocks.putPool).toHaveBeenCalledOnce();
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
  mocks.poolEntry.mockResolvedValue({
    name: 'legacy',
    revision: 'b'.repeat(64),
    graph: legacy,
  });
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
  const nodeType = 'ei.cognition.monitor.arm_status@v0.2';
  const nodePath = 'ei/cognition/monitor/arm_status';
  const demo = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: {
            groups: {
              monitor: {
                nodes: {
                  arm_status: {
                    id: 'arm_status',
                    node_type: nodeType,
                    label: 'EI cognition monitor',
                  },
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
    layer: 'cognition',
    group: 'monitor',
    kind: 'software',
    lifecycle: 'internal',
    description: 'Read-only monitor pass',
    settings: [
      {
        name: 'forward_rate_hz',
        data_type: 'number',
        default: 20,
        required: false,
      },
    ],
    inputs: [],
    outputs: [],
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision, graph: demo },
    library: { types: [eiType] },

    reason: null,
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision, version: '0.3.0' }],
  });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: demo });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  mocks.layout.mockResolvedValue({
    revision: 'layout-r1',
    layout: {
      schema_version: '0.1.0',
      positions: { [nodePath]: { x: 900, y: 500 } },
      mirrors: {},
    },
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
      .find((button) => button.textContent === 'Apply graph')!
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
  mocks.poolEntry.mockImplementation(async (name: string) => ({
    name,
    revision,
    graph,
  }));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  localStorage.setItem('isosui-graph-pool-last-name', 'custom');
  const { container, root } = await mount();
  expect(mocks.poolEntry).toHaveBeenCalledWith('custom');
  expect(container.textContent).toContain('Editing: custom. Apply will update');
  expect(localStorage.getItem('isosui-graph-pool-last-name')).toBe('custom');
  await act(async () => root.unmount());
});

it('falls back to demo when the remembered graph file is missing', async () => {
  mocks.snapshot.mockResolvedValue(snapshot('a'.repeat(64)));
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'a'.repeat(64), version: '0.3.0' }],
  });
  mocks.poolEntry.mockResolvedValue({
    name: 'demo',
    revision: 'a'.repeat(64),
    graph,
  });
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
    requirements: {
      isos_min_inclusive: '0.2.2',
      isos_max_exclusive: '0.2.3',
      packages: {},
    },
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
    library: { types: [sparseType] },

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
  const nodeType = 'ei.cognition.monitor.arm_status@v0.2';
  const graphWithNode = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: {
            groups: {
              monitor: {
                nodes: {
                  arm_status: {
                    id: 'arm_status',
                    node_type: nodeType,
                    label: 'EI cognition monitor',
                  },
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
    layer: 'cognition',
    group: 'monitor',
    kind: 'software',
    lifecycle: 'internal',
    settings: [{ name: 'forward_rate_hz', type: 'number', default: 20, required: false }],
    inputs: [],
    outputs: [],
  };
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: graphWithNode },
    library: { types: [type] },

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
      .find((button) => button.textContent === 'Select ei/cognition/monitor/arm_status')!
      .click(),
  );
  expect(container.textContent).toContain('forward_rate_hz');
  expect(container.querySelector('.node-graph-canvas')).toBeTruthy();
  await act(async () => root.unmount());
});

it('loads the inspected profile on demand and presents its settings and limits', async () => {
  const nodeType = 'ei.cognition.monitor.arm_status@v0.2';
  const node = {
    id: 'arm_status',
    node_type: nodeType,
    label: 'EI cognition monitor',
    description: '',
    settings: { model: 'previous-model', nickname: null },
  };
  const graphWithNode = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: { groups: { monitor: { nodes: { arm_status: node } } } },
        },
      },
    },
  };
  const type = {
    id: nodeType,
    core: 'ei',
    layer: 'cognition',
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
      {
        name: 'nickname',
        data_type: 'string',
        required: false,
        default: 'fallback',
      },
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
  const key = 'd'.repeat(64);
  mocks.profile.mockResolvedValue(type);
  mocks.snapshot.mockResolvedValue({
    graph: { revision: 'a'.repeat(64), graph: graphWithNode },
    library: { types: [{ ...type, key, settings: [] }] },

    reason: null,
  });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  const { container, root } = await mount();
  expect(mocks.profile).not.toHaveBeenCalled();
  try {
    await act(async () =>
      [...container.querySelectorAll('button')]
        .find((button) => button.textContent === 'Select ei/cognition/monitor/arm_status')!
        .click(),
    );
    expect(mocks.profile).toHaveBeenCalledExactlyOnceWith(key);
    const panel = container.querySelector('.node-graph-inspector')!;
    const info = panel.querySelector('.node-graph-profile-info')!;
    const settings = panel.querySelector('.node-graph-profile-settings')!;
    expect(info.querySelector('input, textarea, select')).toBeNull();
    const fields = [...settings.querySelectorAll('label')];
    const model = fields
      .find((field) => field.textContent?.startsWith('model'))!
      .querySelector('input')!;
    expect(model.value).toBe('previous-model');
    expect(model.disabled).toBe(false);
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
  let finishReload!: (value: GraphLibrarySnapshot) => void;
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

it('applies unsaved edits, then keeps Stop available and converges after a late Run', async () => {
  const nodeType = 'ei.cognition.monitor.arm_status@v0.2';
  const stopped = {
    ...status,
    state: 'stopped',
    run_id: null,
    processes: [],
  } as ProcessStatus;
  mocks.status.mockResolvedValue(stopped);
  const draftBeforeEdit = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: {
            groups: {
              monitor: { nodes: { arm_status: { id: 'arm_status', node_type: nodeType } } },
            },
          },
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue({
    ...snapshot('a'.repeat(64)),
    graph: { revision: 'a'.repeat(64), graph: draftBeforeEdit, pool_name: 'demo' },
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'a'.repeat(64), version: graph.version }],
  });
  mocks.poolEntry.mockResolvedValue({
    name: 'demo',
    revision: 'a'.repeat(64),
    graph: draftBeforeEdit,
  });
  mocks.apply.mockResolvedValue({
    pool_name: 'demo',
    revision: 'b'.repeat(64),
    graph,
  });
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
    terminal: {
      run_id: 'run-a',
      outcome: 'confirmed',
      reason_code: null,
      processes: [],
    },
  });
  const { container, root } = await mount();
  const button = (text: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === text)!;
  await act(async () => button('Select ei/cognition/monitor/arm_status').click());
  await act(async () => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete' })));
  await act(async () => button('Launch').click());
  expect((button('Stop') as HTMLButtonElement).disabled).toBe(false);
  expect(mocks.apply).toHaveBeenCalledOnce();
  const [name, revision, draft] = mocks.apply.mock.calls[0];
  expect(name).toBe('demo');
  expect(revision).toBe('a'.repeat(64));
  expect(JSON.stringify(draft)).not.toContain('arm_status');
  expect(mocks.control).toHaveBeenCalledWith('run', 'b'.repeat(64));
  await act(async () => button('Stop').click());
  expect(mocks.stop).toHaveBeenCalledOnce();
  await act(async () => finishRun(status));
  expect(mocks.stop).toHaveBeenCalledTimes(2);
  expect(container.textContent).not.toContain('Run confirmed');
  await act(async () => root.unmount());
});

it('does not launch when automatic Apply rejects a draft', async () => {
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  mocks.snapshot.mockResolvedValue({
    ...snapshot('a'.repeat(64)),
    graph: { revision: 'a'.repeat(64), graph, pool_name: 'demo' },
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision: 'a'.repeat(64), version: graph.version }],
  });
  mocks.apply.mockRejectedValue(new Error('The selected package cannot be applied.'));
  const { container, root } = await mount();
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((item) => item.textContent === 'Launch')!
      .click(),
  );
  expect(mocks.apply).toHaveBeenCalledOnce();
  expect(mocks.control).not.toHaveBeenCalled();
  expect(getUiMessages().map(({ text }) => text)).toContain(
    'The selected package cannot be applied.',
  );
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
  mocks.snapshot.mockResolvedValue({
    ...snapshot(document.revision),
    graph: { ...document, pool_name: 'demo' },
    library: {
      types: [
        ...passageProfiles,
        {
          id: 'eos.hardware.camera.device@v0.2',
          package: { id: 'island/mujoco-sim', version: 'source' },
          core: 'eos',
          layer: 'hardware',
          group: 'camera',
          kind: 'camera',
          lifecycle: 'adapter',
          settings: [],
          inputs: [],
          outputs: [
            {
              name: 'frame',
              data_type: 'image_frame@v0.2',
              data_class: 'image',
              transport: 'in_process',
              contract: { owner: 'eos', id: 'image_frame@v0.2', version: '0.2' },
            },
          ],
        },
        {
          id: 'eos.pool.ingest.writer@v0.2',
          core: 'eos',
          layer: 'pool',
          group: 'ingest',
          kind: 'software',
          lifecycle: 'internal',
          settings: [],
          inputs: [],
          outputs: [],
        },
      ],
    },
  });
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
  const pane = container.querySelector<HTMLElement>('.react-flow__pane')!;
  expect(pane.dataset).toMatchObject({
    selectionOnDrag: 'false',
    nodeAutopan: 'false',
    wireAutopan: 'false',
  });
  expect(pane.dataset.selectionKey).toBeUndefined();
  for (const path of [
    'ei/cognition/context/environment',
    'ei/cognition/model/openai_1',
    'ei/mission/command/execute',
    'eos/primary/dispatcher/parts/control',
  ])
    expect(container.textContent).toContain(`Select ${path}`);
  for (const camera of ['agentview-left', 'agentview-right', 'eye-in-hand', 'free'])
    expect(container.textContent).toContain(`Select eos/primary/hardware/camera/${camera}`);
  expect(container.textContent).not.toContain('Select eos/primary/pool/ingest/spectator_0');
  await openGraphPlane(container, 'demo', 'Pool');
  for (const pool of [
    'state_0',
    'state_1',
    'state_2',
    'state_3',
    'agent_image_0',
    'agent_image_1',
    'agent_image_2',
    'spectator_0',
  ])
    expect(container.textContent).toContain(`Select eos/primary/pool/ingest/${pool}`);
  const passageWire = container.querySelector<HTMLElement>(
    '[data-source^="passage:pool:"][data-target="eos/primary/pool/ingest/spectator_0"][data-input-port="in:data"]',
  );
  expect(passageWire).not.toBeNull();
  const passageId = passageWire!.dataset.source!;
  const passage = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === `Select ${passageId}`,
  )!;
  await act(async () => passage.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  expect(passage.dataset.x).toBe('1234');
  expect(passage.dataset.y).toBe('567');
  const poolWire = container.querySelector<HTMLElement>(
    '[data-source="eos/primary/pool/ingest/spectator_0"][data-target="eos/primary/pool/vision/spectator_0"][data-input-port="pool:data"][data-label="spectator_0"][data-edge-type="portRate"]',
  );
  expect(poolWire?.style.getPropertyValue('--wire')).toBe(priorityColor(-10));
  await openGraphPlane(container, 'demo');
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
    graphs: [
      {
        name: 'demo',
        revision: 'd'.repeat(64),
        version: document.graph.version,
      },
    ],
  });
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Apply graph')!
      .click(),
  );
  expect(mocks.putPool).toHaveBeenCalledOnce();
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'demo',
    'layout-disk',
    expect.objectContaining({
      positions: expect.objectContaining({ [passageId]: { x: 1234, y: 567 } }),
      mirrors: { 'ei/cognition/context/environment': true },
    }),
  );
  expect(
    Object.entries(demoGraph.nodes).filter(
      ([, node]) => node.node_type === 'isos.ui.monitor.camera@v0.2',
    ),
  ).toHaveLength(1);
  expect(demoGraph.nodes['isos/ui/monitor/camera_0'].inputs.frame.node).toBe(
    'eos/primary/pool/vision/spectator_0',
  );
  expect(demoGraph.eos_instances.primary.pools.spectator_0.source_node).toBe(
    'eos/primary/pool/ingest/spectator_0',
  );
  const visionPools = Object.entries(demoGraph.eos_instances.primary.pools).filter(
    ([id, pool]) => pool.kind === 'vision' && id.startsWith('agent_image_'),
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
      .find((button) => button.textContent === 'Apply graph')!
      .click(),
  );
  const saved = mocks.apply.mock.calls.at(-1)![2] as NodeGraph;
  expect(saved.version).toBe('0.2.2');
  expect(saved.eos_instances!.primary.pools).toBeUndefined();
  expect(Object.values(saved.cores).every((core) => Object.keys(core.layers).length === 0)).toBe(
    true,
  );
  expect(Object.keys(demoGraph.eos_instances.primary.pools)).toHaveLength(8);
  expect(mocks.putPool).toHaveBeenCalledExactlyOnceWith('new-graph', '', saved);
  expect(mocks.apply).toHaveBeenCalledExactlyOnceWith('new-graph', 'a'.repeat(64), saved);
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('preserves a node moved while its file layout refresh is pending', async () => {
  const revision = 'a'.repeat(64);
  const path = 'ei/cognition/monitor/arm_status';
  const nodeType = 'ei.cognition.monitor.arm_status@v0.2';
  const current = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: {
            groups: {
              monitor: {
                nodes: {
                  arm_status: { id: 'arm_status', node_type: nodeType },
                },
              },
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
        layer: 'cognition',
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
    library: catalog,

    reason: null,
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision, version: current.version }],
  });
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
      layout: {
        schema_version: '0.1.0',
        positions: { [path]: { x: 1, y: 2 } },
        mirrors: {},
      },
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
        {
          path: '/nodes',
          code: 'package_missing_file',
          message: 'Install the active package',
        },
      ],
    },
    library: null,
    reason: 'Selected definition catalog is unavailable.',
  });
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'draft', revision, version: '0.2.1' }],
  });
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
  const path = 'ei/cognition/monitor/external';
  const draft = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: {
            groups: {
              monitor: {
                nodes: {
                  external: {
                    id: 'external',
                    label: 'External monitor',
                    description: '',
                    node_type: 'ei.cognition.monitor.external@v0.2',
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
  let finishCatalog!: (snapshot: GraphLibrarySnapshot) => void;
  mocks.snapshot.mockImplementation(
    () =>
      new Promise((resolve) => {
        finishCatalog = resolve;
      }),
  );
  mocks.pool.mockResolvedValue({
    graphs: [{ name: 'demo', revision, version: '0.2.1' }],
  });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: draft });
  mocks.layout.mockResolvedValue({
    revision: 'layout-r1',
    layout: {
      schema_version: '0.1.0',
      positions: { [path]: { x: 900, y: 500 } },
      mirrors: {},
    },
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
          {
            path: '/nodes',
            code: 'package_missing_file',
            message: 'Install vendor/camera@1.0.0',
          },
        ],
      },
      library: null,

      reason: 'Selected definition catalog is unavailable.',
    }),
  );
  expect(container.textContent).toContain('Install vendor/camera@1.0.0');
  expect(button('Apply graph').disabled).toBe(false);
  expect(button('Launch').disabled).toBe(false);
  expect(button('Apply graph').disabled).toBe(false);
  await act(async () => button(`Select ${path}`).click());
  await act(async () =>
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', bubbles: true })),
  );
  await act(async () =>
    button(`Select ${path}`).dispatchEvent(new MouseEvent('dblclick', { bubbles: true })),
  );
  await act(async () => button('Apply graph').click());
  expect(mocks.putLayout).toHaveBeenCalledWith(
    'demo',
    'layout-r1',
    expect.objectContaining({
      positions: { [path]: { x: 1234, y: 567 } },
      mirrors: { [path]: true },
    }),
  );
  expect(mocks.putPool).toHaveBeenCalledOnce();
  const savedRevision = 'b'.repeat(64);
  mocks.putPool.mockResolvedValueOnce({ name: 'demo', revision: savedRevision, graph: draft });
  mocks.apply.mockRejectedValueOnce(
    new IsosApiError('graph Apply rejected', 422, 'package_missing_file', undefined, {
      diagnostics: [
        {
          path: `/nodes/${path.split('/').join('~1')}/settings`,
          code: 'package_missing_file',
          message: 'Install the required package before Apply.',
        },
      ],
    }),
  );
  await act(async () => button('Apply graph').click());
  expect(container.textContent).toContain('Install the required package before Apply.');
  expect(button(`Select ${path}`).dataset.error).toBe('true');
  expect(mocks.putPool).toHaveBeenCalledTimes(2);
  expect(mocks.validate).not.toHaveBeenCalled();
  expect(mocks.apply).toHaveBeenLastCalledWith('demo', savedRevision, draft);
  expect(container.textContent).toContain(`Saved: ${savedRevision.slice(0, 8)}`);
  await act(async () => button('Apply graph').click());
  expect(mocks.putPool).toHaveBeenLastCalledWith('demo', savedRevision, draft);
  expect(mocks.control).not.toHaveBeenCalled();
  await act(async () => root.unmount());
});

it('reports package failures without blocking draft actions and retries until recovery', async () => {
  vi.useFakeTimers();
  try {
    const revision = 'a'.repeat(64);
    const unavailable: GraphLibrarySnapshot = {
      ...snapshot(revision),
      graph: {
        ...snapshot(revision).graph,
        pool_name: 'demo',
        read_only: true,
        diagnostics: [
          {
            path: '/nodes',
            code: 'package_missing_file',
            message: 'Reinstall or relink vendor/camera@source',
          },
        ],
      },
      library: null,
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
        (button) => button.textContent === 'Launch',
      ) as HTMLButtonElement;
    expect(run().disabled).toBe(false);
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(mocks.snapshot).toHaveBeenCalledTimes(1);
    visibility.mockRestore();
    let finish!: (value: GraphLibrarySnapshot) => void;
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

it('shows quick owner health while graph readiness never resolves', async () => {
  mocks.readiness.mockImplementation(() => new Promise(() => undefined));
  const { container, root } = await mount();
  expect(container.querySelector('[aria-label="EI: Checking deployment readiness"]')).toBeTruthy();
  expect(container.querySelector('[aria-label="EOS: Checking deployment readiness"]')).toBeTruthy();
  await act(async () => root.unmount());
});

it('keeps mismatched wires without confirmation, shows Apply diagnostics, and deletes the selected wire', async () => {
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
        data_type: 'different@v0.2',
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
                    inputs: {
                      match: { node: 'isos/ui/demo/second', output: 'out' },
                    },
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
    library: { types: [type] },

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

  const confirm = vi.fn(() => true);
  vi.stubGlobal('confirm', confirm);
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Wire mismatched ports')!
      .click(),
  );
  expect(confirm).not.toHaveBeenCalled();
  expect(mocks.wire).not.toHaveBeenCalled();
  expect(mocks.apply).not.toHaveBeenCalled();
  const wrongWire = () =>
    container.querySelector<HTMLButtonElement>('[data-input-port="in:wrong"]');
  expect(wrongWire()).toBeTruthy();
  mocks.apply.mockRejectedValueOnce(
    new IsosApiError('graph Apply rejected', 422, 'edge_contract_mismatch', undefined, {
      diagnostics: [
        {
          path: '/nodes/isos~1ui~1demo~1second/inputs/wrong',
          code: 'edge_contract_mismatch',
          message: 'Protocol contract differs between source and target.',
        },
      ],
    }),
  );
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Apply graph')!
      .click(),
  );
  expect(wrongWire()?.dataset.label).toContain('Protocol contract differs');
  await act(async () => wrongWire()!.click());
  await act(async () => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete' })));
  expect(wrongWire()).toBeNull();
  expect(node('first')).toBeTruthy();
  expect(node('second')).toBeTruthy();
  expect(container.querySelector('[data-input-port="in:match"]')).toBeTruthy();
  await act(async () => root.unmount());
});

it('saves a declared private profile for any node without changing the saved graph', async () => {
  const path = 'ei/cognition/model/example';
  const revision = 'a'.repeat(64);
  const type = {
    id: 'ei.cognition.model.example@v0.2',
    core: 'ei',
    layer: 'cognition',
    group: 'model',
    kind: 'software',
    lifecycle: 'internal',
    settings: [
      { name: 'private_profile', data_type: 'string', required: false },
      { name: 'model', data_type: 'string', required: false, private: true },
      { name: 'address', data_type: 'string', required: false, private: true },
      { name: 'port', data_type: 'integer', required: false, private: true },
      { name: 'api_key', data_type: 'string', required: false, private: true, secret: true },
      { name: 'enabled', data_type: 'boolean', required: false, private: true },
      {
        name: 'optional_model',
        data_type: 'string',
        required: false,
        private: true,
        nullable: true,
      },
      { name: 'max_tokens', data_type: 'integer', required: false },
    ],
    inputs: [],
    outputs: [],
  };
  const saved = {
    ...graph,
    cores: {
      ...graph.cores,
      ei: {
        layers: {
          cognition: {
            groups: {
              model: {
                nodes: {
                  example: {
                    id: 'example',
                    node_type: type.id,
                    settings: { private_profile: 'demo', max_tokens: 1024 },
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
    ...snapshot(revision),
    graph: { revision, graph: saved, pool_name: 'demo' },
    library: { types: [type] },
  });
  mocks.pool.mockResolvedValue({ graphs: [{ name: 'demo', revision, version: '0.2.2' }] });
  mocks.poolEntry.mockResolvedValue({ name: 'demo', revision, graph: saved });
  mocks.status.mockResolvedValue({
    ...status,
    state: 'stopped',
    run_id: null,
    active_revision: null,
  });
  mocks.wire.mockResolvedValue({ profile: 'demo' });
  const { container, root } = await mount();
  await openGraphPlane(container, 'demo');
  const findButton = (text: string) =>
    [...container.querySelectorAll('button')].find((button) => button.textContent === text)!;
  await act(async () => findButton(`Select ${path}`).click());
  const inspector = container.querySelector('.node-graph-inspector')!;
  const editor = inspector.querySelector('[aria-label="Private settings"]')!;
  const input = (label: string) =>
    [...editor.querySelectorAll('label')]
      .find((element) => element.textContent === label)!
      .querySelector<HTMLInputElement>('input')!;
  expect(input('Private profile').value).toBe('demo');
  expect(input('api_key').type).toBe('password');
  expect(input('api_key').value).toBe('');
  await act(async () => {
    for (const [label, value] of [
      ['model', 'fixture-model'],
      ['address', '127.0.0.1'],
      ['port', '8080'],
      ['api_key', 'fixture-key'],
    ]) {
      const element = input(label);
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
        element,
        value,
      );
      element.dispatchEvent(new Event('input', { bubbles: true }));
    }
    const nullable = [...editor.querySelectorAll('label')].find(
      (element) => element.textContent === 'Use null (optional_model)',
    )!;
    nullable.querySelector<HTMLInputElement>('input')!.click();
    const enabled = editor.querySelector('select')!;
    enabled.value = 'false';
    enabled.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await act(async () => findButton('Save private settings').click());
  expect(mocks.wire).toHaveBeenCalledWith(
    '/private-settings',
    'POST',
    {
      profile: 'demo',
      values: {
        model: 'fixture-model',
        address: '127.0.0.1',
        port: 8080,
        api_key: 'fixture-key',
        enabled: false,
        optional_model: null,
      },
    },
    expect.any(AbortSignal),
  );
  expect(inspector.textContent).toContain('Private settings saved.');
  expect(input('api_key').value).toBe('');
  expect(container.textContent).not.toContain('fixture-key');
  expect(container.textContent).not.toContain('Unsaved changes');
  expect(mocks.putPool).not.toHaveBeenCalled();
  await act(async () => findButton('Unlink private profile').click());
  expect(container.textContent).toContain('Unsaved changes');
  expect(inspector.querySelectorAll('[type="password"]')).toHaveLength(1);
  const profileInput = [...inspector.querySelectorAll('label')]
    .find((element) => element.textContent === 'Private profile')!
    .querySelector<HTMLInputElement>('input')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
      profileInput,
      'reuse',
    );
    profileInput.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => findButton('Bind existing private profile').click());
  expect(mocks.wire.mock.calls.filter(([path]) => path === '/private-settings')).toHaveLength(1);
  await act(async () => findButton('Apply graph').click());
  const draft = JSON.stringify(mocks.putPool.mock.calls.at(-1)![2]);
  expect(draft).toContain('"private_profile":"reuse"');
  expect(draft).toContain('"max_tokens":1024');
  expect(draft).not.toContain('fixture-key');
  expect(draft).not.toContain('fixture-model');
  await act(async () => root.unmount());
});
