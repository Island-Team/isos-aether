// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { MissionMarkdown } from '@/components/isos/monitor/MissionMarkdown';
import { MissionMonitor } from '@/components/isos/monitor/MissionMonitor';
import type { MissionMonitorEvent, MissionMonitorSnapshot } from '@/services/isos/mission-monitor';

const api = vi.hoisted(() => ({ getMissionMonitor: vi.fn() }));
vi.mock('@/services/isos/mission-monitor', () => api);

function event(
  sequence: number,
  kind: string,
  record: Record<string, unknown>,
): MissionMonitorEvent {
  return {
    sequence,
    kind,
    record,
    run_id: 'run-1',
    epoch: 1,
    revision: 'rev-1',
    recorded_at: null,
  };
}

const saved = {
  schema_version: '0.1.0',
  deployment: 'local',
  mission: {
    text: '# Move the arm\n\n<img src="https://example.com/check" />',
    digest: 'digest',
  },
  runs: [
    {
      id: 'run-1',
      epoch: 1,
      revision: 'rev-1',
      started_at: null,
      stopped_at: null,
    },
  ],
  runs_before: null,
  run_id: 'run-1',
  plan: event(10, 'plan', {
    plan: {
      current_task: 'task-id',
      task_order: ['task-id'],
      tasks: {
        'task-id': {
          text: 'Position the arm',
          instance_id: 'task-instance-id',
          step_order: ['move', 'check'],
          steps: {
            check: { status: 'pending', actions: [] },
            move: { status: 'completed', dispatch_id: 'dispatch-id' },
          },
        },
      },
    },
  }),
  tasks: [
    event(11, 'task_finished', {
      task_id: 'prior',
      description: 'Earlier plan',
      steps_count: 1,
    }),
  ],
  tasks_before: null,
  history: [event(12, 'cell', { status: 'completed', request_id: 'request-id' })],
  history_before: null,
  detail: null,
  attempt: [],
} satisfies MissionMonitorSnapshot;

async function click(button: HTMLElement | undefined) {
  expect(button).toBeDefined();
  await act(async () => button!.click());
}

async function open(details: HTMLDetailsElement | null | undefined) {
  expect(details).toBeDefined();
  await act(async () => {
    details!.open = true;
    details!.dispatchEvent(new Event('toggle'));
  });
}

afterEach(() => vi.unstubAllGlobals());

it('renders JSON mission text and fenced payloads as labeled fields', () => {
  const mission = '{"task":"inspect"}';
  for (const text of [mission, 'Inspect this task.\n\n```json\n' + mission + '\n```']) {
    const container = document.createElement('div');
    container.innerHTML = renderToStaticMarkup(<MissionMarkdown text={text} />);
    expect(container.querySelector('dt')?.textContent).toBe('task');
    expect(container.querySelector('dd')?.textContent).toBe('inspect');
    expect(container.querySelector('pre')).toBeNull();
  }
});

it('renders saved Markdown safely and loads a finished plan and exact parallel attempt after Stop', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  const root = createRoot(container);
  api.getMissionMonitor.mockImplementation(async (query) => {
    if (query.sequence === 11) {
      return {
        ...saved,
        detail: event(11, 'task_finished', {
          description: 'Earlier plan',
          result: 'saved outcome',
          steps: [{ id: 'prior-step', status: 'completed' }],
        }),
      };
    }
    if (query.dispatch_id === 'dispatch-id') {
      return {
        ...saved,
        attempt: [
          event(8, 'step', {
            status: 'prepared',
            actions: [
              {
                action_id: 'arm-cmd',
                part_port: 'arm',
                callable: 'move_arm',
                arguments: { position: 1 },
              },
              {
                action_id: 'base-cmd',
                part_port: 'base',
                callable: 'move_base',
                arguments: { position: 2 },
              },
            ],
          }),
          event(9, 'step_result', {
            status: 'completed',
            actions: [
              {
                action_id: 'base-cmd',
                outcome: 'accepted',
                effect_verified: false,
              },
              {
                action_id: 'arm-cmd',
                outcome: 'completed',
                effect_verified: true,
              },
            ],
          }),
        ],
      };
    }
    return saved;
  });
  try {
    await act(async () => root.render(<MissionMonitor lang="en" visible activeRunId={null} />));
    expect(container.querySelector('h1')?.textContent).toBe('Move the arm');
    expect(container.querySelector('img')).toBeNull();
    const button = (label: string) =>
      Array.from(container.querySelectorAll('button')).find((item) => item.textContent === label);
    await click(button('Source'));
    expect(container.querySelector('.mission-monitor__source')?.textContent).toBe(
      saved.mission.text,
    );
    await click(button('Plans'));
    const [current, finished] =
      container.querySelectorAll<HTMLDetailsElement>('.mission-monitor__plan');
    expect(current.textContent).toContain('Position the arm');
    expect(finished.textContent).toContain('Earlier plan');
    expect(api.getMissionMonitor.mock.calls.every(([query]) => !query.sequence)).toBe(true);
    await open(finished);
    expect(api.getMissionMonitor).toHaveBeenCalledWith(
      { run_id: 'run-1', sequence: 11, dispatch_id: undefined },
      expect.any(AbortSignal),
    );
    expect(finished.textContent).toContain('saved outcome');
    await open(current);
    const stepRows = current.querySelectorAll<HTMLDetailsElement>(':scope > details');
    expect(stepRows[0].textContent).toContain('move');
    expect(stepRows[1].textContent).toContain('check');
    await open(stepRows[0]);
    const actions = stepRows[0].querySelectorAll<HTMLDetailsElement>(
      '.mission-monitor__step > details',
    );
    expect(api.getMissionMonitor).toHaveBeenCalledWith(
      { run_id: 'run-1', sequence: undefined, dispatch_id: 'dispatch-id' },
      expect.any(AbortSignal),
    );
    expect(actions[0].querySelector('strong')?.textContent).toBe('arm');
    expect(actions[0].textContent).toContain('Effect verified');
    expect(actions[1].querySelector('strong')?.textContent).toBe('base');
    expect(actions[1].textContent).toContain('Effect unverified');
    expect(actions[1].querySelector('[data-tooltip="base-cmd"]')).toBeTruthy();
  } finally {
    await act(async () => root.unmount());
  }
});

it('marks an unresolved prepared step and its actions unknown after Stop', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  const root = createRoot(container);
  api.getMissionMonitor.mockImplementation(async (query) => ({
    ...saved,
    plan: event(10, 'plan', {
      plan: {
        tasks: {
          'task-id': {
            text: 'Saved plan',
            steps: {
              move: { status: 'running', dispatch_id: 'unfinished' },
            },
          },
        },
      },
    }),
    attempt:
      query.dispatch_id === 'unfinished'
        ? [
            event(9, 'step', {
              status: 'prepared',
              actions: [
                {
                  part_port: 'arm',
                  callable: 'move_arm',
                  command_outcome: 'not_dispatched',
                },
              ],
            }),
          ]
        : [],
  }));
  try {
    await act(async () => root.render(<MissionMonitor lang="en" visible activeRunId={null} />));
    await click(
      Array.from(container.querySelectorAll('button')).find((item) => item.textContent === 'Plans'),
    );
    const plan = container.querySelector<HTMLDetailsElement>('.mission-monitor__plan');
    await open(plan);
    await open(plan?.querySelector('details'));
    const action = plan?.querySelector('.mission-monitor__step details > summary');
    expect(action?.textContent).toContain('Outcome unknown');
    expect(action?.textContent).not.toContain('Not dispatched');
  } finally {
    await act(async () => root.unmount());
  }
});
