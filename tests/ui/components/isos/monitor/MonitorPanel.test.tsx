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
    const arrow = async (label: string, arrowKey: string, shiftKey = false): Promise<void> => {
      const button = container.querySelector(`[aria-label="${label}"]`)!;
      await act(async () =>
        button.dispatchEvent(
          new KeyboardEvent('keydown', { key: arrowKey, shiftKey, bubbles: true }),
        ),
      );
    };
    expect(panel().style.width).toBe('480px');
    await arrow('Move Logs', 'ArrowRight');
    await arrow('Move Logs', 'ArrowDown', true);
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
    await act(
      async () => new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve())),
    );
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

it('moves and resizes an embedded panel with native pointer gestures', async () => {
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
    expect(panel.querySelectorAll('.window-frame__edge')).toHaveLength(8);
    expect(panel.querySelector('.monitor-panel__resize')).toBeNull();
    let resize = panel.querySelector<HTMLElement>('[data-edge="se"]')!;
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
        const target = phase === 'down' ? resize : window;
        target.dispatchEvent(pointer('pointer' + phase, x, y));
      });
    await route('down', 600, 500);
    await route('move', 640, 460);
    expect(panel.style.width).toBe('600px');
    expect(panel.style.height).toBe('400px');
    await route('up', 640, 460);
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({
      x: 74,
      y: 104,
      width: 600,
      height: 400,
    });

    await route('down', 640, 460);
    await route('move', 680, 420);
    await route('cancel', 680, 420);
    expect(panel.style.width).toBe('600px');
    resize = panel.querySelector<HTMLElement>('[data-edge="nw"]')!;
    await route('down', 74, 104);
    await route('up', 600, 600);
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({
      x: 394,
      y: 324,
      width: 280,
      height: 180,
    });
    resize = panel.querySelector<HTMLElement>('[data-edge="w"]')!;
    await route('down', 394, 330);
    await route('up', -10, 0);
    expect(JSON.parse(localStorage.getItem(key)!)).toEqual({
      x: 0,
      y: 324,
      width: 674,
      height: 180,
    });
  } finally {
    await act(async () => root.unmount());
    localStorage.removeItem(key);
    container.remove();
    vi.unstubAllGlobals();
  }
});
