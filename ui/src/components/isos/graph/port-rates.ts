import { useEffect, useState } from 'react';
import type { GraphRunIdentity } from '@/services/isos/deployment';
import { getPortRatePage, type LogLine } from '@/services/isos/logs';

const POLL_INTERVAL_MS = 3000;
const PAGE_LIMIT = 40;
const BACKLOG_INTERVAL_MS = 100;
const MAX_PORTS = 4096;

export function portRateKey(path: string, direction: 'input' | 'output', port: string): string {
  return `${path}\0${direction}\0${port}`;
}

export function observedPort(line: LogLine, runId: string): [string, number] | null {
  const { fields, node_path: path } = line;
  const direction =
    fields?.direction === 'out'
      ? 'output'
      : fields?.direction === 'in'
        ? 'input'
        : fields?.direction;
  if (
    line.run_id !== runId ||
    line.event_code !== 'port_rate_sample' ||
    (direction !== 'input' && direction !== 'output') ||
    typeof fields?.port !== 'string' ||
    typeof fields.rate_hz !== 'number' ||
    !Number.isFinite(fields.rate_hz) ||
    fields.rate_hz < 0 ||
    !path
  )
    return null;
  const instance = line.core?.startsWith('eos-') ? line.core.slice(4) : fields.eos_instance;
  const pointer =
    /^\/cores\/([^/]+)(?:\/([^/]+))?\/layers\/([^/]+)\/groups\/([^/]+)\/nodes\/([^/]+)$/.exec(path);
  const ownerPath = pointer
    ? [pointer[1], pointer[2], ...pointer.slice(3)].filter(Boolean).join('/')
    : path;
  const canonical =
    typeof instance === 'string' &&
    instance !== 'eos' &&
    ownerPath.startsWith('eos/') &&
    ownerPath.split('/').length === 4
      ? `eos/${instance}/${ownerPath.slice(4)}`
      : ownerPath;
  return [portRateKey(canonical, direction, fields.port), fields.rate_hz];
}

/** Read a bounded page of actual port rates while the current graph is visible and running. */
export function usePortRates(
  run: GraphRunIdentity | null,
  visible: boolean,
): ReadonlyMap<string, number> {
  const runId = run?.runId;
  const revision = run?.revision;
  const [snapshot, setSnapshot] = useState<{
    runId: string;
    revision: string;
    rates: Map<string, number>;
  }>();
  useEffect(() => {
    if (!runId || !revision || !visible) return;
    const identity = { runId, revision };
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    let cursor: string | undefined;
    let rates = new Map<string, number>();

    async function refresh() {
      let delay = POLL_INTERVAL_MS;
      try {
        const page = await getPortRatePage(PAGE_LIMIT, cursor, controller.signal);
        if (controller.signal.aborted) return;
        if (page === null) {
          cursor = undefined;
          rates = new Map();
          setSnapshot({ ...identity, rates });
          return;
        }
        if (
          !controller.signal.aborted &&
          page.scope.kind === 'deployment_run' &&
          page.scope.run_id === runId &&
          page.scope.active_revision === revision
        ) {
          if (page.lines.length === PAGE_LIMIT && cursor !== page.next_cursor) {
            delay = BACKLOG_INTERVAL_MS;
          }
          cursor = page.next_cursor;
          let next = page.rotated ? new Map<string, number>() : undefined;
          for (const line of page.lines) {
            const sample = observedPort(line, runId);
            if (!sample) continue;
            const [key, rate] = sample;
            next ??= new Map(rates);
            next.delete(key);
            next.set(key, rate);
            if (next.size > MAX_PORTS) {
              const oldest = next.keys().next().value;
              if (oldest !== undefined) next.delete(oldest);
            }
          }
          if (next) {
            rates = next;
            setSnapshot({ ...identity, rates });
          }
        }
      } catch {
        // Keep measurements received for this run while logs are temporarily unavailable.
      } finally {
        if (!controller.signal.aborted) timer = setTimeout(() => void refresh(), delay);
      }
    }
    void refresh();
    return () => {
      controller.abort();
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [runId, revision, visible]);

  return visible && snapshot && snapshot.runId === runId && snapshot.revision === revision
    ? snapshot.rates
    : EMPTY;
}

const EMPTY = new Map<string, number>();
