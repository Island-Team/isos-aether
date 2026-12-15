import { isRecord } from './transport';
import { request } from './api-client';
import type {
  CurrentLogQuery,
  CurrentLogPage,
  LogLine,
} from '../../../../contract/isos/client/isos.v0.1.10';
export type {
  CurrentLogQuery,
  CurrentLogPage,
  LogLine,
  LogPage,
  LogLevel,
  LogScope,
  LogAnchor,
  LogDiagnosticCode,
  LogDiagnostic,
} from '../../../../contract/isos/client/isos.v0.1.10';

export async function getCurrentLogPage(
  query: CurrentLogQuery,
  signal?: AbortSignal,
): Promise<CurrentLogPage> {
  const { source, level, node_path, correlation_id, cursor, limit = 100 } = query;
  const params = new URLSearchParams({
    view: 'current',
    source,
    level,
    limit: String(Math.max(1, Math.min(200, Math.floor(limit)))),
  });
  if (node_path) params.set('node_path', node_path);
  if (correlation_id) params.set('correlation_id', correlation_id);
  if (cursor) params.set('cursor', cursor);
  const page = await request<unknown>(
    `/runtime/logs?${params.toString()}`,
    'GET',
    undefined,
    signal,
  );
  if (isCurrentLogPage(page)) return page;
  throw new Error('IsOS returned an invalid current log page.');
}
function isLogLine(value: unknown): value is LogLine {
  return (
    isRecord(value) &&
    typeof value.timestamp === 'string' &&
    typeof value.level === 'string' &&
    typeof value.source === 'string' &&
    typeof value.message === 'string'
  );
}
export function isCurrentLogPage(page: unknown): page is CurrentLogPage {
  if (
    !isRecord(page) ||
    !isRecord(page.scope) ||
    !isRecord(page.anchor) ||
    !Array.isArray(page.lines) ||
    !Array.isArray(page.diagnostics)
  )
    return false;
  const scope = page.scope;
  const anchor = page.anchor;
  if (
    !['manager_session', 'deployment_run'].includes(String(scope.kind)) ||
    typeof scope.run_id !== 'string' ||
    !/^[A-Za-z0-9_-]{1,64}$/.test(scope.run_id) ||
    (scope.active_revision !== null && typeof scope.active_revision !== 'string')
  )
    return false;
  if (
    !['first_prelaunch_failure', 'first_ready_or_failure'].includes(String(anchor.kind)) ||
    !['pending', 'found', 'unavailable'].includes(String(anchor.state))
  )
    return false;
  if (
    (anchor.state === 'found') !==
    (isLogLine(anchor.event) && anchor.event.run_id === scope.run_id)
  )
    return false;
  if (anchor.state !== 'found' && anchor.event !== null) return false;
  if (
    !page.lines.every(
      (line: unknown) =>
        isLogLine(line) &&
        (line.run_id === scope.run_id ||
          (line.fields?.log_scope === 'manager_initialization' &&
            (line.run_id == null || /^m[A-Za-z0-9_-]{1,63}$/.test(line.run_id)) &&
            (line.core === 'isos' || line.core === 'ei' || line.core === 'eos') &&
            line.source.startsWith(`${line.core}.`)) ||
          (scope.kind === 'manager_session' &&
            (line.core === 'eos' || line.core === 'ei') &&
            line.source.startsWith(`${line.core}.`))),
    )
  )
    return false;
  if (
    typeof page.next_cursor !== 'string' ||
    page.next_cursor.length > 4096 ||
    !/^[\x21-\x7E]*$/.test(page.next_cursor) ||
    typeof page.rotated !== 'boolean'
  )
    return false;
  const codes = [
    'log_run_changed',
    'log_cursor_expired',
    'log_collector_gap',
    'log_anchor_unavailable',
  ];
  return page.diagnostics.every(
    (item: unknown) =>
      isRecord(item) &&
      codes.includes(String(item.code)) &&
      (item.count === null || (Number.isSafeInteger(item.count) && Number(item.count) >= 0)),
  );
}

const LIMIT = 1000;
const lines: LogLine[] = [];
const listeners = new Set<() => void>();
const pending: LogLine[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;
let sending = false;

/** Best-effort bounded persistence; failures must never create recursive logs. */
export async function flushBrowserLogs(): Promise<void> {
  if (sending || !pending.length) return;
  sending = true;
  const body = {
    schema_version: '0.1.0',
    entries: pending.slice(0, 16).map(({ timestamp, level, event_code, message }) => ({
      timestamp,
      level,
      event_code,
      message,
    })),
  };
  const encoder = new TextEncoder();
  while (encoder.encode(JSON.stringify(body)).length > 32_768) body.entries.pop();
  pending.splice(0, body.entries.length);
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 4000);
  try {
    await request('/runtime/logs/browser', 'POST', body, controller.signal);
  } catch {
    /* Keep the local ring available when the server is offline. */
  } finally {
    clearTimeout(timeout);
    sending = false;
    if (pending.length) scheduleFlush();
  }
}

function scheduleFlush(): void {
  if (timer !== undefined) return;
  timer = setTimeout(() => {
    timer = undefined;
    void flushBrowserLogs();
  }, 1000);
}

export function browserLog(
  level: LogLine['level'],
  message: string,
  eventCode = 'ui_message',
): void {
  const normalized = level === 'warning' ? 'warn' : level;
  const safeLevel = ['trace', 'debug', 'info', 'warn', 'error'].includes(normalized)
    ? normalized
    : 'info';
  const sanitized = message
    .replace(/[\u0000-\u001f\u007f-\u009f]/g, ' ')
    .replace(
      /((?:password|token|secret|api_key|authorization)["']?)(\s*[:=]\s*)[\s\S]*/gi,
      '$1$2[REDACTED]',
    );
  const safeMessage = Array.from(sanitized)
    .slice(0, 500)
    .map((char) => (char.length === 1 && /[\ud800-\udfff]/.test(char) ? '\ufffd' : char))
    .join('');
  if (!safeMessage) return;
  const entry: LogLine = {
    timestamp: new Date().toISOString(),
    level: safeLevel,
    source: 'isos.ui.browser@aether-v0.2.2',
    event_code: /^[a-z0-9_]{1,64}$/.test(eventCode) ? eventCode : 'ui_message',
    message: safeMessage,
  };
  lines.push(entry);
  pending.push(entry);
  if (pending.length > 200) pending.splice(0, pending.length - 200);
  scheduleFlush();
  if (lines.length > LIMIT) lines.splice(0, lines.length - LIMIT);
  listeners.forEach((listener) => listener());
}

export function getBrowserLogs(): LogLine[] {
  return [...lines];
}
export function subscribeBrowserLogs(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function printable(value: unknown): string {
  try {
    if (value instanceof Error) return value.stack || value.message;
    if (typeof value === 'string') return value;
    if (value && typeof value === 'object')
      return `[object diagnostic; keys=${Object.keys(value).slice(0, 12).join(',')}]`;
    return String(value);
  } catch {
    return '[unprintable diagnostic]';
  }
}

let installed = false;
export function installBrowserErrorLogging(): void {
  if (installed) return;
  installed = true;
  for (const level of ['log', 'info', 'debug', 'warn', 'error'] as const) {
    const original = console[level].bind(console);
    console[level] = (...args: unknown[]): void => {
      browserLog(
        level === 'log' ? 'info' : level,
        args.map(printable).join(' ').slice(0, 2000),
        'ui_console',
      );
      original(...args);
    };
  }
  window.addEventListener('error', (event) =>
    browserLog('error', `${event.message} (${event.filename}:${event.lineno}:${event.colno})`),
  );
  window.addEventListener('unhandledrejection', (event) =>
    browserLog('error', `Unhandled promise rejection: ${String(event.reason)}`),
  );
}

export function visible(value: string): string {
  return value
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .replace(/[\u0000-\u001f\u007f-\u009f]/g, (character) =>
      character === '\n'
        ? '\\n'
        : character === '\t'
          ? '\\t'
          : `\\u${character.charCodeAt(0).toString(16).padStart(4, '0')}`,
    );
}

/** Presentation changes neither the canonical source nor the structured record. */
export function readableLogParts(line: LogLine): {
  source: string;
  level: string;
  prefix: string;
  message: string;
  tail: string;
} {
  const diagnostic = line.fields?.diagnostic_message;
  const path = line.fields?.diagnostic_path || line.node_path;
  const stage = line.fields?.diagnostic_stage;
  const context = typeof path === 'string' ? path : typeof stage === 'string' ? stage : '';
  const message = typeof diagnostic === 'string' ? diagnostic : line.message;
  const prefix = `[${visible(line.timestamp)}]: ${context ? `${visible(context)}: ` : ''}`;
  return {
    source: `${visible(line.source.split('@')[0])}@IsOS-aether-v0.2.2`,
    level: `[${visible(line.level.toUpperCase())}]`,
    prefix,
    message,
    tail: prefix + visible(message),
  };
}

/** Shared compact presentation; details remain in the JSONL record. */
export function readableLogLine(line: LogLine): string {
  const { source, level, tail } = readableLogParts(line);
  return `${source}${level}${tail}`;
}

export function logLevelColor(
  level: string,
): 'red' | 'yellow' | 'green' | 'blue' | 'gray' | undefined {
  switch (level.toLowerCase()) {
    case 'error':
      return 'red';
    case 'warn':
    case 'warning':
      return 'yellow';
    case 'info':
      return 'green';
    case 'debug':
      return 'blue';
    case 'trace':
      return 'gray';
    default:
      return undefined;
  }
}

export async function getPortRatePage(
  limit: number,
  cursor: string | undefined,
  signal?: AbortSignal,
): Promise<CurrentLogPage | null> {
  const params = new URLSearchParams({ limit: String(limit) });
  if (cursor) params.set('cursor', cursor);
  const page = await request<unknown>(
    `/runtime/port-rates?${params.toString()}`,
    'GET',
    undefined,
    signal,
  );
  if (isRecord(page) && page.lines === null) return null;
  if (isCurrentLogPage(page)) return page;
  throw new Error('IsOS returned an invalid port-rate page.');
}
