// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { WorkspaceLayers } from '@/components/isos/WorkspaceLayers';

it('only starts middle-button panning on the active graph and ignores right drags', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const pan = vi.fn();
  const select = vi.fn();
  const swap = vi.fn();
  const render = (front: 'canvas' | 'details') =>
    act(async () =>
      root.render(
        <WorkspaceLayers
          lang="en"
          front={front}
          onSwap={swap}
          onMiddlePanStart={() => pan}
          onCanvasDragStart={select}
          modules={{ canvas: <div className="react-flow__pane" />, details: <input /> }}
        />,
      ),
    );
  const drag = (button: number) => {
    const target = host.querySelector('[data-layer="front"] > *')!;
    for (const type of ['pointerdown', 'pointermove', 'pointerup']) {
      target.dispatchEvent(
        new PointerEvent(type, {
          pointerId: 1,
          button,
          buttons: button === 1 ? 4 : 2,
          clientX: type === 'pointerdown' ? 0 : 50,
          bubbles: true,
        }),
      );
    }
  };
  try {
    await render('details');
    drag(1);
    drag(2);
    expect(pan).not.toHaveBeenCalled();
    await render('canvas');
    drag(2);
    expect(select).not.toHaveBeenCalled();
    expect(swap).not.toHaveBeenCalled();
    drag(1);
    expect(pan).toHaveBeenCalledWith(50, 0);
  } finally {
    await act(async () => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  }
});

it('returns to Graph only when clicking outside the Control window', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  const root = createRoot(host);
  const swap = vi.fn();
  try {
    await act(async () =>
      root.render(
        <WorkspaceLayers
          lang="en"
          front="details"
          onSwap={swap}
          modules={{
            details: (
              <div>
                <button>Settings</button>
              </div>
            ),
            canvas: <div />,
          }}
        />,
      ),
    );
    const layer = host.querySelector<HTMLElement>('[data-layer="front"]')!;
    layer.querySelector('button')!.click();
    expect(swap).not.toHaveBeenCalled();
    layer.click();
    expect(swap).toHaveBeenCalledOnce();
  } finally {
    await act(async () => root.unmount());
    vi.unstubAllGlobals();
  }
});

it('cancels a foreground marquee when capture is lost and never commits a late release', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const drag = { move: vi.fn(), finish: vi.fn(), cancel: vi.fn() };
  try {
    await act(async () =>
      root.render(
        <WorkspaceLayers
          lang="en"
          front="canvas"
          onSwap={() => undefined}
          onCanvasDragStart={() => drag}
          modules={{ canvas: <div className="react-flow__pane" />, details: <div /> }}
        />,
      ),
    );
    const pane = host.querySelector('.react-flow__pane')!;
    const send = (type: string) =>
      pane.dispatchEvent(
        new PointerEvent(type, {
          pointerId: 3,
          button: 0,
          buttons: 1,
          clientX: 51,
          clientY: 27,
          bubbles: true,
        }),
      );
    await act(async () => {
      send('pointerdown');
      send('pointermove');
      send('lostpointercapture');
      send('pointerup');
    });
    expect(drag.move).toHaveBeenCalledWith(51, 27);
    expect(drag.cancel).toHaveBeenCalledOnce();
    expect(drag.finish).not.toHaveBeenCalled();
  } finally {
    await act(async () => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  }
});
