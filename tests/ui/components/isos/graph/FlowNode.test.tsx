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
        { name: 'observation', data_type: 'arm_monitor_state@v0.2', transport: 'unix_socket' },
      ],
    },
  };
  const props = {
    id: entry.path,
    type: 'profile',
    data: { entry, error: false, mirrored: false, lang: 'en', dataTypes: [] },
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
it('opens node details by focus and hover without card action buttons covering ports', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const { FlowNode } = await import('@/components/isos/graph/FlowNode');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const entry = {
    path: 'isos/eos_hardware/base/drive',
    node: {
      id: 'drive',
      node_type: 'isos.eos_hardware.base@v0.2',
      label: 'Drive',
      description: 'Instance notes',
    },
    definition: {
      id: 'isos.eos_hardware.base@v0.2',
      core: 'isos',
      layer: 'eos_hardware',
      group: 'base',
      kind: 'base',
      lifecycle: 'adapter',
      description: 'Catalog notes',
      capabilities: [],
      settings: [],
      inputs: [
        {
          name: 'command',
          data_type: 'base_movement',
          required: true,
          transport: 'in_process',
          delivery_mode: 'message',
          contract: { owner: 'eos', id: 'base-movement', version: '1.0' },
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
      dataTypes: [
        {
          id: 'base_movement',
          version: '1.0',
          purpose: '',
          media_type: 'application/json',
          codec: 'json_v1',
          max_payload_bytes: 1024,
          schema: {
            properties: { x_m_s: { type: 'number', 'x-unit': 'm/s' } },
          },
        },
      ],
    },
    selected: false,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  const node = container.querySelector('.node-graph-card') as HTMLElement;
  await act(async () => node.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
  expect(document.body.querySelector('.node-graph-info-card')?.textContent).toContain(
    'Catalog notes',
  );
  const identity = document.querySelector('.node-graph-info-card .node-graph-identity')!;
  expect([...identity.children].map((item) => item.textContent)).toEqual([
    'Node path',
    entry.path,
    'Node type',
    entry.node.node_type,
  ]);
  expect(document.body.querySelector('.node-graph-info-card')?.textContent).toContain(
    'Instance notes',
  );
  expect(document.body.querySelector('.node-graph-info-card')?.textContent).toContain('m/s');
  expect(document.body.querySelector('.node-graph-info-card')?.textContent).toContain(
    'eos/base-movement@1.0',
  );
  expect(document.body.querySelector('.node-graph-info-card')?.textContent).toContain('json_v1');
  expect(document.body.querySelector('.node-graph-info-card')?.textContent).toContain('x_m_s');
  expect(container.querySelector('[data-testid="port"]')).not.toBeNull();
  expect(container.querySelector('.node-graph-card__details')).toBeNull();
  await act(async () => {
    (document.body.querySelector('.node-graph-info-card button') as HTMLButtonElement).click();
  });
  expect(document.body.querySelector('.node-graph-info-card')).toBeNull();
  await act(async () => {
    node.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    node.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    node.dispatchEvent(new Event('pointerup', { bubbles: true }));
  });
  expect(document.body.querySelector('.node-graph-info-card')).toBeNull();
  await act(async () =>
    node.dispatchEvent(
      new MouseEvent('mouseover', {
        bubbles: true,
        clientX: 790,
        clientY: 590,
      }),
    ),
  );
  expect(document.body.querySelector('.node-graph-info-card')).toBeNull();
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 580));
  });
  expect(document.body.querySelector('.node-graph-info-card')).not.toBeNull();
  await act(async () =>
    node.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'Escape' })),
  );
  expect(document.body.querySelector('.node-graph-info-card')).toBeNull();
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
    path: 'isos/eos_hardware/base/drive',
    node: {
      id: 'drive',
      node_type: 'isos.eos_hardware.health@v0.2',
      label: 'Drive',
      description: '',
    },
    definition: {
      id: 'isos.eos_hardware.base@v0.2',
      core: 'isos',
      layer: 'eos_hardware',
      group: 'base',
      kind: 'base',
      lifecycle: 'adapter',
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
            dataTypes: [],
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

it('renders one integrated port anchor per endpoint and keeps independent response wires', async () => {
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
    data: { entry, error: false, mirrored: false, lang: 'en', dataTypes: [] },
    selected: true,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  const card = container.querySelector('.node-graph-card--selected')!;
  expect(card.querySelector('.node-graph-card__role-strip')).toBeNull();
  const service = card.querySelector('[aria-label="Service read"]')!;
  expect(service.querySelector('[data-shape="notch"] [data-id="in:request"]')).not.toBeNull();
  expect(service.querySelector('[data-id="in:request"] [data-lobes="2"]')).not.toBeNull();
  expect(service.querySelectorAll('svg rect')).toHaveLength(2);
  expect(service.querySelector('.graph-port__response')?.textContent).toBe('Reply reply · data@v1');
  const action = card.querySelector('[aria-label="Action run"]')!;
  expect(action.querySelectorAll('svg rect')).toHaveLength(1);
  expect(action.querySelectorAll('svg circle')).toHaveLength(1);
  expect(action.querySelectorAll('[data-shape="notch"]')).toHaveLength(1);
  expect(action.querySelector('[data-id="in:goal"] [data-lobes="3"]')).not.toBeNull();
  expect(action.querySelector('[data-id="in:goal"]')?.getAttribute('aria-label')).toContain(
    'Feedback progress',
  );
  expect(
    [...action.querySelectorAll('.graph-port__response')].map((item) => item.textContent),
  ).toEqual(['Result result · data@v1', 'Feedback progress · data@v1']);
  const halt = card.querySelector('[aria-label="Action halt"]')!;
  expect(halt.querySelector('[data-carrier-shape="diamond"]')).not.toBeNull();
  expect(halt.querySelector('[data-id="in:stop"] [data-lobes="3"]')).not.toBeNull();
  expect(halt.textContent).not.toContain('Feedback');
  expect(card.querySelectorAll('[data-testid="port"]')).toHaveLength(3);
  expect(card.querySelector('[data-shape="tab"]')).toBeNull();
  await act(async () =>
    root.render(
      <FlowNode
        {...props}
        data={{
          ...props.data,
          lang: 'cn',
          mirrored: true,
          connectedOutputs: ['reply', 'progress', 'progress'],
        }}
      />,
    ),
  );
  expect(card.querySelector('[aria-label="动作 run"]')?.textContent).toContain('反馈');
  expect(
    card
      .querySelector('[aria-label="服务 read"] [data-id="in:request"]')
      ?.getAttribute('data-position'),
  ).toBe('right');
  expect(card.querySelectorAll('[data-testid="port"]')).toHaveLength(5);
  expect(card.querySelector('[data-id="out:reply"]')?.getAttribute('data-position')).toBe('left');
  expect(card.querySelectorAll('[data-id="out:progress"]')).toHaveLength(1);
  expect(card.querySelector('[data-id="out:result"]')).toBeNull();
  await act(async () => root.render(<FlowNode {...props} />));
  expect(card.querySelectorAll('[data-testid="port"]')).toHaveLength(3);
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
    data: { entry, error: false, mirrored: false, lang: 'en', dataTypes: [] },
    selected: false,
  } as unknown as Parameters<typeof FlowNode>[0];
  await act(async () => root.render(<FlowNode {...props} />));
  const card = container.querySelector('.node-graph-card')!;
  expect(card.querySelector('.node-graph-card__endpoint')?.textContent).toBe(
    'Service command · Action goal',
  );
  expect(card.querySelectorAll('[data-id="in:command"]')).toHaveLength(1);
  expect(card.querySelector('[data-id="in:command"]')?.getAttribute('aria-label')).toContain(
    'Goal / Request',
  );
  expect(card.querySelectorAll('[data-testid="port"]')).toHaveLength(1);
  expect(card.querySelector('[data-id="in:command"] [data-lobes="3"]')).not.toBeNull();
  expect(card.querySelector('.graph-port__response')?.textContent).toBe(
    'Result / Reply receipt · command_receipt@v0.2',
  );
  await act(async () => card.dispatchEvent(new FocusEvent('focusin', { bubbles: true })));
  const details = document.querySelector('.node-graph-info-card')!;
  expect(details.textContent).toContain('Request command · normalized_axes_command@v0.2');
  expect(details.textContent).toContain('Reply receipt · command_receipt@v0.2');
  expect(details.textContent).toContain('Goal command · normalized_axes_command@v0.2');
  expect(details.textContent).toContain('Result receipt · command_receipt@v0.2');
  expect(details.textContent).toContain('Feedback observation · pose_state@v0.2');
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
            dataTypes: [],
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
            dataTypes: [],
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
            dataTypes: [],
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
            dataTypes: [],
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
