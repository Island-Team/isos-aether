import GripVertical from 'lucide-react/icons/grip-vertical';
import { MonitorStack } from './MonitorStack';
import X from 'lucide-react/icons/x';
import React, { useEffect, useRef, useState } from 'react';
import type { Language } from '@/types';
import './window-edges.scss';

const edges = ['n', 'e', 's', 'w', 'ne', 'se', 'sw', 'nw'] as const;
export type WindowEdge = (typeof edges)[number];
const minWidth = 280;
const minHeight = 180;

interface Geometry {
  x: number;
  y: number;
  width: number;
  height: number;
}
interface Size {
  width: number;
  height: number;
}

type DragPhase = 'move' | 'end' | 'cancel';

export function trackWindowDrag(
  event: React.PointerEvent<HTMLElement>,
  onChange: (dx: number, dy: number, phase: DragPhase) => void,
): () => void {
  event.preventDefault();
  event.stopPropagation();
  try {
    event.currentTarget.setPointerCapture?.(event.pointerId);
  } catch {
    // Native listeners also cover in-viewport motion without capture.
  }
  const start = event.nativeEvent;
  const route = (phase: DragPhase, pointer: PointerEvent): void => {
    if (pointer.pointerId !== start.pointerId) return;
    if (phase !== 'move') cleanup();
    onChange(pointer.clientX - start.clientX, pointer.clientY - start.clientY, phase);
  };
  const move = (pointer: PointerEvent): void => route('move', pointer);
  const end = (pointer: PointerEvent): void => route('end', pointer);
  const cancel = (pointer: PointerEvent): void => route('cancel', pointer);
  const blur = (): void => cancel(start);
  const cleanup = () => {
    window.removeEventListener('pointermove', move, true);
    window.removeEventListener('pointerup', end, true);
    window.removeEventListener('pointercancel', cancel, true);
    window.removeEventListener('blur', blur);
  };
  window.addEventListener('pointermove', move, true);
  window.addEventListener('pointerup', end, true);
  window.addEventListener('pointercancel', cancel, true);
  window.addEventListener('blur', blur);
  return cleanup;
}

export function monitorStorageKey(robotId?: string): string {
  return `isos-monitor-v1:${robotId || 'unknown'}`;
}

export function resetMonitorLayout(robotId?: string): void {
  const key = monitorStorageKey(robotId);
  try {
    for (let index = localStorage.length - 1; index >= 0; index--) {
      const item = localStorage.key(index);
      if (item?.startsWith(`${key}:panel:`)) localStorage.removeItem(item);
    }
  } catch {
    /* Storage may be unavailable. */
  }
  window.dispatchEvent(new CustomEvent('isosui:monitor-layout-reset', { detail: key }));
}

function readGeometry(key: string, defaults: Geometry): Geometry {
  try {
    const saved = JSON.parse(localStorage.getItem(key) || 'null');
    const number = (value: unknown, fallback: number): number =>
      typeof value === 'number' && Number.isFinite(value) && value >= 0 ? value : fallback;
    return {
      x: number(saved?.x, defaults.x),
      y: number(saved?.y, defaults.y),
      width: number(saved?.width, defaults.width),
      height: number(saved?.height, defaults.height),
    };
  } catch {
    return defaults;
  }
}

function fit(geometry: Geometry, canvas: Size): Geometry {
  const width = Math.min(canvas.width, Math.max(minWidth, geometry.width));
  const height = Math.min(canvas.height, Math.max(minHeight, geometry.height));
  return {
    width,
    height,
    x: Math.max(0, Math.min(geometry.x, canvas.width - width)),
    y: Math.max(0, Math.min(geometry.y, canvas.height - height)),
  };
}

/** Presentation geometry is scoped to the robot and never changes graph bytes. */
export function MonitorPanel({
  id,
  storageKey,
  title,
  lang,
  children,
  onClose,
  initial,
}: {
  id: string;
  storageKey: string;
  title: string;
  lang: Language;
  children: React.ReactNode;
  onClose?: () => void;
  initial?: Geometry;
}): React.ReactElement {
  const stack = React.useContext(MonitorStack);
  const raise = stack?.raise;
  useEffect(() => {
    raise?.(id, true);
  }, [id, raise]);
  const defaults =
    initial ??
    (id === 'chat'
      ? { x: 920, y: 24, width: 380, height: 440 }
      : { x: id === 'logs' ? 24 : 460, y: 64, width: id === 'logs' ? 560 : 440, height: 440 });
  return (
    <FloatingPanel
      key={`${storageKey}:panel:${id}`}
      storageKey={`${storageKey}:panel:${id}`}
      defaults={defaults}
      level={stack ? stack.order.indexOf(id) + 1 : undefined}
      onRaise={() => raise?.(id)}
      title={title}
      lang={lang}
      onClose={onClose}
    >
      {children}
    </FloatingPanel>
  );
}

function FloatingPanel({
  storageKey,
  defaults,
  level,
  onRaise,
  title,
  lang,
  children,
  onClose,
}: {
  storageKey: string;
  defaults: Geometry;
  level?: number;
  onRaise: () => void;
  title: string;
  lang: Language;
  children: React.ReactNode;
  onClose?: () => void;
}): React.ReactElement {
  const panel = useRef<HTMLElement>(null);
  const nativeCleanup = useRef<(() => void) | null>(null);
  useEffect(() => () => nativeCleanup.current?.(), []);
  const [preferred, setPreferred] = useState(() => readGeometry(storageKey, defaults));
  const [draft, setDraft] = useState<Geometry | null>(null);
  const [canvas, setCanvas] = useState<Size>({ width: 800, height: 600 });
  const geometry = fit(draft ?? preferred, canvas);

  useEffect(() => {
    const parent = panel.current?.parentElement;
    if (!parent) return;
    let frame: number | null = null;
    const measure = (): void => {
      const { clientWidth: width, clientHeight: height } = parent;
      if (width && height) {
        setCanvas((current) =>
          current.width === width && current.height === height ? current : { width, height },
        );
      }
    };
    const scheduleMeasure = (): void => {
      if (frame !== null) return;
      frame = window.requestAnimationFrame(() => {
        frame = null;
        measure();
      });
    };
    // Resize notifications run during layout. Update the panel on the next frame.
    const observer =
      typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(scheduleMeasure);
    observer?.observe(parent);
    window.addEventListener('resize', measure);
    measure();
    return () => {
      observer?.disconnect();
      window.removeEventListener('resize', measure);
      if (frame !== null) window.cancelAnimationFrame(frame);
    };
  }, []);

  const resetDefaults = useRef(defaults);
  useEffect(() => {
    const reset = (event: Event): void => {
      if (!storageKey.startsWith(`${(event as CustomEvent<string>).detail}:panel:`)) return;
      nativeCleanup.current?.();
      nativeCleanup.current = null;
      setDraft(null);
      setPreferred(resetDefaults.current);
    };
    window.addEventListener('isosui:monitor-layout-reset', reset);
    return () => window.removeEventListener('isosui:monitor-layout-reset', reset);
  }, [storageKey]);

  const save = (next: Geometry): void => {
    setPreferred(next);
    try {
      localStorage.setItem(storageKey, JSON.stringify(next));
    } catch {
      /* Optional persistence. */
    }
  };
  const adjust = (origin: Geometry, x: number, y: number, edge?: WindowEdge): Geometry => {
    if (!edge) return fit({ ...origin, x: origin.x + x, y: origin.y + y }, canvas);
    const right = origin.x + origin.width;
    const bottom = origin.y + origin.height;
    const next = { ...origin };
    if (edge.includes('w')) {
      next.x = Math.max(0, Math.min(origin.x + x, right - minWidth));
      next.width = right - next.x;
    }
    if (edge.includes('n')) {
      next.y = Math.max(0, Math.min(origin.y + y, bottom - minHeight));
      next.height = bottom - next.y;
    }
    if (edge.includes('e'))
      next.width = Math.min(canvas.width - origin.x, Math.max(minWidth, origin.width + x));
    if (edge.includes('s'))
      next.height = Math.min(canvas.height - origin.y, Math.max(minHeight, origin.height + y));
    return next;
  };
  const beginDrag = (event: React.PointerEvent<HTMLElement>, edge?: WindowEdge) => {
    if (event.button !== 0 || nativeCleanup.current) return;
    if (!edge) event.currentTarget.focus({ preventScroll: true });
    setDraft(geometry);
    nativeCleanup.current = trackWindowDrag(event, (dx, dy, phase) => {
      const next = adjust(geometry, dx, dy, edge);
      if (phase === 'move') {
        setDraft(next);
        return;
      }
      nativeCleanup.current = null;
      setDraft(null);
      if (
        phase === 'end' &&
        (geometry.x !== next.x ||
          geometry.y !== next.y ||
          geometry.width !== next.width ||
          geometry.height !== next.height)
      )
        save(next);
    });
  };
  const keyMove = (event: React.KeyboardEvent) => {
    const steps: Record<string, [number, number]> = {
      ArrowLeft: [-20, 0],
      ArrowRight: [20, 0],
      ArrowUp: [0, -20],
      ArrowDown: [0, 20],
    };
    const delta = steps[event.key];
    if (!delta) return;
    event.preventDefault();
    save(adjust(geometry, ...delta, event.shiftKey ? 'se' : undefined));
  };
  return (
    <section
      ref={panel}
      onPointerDownCapture={onRaise}
      onClickCapture={onRaise}
      onFocusCapture={onRaise}
      className="canvas-card window-frame monitor-panel"
      data-dragging={draft === null ? undefined : true}
      aria-label={title}
      style={{
        zIndex: level,
        left: geometry.x,
        top: geometry.y,
        width: geometry.width,
        height: geometry.height,
      }}
    >
      <header>
        <button
          type="button"
          className="monitor-panel__drag"
          aria-label={lang === 'cn' ? `移动${title}` : `Move ${title}`}
          aria-description={
            lang === 'cn'
              ? '方向键移动，Shift + 方向键调整大小'
              : 'Arrow keys move, Shift + arrow keys resize'
          }
          onPointerDown={(event) => beginDrag(event)}
          onKeyDown={keyMove}
        >
          <GripVertical aria-hidden="true" size={16} />
          <span>{title}</span>
        </button>
        {onClose && (
          <button
            type="button"
            className="icon-only"
            aria-label={lang === 'cn' ? `关闭${title}` : `Close ${title}`}
            onClick={onClose}
          >
            <X aria-hidden="true" size={16} />
          </button>
        )}
      </header>
      <div className="monitor-panel__content">{children}</div>
      <WindowEdges onPointerDown={(edge, event) => beginDrag(event, edge)} />
    </section>
  );
}

export function WindowEdges({
  onPointerDown,
}: {
  onPointerDown: (edge: WindowEdge, event: React.PointerEvent<HTMLElement>) => void;
}): React.ReactElement {
  return (
    <>
      {edges.map((edge) => (
        <span
          key={edge}
          aria-hidden="true"
          className="window-frame__edge"
          data-edge={edge}
          onPointerDown={(event) => onPointerDown(edge, event)}
        />
      ))}
    </>
  );
}
