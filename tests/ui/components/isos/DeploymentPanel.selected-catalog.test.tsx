// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { GraphLibrarySnapshot } from '@/services/isos/node-graph';
import type { InstalledPackage, PackageCheckSelection } from '@/services/isos/packages';
import type { ProcessStatus } from '@/services/isos/deployment';

const mocks = vi.hoisted(() => ({
  snapshot: vi.fn(),
  status: vi.fn(),
  health: vi.fn(),
  readiness: vi.fn(),
  setup: vi.fn(),
  control: vi.fn(),
  stop: vi.fn(),
  inventory: vi.fn(async (): Promise<{ installed: InstalledPackage[] }> => ({ installed: [] })),
}));
vi.mock('@/services/isos/node-graph', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/node-graph')>()),
  getGraphLibrarySnapshot: mocks.snapshot,
}));
vi.mock('@/services/isos/deployment', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/deployment')>()),
  getProcessStatus: mocks.status,
  getSystemHealth: mocks.health,
  getSetupStatus: mocks.setup,
  getCoreReadiness: mocks.readiness,
  controlProcesses: mocks.control,
  stopProcesses: mocks.stop,
}));
vi.mock('@/services/isos/packages', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/packages')>()),
  getInstalledPackages: mocks.inventory,
}));
vi.mock('@/components/isos/packages/PackageConfigPanel', () => ({
  PackageConfigPanel: ({
    packageUuid,
    selection,
  }: {
    packageUuid?: string;
    selection?: PackageCheckSelection;
  }) => <div data-package-uuid={packageUuid} data-graph-revision={selection?.revision} />,
}));

const graph = {
  version: '0.2.2',
  robot: { id: 'test', name: 'Test' },
  cores: { isos: { layers: {} }, ei: { layers: {} } },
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
  saved_revision: 'b'.repeat(64),
  active_revision: 'b'.repeat(64),
  processes: [],
};

afterEach(() => {
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

it('distinguishes same-pin releases and scopes Check to the saved graph UUID', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const pin = { id: 'lab/camera', version: '1.0.0' };
  const first = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
  const second = '26ecf74b-ff53-4eb3-a849-1f49b2ead970';
  const revision = 'a'.repeat(64);
  const asset_sha256 = 'b'.repeat(64),
    release_sha256 = 'c'.repeat(64),
    payload_sha256 = 'd'.repeat(64);
  const receipt = (uuid: string, source: string, key_id: string): InstalledPackage => ({
    ...pin,
    schema_version: 3,
    package_uuid: uuid,
    configurable: true,
    asset_sha256,
    release_sha256,
    payload_sha256,
    source_commit: null,
    local_link: null,
    center: {
      source,
      key_id,
      revision: 7,
      expires_at: 0,
      snapshot_sha256: 'e'.repeat(64),
    },
  });
  const key_id = 'f'.repeat(64);
  mocks.inventory.mockResolvedValueOnce({
    installed: [receipt(first, 'lab-first', '0'.repeat(64)), receipt(second, 'lab-second', key_id)],
  });
  const saved = snapshot(revision);
  saved.graph.graph = { ...saved.graph.graph };
  saved.graph.graph.requirements = {
    isos_min_inclusive: '0.2.2',
    isos_max_exclusive: '0.2.3',
    packages: { [pin.id]: pin.version },
    package_lineage: {
      schema_version: '0.1.2',
      packages: {
        [pin.id]: {
          version: pin.version,
          uuid: second,
          center: { source: 'lab-second', key_id },
          asset_sha256,
          release_sha256,
          payload_sha256,
        },
      },
    },
  };
  mocks.snapshot.mockResolvedValue(saved);
  mocks.status.mockResolvedValue(status);
  mocks.health.mockResolvedValue({ owners: [] });
  mocks.readiness.mockResolvedValue({ cores: [] });
  mocks.setup.mockResolvedValue({ issues: [] });
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  try {
    await act(async () =>
      root.render(<DeploymentPanel lang="en" onOpenGraph={() => undefined} graphDirty={false} />),
    );
    expect(mocks.inventory).toHaveBeenCalledWith(true);
    const select = container.querySelector<HTMLSelectElement>('#isos-package-config-select')!;
    expect([...select.options].map((option) => option.label)).toEqual([
      '—',
      `lab/camera@1.0.0 · lab-first · ${first}`,
      `lab/camera@1.0.0 · lab-second · ${second}`,
    ]);
    const choose = (uuid: string): void => {
      select.value = `${uuid}@1.0.0`;
      select.dispatchEvent(new Event('change', { bubbles: true }));
    };
    await act(async () => choose(first));
    expect(
      container
        .querySelector(`[data-package-uuid="${first}"]`)
        ?.hasAttribute('data-graph-revision'),
    ).toBe(false);
    await act(async () => choose(second));
    expect(
      container
        .querySelector(`[data-package-uuid="${second}"]`)
        ?.getAttribute('data-graph-revision'),
    ).toBe(revision);
  } finally {
    await act(async () => root.unmount());
  }
});

it('shows process status while graph and readiness requests remain pending', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.snapshot.mockImplementation(() => new Promise(() => undefined));
  mocks.readiness.mockImplementation(() => new Promise(() => undefined));
  mocks.setup.mockImplementation(() => new Promise(() => undefined));
  mocks.status.mockResolvedValue(status);
  mocks.health.mockResolvedValue({
    service: 'isos',
    state: 'ready',
    owners: [
      {
        core: 'eos',
        state: 'failed',
        run_id: 'old-run',
        revision: 'a'.repeat(64),
      },
      { core: 'ei', state: 'idle', run_id: null, revision: null },
    ],
  });
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(<DeploymentPanel lang="en" onOpenGraph={() => undefined} graphDirty={false} />),
  );
  expect(container.querySelector('.isos-deployment__overview')?.textContent).toContain('running');
  expect(container.querySelector('.isos-deployment__overview')?.textContent).toContain(
    status.active_revision,
  );
  expect(container.querySelector('.isos-deployment__owners')?.textContent).toContain('failed');
  expect(container.querySelector('.isos-deployment__owners')?.textContent).toContain(
    'Owner run identity differs',
  );
  expect(container.querySelector('.isos-deployment__owners')?.textContent).toContain('idle');
  await act(async () => root.unmount());
});

it('polls status without repeating graph/package reads and skips an overlapping status request', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  let tick!: () => void;
  const interval = vi.spyOn(window, 'setInterval').mockImplementation((callback) => {
    tick = callback as () => void;
    return 1 as unknown as ReturnType<typeof setInterval>;
  });
  const clear = vi.spyOn(window, 'clearInterval').mockImplementation(() => undefined);
  mocks.snapshot.mockResolvedValue(snapshot('b'.repeat(64)));
  mocks.status.mockResolvedValueOnce(status).mockImplementation(() => new Promise(() => undefined));
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(<DeploymentPanel lang="en" onOpenGraph={() => undefined} graphDirty={false} />),
  );
  await act(async () => {
    tick();
    tick();
  });
  expect(mocks.status).toHaveBeenCalledTimes(2);
  expect(mocks.snapshot).toHaveBeenCalledOnce();
  await act(async () => root.unmount());
  interval.mockRestore();
  clear.mockRestore();
});

it('shows source build progress and keeps logs available during startup', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.snapshot.mockResolvedValue(snapshot('b'.repeat(64)));
  mocks.status.mockResolvedValue({
    ...status,
    state: 'starting',
    startup_phase: 'building_source',
    run_id: null,
    run_id_state: 'unknown',
    active_revision: null,
  });
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const openLogs = vi.fn();
  await act(async () =>
    root.render(
      <DeploymentPanel
        lang="en"
        onOpenGraph={() => undefined}
        onOpenLogs={openLogs}
        graphDirty={false}
      />,
    ),
  );
  expect(container.textContent).toContain('Building linked source package');
  const logs = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === 'Logs',
  );
  await act(async () => logs?.click());
  expect(openLogs).toHaveBeenCalledOnce();
  await act(async () => root.unmount());
});

it('keeps the newer selected graph when an older refresh completes late', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  let finishOld!: (value: GraphLibrarySnapshot) => void;
  mocks.snapshot
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishOld = resolve;
        }),
    )
    .mockResolvedValueOnce(snapshot('b'.repeat(64)));
  mocks.status.mockResolvedValue(status);
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(<DeploymentPanel lang="en" onOpenGraph={() => undefined} graphDirty={false} />),
  );
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Refresh')!
      .click(),
  );
  expect(container.textContent).toContain('b'.repeat(64));
  await act(async () => finishOld(snapshot('a'.repeat(64))));
  expect(container.textContent).toContain('b'.repeat(64));
  expect(container.textContent).not.toContain('a'.repeat(64));
  await act(async () => root.unmount());
});

it('keeps Stop callable while a Run request is pending', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.snapshot.mockResolvedValue({
    ...snapshot('b'.repeat(64)),
    library: null,
    reason: 'Selected definition catalog is unavailable.',
  });
  const stopped = {
    ...status,
    state: 'stopped',
    run_id: null,
  } as ProcessStatus;
  mocks.status.mockResolvedValueOnce(status).mockResolvedValue(stopped);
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
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const openLogs = vi.fn();
  await act(async () =>
    root.render(
      <DeploymentPanel
        lang="en"
        onOpenGraph={() => undefined}
        onOpenLogs={openLogs}
        graphDirty={false}
      />,
    ),
  );
  const button = (text: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === text)!;
  expect(container.textContent).toContain(
    'Graph notice: Selected definition catalog is unavailable.',
  );
  await act(async () => button('Run').click());
  expect(openLogs).toHaveBeenCalledOnce();
  expect((button('Stop') as HTMLButtonElement).disabled).toBe(false);
  await act(async () => button('Stop').click());
  expect(mocks.stop).toHaveBeenCalledOnce();
  await act(async () => finishRun(status));
  expect(mocks.stop).toHaveBeenCalledTimes(2);
  expect(container.querySelector('.isos-deployment__overview')?.textContent).toContain('stopped');
  expect(mocks.snapshot).toHaveBeenCalledTimes(1);
  await act(async () => root.unmount());
});

it('fences Deployment Run when the workspace Stop arrives from another surface', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.snapshot.mockResolvedValue(snapshot('b'.repeat(64)));
  mocks.status.mockResolvedValue(status);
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
  const { stopDeploymentConverged } = await import(
    '@/components/isos/deployment/deployment-control'
  );
  const { DeploymentPanel } = await import('@/components/isos/deployment/DeploymentPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(<DeploymentPanel lang="en" onOpenGraph={() => undefined} graphDirty={false} />),
  );
  await act(async () =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === 'Run')!.click(),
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
  expect(mocks.snapshot).toHaveBeenCalledTimes(1);
  await act(async () => root.unmount());
});
