// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { ModelMonitor } from '@/components/isos/monitor/ModelMonitor';
const api = vi.hoisted(() => ({ getModelMonitorSnapshot: vi.fn() }));
vi.mock('@/services/isos/monitor', () => api);
it('renders matching request text and metrics and clears data on a stale revision', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  api.getModelMonitorSnapshot.mockResolvedValue({ run_id: 'run', revision: 'rev', monitors: [{ monitor_path: 'model', label: 'Llama', source_path: 'infer', result: { request_id: 'request-1', text: 'The model result' }, info: { request_id: 'request-1', status: 'completed', elapsed_ms: 50, usage: { prompt_tokens: 10, completion_tokens: 20, total_tokens: 30 } } }] });
  const container = document.createElement('div'); const root = createRoot(container);
  await act(async () => root.render(<ModelMonitor lang="en" runId="run" revision="rev" visible />));
  expect(container.textContent).toContain('The model result'); expect(container.textContent).toContain('10 / 20 / 30'); expect(container.textContent).toContain('50.0 ms');
  await act(async () => root.render(<ModelMonitor lang="en" runId="run" revision="new" visible />));
  expect(container.textContent).not.toContain('The model result'); expect(container.textContent).toContain('model_monitor_identity_mismatch');
  await act(async () => root.unmount()); vi.unstubAllGlobals();
});
