import { useEffect, useState } from 'react';
import { StructuredValue } from '@/components/ui/StructuredValue';
import {
  getMissionMonitor,
  type MissionMonitorEvent,
  type MissionMonitorQuery,
  type MissionMonitorSnapshot,
} from '@/services/isos/mission-monitor';
import type { MissionCopy } from './mission-monitor-copy';
import { field, record, records, steps, type MemoryRecord } from './mission-monitor-values';

export function SmallId({ value }: { value: string }): React.ReactElement | null {
  return value ? (
    <code className="mission-monitor__id" data-tooltip={value}>
      {value}
    </code>
  ) : null;
}

export function useMissionDetail(
  runId: string,
  sequence?: number,
  dispatchId?: string,
  phase?: string,
) {
  const [reply, setReply] = useState<MissionMonitorSnapshot>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (sequence === undefined && !dispatchId) return;
    const controller = new AbortController();
    const query: MissionMonitorQuery = {
      run_id: runId || undefined,
      sequence,
      dispatch_id: dispatchId,
    };
    void getMissionMonitor(query, controller.signal)
      .then((next) => {
        if (controller.signal.aborted) return;
        setReply(next);
        setFailed(false);
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailed(true);
      });
    return () => controller.abort();
  }, [runId, sequence, dispatchId, phase]);
  return { reply, failed };
}

function savedStatus(copy: MissionCopy, value: unknown): string {
  const status = field(value);
  switch (status) {
    case 'not_dispatched':
      return copy.notDispatched;
    case 'running':
      return copy.running;
    case 'pending':
      return copy.pending;
    case 'completed':
      return copy.completed;
    case 'accepted':
      return copy.accepted;
    case 'finished':
      return copy.planFinished;
    case 'rejected':
      return copy.rejected;
    case 'unknown':
    case 'outcome_unknown':
      return copy.unknown;
    case 'failed':
      return copy.failed;
    default:
      return status;
  }
}

function actionKey(action: MemoryRecord): string {
  return (
    field(action.part_port) ||
    field(action.part) ||
    field(action.node) ||
    field(action.control_id) ||
    field(action.callable)
  );
}

function ActionDetails({ action, copy }: { action: MemoryRecord; copy: MissionCopy }) {
  const part = actionKey(action);
  const command = field(action.callable) || field(action.control_id);
  const id = field(action.action_id);
  const status = savedStatus(copy, action.outcome ?? action.command_outcome);
  const receipt = action.receipt;
  return (
    <details>
      <summary>
        <strong>{part || command}</strong>
        {part !== command && command && <SmallId value={command} />}
        {status && <span>{status}</span>}
        <SmallId value={id} />
      </summary>
      {action.arguments !== undefined && (
        <section>
          <h5>{copy.arguments}</h5>
          <StructuredValue value={action.arguments} />
        </section>
      )}
      {receipt !== undefined && (
        <section>
          <h5>{copy.receipt}</h5>
          <StructuredValue value={receipt} />
        </section>
      )}
      {typeof action.effect_verified === 'boolean' && (
        <section>
          <h5>{action.effect_verified ? copy.verified : copy.unverified}</h5>
          <SmallId value={field(action.snapshot_id)} />
          {action.checks !== undefined && <StructuredValue value={action.checks} />}
        </section>
      )}
      {field(action.error) && <p>{field(action.error)}</p>}
    </details>
  );
}

function attemptActions(step: MemoryRecord, attempt: MissionMonitorEvent[]): MemoryRecord[] {
  const dispatch =
    attempt.find((event) => event.kind === 'step' && event.record.status === 'prepared') ??
    attempt.find((event) => event.kind === 'step');
  const result = attempt.find((event) => event.kind === 'step_result');
  const planned = records(dispatch?.record.actions ?? step.actions);
  const outcomes = records(result?.record.actions ?? record(step.result).actions);
  const receipt = record(result?.record.receipt ?? record(step.result).receipt);
  const receipts = new Map(
    records(receipt.actions).map((item) => [
      field(item.event_id) || field(item.action_id) || field(item.command_id),
      item,
    ]),
  );
  const usedOutcomes = new Set<MemoryRecord>();
  const combined = planned.map((action, index) => {
    const outcome = action.action_id
      ? outcomes.find((value) => value.action_id === action.action_id)
      : outcomes[index];
    if (outcome) usedOutcomes.add(outcome);
    // A prepared record describes the requested action, before any receipt exists.
    const requested = { ...action };
    if (!outcome) {
      delete requested.command_outcome;
      delete requested.effect_verified;
    }
    return { ...requested, ...outcome };
  });
  return combined
    .concat(outcomes.filter((item) => !usedOutcomes.has(item)))
    .map((item) => {
      const id = field(item.action_id);
      return receipts.has(id) ? { ...item, receipt: receipts.get(id) } : item;
    })
    .sort((left, right) => actionKey(left).localeCompare(actionKey(right)));
}

function StepDetails({
  step,
  copy,
  runId,
  stopped,
}: {
  step: MemoryRecord;
  copy: MissionCopy;
  runId: string;
  stopped: boolean;
}) {
  const dispatchId = field(step.dispatch_id);
  const { reply, failed } = useMissionDetail(
    runId,
    undefined,
    dispatchId || undefined,
    `${field(step.status)}:${stopped}`,
  );
  const attempt = [...(reply?.attempt ?? [])].reverse();
  const outcome =
    attempt.find((event) => event.kind === 'step_result')?.record ?? record(step.result);
  const stepOutcome =
    outcome.status ?? (stopped && step.status === 'running' ? 'unknown' : step.status);
  const status = savedStatus(copy, stepOutcome);
  const prepared = attempt.some(
    (event) => event.kind === 'step' && event.record.status === 'prepared',
  );
  const actions = attemptActions(step, attempt).map((action) => {
    if (action.command_outcome || action.outcome) return action;
    if (stepOutcome === 'unknown' || stepOutcome === 'outcome_unknown') {
      return { ...action, outcome: 'unknown' };
    }
    return stepOutcome === 'rejected' && !prepared
      ? { ...action, outcome: 'not_dispatched' }
      : action;
  });
  return (
    <div className="mission-monitor__step">
      {status && <strong>{status}</strong>}
      {field(outcome.error) && <p>{field(outcome.error)}</p>}
      {failed && <p role="alert">{copy.loadFailed}</p>}
      {!failed && dispatchId && !reply && <p role="status">{copy.loading}</p>}
      <h4>{copy.parallel}</h4>
      {actions.length ? (
        actions.map((action, index) => (
          <ActionDetails key={field(action.action_id) || index} action={action} copy={copy} />
        ))
      ) : (
        <p>{copy.noActions}</p>
      )}
      {outcome.receipt !== undefined && (
        <details>
          <summary>{copy.receipt}</summary>
          <StructuredValue value={outcome.receipt} />
        </details>
      )}
    </div>
  );
}

function StepRow(props: Parameters<typeof StepDetails>[0] & { index: number }) {
  const [open, setOpen] = useState(false);
  const { step, copy, index, stopped } = props;
  const status = savedStatus(copy, stopped && step.status === 'running' ? 'unknown' : step.status);
  return (
    <details onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>
        <strong>
          {copy.step} {index + 1}
        </strong>
        <SmallId value={field(step.id)} />
        <span>{status}</span>
        <SmallId value={field(step.dispatch_id)} />
      </summary>
      {open && <StepDetails {...props} />}
    </details>
  );
}

export function MissionPlanCard({
  task,
  sequence,
  current,
  copy,
  runId,
  stopped,
}: {
  task: MemoryRecord;
  sequence?: number;
  current?: boolean;
  copy: MissionCopy;
  runId: string;
  stopped: boolean;
}) {
  const [open, setOpen] = useState(false);
  const { reply, failed } = useMissionDetail(runId, open ? sequence : undefined);
  const detail = reply?.detail?.record ?? task;
  const knownSteps = steps(detail.steps, detail.step_order);
  const size = typeof task.steps_count === 'number' ? task.steps_count : knownSteps.length;
  return (
    <details
      className="mission-monitor__plan"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>
        <strong>{field(task.description) || field(task.text) || copy.plans}</strong>
        <SmallId value={field(task.task_id)} />
        <SmallId value={field(task.instance_id)} />
        {current && <span>{copy.current}</span>}
        {field(task.status) && <span>{savedStatus(copy, task.status)}</span>}
        <span>
          {copy.step} · {size}
        </span>
      </summary>
      {detail.result !== undefined && (detail.result !== null || !!reply?.detail) && (
        <section>
          <h4>{copy.result}</h4>
          <StructuredValue value={detail.result} />
        </section>
      )}
      {open &&
        knownSteps.map((step, index) => (
          <StepRow
            key={field(step.dispatch_id) || field(step.id) || index}
            step={step}
            copy={copy}
            runId={runId}
            stopped={stopped}
            index={index}
          />
        ))}
      {open &&
        !knownSteps.length &&
        (failed ? (
          <p role="alert">{copy.loadFailed}</p>
        ) : (
          <p>{sequence !== undefined && !reply ? copy.loading : copy.noSteps}</p>
        ))}
    </details>
  );
}
