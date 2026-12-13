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
  await edit('Inspect the scene');
  await click('Send');
  const actions = mocks.input.mock.calls.map(([input]) => input).filter(input => input.op !== 'status');
  expect(actions.map(input => [input.op, input.node])).toEqual([['goal', source], ['start', target]]);
  expect(actions[0].event_id).toBe(actions[1].event_id);
  expect(container.querySelectorAll('button')).toHaveLength(1);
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
  await click('Send');
  expect(container.textContent).toContain('Reply was lost');
  const goals = () => mocks.input.mock.calls.filter(([input]) => input.op === 'goal').map(([input]) => input);
  const first = goals()[0];
  expect(first.schema_version).toBe(2);
  expect(first.event_id).toMatch(/^id1_[0-9a-f]{32}$/);
  await click('Send');
  expect(goals()[1]).toEqual(first);
  await edit('Open the fridge');
  await click('Send');
  const replacement = goals()[2];
  expect(replacement.event_id).not.toBe(first.event_id);
  expect(replacement.text).toBe('Open the fridge');
  const nextRevision = 'b'.repeat(64);
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} statusCurrent={false} current runId="run-1" revision={nextRevision} />));
  await edit('Open the fridge');
  await click('Send');
  const revised = goals()[3];
  expect(revised.event_id).not.toBe(replacement.event_id);
  expect(revised.active_revision).toBe(nextRevision);
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} statusCurrent={false} current runId="run-2" revision={nextRevision} />));
  await edit('Open the fridge');
  await click('Send');
  const restarted = goals()[4];
  expect(restarted.event_id).not.toBe(revised.event_id);
  expect(restarted.run_id).toBe('run-2');
  expect(restarted.node).toBe(source);
});


it('blocks sending after the owner reports terminal Stop', async () => {
  mocks.input.mockResolvedValue({ status: { state: 'model_done', iteration: 2, operator_stopped: true } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  await edit('Inspection');
  expect(container.textContent).toContain('Control stopped; start a new deployment Run');
  expect(container.querySelector('button')?.disabled).toBe(true);
});

it('queues work without another Start when EI reports an active session', async () => {
  mocks.input.mockResolvedValue({ status: { state: 'running', session_active: true, task_control: true } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  await edit('Next goal');
  await click('Send');
  expect(mocks.input.mock.calls.map(([input]) => input.op)).toEqual(['status', 'goal']);
});

it('keeps the draft and action identity when only Start needs retrying', async () => {
  mocks.input.mockResolvedValueOnce({ status: { session_active: false } })
    .mockRejectedValueOnce(new Error('Start reply was lost'));
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current statusCurrent={false} runId="run-1" revision={revision} />));
  await edit('Inspect the scene');
  await click('Send');
  expect(container.textContent).toContain('Goal received. Could not start: Start reply was lost');
  expect(container.querySelector('textarea')?.value).toBe('Inspect the scene');
  await click('Send');
  const actions = mocks.input.mock.calls.map(([input]) => input);
  expect(actions.map(input => input.op)).toEqual(['goal', 'start', 'goal', 'start']);
  expect(new Set(actions.map(input => input.event_id)).size).toBe(1);
  expect(container.querySelector('textarea')?.value).toBe('');
});

it('separates an answer to the active question from a new queued goal', async () => {
  mocks.input.mockImplementation(async (input: { op: string }) => input.op === 'status'
    ? { status: { state: 'awaiting_clarification', task_control: true, question: 'How far?', clarification_request_id: 'mission-1.g1.t1', queued_tasks: [{ text: 'turn later' }] } }
    : { ok: true });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  expect(container.textContent).toContain('How far?');
  expect(container.textContent).toContain('Queued tasks: 1');
  await edit('0.2 metres');
  await click('Send');
  const reply = mocks.input.mock.calls.map(([input]) => input).find(input => input.op === 'goal');
  expect(JSON.parse(reply.text)).toEqual({ protocol: 'robot_clarification/1', request_id: 'mission-1.g1.t1', text: '0.2 metres' });
  expect((container.querySelector('textarea') as HTMLTextAreaElement).value).toBe('');
  expect(mocks.input.mock.calls.every(([input]) => input.op !== 'start')).toBe(true);
  await act(async () => {
    const select = container.querySelector('select')!;
    select.value = 'goal';
    select.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await edit('turn later');
  await click('Send');
  expect(mocks.input.mock.calls.filter(([input]) => input.op === 'goal').at(-1)![0].text).toBe('turn later');
});

it('allows an explicitly repeated task after successful submission with a fresh event identity', async () => {
  mocks.input.mockResolvedValue({ status: { state: 'idle', task_control: true, queued_tasks: [] } });
  await act(async () => root.render(<RobotCommand lang="en" source={source} target={target} current runId="run-1" revision={revision} />));
  await edit('stand');
  await click('Send');
  await edit('stand');
  await click('Send');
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
