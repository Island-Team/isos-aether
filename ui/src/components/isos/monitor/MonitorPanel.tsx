import GripVertical from 'lucide-react/icons/grip-vertical';
import MoveDiagonal2 from 'lucide-react/icons/move-diagonal-2';
import X from 'lucide-react/icons/x';
import React, { useEffect, useRef, useState } from 'react';
import type { Language } from '@/types';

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
export interface MonitorDragEvent {
  phase: 'start' | 'move' | 'end' | 'cancel';
  pointerId: number;
  x: number;
  y: number;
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
  const width = Math.min(canvas.width, Math.max(280, geometry.width));
  const height = Math.min(canvas.height, Math.max(180, geometry.height));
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
  title,
  lang,
  children,
  onClose,
}: {
  storageKey: string;
  defaults: Geometry;
  title: string;
  lang: Language;
  children: React.ReactNode;
  onClose?: () => void;
}): React.ReactElement {
  const panel = useRef<HTMLElement>(null);
  const moveHandle = useRef<HTMLButtonElement>(null);
  const resizeHandle = useRef<HTMLButtonElement>(null);
  const gesture = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    origin: Geometry;
    latest: Geometry;
    resize: boolean;
  } | null>(null);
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
      gesture.current = null;
      nativeCleanup.current?.();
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
  const adjust = (origin: Geometry, x: number, y: number, resize: boolean): Geometry =>
    resize
      ? {
          ...origin,
          width: Math.min(canvas.width - origin.x, Math.max(280, origin.width + x)),
          height: Math.min(canvas.height - origin.y, Math.max(180, origin.height + y)),
        }
      : {
          ...origin,
          x: Math.max(0, Math.min(origin.x + x, canvas.width - origin.width)),
          y: Math.max(0, Math.min(origin.y + y, canvas.height - origin.height)),
        };
  const updateGesture = ({ phase, pointerId, x, y }: MonitorDragEvent, resize: boolean): void => {
    if (phase === 'start') {
      if (gesture.current) return;
      gesture.current = {
        pointerId,
        startX: x,
        startY: y,
        origin: geometry,
        latest: geometry,
        resize,
      };
      setDraft(geometry);
      return;
    }
    const active = gesture.current;
    if (!active || active.pointerId !== pointerId) return;
    if (phase !== 'cancel') {
      active.latest = adjust(active.origin, x - active.startX, y - active.startY, active.resize);
    }
    if (phase === 'move') {
      setDraft(active.latest);
      return;
    }
    gesture.current = null;
    nativeCleanup.current?.();
    setDraft(null);
    if (
      phase === 'end' &&
      (active.origin.x !== active.latest.x ||
        active.origin.y !== active.latest.y ||
        active.origin.width !== active.latest.width ||
        active.origin.height !== active.latest.height)
    )
      save(active.latest);
  };
  const routeGesture = useRef(updateGesture);
  routeGesture.current = updateGesture;
  useEffect(() => {
    const move = moveHandle.current;
    const resize = resizeHandle.current;
    if (!move || !resize) return;
    const handleMove = (event: Event): void =>
      routeGesture.current((event as CustomEvent<MonitorDragEvent>).detail, false);
    const handleResize = (event: Event): void =>
      routeGesture.current((event as CustomEvent<MonitorDragEvent>).detail, true);
    move.addEventListener('isosui:monitor-drag', handleMove);
    resize.addEventListener('isosui:monitor-drag', handleResize);
    return () => {
      move.removeEventListener('isosui:monitor-drag', handleMove);
      resize.removeEventListener('isosui:monitor-drag', handleResize);
    };
  }, []);

  const controls = (resize: boolean): React.ButtonHTMLAttributes<HTMLButtonElement> => ({
    onPointerDown: (event) => {
      if (event.button !== 0 || gesture.current) return;
      event.preventDefault();
      event.stopPropagation();
      event.currentTarget.focus({ preventScroll: true });
      try {
        event.currentTarget.setPointerCapture?.(event.pointerId);
      } catch {
        /* Window listeners cover in-viewport movement. */
      }
      const start = event.nativeEvent;
      const route = (phase: MonitorDragEvent['phase'], pointer: PointerEvent): void => {
        routeGesture.current(
          { phase, pointerId: pointer.pointerId, x: pointer.clientX, y: pointer.clientY },
          resize,
        );
      };
      route('start', start);
      const move = (pointer: PointerEvent): void => route('move', pointer);
      const end = (pointer: PointerEvent): void => route('end', pointer);
      const cancel = (pointer: PointerEvent): void => route('cancel', pointer);
      const blur = (): void => cancel(start);
      // Observe the full gesture even when the pointer leaves the small window grip.
      window.addEventListener('pointermove', move, true);
      window.addEventListener('pointerup', end, true);
      window.addEventListener('pointercancel', cancel, true);
      window.addEventListener('blur', blur);
      nativeCleanup.current = () => {
        window.removeEventListener('pointermove', move, true);
        window.removeEventListener('pointerup', end, true);
        window.removeEventListener('pointercancel', cancel, true);
        window.removeEventListener('blur', blur);
        nativeCleanup.current = null;
      };
    },
    onKeyDown: (event) => {
      const steps: Record<string, [number, number]> = {
        ArrowLeft: [-20, 0],
        ArrowRight: [20, 0],
        ArrowUp: [0, -20],
        ArrowDown: [0, 20],
      };
      const delta = steps[event.key];
      if (!delta) return;
      event.preventDefault();
      save(adjust(geometry, ...delta, resize));
    },
  });
  return (
    <section
      ref={panel}
      className="canvas-card monitor-panel"
      data-dragging={draft === null ? undefined : true}
      aria-label={title}
      style={{ left: geometry.x, top: geometry.y, width: geometry.width, height: geometry.height }}
    >
      <header>
        <button
          ref={moveHandle}
          type="button"
          className="monitor-panel__drag"
          aria-label={lang === 'cn' ? `移动${title}` : `Move ${title}`}
          {...controls(false)}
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
      <button
        ref={resizeHandle}
        type="button"
        className="monitor-panel__resize icon-only"
        aria-label={lang === 'cn' ? `调整${title}大小` : `Resize ${title}`}
        {...controls(true)}
      >
        <MoveDiagonal2 aria-hidden="true" size={16} />
      </button>
    </section>
  );
}
