import React, { useEffect, useRef, useState } from 'react';
import type { Language } from '@/types';
import { WindowEdges, trackWindowDrag, type WindowEdge } from '../WindowEdges';

/** Control stays centered while either edge follows the pointer. CSS caps it to the viewport. */
export function ControlWindow({ lang, children }: React.PropsWithChildren<{ lang: Language }>) {
  const panel = useRef<HTMLDivElement>(null);
  const cleanup = useRef<(() => void) | null>(null);
  const [size, setSize] = useState<{ '--control-width'?: string; '--control-height'?: string }>({});
  useEffect(() => () => cleanup.current?.(), []);

  function resize(edge: WindowEdge, event: React.PointerEvent<HTMLElement>) {
    const element = panel.current;
    if (!element || event.button !== 0 || cleanup.current) return;
    const { width, height } = element.getBoundingClientRect();
    const horizontal = edge.includes('e') ? 1 : edge.includes('w') ? -1 : 0;
    const vertical = edge.includes('s') ? 1 : edge.includes('n') ? -1 : 0;
    cleanup.current = trackWindowDrag(event, (dx, dy, phase) => {
      if (phase !== 'move') cleanup.current = null;
      if (phase === 'cancel' || (!dx && !dy)) {
        setSize(size);
        return;
      }
      const next = { ...size };
      if (horizontal) next['--control-width'] = Math.max(640, width + 2 * horizontal * dx) + 'px';
      if (vertical) next['--control-height'] = Math.max(300, height + 2 * vertical * dy) + 'px';
      setSize(next);
    });
  }

  return (
    <div
      id="node-graph-sidebar"
      className="canvas-card window-frame node-graph-sidebar"
      ref={panel}
      style={size as React.CSSProperties}
      aria-label={lang === 'cn' ? '控制层' : 'Control layer'}
    >
      {children}
      <WindowEdges onPointerDown={resize} />
    </div>
  );
}
