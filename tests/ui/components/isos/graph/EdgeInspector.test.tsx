// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { request } from '@/services/isos/api-client';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { EdgeInspector } from '@/components/isos/graph/EdgeInspector';
import type { GraphNode } from '@/components/isos/graph/node-graph-edits';
import type { PortDefinition } from '@/services/isos/node-graph';

const port = (delivery_mode: string, direction: 'input' | 'output'): PortDefinition => ({
  name: direction === 'input' ? 'incoming' : 'outgoing',
  data_type: 'status@v1',
  transport: delivery_mode === 'declaration' ? 'none' : 'unix_socket',
  delivery_mode,
  required: false,
  ...(delivery_mode === 'declaration'
    ? {}
    : { contract: { owner: 'eos', id: 'status', version: '1.0' } }),
});
const entries = (mode: string): GraphNode[] => [
  {
    path: 'a',
    node: { id: 'a', node_type: 'sample.a@v0.2', label: '', description: '' },
    definition: {
      id: 'sample.a@v0.2',
      core: 'isos',
      layer: 'x',
      group: 'y',
      kind: 'software',
      lifecycle: 'internal',
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [port(mode, 'output')],
    },
  },
  {
    path: 'b',
    node: { id: 'b', node_type: 'sample.b@v0.2', label: '', description: '' },
    definition: {
      id: 'sample.b@v0.2',
      core: 'isos',
      layer: 'x',
      group: 'y',
      kind: 'software',
      lifecycle: 'internal',
      capabilities: [],
      settings: [],
      inputs: [port(mode, 'input')],
      outputs: [],
    },
  },
];
const edge = {
  id: 'a-b',
  source: 'a',
  outputPort: 'outgoing',
  target: 'b',
  inputPort: 'incoming',
};
const panel = (mode: string, lang: 'en' | 'cn', rates = {}) =>
  renderToStaticMarkup(
    <EdgeInspector
      edge={edge}
      entries={entries(mode)}
      dataTypes={[
        {
          id: 'status@v1',
          version: '1',
          purpose: 'status',
          codec: 'json',
          media_type: 'application/json',
          max_payload_bytes: 64,
          schema: { type: 'object', properties: { state: { type: 'string' } } },
        },
      ]}
      diagnostics={[]}
      processStatus={null}
      lang={lang}
      {...rates}
    />,
  );

describe('edge details', () => {
  it('labels declarations without claiming delivery', () => {
    expect(panel('declaration', 'en')).toContain('Static topology link');
    expect(panel('declaration', 'cn')).toContain('静态拓扑连接');
  });
  it('shows live channel, protocol and payload', () => {
    const html = panel('event', 'en');
    expect(html).toContain('Live data connection');
    expect(html).toContain('unix_socket');
    expect(html).toContain('eos/status@1.0');
    expect(html).toContain('Payload descriptor');
    expect(html).toContain('structured-fields');
    expect(html).not.toContain('&quot;codec&quot;');
  });
  it('shows the source and destination runtime rates separately', () => {
    const html = panel('event', 'en', { outputRate: 30, inputRate: 2 });
    expect(html).toContain('Measured source output rate: 30.00 Hz');
    expect(html).toContain('Measured target input rate: 2.00 Hz');
  });
});

vi.mock('@/services/isos/api-client', () => ({ request: vi.fn() }));

it('refreshes a retained payload and fences pending replies when the run ends', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const element = document.createElement('div');
  const root = createRoot(element);
  const render = (run: { runId: string; revision: string } | null) =>
    root.render(
      <EdgeInspector
        edge={edge}
        entries={entries('event')}
        diagnostics={[]}
        processStatus={null}
        lang="en"
        run={run}
      />,
    );
  const identity = {
    run_id: 'run',
    revision: 'rev',
    node: 'a',
    port: 'outgoing',
    data_type: 'status@v1',
  };
  vi.mocked(request).mockResolvedValueOnce({ ...identity, sample: null });
  try {
    await act(async () => render({ runId: 'run', revision: 'rev' }));
    expect(element.textContent).toContain('No retained sample');
    vi.mocked(request).mockResolvedValueOnce({
      ...identity,
      sample: { output: { port: 'outgoing', payload: { state: 'observed' } } },
    });
    await act(async () => element.querySelector('button')!.click());
    expect(element.textContent).toContain('observed');
    let resolve!: (value: unknown) => void;
    vi.mocked(request).mockReturnValueOnce(
      new Promise((done) => {
        resolve = done;
      }),
    );
    await act(async () => element.querySelector('button')!.click());
    const signal = vi.mocked(request).mock.lastCall![3];
    await act(async () => render(null));
    expect(signal?.aborted).toBe(true);
    await act(async () =>
      resolve({ ...identity, sample: { output: { port: 'outgoing', payload: 'stale' } } }),
    );
    expect(element.textContent).toContain('requires a matching active deployment');
    expect(element.textContent).not.toContain('stale');
  } finally {
    await act(async () => root.unmount());
    vi.unstubAllGlobals();
  }
});
