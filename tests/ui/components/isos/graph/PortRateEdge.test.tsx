// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { Position } from 'reactflow';
import { describe, expect, it, vi } from 'vitest';
import { PortRateEdge, rateDotPositions } from '@/components/isos/graph/PortRateEdge';

describe('rateDotPositions', () => {
  const gaps = (output: number, input: number) => {
    const dots = rateDotPositions(100, output, input);
    return dots.slice(1).map((dot, index) => dot - dots[index]);
  };

  it('omits dots when rates are missing or zero', () => {
    expect(rateDotPositions(100)).toEqual([]);
    expect(rateDotPositions(100, 0, 0)).toEqual([]);
    expect(rateDotPositions(100, undefined, 0)).toEqual([]);
  });

  it('uses uniform spacing when only one measured rate is available', () => {
    expect(rateDotPositions(100, undefined, 4)).toEqual(rateDotPositions(100, 4));
    expect(rateDotPositions(100, 4)).toEqual(rateDotPositions(100, 4, 4));
  });

  it('adds more dots to a longer wire at the same rate', () => {
    const short = rateDotPositions(100, 1, 1);
    const long = rateDotPositions(200, 1, 1);
    expect(long.length).toBeGreaterThan(short.length);
    expect(Math.abs(long.length - short.length * 2)).toBeLessThanOrEqual(1);
    expect(long.slice(0, short.length)).toEqual(short);
  });

  it('moves toward denser dots at the faster endpoint', () => {
    const fasterTarget = gaps(0, 30);
    const fasterSource = gaps(30, 0);
    expect(fasterTarget[0]).toBeGreaterThan(fasterTarget.at(-1)!);
    expect(fasterSource[0]).toBeLessThan(fasterSource.at(-1)!);
    expect(rateDotPositions(100, 0, 30)[0]).toBeGreaterThan(rateDotPositions(100, 30, 30)[0]);
  });
});

it('shows the edge type only while the wire is selected', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  // React Flow measures its SVG label after mount. jsdom does not implement SVG layout.
  Object.defineProperty(SVGElement.prototype, 'getBBox', {
    configurable: true,
    value: () => ({ x: 0, y: 0, width: 80, height: 16 }),
  });
  const container = document.createElement('div');
  const root = createRoot(container);
  const render = (selected?: boolean) =>
    act(async () =>
      root.render(
        <svg>
          <PortRateEdge
            id="edge"
            source="a"
            target="b"
            sourceX={0}
            sourceY={0}
            targetX={100}
            targetY={0}
            sourcePosition={Position.Right}
            targetPosition={Position.Left}
            label="image_frame@v0.2"
            selected={selected}
          />
        </svg>,
      ),
    );
  try {
    await render();
    expect(container.querySelector('path')).not.toBeNull();
    expect(container.querySelector('text')).toBeNull();
    await render(true);
    expect(container.querySelector('text')?.textContent).toBe('image_frame@v0.2');
    await render(false);
    expect(container.querySelector('text')).toBeNull();
    expect(container.querySelector('path')).not.toBeNull();
  } finally {
    await act(async () => root.unmount());
    Reflect.deleteProperty(SVGElement.prototype, 'getBBox');
    vi.unstubAllGlobals();
  }
});
