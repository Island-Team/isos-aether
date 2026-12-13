import { expect, it } from 'vitest';
import { logLevelColor, readableLogLine } from '@/services/isos/log-format';

it('renders the compact operational header and keeps structured details out of the message', () => {
  const line = { timestamp: '2026-11-22T07:30:00.123Z', level: 'info', source: 'isos.ui.browser@aether-v0.2.2', event_code: 'ui_connected', message: 'Workbench\nconnected', correlation_id: 'op1', fields: { count: 10 } };
  expect(readableLogLine(line)).toBe('isos.ui.browser@IsOS-aether-v0.2.2[INFO][2026-11-22T07:30:00.123Z]: Workbench\\nconnected');
  expect(line.fields).toEqual({ count: 10 });
});

it('does not turn embedded terminal control characters into colors', () => {
  expect(readableLogLine({ timestamp: 'time', level: 'error', source: 'module', message: '\u001b[31mfailed' })).toBe('module@IsOS-aether-v0.2.2[ERROR][time]: \\u001b[31mfailed');
});

it('uses the requested severity colors without changing stored text', () => {
  expect(['error', 'warn', 'info', 'debug'].map(logLevelColor)).toEqual(['red', 'yellow', 'green', 'blue']);
});

it('shows the failing package field and the server diagnostic', () => {
  const path = '/packages/island~1mujoco-sim/host/python_interpreter';
  const line = readableLogLine({
    timestamp: 'time', level: 'error', source: 'isos.runtime.isos.event@aether-v0.2.2',
    message: 'Deployment preflight failed before launch',
    fields: { diagnostic_path: path, diagnostic_message: 'The required local input is missing' },
  });
  expect(line).toContain(`${path}: The required local input is missing`);
  expect(line).toContain('isos.runtime.isos.event');
});
