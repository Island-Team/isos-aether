// @vitest-environment jsdom
import React, { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { VisionCanvas } from '@/components/isos/monitor/VisionCanvas';
import { ToggleButton } from '@/components/ui/ToggleButton';
import { MonitorPanel } from '@/components/isos/monitor/MonitorPanel';

it('renders a movable single-camera card with window toggles and deployment Stop', () => {
  const html = renderToStaticMarkup(
    <VisionCanvas
      lang="en"
      sidebar={<ToggleButton label="Front camera" checked onChange={() => undefined} />}
    >
      <MonitorPanel lang="en" storageKey="test" id="camera:front" title="Front camera">
        Waiting
      </MonitorPanel>
    </VisionCanvas>,
  );
  expect(html).not.toContain('react-flow__background');
  expect(html).not.toContain('react-flow__node');
  expect(html).toContain('role="switch"');
  expect(html).toContain('Move Front camera');
  expect(html).toContain('Resize Front camera');
  expect(html).toContain('Stop deployment');
});

it('renders the Monitor windows as a graph overlay', () => {
  const html = renderToStaticMarkup(
    <VisionCanvas lang="en">
      <MonitorPanel lang="en" storageKey="test" id="logs" title="Logs">
        Entries
      </MonitorPanel>
    </VisionCanvas>,
  );
  expect(html).toContain('monitor-overlays');
  expect(html).not.toContain('react-flow__background');
  expect(html).not.toContain('Fill window');
  expect(html).toContain('Move Logs');
  expect(html).toContain('Stop deployment');
});

it('toggles all Monitor windows without clearing their state or intercepting text entry', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const pressH = (target: EventTarget, options: KeyboardEventInit = {}) =>
    target.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'h', bubbles: true, cancelable: true, ...options }),
    );

  try {
    await act(async () =>
      root.render(
        <VisionCanvas lang="en">
          <MonitorPanel lang="en" storageKey="test" id="logs" title="Logs">
            <input aria-label="Filter logs" defaultValue="saved filter" />
          </MonitorPanel>
        </VisionCanvas>,
      ),
    );
    const shell = host.querySelector<HTMLElement>('.monitor-overlays')!;
    const filter = shell.querySelector('input')!;
    expect(shell.hidden).toBe(false);
    await act(async () => {
      pressH(filter);
      pressH(document, { ctrlKey: true });
    });
    expect(shell.hidden).toBe(false);
    await act(async () => {
      pressH(document);
    });
    expect(shell.hidden).toBe(true);
    await act(async () => {
      pressH(document, { repeat: true });
    });
    expect(shell.hidden).toBe(true);
    await act(async () => {
      pressH(document, { key: 'H' });
    });
    expect(shell.hidden).toBe(false);
    expect(shell.querySelector('input')).toBe(filter);
    expect(filter.value).toBe('saved filter');
  } finally {
    await act(async () => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  }
});
