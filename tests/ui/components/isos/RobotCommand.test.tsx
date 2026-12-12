// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RobotCommand } from '@/components/isos/RobotCommand';

const mocks = vi.hoisted(() => ({ input: vi.fn() }));
vi.mock('@/services/isos/robot', () => ({ robotInput: mocks.input }));
const revision = 'a'.repeat(64);
const source = 'isos/ui/text/goal';
const target = 'ei/cognition/context/robot';
let container: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  let identity = 0;
  vi.stubGlobal('crypto', { getRandomValues: (bytes: Uint8Array) => bytes.fill(++identity) });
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

it('shows the control failure reason next to the iteration', async () => {
  mocks.input.mockResolvedValue({ status: { state: 'failed', iteration: 1, error: 'motion target deadline exceeded' } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  expect(container.querySelectorAll('[role="status"]')[1].textContent).toBe('Control failed · Iteration 1 · motion target deadline exceeded');
});

it('reuses a failed goal identity only for unchanged text and the exact run/revision', async () => {
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} statusCurrent={false} current runId="run-1" revision={revision} />));
  await edit('Close the fridge 🦾');
  expect(mocks.input).not.toHaveBeenCalled();
  mocks.input.mockRejectedValueOnce(new Error('Reply was lost'));
  await click('Send goal');
  expect(container.textContent).toContain('Reply was lost');
  const first = mocks.input.mock.calls[0][0];
  expect(first.schema_version).toBe(2);
  expect(first.event_id).toMatch(/^id1_[0-9a-f]{32}$/);
  await click('Send goal');
  expect(mocks.input.mock.calls[1][0]).toEqual(first);
  await edit('Open the fridge');
  await click('Send goal');
  const replacement = mocks.input.mock.calls[2][0];
  expect(replacement.event_id).not.toBe(first.event_id);
  expect(replacement.text).toBe('Open the fridge');
  const nextRevision = 'b'.repeat(64);
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} statusCurrent={false} current runId="run-1" revision={nextRevision} />));
  await click('Send goal');
  const revised = mocks.input.mock.calls[3][0];
  expect(revised.event_id).not.toBe(replacement.event_id);
  expect(revised.active_revision).toBe(nextRevision);
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} statusCurrent={false} current runId="run-2" revision={nextRevision} />));
  await click('Send goal');
  const restarted = mocks.input.mock.calls[4][0];
  expect(restarted.event_id).not.toBe(revised.event_id);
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

it('separates an answer to the active question from a new queued goal', async () => {
  mocks.input.mockImplementation(async (input: { op: string }) => input.op === 'status'
    ? { status: { state: 'awaiting_clarification', task_control: true, question: 'How far?', clarification_request_id: 'mission-1.g1.t1', queued_tasks: [{ text: 'turn later' }] } }
    : { ok: true });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  expect(container.textContent).toContain('How far?');
  expect(container.textContent).toContain('Queued tasks: 1');
  await edit('0.2 metres');
  await click('Answer current question');
  const reply = mocks.input.mock.calls.map(([input]) => input).find(input => input.op === 'goal');
  expect(JSON.parse(reply.text)).toEqual({ protocol: 'robot_clarification/1', request_id: 'mission-1.g1.t1', text: '0.2 metres' });
  expect((container.querySelector('textarea') as HTMLTextAreaElement).value).toBe('');
  await edit('turn later');
  await click('Send goal');
  expect(mocks.input.mock.calls.filter(([input]) => input.op === 'goal').at(-1)![0].text).toBe('turn later');
});

it('allows an explicitly repeated task after successful submission with a fresh event identity', async () => {
  mocks.input.mockResolvedValue({ status: { state: 'idle', task_control: true, queued_tasks: [] } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  await edit('stand');
  await click('Send goal');
  await edit('stand');
  await click('Send goal');
  const goals = mocks.input.mock.calls.filter(([input]) => input.op === 'goal').map(([input]) => input);
  expect(goals).toHaveLength(2);
  expect(goals[0].event_id).not.toBe(goals[1].event_id);
});


it.each(['en', 'cn'] as const)('labels model completion without claiming physical success (%s)', async (lang) => {
  mocks.input.mockResolvedValue({ status: { state: 'model_done', task_control: true, task_verify_effects: false, effect_verified: false, message: 'The goal was achieved' } });
  await act(async () => root.render(<RobotCommand lang={lang} source={source} target={target} current runId="run-1" revision={revision} />));
  const statuses = [...container.querySelectorAll('[role="status"]')].map(item => item.textContent).join(' ');
  expect(statuses).toContain(lang === 'cn' ? '模型已结束（任务成功未验证）' : 'Model finished (goal success unverified)');
  expect(container.querySelector('p')).toBeNull();
});

it('distinguishes an unknown command result from rejection', async () => {
  mocks.input.mockResolvedValue({ status: { state: 'failed', task_control: true, task_verify_effects: false, command_outcome: 'unknown', error: 'receipt timed out', message: 'Done' } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  expect(container.textContent).toContain('Command outcome unknown (no automatic retry)');
  expect(container.querySelector('p')).toBeNull();
});


it.each(['en', 'cn'] as const)('shows waiting within an active goal (%s)', async (lang) => {
  mocks.input.mockResolvedValue({ status: { state: 'waiting', task_control: true, task_verify_effects: false, message: 'Waiting for the operation result', task_blocked: false } });
  await act(async () => root.render(<RobotCommand lang={lang} source={source} target={target} current runId="run-1" revision={revision} />));
  const statuses = [...container.querySelectorAll('[role="status"]')].map(item => item.textContent).join(' ');
  expect(statuses).toContain(lang === 'cn' ? '正在等待' : 'Waiting');
  expect(container.querySelector('p')?.textContent).toBe('Waiting for the operation result');
});
