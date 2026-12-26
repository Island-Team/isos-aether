// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { WorkspaceLayers } from '@/components/isos/WorkspaceLayers';

it('pans the graph on middle drag and routes a stationary middle click to keyboard focus', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const clickCanvas = vi.fn();
  const clickDetails = vi.fn();
  const pan = vi.fn();
  const middle = (name: string, x: number, y: number, buttons: number): MouseEvent => {
    const event = new MouseEvent(name, {
      button: 1,
      buttons,
      clientX: x,
      clientY: y,
      bubbles: true,
      cancelable: true,
    });
    Object.defineProperty(event, 'pointerId', { value: 1 });
    return event;
  };

  try {
    await act(async () =>
      root.render(
        <WorkspaceLayers
          lang="en"
          front="canvas"
          back="details"
          onSwap={() => undefined}
          onMiddlePanStart={() => pan}
          modules={{
            canvas: <div id="canvas-area" onClick={clickCanvas} />,
            details: <input id="detail-field" onClick={clickDetails} />,
          }}
        />,
      ),
    );
    const canvas = host.querySelector('#canvas-area')!;
    const field = host.querySelector<HTMLInputElement>('#detail-field')!;
    Object.defineProperty(document, 'elementFromPoint', { configurable: true, value: () => field });
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    expect(document.activeElement).toBe(field.closest('[data-layer="back"]'));
    expect(clickDetails).not.toHaveBeenCalled();
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    expect(document.activeElement).toBe(field);
    clickDetails.mockClear();
    canvas.closest<HTMLElement>('[data-layer="front"]')!.focus();

    await act(async () => {
      canvas.dispatchEvent(middle('pointerdown', 10, 20, 4));
      canvas.dispatchEvent(middle('pointermove', 30, 55, 4));
      canvas.dispatchEvent(middle('pointerup', 35, 60, 0));
      canvas.dispatchEvent(middle('auxclick', 35, 60, 0));
    });
    expect(pan.mock.calls).toEqual([
      [20, 35],
      [25, 40],
    ]);
    expect(clickCanvas).not.toHaveBeenCalled();
    expect(clickDetails).not.toHaveBeenCalled();
    await act(async () =>
      canvas.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    clickDetails.mockClear();
    pan.mockClear();

    await act(async () => {
      canvas.dispatchEvent(middle('pointerdown', 10, 20, 4));
      canvas.dispatchEvent(middle('pointerup', 10, 20, 0));
      canvas.dispatchEvent(middle('auxclick', 10, 20, 0));
    });
    expect(clickDetails).toHaveBeenCalledOnce();
    expect(pan).not.toHaveBeenCalled();

    await act(async () => {
      field.dispatchEvent(middle('pointerdown', 10, 20, 4));
      field.dispatchEvent(middle('pointermove', 30, 55, 4));
      field.dispatchEvent(middle('pointerup', 35, 60, 0));
      field.dispatchEvent(middle('auxclick', 35, 60, 0));
    });
    expect(pan.mock.calls).toEqual([
      [20, 35],
      [25, 40],
    ]);
    expect(document.activeElement).toBe(field);
    expect(clickDetails).toHaveBeenCalledOnce();
  } finally {
    await act(async () => root.unmount());
    host.remove();
    Reflect.deleteProperty(document, 'elementFromPoint');
    vi.unstubAllGlobals();
  }
});

it('routes wheel input to the focused layer even over the other layer', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const graphWheel = vi.fn();
  const wheel = () =>
    new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY: 35, clientX: 20 });

  try {
    await act(async () =>
      root.render(
        <WorkspaceLayers
          lang="en"
          front="details"
          back="canvas"
          onSwap={() => undefined}
          modules={{
            canvas: <div className="react-flow__renderer" />,
            details: (
              <div className="node-graph-control-content">
                <div style={{ overflowY: 'auto' }}>
                  <button>Control</button>
                </div>
              </div>
            ),
          }}
        />,
      ),
    );
    const canvas = host.querySelector('.react-flow__renderer')!;
    const scrollPane = host.querySelector<HTMLElement>('.node-graph-control-content > div')!;
    const control = scrollPane.querySelector('button')!;
    Object.defineProperties(scrollPane, {
      scrollHeight: { value: 200 },
      clientHeight: { value: 100 },
    });
    canvas.addEventListener('wheel', graphWheel);

    control.focus();
    const detailsEvent = wheel();
    canvas.dispatchEvent(detailsEvent);
    expect(detailsEvent.defaultPrevented).toBe(true);
    expect(scrollPane.scrollTop).toBe(35);
    expect(graphWheel).not.toHaveBeenCalled();

    await act(async () => {
      Object.defineProperty(document, 'elementFromPoint', {
        configurable: true,
        value: () => canvas,
      });
      control.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, button: 2 }));
    });
    expect(document.activeElement).toBe(canvas.closest('.workspace-layer'));
    const graphEvent = wheel();
    control.dispatchEvent(graphEvent);
    expect(graphEvent.defaultPrevented).toBe(true);
    expect(graphWheel).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ deltaY: 35, clientX: 20 }),
    );
    expect(scrollPane.scrollTop).toBe(35);
  } finally {
    await act(async () => root.unmount());
    host.remove();
    Reflect.deleteProperty(document, 'elementFromPoint');
    vi.unstubAllGlobals();
  }
});

it('routes a background Monitor grip drag without activating a foreground control', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const onClick = vi.fn();
  const phases: string[] = [];
  const pointer = (type: string, x: number, buttons: number): MouseEvent => {
    const event = new MouseEvent(type, { button: 2, buttons, clientX: x, bubbles: true, cancelable: true });
    Object.defineProperty(event, 'pointerId', { value: 7 });
    return event;
  };

  try {
    await act(async () => root.render(<WorkspaceLayers lang="en" front="details" back="canvas" onSwap={() => undefined}
      modules={{
        canvas: <button className="monitor-panel__drag">Move Logs</button>,
        details: <button onClick={onClick}>Control</button>,
      }}
    />));
    const foreground = host.querySelector('[data-layer="front"] button')!;
    const grip = host.querySelector('.monitor-panel__drag')!;
    grip.addEventListener('isosui:monitor-drag', event => phases.push((event as CustomEvent).detail.phase));
    Object.defineProperty(document, 'elementFromPoint', { configurable: true, value: () => grip });
    await act(async () =>
      foreground.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );

    await act(async () => {
      foreground.dispatchEvent(pointer('pointerdown', 10, 2));
      foreground.dispatchEvent(pointer('pointermove', 25, 2));
      foreground.dispatchEvent(pointer('pointerup', 30, 0));
      foreground.dispatchEvent(pointer('contextmenu', 30, 0));
    });

    expect(phases).toEqual(['start', 'move', 'move', 'end']);
    expect(document.activeElement).toBe(host.querySelector('[data-layer="back"]'));
    expect(onClick).not.toHaveBeenCalled();
  } finally {
    await act(async () => root.unmount());
    host.remove();
    Reflect.deleteProperty(document, 'elementFromPoint');
    vi.unstubAllGlobals();
  }
});

it('routes a right-button box drag on the background pane and preserves stationary clicks', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const drag = { move: vi.fn(), finish: vi.fn(), cancel: vi.fn() };
  const start = vi.fn(() => drag);
  const click = vi.fn();
  const pointer = (type: string, x: number, y: number, buttons: number): MouseEvent => {
    const event = new MouseEvent(type, { button: 2, buttons, clientX: x, clientY: y, bubbles: true, cancelable: true });
    Object.defineProperty(event, 'pointerId', { value: 1 });
    return event;
  };

  try {
    await act(async () => root.render(<WorkspaceLayers lang="en" front="details" back="canvas"
      onSwap={() => undefined} onCanvasDragStart={start}
      modules={{
        canvas: <div className="react-flow__pane" onClick={click} />,
        details: <div id="front-controls" />,
      }}
    />));
    const foreground = host.querySelector('#front-controls')!;
    const pane = host.querySelector('.react-flow__pane')!;
    Object.defineProperty(document, 'elementFromPoint', { configurable: true, value: () => pane });
    await act(async () =>
      foreground.dispatchEvent(new MouseEvent('contextmenu', { button: 2, bubbles: true })),
    );
    await act(async () => {
      foreground.dispatchEvent(pointer('pointerdown', 5, 15, 2));
      foreground.dispatchEvent(pointer('pointermove', 35, 45, 2));
      foreground.dispatchEvent(pointer('pointerup', 50, 60, 0));
      foreground.dispatchEvent(pointer('contextmenu', 50, 60, 0));
    });
    expect(start).toHaveBeenCalledWith(pane, 5, 15);
    expect(drag.move).toHaveBeenCalledExactlyOnceWith(35, 45);
    expect(drag.finish).toHaveBeenCalledExactlyOnceWith(50, 60);
    expect(click).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(pane.closest('[data-layer="back"]'));

    await act(async () => {
      foreground.dispatchEvent(pointer('pointerdown', 5, 15, 2));
      foreground.dispatchEvent(pointer('pointerup', 5, 15, 0));
    });
    expect(drag.finish).toHaveBeenCalledOnce();
    expect(click).toHaveBeenCalledOnce();
  } finally {
    await act(async () => root.unmount());
    host.remove();
    Reflect.deleteProperty(document, 'elementFromPoint');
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
          back="details"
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
