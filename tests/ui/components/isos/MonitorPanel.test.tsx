// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { MonitorPanel, monitorStorageKey, resetMonitorLayout } from '@/components/isos/MonitorPanel';

it('restores and resets the per-robot panel dimensions and position', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  let canvasWidth = 800;
  Object.defineProperty(container, 'clientWidth', { get: () => canvasWidth });
  Object.defineProperty(container, 'clientHeight', { value: 600 });
  const storageKey = monitorStorageKey('robot');
  const key = `${storageKey}:panel:logs`;
  const view = <MonitorPanel id="logs" lang="en" title="Logs" storageKey={storageKey} onClose={() => undefined}>Entries</MonitorPanel>;
  localStorage.setItem(key, JSON.stringify({ x: 40, y: 50, width: 480, height: 300 }));
  try {
    await act(async () => root.render(view));
    const panel = () => container.querySelector<HTMLElement>('.monitor-panel')!;
    const arrow = async (label: string, arrowKey: string): Promise<void> => {
      const button = container.querySelector(`[aria-label="${label}"]`)!;
      await act(async () => button.dispatchEvent(new KeyboardEvent('keydown', { key: arrowKey, bubbles: true })));
    };
    expect(panel().style.width).toBe('480px');
    await arrow('Move Logs', 'ArrowRight');
    await arrow('Resize Logs', 'ArrowDown');
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({ x: 60, y: 50, width: 480, height: 320 });
    await act(async () => root.render(null));
    await act(async () => root.render(view));
    expect(panel().style.left).toBe('60px');
    expect(panel().style.height).toBe('320px');
    canvasWidth = 350;
    await act(async () => window.dispatchEvent(new Event('resize')));
    expect(panel().style.width).toBe('350px');
    expect(panel().style.left).toBe('0px');
    canvasWidth = 800;
    await act(async () => window.dispatchEvent(new Event('resize')));
    expect(panel().style.width).toBe('480px');
    expect(panel().style.left).toBe('60px');
    await act(async () => resetMonitorLayout('robot'));
    expect(panel().style.left).toBe('24px');
    expect(panel().style.width).toBe('560px');
    expect(localStorage.getItem(key)).toBeNull();
  } finally {
    await act(async () => root.unmount());
    localStorage.removeItem(key);
    container.remove();
    vi.unstubAllGlobals();
  }
});
