// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import {
  MonitorPanel,
  monitorStorageKey,
  resetMonitorLayout,
} from '@/components/isos/monitor/MonitorPanel';

it('restores and resets the per-robot panel dimensions and position', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  let canvasWidth = 800;
  let notifyResize: (() => void) | undefined;
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(notify: () => void) {
        notifyResize = notify;
      }
      observe() {}
      disconnect() {}
    },
  );
  const nextFrame = vi.spyOn(window, 'requestAnimationFrame');
  Object.defineProperty(container, 'clientWidth', { get: () => canvasWidth });
  Object.defineProperty(container, 'clientHeight', { value: 600 });
  const storageKey = monitorStorageKey('robot');
  const key = `${storageKey}:panel:logs`;
  const view = (
    <MonitorPanel
      id="logs"
      lang="en"
      title="Logs"
      storageKey={storageKey}
      onClose={() => undefined}
    >
      Entries
    </MonitorPanel>
  );
  localStorage.setItem(key, JSON.stringify({ x: 40, y: 50, width: 480, height: 300 }));
  try {
    await act(async () => root.render(view));
    const panel = () => container.querySelector<HTMLElement>('.monitor-panel')!;
    const arrow = async (label: string, arrowKey: string): Promise<void> => {
      const button = container.querySelector(`[aria-label="${label}"]`)!;
      await act(async () =>
        button.dispatchEvent(new KeyboardEvent('keydown', { key: arrowKey, bubbles: true })),
      );
    };
    expect(panel().style.width).toBe('480px');
    await arrow('Move Logs', 'ArrowRight');
    await arrow('Resize Logs', 'ArrowDown');
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({
      x: 60,
      y: 50,
      width: 480,
      height: 320,
    });
    await act(async () => root.render(null));
    await act(async () => root.render(view));
    expect(panel().style.left).toBe('60px');
    expect(panel().style.height).toBe('320px');
    canvasWidth = 350;
    await act(async () => {
      notifyResize?.();
      notifyResize?.();
    });
    expect(nextFrame).toHaveBeenCalledTimes(1);
    expect(panel().style.width).toBe('480px');
    await act(async () => new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve())));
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
    nextFrame.mockRestore();
    vi.unstubAllGlobals();
  }
});

it('moves an embedded panel on a native pointer stream and resizes it on a routed gesture', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  Object.defineProperties(container, {
    clientWidth: { value: 1000 },
    clientHeight: { value: 600 },
  });
  document.body.append(container);
  const root = createRoot(container);
  const storageKey = monitorStorageKey('drag-test');
  const key = `${storageKey}:panel:logs`;
  const pointer = (type: string, x: number, y: number) => {
    const event = new MouseEvent(type, { button: 0, bubbles: true, clientX: x, clientY: y });
    Object.defineProperty(event, 'pointerId', { value: 18 });
    return event;
  };
  try {
    await act(async () =>
      root.render(
        <MonitorPanel id="logs" lang="en" title="Logs" storageKey={storageKey}>
          Entries
        </MonitorPanel>,
      ),
    );
    const panel = container.querySelector<HTMLElement>('.monitor-panel')!;
    const move = panel.querySelector<HTMLButtonElement>('.monitor-panel__drag')!;
    const resize = panel.querySelector<HTMLButtonElement>('.monitor-panel__resize')!;
    await act(async () => move.dispatchEvent(pointer('pointerdown', 80, 90)));
    await act(async () => window.dispatchEvent(pointer('pointermove', 130, 130)));
    expect(panel.style.left).toBe('74px');
    expect(panel.style.top).toBe('104px');
    expect(localStorage.getItem(key)).toBeNull();
    await act(async () => window.dispatchEvent(pointer('pointerup', 130, 130)));
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({
      x: 74,
      y: 104,
      width: 560,
      height: 440,
    });

    const route = (phase: string, x: number, y: number): Promise<void> =>
      act(async () => {
        resize.dispatchEvent(
          new CustomEvent('isosui:monitor-drag', { detail: { phase, pointerId: 20, x, y } }),
        );
      });
    await route('start', 600, 500);
    await route('move', 640, 460);
    expect(panel.style.width).toBe('600px');
    expect(panel.style.height).toBe('400px');
    await route('end', 640, 460);
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({
      x: 74,
      y: 104,
      width: 600,
      height: 400,
    });

    await route('start', 640, 460);
    await route('move', 680, 420);
    await route('cancel', 680, 420);
    expect(panel.style.width).toBe('600px');
  } finally {
    await act(async () => root.unmount());
    localStorage.removeItem(key);
    container.remove();
    vi.unstubAllGlobals();
  }
});
