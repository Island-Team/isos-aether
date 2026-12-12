import { afterEach, describe, expect, it, vi } from 'vitest';
import { browserLog, flushBrowserLogs, getBrowserLogs, subscribeBrowserLogs } from '@/services/isos/browser-logs';

vi.mock('@/services/isos/api-client', () => ({ request: vi.fn().mockResolvedValue({ accepted: 1 }) }));
import { request } from '@/services/isos/api-client';

afterEach(() => { vi.useRealTimers(); });

describe('browser log stream', () => {
  it('retains browser events for a log panel opened later and notifies live listeners', () => {
    let updates = 0;
    const unsubscribe = subscribeBrowserLogs(() => { updates += 1; });
    browserLog('warn', 'Graph nodes outside canvas');
    expect(getBrowserLogs()[getBrowserLogs().length - 1]).toMatchObject({ source: 'isos.ui.browser@aether-v0.2.2', event_code: 'ui_message', level: 'warn', message: 'Graph nodes outside canvas' });
    expect(updates).toBe(1);
    unsubscribe();
    browserLog('info', 'Graph shown');
    expect(updates).toBe(1);
  });
});

it('persists bounded sanitized records without recursive failure logging', async () => {
  vi.useFakeTimers();
  browserLog('warn', 'token=private\nNext line', 'ui_connection_failed');
  await flushBrowserLogs();
  expect(request).toHaveBeenCalledWith('/runtime/logs/browser', 'POST', expect.objectContaining({ schema_version: '0.1.0', entries: expect.arrayContaining([expect.objectContaining({ event_code: 'ui_connection_failed', message: 'token=[REDACTED]' })]) }), expect.any(AbortSignal));
  vi.mocked(request).mockRejectedValueOnce(new Error('offline'));
  browserLog('error', 'Connection unavailable');
  const before = getBrowserLogs().length;
  await flushBrowserLogs();
  expect(getBrowserLogs()).toHaveLength(before);
});

it('removes complete authorization values and truncates Unicode without broken surrogates', () => {
  browserLog('warn', 'Authorization: Bearer private-credential');
  expect(getBrowserLogs()[getBrowserLogs().length - 1]?.message).toBe('Authorization: [REDACTED]');
  browserLog('info', 'a'.repeat(499) + '😀');
  expect(getBrowserLogs()[getBrowserLogs().length - 1]?.message.endsWith('😀')).toBe(true);
});

it('sends full Unicode messages in batches that fit the server body limit', async () => {
  vi.useFakeTimers();
  vi.mocked(request).mockClear();
  for (let index = 0; index < 16; index += 1) {
    browserLog('info', '\u0085' + '😀'.repeat(499), 'large_unicode_log');
  }
  await flushBrowserLogs();
  await flushBrowserLogs();
  const bodies = vi.mocked(request).mock.calls.map(([, , body]) => body as { entries: { event_code: string; message: string }[] });
  expect(bodies).toHaveLength(2);
  for (const body of bodies) {
    expect(new TextEncoder().encode(JSON.stringify(body)).length).toBeLessThanOrEqual(32768);
  }
  const messages = bodies.flatMap(({ entries }) => entries).filter(({ event_code }) => event_code === 'large_unicode_log');
  expect(messages).toHaveLength(16);
  expect(messages.every(({ message }) => message === ' ' + '😀'.repeat(499))).toBe(true);
});
