// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
const updateNodeInternals = vi.fn();
vi.mock('reactflow', async (importOriginal) => ({
  ...(await importOriginal<typeof import('reactflow')>()),
  Handle: ({ type, position, id, ...props }: { type: string; position: string; id: string }) => (
    <span data-testid="port" data-id={id} data-type={type} data-position={position} {...props} />
  ),
  useUpdateNodeInternals: () => updateNodeInternals,
}));
it('recalculates connected port anchors when the node is mirrored', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const entry = {
    path: 'isos/interface/egress/monitor',
    node: {
      id: 'monitor',
      node_type: 'isos.interface.egress@v0.2',
      label: 'Monitor',
    },
    definition: {
      core: 'isos',
      layer: 'interface',
      group: 'egress',
      kind: 'software',
      inputs: [
        {
          name: 'observation',
          data_type: 'arm_monitor_state@v0.2',
          required: true,
        },
      ],
      outputs: [
        {
          name: 'observation',
          data_type: 'arm_monitor_state@v0.2',
          transport: 'unix_socket',
        },
      ],
    },
  };
  const props = {
    id: entry.path,
    type: 'profile',
    data: { entry, error: false, mirrored: false, lang: 'en' },
    selected: false,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  expect(
    [...container.querySelectorAll('[data-testid="port"]')].map((port) => [
      port.getAttribute('data-type'),
      port.getAttribute('data-position'),
    ]),
  ).toEqual([
    ['target', 'left'],
    ['source', 'right'],
  ]);
  expect(
    container
      .querySelector('[data-carrier-shape="round"] [data-id="in:observation"]')
      ?.getAttribute('aria-label'),
  ).toContain('Sub');
  expect(
    container
      .querySelector('[data-carrier-shape="square"] [data-id="out:observation"]')
      ?.getAttribute('aria-label'),
  ).toContain('Pub');
  updateNodeInternals.mockClear();
  await act(async () =>
    root.render(<FlowNode {...props} data={{ ...props.data, mirrored: true }} />),
  );
  expect(
    [...container.querySelectorAll('[data-testid="port"]')].map((port) => [
      port.getAttribute('data-type'),
      port.getAttribute('data-position'),
    ]),
  ).toEqual([
    ['target', 'right'],
    ['source', 'left'],
  ]);
  expect(updateNodeInternals).toHaveBeenCalledWith(entry.path);
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});
it('loads a missing description only for the hovered profile and reuses the result', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  const service = await import('@/services/isos/node-graph');
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const profile = { description: 'Runs an inference request.' } as Awaited<
    ReturnType<typeof service.getNodeProfile>
  >;
  let finishOld!: (value: typeof profile) => void;
  const fetchProfile = vi
    .spyOn(service, 'getNodeProfile')
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishOld = resolve;
        }),
    )
    .mockResolvedValue(profile);
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const props = (key: string) =>
    ({
      id: 'infer',
      data: {
        lang: 'en',
        entry: {
          path: 'ei/cognition/model/infer',
          node: { id: 'infer', node_type: 'ei.cognition.model.infer@v0.2' },
          definition: {
            key,
            core: 'ei',
            layer: 'cognition',
            group: 'model',
            inputs: [],
            outputs: [],
          },
        },
      },
    }) as unknown as Parameters<typeof FlowNode>[0];
  try {
    await act(async () => root.render(<FlowNode {...props('old-key')} />));
    const card = container.querySelector('.node-graph-card') as HTMLElement;
    const tooltip = () => document.querySelector('[role="tooltip"]');
    const hover = () =>
      act(async () => card.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })));
    const leave = () =>
      act(async () => card.dispatchEvent(new MouseEvent('mouseout', { bubbles: true })));
    await hover();
    expect(fetchProfile).not.toHaveBeenCalled();
    await act(async () => vi.advanceTimersByTime(550));
    expect(fetchProfile.mock.calls[0][0]).toBe('old-key');
    expect(tooltip()).toBeNull();
    await leave();
    expect(fetchProfile.mock.calls[0][1]?.aborted).toBe(true);
    await act(async () => root.render(<FlowNode {...props('selected-key')} />));
    await act(async () => card.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
    expect(fetchProfile.mock.calls[1][0]).toBe('selected-key');
    await act(async () => finishOld({ ...profile, description: 'Stale description' }));
    expect(tooltip()?.textContent).toBe(profile.description);
    await act(async () => card.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
    await hover();
    expect(tooltip()).toBeNull();
    await act(async () => vi.advanceTimersByTime(550));
    expect(tooltip()?.textContent).toBe(profile.description);
    expect(fetchProfile).toHaveBeenCalledTimes(2);
    fetchProfile.mockRejectedValueOnce(new Error('Disconnected'));
    await act(async () => root.render(<FlowNode {...props('other-key')} />));
    expect(tooltip()?.textContent).toBe('No node description available.');
    await leave();
    await hover();
    await act(async () => vi.advanceTimersByTime(550));
    expect(tooltip()?.textContent).toBe(profile.description);
    await act(async () => root.render(<FlowNode {...props('')} />));
    expect(tooltip()?.textContent).toBe('No node description available.');
  } finally {
    await act(async () => root.unmount());
    container.remove();
    fetchProfile.mockRestore();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});
it('transfers a focused preview between nodes and toolbar controls without moving keyboard focus', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const { WorkbenchHoverDetails } = await import('@/components/ui/HoverDetail');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const props = (id: string) =>
    ({
      id,
      data: {
        lang: 'en',
        entry: { path: id, node: { id, node_type: id, description: id } },
      },
    }) as unknown as Parameters<typeof FlowNode>[0];
  const visible = () =>
    Array.from(document.querySelectorAll('[role="tooltip"]'), (el) => el.textContent);
  const hover = async (target: Element) => {
    await act(async () => {
      target.dispatchEvent(new MouseEvent('pointerover', { bubbles: true }));
      target.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
      vi.advanceTimersByTime(550);
    });
  };
  try {
    await act(async () =>
      root.render(
        <>
          <WorkbenchHoverDetails />
          <FlowNode {...props('first')} />
          <FlowNode {...props('second')} />
          <button data-tooltip="Settings" aria-describedby="existing">
            Settings
          </button>
        </>,
      ),
    );
    const [first, second] = container.querySelectorAll<HTMLElement>('.node-graph-card');
    const button = container.querySelector('button')!;
    await act(async () => first.focus());
    expect(visible()).toEqual(['first']);
    await hover(second);
    expect(document.activeElement).toBe(first);
    expect(visible()).toEqual(['second']);
    expect(first.hasAttribute('aria-describedby')).toBe(false);
    await act(async () =>
      first.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })),
    );
    expect(visible()).toEqual([]);
    await hover(second);
    await hover(button);
    expect(visible()).toEqual(['Settings']);
    expect(second.hasAttribute('aria-describedby')).toBe(false);
    await hover(first);
    expect(visible()).toEqual(['first']);
    expect(button.getAttribute('aria-describedby')).toBe('existing');
  } finally {
    await act(async () => root.unmount());
    container.remove();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});
it('opens node details by focus and hover without card action buttons covering ports', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const entry = {
    path: 'eos/primary/hardware/base/drive',
    node: {
      id: 'drive',
      node_type: 'eos.hardware.base.normalized_axes@v0.2',
      label: 'Drive',
      description: 'Instance notes',
    },
    definition: {
      id: 'eos.hardware.base.normalized_axes@v0.2',
      core: 'eos',
      layer: 'hardware',
      group: 'base',
      kind: 'base',
      lifecycle: 'adapter',
      description: 'Catalog notes',
      capabilities: [],
      settings: [],
      inputs: [
        {
          name: 'command',
          data_type: 'normalized_axes_command@v0.2',
          required: true,
          transport: 'in_process',
          delivery_mode: 'message',
          contract: { owner: 'isos', id: 'normalized_axes_command@v0.2', version: '1.0' },
        },
      ],
      outputs: [],
    },
  };
  const select = vi.fn();
  const props = {
    id: entry.path,
    type: 'profile',
    data: {
      entry,
      onSelect: select,
      error: false,
      mirrored: false,
      lang: 'en',
      liveAllowed: false,
      liveRunId: null,
    },
    selected: false,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  const node = container.querySelector('.node-graph-card') as HTMLElement;
  await act(async () => node.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
  const tooltip = () => document.querySelector('[role="tooltip"]');
  expect(tooltip()?.textContent).toBe('Instance notes');
  expect(tooltip()?.querySelector('button')).toBeNull();
  expect(node.getAttribute('aria-describedby')).toBe(tooltip()?.id);
  expect(container.querySelector('[data-testid="port"]')).not.toBeNull();
  await act(async () => node.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
  expect(tooltip()).toBeNull();
  await act(async () => {
    node.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    node.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    node.dispatchEvent(new Event('pointerup', { bubbles: true }));
  });
  expect(document.body.querySelector('.hover-detail')).toBeNull();
  vi.useFakeTimers();
  await act(async () =>
    node.dispatchEvent(
      new MouseEvent('mouseover', {
        bubbles: true,
        clientX: 790,
        clientY: 590,
      }),
    ),
  );
  expect(tooltip()).toBeNull();
  await act(async () => vi.advanceTimersByTime(400));
  const body = node.querySelector('.node-graph-card__body') as HTMLElement;
  await act(async () => body.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })));
  await act(async () => vi.advanceTimersByTime(150));
  expect(tooltip()?.textContent).toBe('Instance notes');
  await act(async () => node.dispatchEvent(new MouseEvent('mousemove', { bubbles: true })));
  expect(tooltip()?.textContent).toBe('Instance notes');
  const port = node.querySelector('.graph-port-anchor') as HTMLElement;
  await act(async () => port.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })));
  expect(tooltip()).toBeNull();
  await act(async () => node.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })));
  await act(async () => node.dispatchEvent(new MouseEvent('mouseout', { bubbles: true })));
  await act(async () => vi.advanceTimersByTime(550));
  expect(tooltip()).toBeNull();
  vi.useRealTimers();
  await act(async () => node.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
  await act(async () =>
    node.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'Escape' })),
  );
  expect(tooltip()).toBeNull();
  expect(container.querySelector('.node-graph-card__info')).toBeNull();
  expect(container.querySelector('.node-graph-card__actions')).toBeNull();
  await act(async () =>
    node.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'Enter' })),
  );
  expect(select).toHaveBeenCalledWith(entry.path);
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('labels a health-only node without creating graph ports', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const entry = {
    path: 'eos/primary/hardware/sensor/health',
    node: {
      id: 'health',
      node_type: 'eos.hardware.sensor.health@v0.2',
      label: 'Sensor health',
      description: '',
    },
    definition: {
      id: 'eos.hardware.sensor.health@v0.2',
      core: 'eos',
      layer: 'hardware',
      group: 'sensor',
      kind: 'sensor',
      lifecycle: 'adapter',
      package: { id: 'vendor/sensor', version: '1.0.0' },
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [],
    },
  };
  await act(async () =>
    root.render(
      <FlowNode
        {...({
          id: entry.path,
          type: 'profile',
          data: {
            entry,
            error: false,
            mirrored: false,
            lang: 'en',
          },
          selected: false,
        } as unknown as Parameters<typeof FlowNode>[0])}
      />,
    ),
  );
  expect(container.textContent).toContain('No graph ports · owner health');
  expect(container.querySelector('[data-testid="port"]')).toBeNull();
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('renders independently ordered endpoint ports with matching input and output shapes', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const port = (name: string, transport = 'in_process') => ({
    name,
    data_type: 'data@v1',
    required: false,
    transport,
  });
  const entry = {
    path: 'eos/process/vision/transform',
    node: {
      id: 'transform',
      node_type: 'eos.process.vision.transform@v0.2',
      label: 'Vision',
    },
    definition: {
      id: 'eos.process.vision.transform@v0.2',
      core: 'eos',
      layer: 'process',
      group: 'vision',
      kind: 'software',
      lifecycle: 'internal',
      inputs: [port('request', 'unix_socket'), port('goal'), port('stop', 'none')],
      outputs: [
        port('reply', 'unix_socket'),
        port('result'),
        port('progress', 'unix_socket'),
        port('stopped'),
      ],
      endpoints: [
        { name: 'read', role: 'service', input: 'request', output: 'reply' },
        {
          name: 'run',
          role: 'action',
          input: 'goal',
          output: 'result',
          feedback: 'progress',
        },
        { name: 'halt', role: 'action', input: 'stop', output: 'stopped' },
      ],
    },
  };
  const props = {
    id: entry.path,
    type: 'profile',
    data: { entry, error: false, mirrored: false, lang: 'en' },
    selected: true,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  const card = container.querySelector('.node-graph-card--selected')!;
  expect(card.querySelector('.node-graph-card__role-strip')).toBeNull();
  const handle = (id: string) => card.querySelector(`[data-id="${id}"]`)!;
  expect(handle('in:request').closest('.graph-port')?.getAttribute('data-shape')).toBe('notch');
  expect(handle('out:reply').closest('.graph-port')?.getAttribute('data-shape')).toBe('tab');
  expect(handle('in:goal').getAttribute('aria-label')).toContain('Action request');
  expect(handle('out:progress').getAttribute('aria-label')).toContain('Action feedback');
  expect(handle('in:stop').closest('.graph-port')?.getAttribute('data-carrier-shape')).toBe(
    'diamond',
  );
  const reorder = vi.fn();
  await act(async () =>
    root.render(
      <FlowNode
        {...props}
        data={{
          ...props.data,
          mirrored: true,
          portOrder: { input: ['stop', 'goal', 'request'] },
          onPortOrder: reorder,
        }}
      />,
    ),
  );
  expect(handle('in:request').getAttribute('data-position')).toBe('right');
  expect(handle('out:reply').getAttribute('data-position')).toBe('left');
  expect(
    [...card.querySelectorAll('[data-side="right"] [data-testid="port"]')].map((item) =>
      item.getAttribute('data-id'),
    ),
  ).toEqual(['in:stop', 'in:goal', 'in:request']);
  const grip = card.querySelector(
    '[aria-label="Reorder port goal"], [aria-label="移动端口 goal"]',
  )!;
  await act(async () =>
    grip.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true })),
  );
  expect(reorder).toHaveBeenCalledWith('input', ['goal', 'stop', 'request']);
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('shows selected catalog endpoint contracts and distinguishes graph debug opt-in', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const base = {
    description: 'Drives the base.',
    id: 'eos.hardware.base.normalized_axes@v0.2',
    package: { id: 'island/mujoco-sim', version: 'source' },
    core: 'eos',
    layer: 'hardware',
    group: 'base',
    kind: 'base',
    lifecycle: 'adapter' as const,
    capabilities: [],
    settings: [],
    inputs: [
      {
        name: 'command',
        data_type: 'normalized_axes_command@v0.2',
        required: true,
      },
    ],
    outputs: [
      {
        name: 'receipt',
        data_type: 'command_receipt@v0.2',
        transport: 'none',
        delivery_mode: 'declaration',
        required: false,
      },
      { name: 'observation', data_type: 'pose_state@v0.2', required: false },
    ],
  };
  const selected = {
    ...base,
    endpoints: [
      {
        name: 'command',
        role: 'service' as const,
        input: 'command',
        output: 'receipt',
      },
      {
        name: 'goal',
        role: 'action' as const,
        input: 'command',
        output: 'receipt',
        feedback: 'observation',
      },
    ],
  };
  const entry = {
    path: 'eos/primary/hardware/base/mobile-base',
    node: {
      id: 'mobile-base',
      label: 'Mobile base',
      description: '',
      node_type: selected.id,
      package: selected.package,
      debug_endpoints: ['command'],
    },
    definition: selected,
  };
  const props = {
    id: entry.path,
    type: 'profile',
    data: { entry, error: false, mirrored: false, lang: 'en' },
    selected: false,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  const card = container.querySelector('.node-graph-card')!;
  expect(card.querySelectorAll('[data-id="in:command"]')).toHaveLength(1);
  expect(card.querySelector('[data-id="in:command"]')?.getAttribute('aria-label')).toContain(
    'Action request / Service request',
  );
  expect(card.querySelector('[data-id="out:receipt"]')?.getAttribute('aria-label')).toContain(
    'Action result / Service reply',
  );
  await act(async () => card.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
  expect(document.querySelector('[role="tooltip"]')?.textContent).toBe('Drives the base.');
  const { NodeEndpointDetails } = await import('@/components/isos/graph/NodeDetails');
  await act(async () =>
    root.render(
      <>
        <FlowNode {...props} />
        <NodeEndpointDetails entry={props.data.entry} lang="en" />
      </>,
    ),
  );
  const details = container.querySelector('.node-graph-port-details')!;
  expect(details.textContent).toContain('Service request command · normalized_axes_command@v0.2');
  expect(details.textContent).toContain('Service reply receipt · command_receipt@v0.2');
  expect(details.textContent).toContain('Action request command · normalized_axes_command@v0.2');
  expect(details.textContent).toContain('Action result receipt · command_receipt@v0.2');
  expect(details.textContent).toContain('Action feedback observation · pose_state@v0.2');
  expect(details.textContent).toContain('Debug enabled in graph · subject to owner admission');
  expect(details.textContent).toContain('Debug disabled in graph');
  await act(async () =>
    root.render(
      <FlowNode {...props} data={{ ...props.data, entry: { ...entry, definition: base } }} />,
    ),
  );
  expect(card.querySelector('[data-port-types="sub"]')).not.toBeNull();
  expect(card.querySelector('[data-port-types~="service"]')).toBeNull();
  expect(card.querySelector('[role="alert"]')?.textContent).toContain(
    'Selected definition lacks endpoints enabled in the graph · command',
  );
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('shows graph placement and a catalog error when a definition is unavailable', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const entry = {
    path: 'ei/cognition/context/builder',
    node: {
      id: 'builder',
      node_type: 'ei.cognition.context.health@v0.2',
      label: 'EI cognition',
      description: '',
    },
    definition: undefined,
  };
  await act(async () =>
    root.render(
      <FlowNode
        {...({
          id: entry.path,
          type: 'profile',
          data: {
            entry,
            error: false,
            mirrored: false,
            lang: 'en',
          },
          selected: false,
        } as unknown as Parameters<typeof FlowNode>[0])}
      />,
    ),
  );
  expect(container.textContent).toContain('ei > cognition > context > health@v0.2');
  expect(container.textContent).toContain(entry.node.id);
  expect(container.textContent).toContain('Definition unavailable, ports cannot be shown');
  expect(container.querySelector('[data-testid="port"]')).toBeNull();
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('keeps the runtime Activate action while removing Info and Configure card buttons', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const entry = {
    path: 'isos/ui/button/trigger',
    node: {
      id: 'trigger',
      node_type: 'isos.ui.button.trigger@v0.2',
      label: 'Trigger',
      description: '',
    },
    definition: {
      id: 'isos.ui.button.trigger@v0.2',
      core: 'isos',
      layer: 'ui',
      group: 'button',
      kind: 'software',
      lifecycle: 'internal',
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [],
      implementation: {
        kind: 'built_in',
        interface: 'isos.ui.node.v1',
        version: '1',
      },
      extensions: [
        {
          id: 'isos.ui.component',
          version: '1',
          kind: 'presentation',
          required: false,
          config: { component: 'button', event: 'activate' },
        },
      ],
    },
  };
  await act(async () =>
    root.render(
      <FlowNode
        {...({
          id: entry.path,
          type: 'profile',
          data: {
            entry,
            error: false,
            mirrored: false,
            lang: 'en',
          },
          selected: false,
        } as unknown as Parameters<typeof FlowNode>[0])}
      />,
    ),
  );
  expect(container.querySelector('.node-graph-card__info')).toBeNull();
  expect(document.body.querySelector('.node-graph-config-card')).toBeNull();
  expect(container.querySelectorAll('.node-graph-card__actions button')).toHaveLength(1);
  expect(container.querySelector('.node-graph-card__actions button')?.textContent).toBe('Activate');
  const untrusted = {
    ...entry,
    definition: {
      ...entry.definition,
      implementation: { ...entry.definition.implementation, kind: 'external' },
    },
  };
  await act(async () =>
    root.render(
      <FlowNode
        {...({
          id: entry.path,
          type: 'profile',
          data: {
            entry: untrusted,
            error: false,
            mirrored: false,
            lang: 'en',
          },
          selected: false,
        } as unknown as Parameters<typeof FlowNode>[0])}
      />,
    ),
  );
  expect(container.querySelector('.node-graph-card__actions button')).toBeNull();

  const textType = 'isos.ui.text.speak_text@v0.2';
  const text = {
    path: 'isos/ui/text/sender',
    node: { ...entry.node, id: 'sender', node_type: textType },
    definition: {
      ...entry.definition,
      id: textType,
      group: 'text',
      extensions: [
        {
          ...entry.definition.extensions[0],
          config: { component: 'text_speak', event: 'submit' },
        },
      ],
    },
  };
  await act(async () =>
    root.render(
      <FlowNode
        {...({
          id: text.path,
          type: 'profile',
          data: {
            entry: text,
            error: false,
            mirrored: false,
            lang: 'en',
          },
          selected: false,
        } as unknown as Parameters<typeof FlowNode>[0])}
      />,
    ),
  );
  expect(container.querySelector('textarea')).toBeNull();
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});
