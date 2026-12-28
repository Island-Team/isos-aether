// @vitest-environment jsdom
import React, { act, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { NodeGraph, NodeInstance, NodeTypeDefinition } from '@/services/isos/node-graph';
import {
  NodeProfileFields,
  NodeProfileInfo,
  ValueEditor,
  defaultSchema,
  settingProvenance,
} from '@/components/isos/graph/NodeLimitsInspector';

const path = 'eos/primary/hardware/camera/agent';
const definition: NodeTypeDefinition = {
  id: 'eos.hardware.camera.device@v0.2',
  core: 'eos',
  layer: 'hardware',
  group: 'camera',
  kind: 'camera',
  lifecycle: 'adapter',
  capabilities: [],
  inputs: [],
  outputs: [
    {
      name: 'frame',
      data_type: 'image_frame@v0.2',
      transport: 'in_process',
      required: true,
    },
  ],
  settings: [
    { name: 'capture_frequency_hz', data_type: 'number', required: false, default: 30 },
    { name: 'jpeg_quality', data_type: 'integer', required: false, default: 80 },
    { name: 'unresolved', data_type: 'number', required: false },
    {
      name: 'execution',
      data_type: 'object',
      required: false,
      default: {
        queue_capacity: 64,
        queue_bytes: 4194304,
        publish_timeout_s: 5,
        task_limit: null,
        stop_timeout_s: null,
        inputs: {},
      },
    },
  ],
};
const initial: NodeInstance = {
  id: 'agent',
  node_type: definition.id,
  label: 'Agent',
  description: '',
  settings: { jpeg_quality: 25, custom: { enabled: true } },
  adapter: {
    type: 'verified',
    settings: { frequency_hz: 9, device_id: 'cam', unknown: { retain: true } },
  },
  resources: {
    vision: { pool: 'vision', max_copy_bytes: 5000, max_handles: 2, unknown_grant: 'preserve' },
  } as NodeInstance['resources'],
  unknown_extension: { keep: ['exact'] },
};
function makeGraph(): NodeGraph {
  return {
    version: '0.2.2',
    robot: { id: 'robot', name: 'Robot' },
    cores: {},
    eos_instances: {
      primary: {
        pool_budget_bytes: 100000,
        pools: {
          vision: {
            kind: 'vision',
            source_node: path,
            source_port: 'frame',
            type_id: 'image_frame@v0.2',
            max_sample_bytes: 10000,
            capacity_bytes: 50000,
            history: { max_samples: 2 },
            unknown_pool: true,
          } as never,
        },
      },
      other: { pool_budget_bytes: 777, pools: {} },
    },
  };
}
let container: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
let currentNode: NodeInstance;
let currentGraph: NodeGraph;
function Fixture(): React.ReactElement {
  const [node, setNode] = useState(initial);
  const [graph, setGraph] = useState(makeGraph);
  currentNode = node;
  currentGraph = graph;
  const entry = { path, node, definition };
  return (
    <>
      <NodeProfileInfo
        entry={entry}
        dataTypes={[
          {
            id: 'image_frame@v0.2',
            version: '0.2',
            purpose: 'Camera',
            codec: 'json',
            media_type: 'application/json',
            max_payload_bytes: 12000000,
            schema: { properties: { width_px: { type: 'integer', maximum: 2048 } } },
          },
        ]}
        lang="en"
      />
      <ValueEditor
        name="settings.execution"
        schema={defaultSchema(
          definition.settings.find((field) => field.name === 'execution')?.default,
        )}
        value={node.settings?.execution}
        lang="en"
        onChange={(execution) =>
          setNode((value) => ({ ...value, settings: { ...value.settings, execution } }))
        }
      />
      <NodeProfileFields
        entry={entry}
        graph={graph}
        lang="en"
        onChange={(change) => setNode((value) => ({ ...value, ...change }))}
        onGraphChange={setGraph}
      />
    </>
  );
}
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
  await act(async () => root.render(<Fixture />));
});
afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});
async function change(label: string, value: string): Promise<void> {
  const field = container.querySelector<HTMLInputElement | HTMLTextAreaElement>(
    `[aria-label="${label}"]`,
  )!;
  expect(field).not.toBeNull();
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      field instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : HTMLInputElement.prototype,
      'value',
    )!.set!.call(field, value);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => field.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
}
it('shows declared defaults, authored overrides, absent hardware limits and inherited execution fields', async () => {
  const values = settingProvenance(currentNode, definition);
  expect(values.find((field) => field.name === 'jpeg_quality')).toMatchObject({
    value: 25,
    source: 'authored',
  });
  expect(values.find((field) => field.name === 'capture_frequency_hz')).toMatchObject({
    value: 30,
    source: 'catalog default',
  });
  expect(values.find((field) => field.name === 'unresolved')?.source).toBe(
    'owner default unavailable',
  );
  expect(container.textContent).not.toContain('adapter.settings.frequency_hz');
  for (const name of [
    'observation.max_rate_hz',
    'observation.max_payload_bytes',
    'health_timing.poll_interval_ms',
    'health_timing.stale_after_ms',
    'settings.execution.queue_capacity',
    'settings.execution.publish_timeout_s',
    'settings.execution.task_limit',
    'settings.execution.stop_timeout_s',
    'resources.vision.max_copy_handles',
    'resources.vision.max_waiters',
    'resources.vision.release_grace_ms',
    'pools.vision.history.max_age_ms',
    'pools.vision.require_source_age',
  ])
    expect(container.querySelector(`[aria-label="${name}"]`)).not.toBeNull();
  const portDetails = container.querySelector('.node-graph-port-details')!;
  expect(portDetails.querySelector('dl.structured-fields')).not.toBeNull();
  expect(portDetails.textContent).not.toContain('"port":');
  // Expand one level at a time, as nested fields are mounted on demand.
  for (let depth = 0; depth < 8; depth++) {
    const closed = portDetails.querySelectorAll<HTMLDetailsElement>(
      'details.structured-branch:not([open])',
    );
    const more = portDetails.querySelectorAll<HTMLButtonElement>('button.structured-more');
    if (!closed.length && !more.length) break;
    await act(async () => {
      more.forEach((button) => button.click());
      closed.forEach((branch) => {
        branch.open = true;
        branch.dispatchEvent(new Event('toggle'));
      });
    });
  }
  expect(portDetails.textContent).toContain('12000000');
  expect(portDetails.textContent).toContain('2048');
  expect(container.querySelector('[aria-label="payload.max_payload_bytes"]')).toBeNull();
  expect(currentNode.observation).toBeUndefined();
  expect(currentNode.settings?.execution).toBeUndefined();
});
it('edits resource, observation and execution limits without replacing unknown or adjacent settings', async () => {
  await change('resources.vision.max_copy_bytes', '9000');
  expect(currentNode.resources?.vision).toMatchObject({
    max_copy_bytes: 9000,
    max_handles: 2,
    unknown_grant: 'preserve',
  });
  await change('resources.vision.max_handles', '');
  expect(Object.prototype.hasOwnProperty.call(currentNode.resources?.vision, 'max_handles')).toBe(
    false,
  );
  await change('observation.max_payload_bytes', '3000000');
  expect(currentNode.observation).toEqual({ max_payload_bytes: 3000000 });
  await change('settings.execution.publish_timeout_s', '2.5');
  expect(currentNode.settings?.execution).toEqual({ publish_timeout_s: 2.5 });
  expect(currentNode.settings?.custom).toEqual({ enabled: true });
  expect(
    container.querySelector('[aria-label="adapter.settings (authored).device_id"]'),
  ).toBeNull();
  expect(currentNode.adapter?.settings).toEqual(initial.adapter?.settings);
  await change('resources.vision.timeout_ms', '60001');
  expect(currentNode.resources?.vision.timeout_ms).toBe(60001);
  expect(container.querySelector('[role="alert"]')).toBeNull();
});
it('edits selected EOS pool history and budget without touching another instance or materializing omitted defaults', async () => {
  await change('pools.vision.history.max_age_ms', '250');
  await change('pool_budget_bytes', '200000');
  expect(currentGraph.eos_instances?.primary.pools?.vision).toMatchObject({
    unknown_pool: true,
    history: { max_samples: 2, max_age_ms: 250 },
  });
  expect(currentGraph.eos_instances?.primary.pool_budget_bytes).toBe(200000);
  expect(currentGraph.eos_instances?.other).toEqual(makeGraph().eos_instances?.other);
  expect(currentGraph.eos_instances?.primary.pools?.vision.require_source_age).toBeUndefined();
});
it('keeps unknown node fields while editing individual settings', async () => {
  expect(container.querySelector('textarea')).toBeNull();
  expect(container.querySelectorAll('.control-fieldset[data-expanded="true"]')).toHaveLength(0);
  await change('settings.execution.publish_timeout_s', '8');
  expect(currentNode.unknown_extension).toEqual({ keep: ['exact'] });
  expect(currentNode.settings?.execution).toMatchObject({ publish_timeout_s: 8 });
  expect(currentNode.id).toBe('agent');
});

it('reports unavailable cadence when the declared setting has no value or default', async () => {
  const noDefault = {
    ...definition,
    settings: [{ name: 'capture_frequency_hz', data_type: 'number' as const, required: false }],
  };
  await act(async () =>
    root.render(
      <NodeProfileInfo
        entry={{
          path,
          node: {
            ...initial,
            settings: {},
            adapter: { type: 'verified', settings: { frequency_hz: 3 } },
          },
          definition: noDefault,
        }}
        dataTypes={[]}
        lang="en"
      />,
    ),
  );
  expect(container.textContent).toContain('Not authored; owner default unavailable');
  expect(container.textContent).not.toContain('adapter.settings.frequency_hz');
});

it('reports private setting provenance without exposing a value or a misleading default', () => {
  const values = settingProvenance(
    { ...currentNode, settings: { private_profile: 'demo', api_key: 'invalid-secret' } },
    {
      ...definition,
      settings: [
        { name: 'private_profile', data_type: 'string', required: false },
        { name: 'port', data_type: 'integer', required: false, private: true, default: 8080 },
        { name: 'api_key', data_type: 'string', required: false, private: true, secret: true },
      ],
    },
  );
  expect(values.find((field) => field.name === 'port')).toMatchObject({
    value: undefined,
    source: 'private profile',
  });
  expect(values.find((field) => field.name === 'api_key')).toMatchObject({
    value: undefined,
    source: 'private profile',
  });
  expect(JSON.stringify(values)).not.toContain('invalid-secret');
});
