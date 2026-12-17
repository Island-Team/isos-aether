// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { GraphVision } from '@/components/isos/monitor/GraphVision';
import { defaultPreferences } from '@/components/isos/preferences';
import { chatBindings } from '@/components/isos/monitor/ChatMonitor';
import type { NodeGraph } from '@/services/isos/node-graph';
import type { ProcessStatus } from '@/services/isos/deployment';

vi.mock('@/components/isos/monitor/IsosLogsPanel', () => ({ IsosLogsPanel: () => null }));
const revision = 'a'.repeat(64);
const status: ProcessStatus = {
  schema_version: '1.0.0',
  state: 'running',
  run_id_state: 'known',
  run_id: 'run-1',
  active_revision: revision,
  saved_revision: revision,
  processes: [],
};
const sender = 'isos/ui/text/outgoing';
const receiver = 'isos/ui/text/incoming';
const speaker = 'eos/primary/hardware/speech/voice';
const send = {
  id: 'outgoing',
  node_type: 'isos.ui.text.speak_text@v0.2',
  label: '',
  description: '',
};
const hear = {
  id: 'incoming',
  node_type: 'isos.ui.text.hear_text@v0.2',
  label: '',
  description: '',
  inputs: { text: { node: speaker, output: 'speak_text' } },
};
const voice = {
  id: 'voice',
  node_type: 'eos.hardware.speech.speak@v0.2',
  label: '',
  description: '',
};
const context = {
  id: 'scene',
  node_type: 'ei.cognition.context.environment@v0.2',
  label: '',
  description: '',
  inputs: { hear_text: { sources: [{ node: sender, output: 'text' }] } },
};
function graph(sending = true, receiving = true): NodeGraph {
  const nodes = { ...(sending && { outgoing: send }), ...(receiving && { incoming: hear }) };
  return {
    version: '0.2.2',
    robot: { id: 'r', name: 'R' },
    cores: {
      isos: { layers: { ui: { groups: { text: { nodes } } } } },
      ei: { layers: { cognition: { groups: { context: { nodes: { scene: context } } } } } },
      'eos/primary': { layers: { hardware: { groups: { speech: { nodes: { voice } } } } } },
    },
  } as NodeGraph;
}
const snapshot = {
  run_id: 'run-1',
  revision,
  monitors: [
    {
      monitor_path: 'isos/ui/text/other',
      source_path: speaker,
      available: true, speech: { sequence: 1, text: 'Unrelated' },
    },
    {
      monitor_path: receiver,
      source_path: speaker,
      available: true, speech: { sequence: 1, text: 'Which room?' },
    },
  ],
};
const request = vi.fn(async (url: string, init: RequestInit) => {
  const body = init.body && JSON.parse(String(init.body));
  const data = url.endsWith('/monitor/text')
    ? snapshot
    : { event_id: body.event_id, run_id: body.run_id, revision: body.active_revision };
  return { ok: true, json: async () => ({ schema_version: '0.1.0', ok: true, error: null, data }) };
});
let container: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('fetch', request);
  request.mockClear();
  snapshot.monitors[1].speech = { sequence: 1, text: 'Which room?' };
  snapshot.run_id = 'run-1';
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});
afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
async function mount(selected: NodeGraph, process = status, visible = true): Promise<void> {
  await act(async () =>
    root.render(
      <GraphVision
        lang="en"
        graph={selected}
        status={process}
        revision={revision}
        preferences={defaultPreferences()}
        onChange={() => undefined}
        visible={visible}
      />,
    ),
  );
}
async function sendText(value: string): Promise<void> {
  const field = container.querySelector('textarea')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(
      field,
      value,
    );
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () =>
    container.querySelector<HTMLButtonElement>('.monitor-chat form button')!.click(),
  );
}

it('discovers separate endpoints in one floating chat and sends the unmodified text without Start', async () => {
  await mount(graph());
  expect(container.querySelectorAll('.monitor-panel[aria-label="Chat"]')).toHaveLength(1);
  expect(container.textContent).toContain('Which room?');
  expect(container.textContent).not.toContain('Unrelated');
  await sendText('Kitchen\n餐厅');
  const writes = request.mock.calls.filter(([, init]) => init.body);
  expect(writes).toHaveLength(1);
  expect(JSON.parse(String(writes[0][1].body))).toMatchObject({
    node: sender,
    text: 'Kitchen\n餐厅',
    run_id: 'run-1',
    active_revision: revision,
  });
  await act(async () => vi.advanceTimersByTimeAsync(1000));
  expect(container.querySelectorAll('.monitor-chat [role=status]')).toHaveLength(1);
  expect(container.querySelector('[aria-label="You"]')?.textContent).toBe('Kitchen\n餐厅');
  await mount(graph(), status, false);
  const reads = request.mock.calls.length;
  await act(async () => vi.advanceTimersByTimeAsync(2000));
  expect(request.mock.calls).toHaveLength(reads);
  await mount(graph());
  expect(container.querySelectorAll('.monitor-chat [role=status]')).toHaveLength(1);
  snapshot.monitors[1].speech = { sequence: 2, text: 'The kitchen.' };
  await act(async () => vi.advanceTimersByTimeAsync(1000));
  expect(container.textContent).toContain('The kitchen.');
  expect(container.textContent).not.toContain('Which room?');
  snapshot.run_id = 'old';
  await act(async () => vi.advanceTimersByTimeAsync(1000));
  expect(container.textContent).not.toContain('The kitchen.');
  await mount(graph(), { ...status, state: 'stopped', run_id: null });
  expect(container.textContent).not.toContain('Kitchen');
  expect(container.querySelector('textarea')?.disabled).toBe(true);
});
it('sends without polling for speech and hides the panel for an unconnected graph', async () => {
  await mount(graph(true, false));
  expect(container.querySelector('[aria-label="Send text"]')).not.toBeNull();
  expect(container.querySelector('.monitor-chat__messages + form')).not.toBeNull();
  await sendText('Hello');
  expect(request).toHaveBeenCalledTimes(1);
  expect(container.querySelector('[aria-label="You"]')?.textContent).toBe('Hello');
  await mount(graph(false, false));
  expect(container.querySelector('.monitor-chat')).toBeNull();
});
it('receives without a composer and fences the saved revision', async () => {
  await mount(graph(false, true));
  expect(container.querySelector('[aria-label="Text monitor"]')).not.toBeNull();
  expect(container.querySelector('textarea')).toBeNull();
  expect(container.textContent).toContain('Which room?');
  await mount(graph(false, true), { ...status, saved_revision: 'b'.repeat(64) });
  expect(container.textContent).not.toContain('Which room?');
});
it('does not guess a context when one sender has two targets', () => {
  const entries = [
    { path: sender, node: send },
    { path: 'ei/cognition/context/a', node: context },
    { path: 'ei/cognition/context/b', node: context },
  ];
  expect(chatBindings(entries).senders).toEqual([]);
});

it('reuses a failed submission ID only for unchanged text on the same run', async () => {
  await mount(graph(true, false));
  request.mockRejectedValueOnce(new Error('Interrupted'));
  await sendText('Hello');
  expect(container.querySelector('textarea')?.value).toBe('Hello');
  expect(container.querySelector('[aria-label="You"]')).toBeNull();
  const id = (index: number) => JSON.parse(String(request.mock.calls[index][1].body)).event_id;
  await sendText('Hello');
  expect(id(1)).toBe(id(0));
  await sendText('Hello');
  expect(id(2)).not.toBe(id(1));
  request.mockRejectedValueOnce(new Error('Interrupted'));
  await sendText('Hello');
  request.mockRejectedValueOnce(new Error('Interrupted'));
  await sendText('Changed');
  expect(id(4)).not.toBe(id(3));
  await mount(graph(true, false), { ...status, run_id: 'run-2' });
  expect(container.querySelector('textarea')?.value).toBe('');
  await sendText('Changed');
  expect(id(5)).not.toBe(id(4));
});

it('blocks sending when data admission closes despite a matching running revision', async () => {
  await mount(graph(true, false), { ...status, data_admission_open: false });
  expect(container.querySelector('textarea')?.disabled).toBe(true);
  expect(request).not.toHaveBeenCalled();
});
