import type { LogLine } from './node-graph';
import { request } from './api-client';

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
    entries: pending.slice(0, 16).map(({ timestamp, level, event_code, message }) => ({ timestamp, level, event_code, message })),
  };
  const encoder = new TextEncoder();
  while (encoder.encode(JSON.stringify(body)).length > 32_768) body.entries.pop();
  pending.splice(0, body.entries.length);
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 4000);
  try { await request('/runtime/logs/browser', 'POST', body, controller.signal); }
  catch { /* Keep the local ring available when the server is offline. */ }
  finally {
    clearTimeout(timeout);
    sending = false;
    if (pending.length) scheduleFlush();
  }
}

function scheduleFlush(): void {
  if (timer !== undefined) return;
  timer = setTimeout(() => { timer = undefined; void flushBrowserLogs(); }, 1000);
}

export function browserLog(level: LogLine['level'], message: string, eventCode = 'ui_message'): void {
  const normalized = level === 'warning' ? 'warn' : level;
  const safeLevel = ['trace', 'debug', 'info', 'warn', 'error'].includes(normalized) ? normalized : 'info';
  const sanitized = message.replace(/[\u0000-\u001f\u007f-\u009f]/g, ' ').replace(/((?:password|token|secret|api_key|authorization)["']?)(\s*[:=]\s*)[\s\S]*/gi, '$1$2[REDACTED]');
  const safeMessage = Array.from(sanitized).slice(0, 500).map((char) => char.length === 1 && /[\ud800-\udfff]/.test(char) ? '\ufffd' : char).join('');
  if (!safeMessage) return;
  const entry: LogLine = { timestamp: new Date().toISOString(), level: safeLevel, source: 'isos.ui.browser@aether-v0.2.2', event_code: /^[a-z0-9_]{1,64}$/.test(eventCode) ? eventCode : 'ui_message', message: safeMessage };
  lines.push(entry);
  pending.push(entry);
  if (pending.length > 200) pending.splice(0, pending.length - 200);
  scheduleFlush();
  if (lines.length > LIMIT) lines.splice(0, lines.length - LIMIT);
  listeners.forEach((listener) => listener());
}

export function getBrowserLogs(): LogLine[] { return [...lines]; }
export function subscribeBrowserLogs(listener: () => void): () => void {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

function printable(value: unknown): string {
  try {
    if (value instanceof Error) return value.stack || value.message;
    if (typeof value === 'string') return value;
    if (value && typeof value === 'object') return `[object diagnostic; keys=${Object.keys(value).slice(0, 12).join(',')}]`;
    return String(value);
  } catch { return '[unprintable diagnostic]'; }
}

let installed = false;
export function installBrowserErrorLogging(): void {
  if (installed) return;
  installed = true;
  for (const level of ['log', 'info', 'debug', 'warn', 'error'] as const) {
    const original = console[level].bind(console);
    console[level] = (...args: unknown[]): void => {
      browserLog(level === 'log' ? 'info' : level, args.map(printable).join(' ').slice(0, 2000), 'ui_console');
      original(...args);
    };
  }
  window.addEventListener('error', (event) => browserLog('error', `${event.message} (${event.filename}:${event.lineno}:${event.colno})`));
  window.addEventListener('unhandledrejection', (event) => browserLog('error', `Unhandled promise rejection: ${String(event.reason)}`));
}
