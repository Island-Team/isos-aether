import { useEffect, useState } from 'react';
import { StructuredText, StructuredValue } from '@/components/ui/StructuredValue';
import {
  getMissionMonitor,
  type MissionMonitorEvent,
  type MissionMonitorRun,
  type MissionMonitorSnapshot,
} from '@/services/isos/mission-monitor';
import type { Language } from '@/types';
import { MissionMarkdown } from './MissionMarkdown';
import { MissionPlanCard, SmallId, useMissionDetail } from './MissionPlanCards';
import { missionCopy, type MissionCopy } from './mission-monitor-copy';
import { field, orderedEntries, record } from './mission-monitor-values';
import './mission-monitor.scss';

const pollMs = 3000;

function prependNew<T>(recent: T[], earlier: T[], id: (row: T) => string | number): T[] {
  const seen = new Set(recent.map(id));
  return recent.concat(earlier.filter((row) => !seen.has(id(row))));
}

const eventId = (row: MissionMonitorEvent) => row.sequence;
const runKey = (row: MissionMonitorRun) => row.id;

function eventName(event: MissionMonitorEvent, copy: MissionCopy): string {
  switch (event.kind) {
    case 'mission':
      return copy.revision;
    case 'plan':
      return copy.planEdit;
    case 'step':
      return copy.stepAttempt;
    case 'step_result':
      return copy.stepResult;
    case 'task_finished':
      return copy.taskFinished;
    case 'cell':
      return copy.pythonResult;
    case 'error':
      return copy.memoryError;
    case 'run_started':
      return copy.runStarted;
    case 'run_stopped':
      return copy.runStopped;
    default:
      return event.kind;
  }
}

function EventDetail({
  event,
  runId,
  copy,
}: {
  event: MissionMonitorEvent;
  runId: string;
  copy: MissionCopy;
}) {
  const { reply, failed } = useMissionDetail(runId, event.sequence);
  const detail = reply?.detail;
  if (failed) return <p role="alert">{copy.loadFailed}</p>;
  if (!reply) return <p role="status">{copy.loading}</p>;
  if (!detail) return <p>{copy.noDetails}</p>;
  if (detail.kind === 'mission') {
    const text = field(detail.record.text);
    return text ? <MissionMarkdown text={text} /> : <p>{copy.emptyMission}</p>;
  }
  return <StructuredValue value={detail.record} />;
}

function HistoryRow(props: Parameters<typeof EventDetail>[0]): React.ReactElement {
  const [open, setOpen] = useState(false);
  const { event, copy } = props;
  const detail = event.record;
  return (
    <details onToggle={(change) => setOpen(change.currentTarget.open)}>
      <summary>
        <strong>{eventName(event, copy)}</strong>
        {['task_id', 'step_id', 'dispatch_id', 'request_id', 'digest'].map((key) => (
          <SmallId key={key} value={field(detail[key])} />
        ))}
        <SmallId value={`#${event.sequence}`} />
        {event.recorded_at && <time dateTime={event.recorded_at}>{event.recorded_at}</time>}
      </summary>
      {open && <EventDetail {...props} />}
    </details>
  );
}

type View = 'mission' | 'plans' | 'history';
type Page = 'tasks' | 'history';

function RunContents({
  snapshot,
  view,
  copy,
  activeRunId,
}: {
  snapshot: MissionMonitorSnapshot;
  view: View;
  copy: MissionCopy;
  activeRunId?: string | null;
}) {
  const [source, setSource] = useState(false);
  const [pages, setPages] = useState<
    Partial<Record<Page, { rows: MissionMonitorEvent[]; before: number | null }>>
  >({});
  const [loading, setLoading] = useState<Page>();
  const [failed, setFailed] = useState(false);
  const runId = snapshot.run_id;
  const stopped = !snapshot.run_id || snapshot.run_id !== activeRunId;
  const plan = record(snapshot.plan?.record.plan);
  const tasks = orderedEntries(plan.tasks, plan.task_order);
  const more = (name: Page) => (pages[name] ? pages[name].before : snapshot[`${name}_before`]);

  const loadPage = async (name: Page) => {
    const before = more(name);
    if (runId == null || before == null || loading) return;
    setLoading(name);
    setFailed(false);
    try {
      const next = await getMissionMonitor(
        { run_id: runId, [`${name}_before`]: before },
        new AbortController().signal,
      );
      setPages((previous) => ({
        ...previous,
        [name]: {
          rows: prependNew(previous[name]?.rows ?? [], next[name], eventId),
          before: next[`${name}_before`],
        },
      }));
    } catch {
      setFailed(true);
    } finally {
      setLoading(undefined);
    }
  };

  if (view === 'mission')
    return (
      <section>
        {snapshot.mission.text ? (
          <>
            <div className="mission-monitor__tools">
              <button type="button" aria-pressed={source} onClick={() => setSource(!source)}>
                {source ? copy.rendered : copy.source}
              </button>
              <SmallId value={snapshot.mission.digest} />
            </div>
            {source ? (
              <div className="mission-monitor__source">
                <StructuredText text={snapshot.mission.text} />
              </div>
            ) : (
              <MissionMarkdown text={snapshot.mission.text} />
            )}
          </>
        ) : (
          <p>{copy.emptyMission}</p>
        )}
      </section>
    );
  if (runId == null) return <p>{view === 'history' ? copy.noHistory : copy.noTasks}</p>;
  if (view === 'history') {
    const history = prependNew(snapshot.history, pages.history?.rows ?? [], eventId);
    return (
      <section>
        {history.length ? (
          history.map((event) => (
            <HistoryRow key={event.sequence} event={event} copy={copy} runId={runId} />
          ))
        ) : (
          <p>{copy.noHistory}</p>
        )}
        {failed && <p role="alert">{copy.loadFailed}</p>}
        {more('history') != null && (
          <button type="button" disabled={!!loading} onClick={() => void loadPage('history')}>
            {copy.loadHistory}
          </button>
        )}
      </section>
    );
  }
  const finished = prependNew(snapshot.tasks, pages.tasks?.rows ?? [], eventId);
  return (
    <section>
      {!tasks.length && !finished.length && <p>{copy.noTasks}</p>}
      {!!tasks.length && <h3>{stopped ? copy.savedPlan : copy.currentPlan}</h3>}
      {tasks.map(([id, task]) => (
        <MissionPlanCard
          key={field(record(task).instance_id) || id}
          task={{ ...record(task), task_id: id }}
          current={!stopped && id === plan.current_task}
          copy={copy}
          runId={runId}
          stopped={stopped}
        />
      ))}
      {!!finished.length && <h3>{copy.finished}</h3>}
      {finished.map((event) => (
        <MissionPlanCard
          key={event.sequence}
          task={event.record}
          sequence={event.sequence}
          copy={copy}
          runId={runId}
          stopped={stopped}
        />
      ))}
      {failed && <p role="alert">{copy.loadFailed}</p>}
      {more('tasks') != null && (
        <button type="button" disabled={!!loading} onClick={() => void loadPage('tasks')}>
          {copy.loadTasks}
        </button>
      )}
    </section>
  );
}

export function MissionMonitor({
  lang,
  visible,
  activeRunId,
}: {
  lang: Language;
  visible: boolean;
  activeRunId?: string | null;
}): React.ReactElement {
  const copy = missionCopy(lang);
  const [view, setView] = useState<View>('mission');
  const [runId, setRunId] = useState('');
  const [reading, setReading] = useState<{ selection: string; snapshot: MissionMonitorSnapshot }>();
  const [error, setError] = useState(false);
  const [refresh, setRefresh] = useState(0);
  const [earlierRuns, setEarlierRuns] = useState<MissionMonitorRun[]>([]);
  const [runsBefore, setRunsBefore] = useState<number | null>();
  const [loadingRuns, setLoadingRuns] = useState(false);
  const snapshot = reading?.selection === runId ? reading.snapshot : undefined;

  useEffect(() => {
    if (!visible) return;
    const controller = new AbortController();
    let timer: number | undefined;
    const read = async () => {
      try {
        const reply = await getMissionMonitor({ run_id: runId || undefined }, controller.signal);
        if (controller.signal.aborted) return;
        setReading({ selection: runId, snapshot: reply });
        setError(false);
      } catch {
        if (!controller.signal.aborted) setError(true);
      } finally {
        if (!controller.signal.aborted && activeRunId && (!runId || runId === activeRunId)) {
          timer = window.setTimeout(() => void read(), pollMs);
        }
      }
    };
    void read();
    return () => {
      controller.abort();
      window.clearTimeout(timer);
    };
  }, [visible, activeRunId, runId, refresh]);

  const runs = prependNew(reading?.snapshot.runs ?? [], earlierRuns, runKey);
  const cursor = runsBefore === undefined ? reading?.snapshot.runs_before : runsBefore;
  const loadRuns = async () => {
    if (cursor == null || loadingRuns) return;
    setLoadingRuns(true);
    try {
      const next = await getMissionMonitor({ runs_before: cursor }, new AbortController().signal);
      setEarlierRuns((previous) => prependNew(previous, next.runs, runKey));
      setRunsBefore(next.runs_before);
      setError(false);
    } catch {
      setError(true);
    } finally {
      setLoadingRuns(false);
    }
  };
  return (
    <div className="mission-monitor">
      <div className="mission-monitor__tools">
        {(['mission', 'plans', 'history'] as const).map((tab) => (
          <button key={tab} type="button" aria-pressed={view === tab} onClick={() => setView(tab)}>
            {copy[tab]}
          </button>
        ))}
        <button type="button" onClick={() => setRefresh((value) => value + 1)}>
          {copy.refresh}
        </button>
      </div>
      {reading && (
        <div className="mission-monitor__tools">
          <label>
            {copy.run}{' '}
            <select
              aria-label={copy.run}
              value={runId}
              onChange={(event) => {
                setRunId(event.target.value);
                setError(false);
              }}
            >
              <option value="">{copy.latestRun}</option>
              {runs.map((run) => (
                <option key={run.id} value={run.id}>
                  {run.started_at ? `${run.started_at} · ${run.id.slice(0, 10)}` : run.id}
                </option>
              ))}
            </select>
          </label>
          {cursor != null && (
            <button type="button" disabled={loadingRuns} onClick={() => void loadRuns()}>
              {copy.loadRuns}
            </button>
          )}
          <span>
            {copy.deployment} <SmallId value={reading.snapshot.deployment} />
          </span>
          <SmallId value={snapshot?.run_id ?? ''} />
        </div>
      )}
      {error && <p role="alert">{copy.loadFailed}</p>}
      {!error && !snapshot && <p role="status">{copy.loading}</p>}
      {snapshot && (
        <RunContents
          key={snapshot.run_id ?? ''}
          snapshot={snapshot}
          view={view}
          copy={copy}
          activeRunId={activeRunId}
        />
      )}
    </div>
  );
}
