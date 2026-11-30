// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RobotCommand } from './RobotCommand';

const mocks = vi.hoisted(() => ({ input: vi.fn() }));
vi.mock('../../services/isos/robot', () => ({ robotInput: mocks.input }));
const revision = 'a'.repeat(64);
const source = 'isos/ui/text/goal';
const target = 'ei/cognition/context/robot';
let container: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  let identity = 0;
  vi.stubGlobal('crypto', { randomUUID: () => `request-${++identity}` });
  mocks.input.mockReset();
  mocks.input.mockResolvedValue({ status: { state: 'idle' } });
  container = document.createElement('div'); document.body.appendChild(container);
  root = createRoot(container);
});
afterEach(async () => {
  await act(async () => root.unmount()); container.remove();
  vi.clearAllTimers(); vi.useRealTimers(); vi.unstubAllGlobals();
});
async function edit(value: string): Promise<void> {
  const field = container.querySelector('textarea')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(field, value);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
}
async function click(label: string): Promise<void> {
  await act(async () => [...container.querySelectorAll('button')].find((button) => button.textContent === label)!.click());
}

it('keeps live session progress visible after acknowledging an operator action', async () => {
  let iteration = 1;
  mocks.input.mockImplementation(async (input: { op: string }) => input.op === 'status'
    ? { status: { state: 'running', iteration } } : { status: { state: 'running' } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  expect(container.textContent).toContain('Iteration 1');
  await click('Start');
  expect(mocks.input.mock.calls.some(([input]) => input.op === 'start' && input.node === target)).toBe(true);
  expect(container.textContent).toContain('Accepted');
  expect(container.textContent).toContain('Iteration 1');
  iteration = 2;
  await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
  expect(container.textContent).toContain('Accepted');
  expect(container.textContent).toContain('Iteration 2');
  expect(container.textContent).not.toContain('[object Object]');
});

it('reuses a failed goal identity only for unchanged text and the exact run/revision', async () => {
  await act(async () => root.render(<RobotCommand lang="en" source={source} current runId="run-1" revision={revision} />));
  await edit('Close the fridge 🦾');
  expect(mocks.input).not.toHaveBeenCalled();
  mocks.input.mockRejectedValueOnce(new Error('Reply was lost'));
  await click('Send goal');
  expect(container.textContent).toContain('Reply was lost');
  const first = mocks.input.mock.calls[0][0];
  await click('Send goal');
  expect(mocks.input.mock.calls[1][0]).toEqual(first);
  await edit('Open the fridge');
  await click('Send goal');
  const replacement = mocks.input.mock.calls[2][0];
  expect(replacement.request_id).not.toBe(first.request_id);
  expect(replacement.text).toBe('Open the fridge');
  const nextRevision = 'b'.repeat(64);
  await act(async () => root.render(<RobotCommand lang="en" source={source} current runId="run-1" revision={nextRevision} />));
  await click('Send goal');
  const revised = mocks.input.mock.calls[3][0];
  expect(revised.request_id).not.toBe(replacement.request_id);
  expect(revised.active_revision).toBe(nextRevision);
  await act(async () => root.render(<RobotCommand lang="en" source={source} current runId="run-2" revision={nextRevision} />));
  await click('Send goal');
  const restarted = mocks.input.mock.calls[4][0];
  expect(restarted.request_id).not.toBe(revised.request_id);
  expect(restarted.run_id).toBe('run-2');
  expect(restarted.node).toBe(source);
});


it('keeps operator Stop visible and prevents another Start in the same Run', async () => {
  let stopped = false;
  mocks.input.mockImplementation(async (input: { op: string }) => {
    if (input.op === 'stop') stopped = true;
    return { status: { state: 'model_done', iteration: 2, operator_stopped: stopped } };
  });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  await click('Stop control');
  await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
  expect(container.textContent).toContain('Control stopped; start a new deployment Run');
  const start = [...container.querySelectorAll('button')].find(button => button.textContent === 'Start')!;
  expect(start.disabled).toBe(true);
});
