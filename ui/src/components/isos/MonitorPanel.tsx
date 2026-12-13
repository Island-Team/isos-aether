import React, { useEffect, useRef, useState } from 'react';
import type { Language } from '@/types';

interface Geometry { x: number; y: number; width: number; height: number }
interface Size { width: number; height: number }

export function monitorStorageKey(robotId?: string): string {
  return `isos-monitor-v1:${robotId || 'unknown'}`;
}

export function resetMonitorLayout(robotId?: string): void {
  const key = monitorStorageKey(robotId);
  try {
    for (const panel of ['logs', 'model', 'chat']) localStorage.removeItem(`${key}:panel:${panel}`);
  } catch { /* Storage may be unavailable. */ }
  window.dispatchEvent(new CustomEvent("isosui:monitor-layout-reset", { detail: key }));
}

function readGeometry(key: string, defaults: Geometry): Geometry {
  try {
    const saved = JSON.parse(localStorage.getItem(key) || 'null');
    const number = (value: unknown, fallback: number): number => typeof value === 'number' && Number.isFinite(value) && value >= 0 ? value : fallback;
    return {
      x: number(saved?.x, defaults.x), y: number(saved?.y, defaults.y),
      width: number(saved?.width, defaults.width), height: number(saved?.height, defaults.height),
    };
  } catch { return defaults; }
}

function fit(geometry: Geometry, canvas: Size): Geometry {
  const width = Math.min(canvas.width, Math.max(280, geometry.width));
  const height = Math.min(canvas.height, Math.max(180, geometry.height));
  return { width, height, x: Math.max(0, Math.min(geometry.x, canvas.width - width)), y: Math.max(0, Math.min(geometry.y, canvas.height - height)) };
}

/** Presentation geometry is scoped to the robot and never changes graph bytes. */
export function MonitorPanel({
  id,
  storageKey,
  title,
  lang,
  children,
  onClose,
}: {
  id: string;
  storageKey: string;
  title: string;
  lang: Language;
  children: React.ReactNode;
  onClose?: () => void;
}): React.ReactElement {
  const defaults =
    id === 'chat'
      ? { x: 920, y: 24, width: 380, height: 440 }
      : { x: id === 'logs' ? 24 : 460, y: 64, width: id === 'logs' ? 560 : 440, height: 440 };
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

function FloatingPanel({ storageKey, defaults, title, lang, children, onClose }: { storageKey: string; defaults: Geometry; title: string; lang: Language; children: React.ReactNode; onClose?: () => void }): React.ReactElement {
  const panel = useRef<HTMLElement>(null);
  const gesture = useRef<{ startX: number; startY: number; origin: Geometry; latest: Geometry } | null>(null);
  const [preferred, setPreferred] = useState(() => readGeometry(storageKey, defaults));
  const [draft, setDraft] = useState<Geometry | null>(null);
  const [canvas, setCanvas] = useState<Size>({ width: 800, height: 600 });
  const geometry = fit(draft ?? preferred, canvas);

  useEffect(() => {
    const parent = panel.current?.parentElement;
    if (!parent) return;
    const measure = (): void => {
      if (parent.clientWidth && parent.clientHeight) setCanvas({ width: parent.clientWidth, height: parent.clientHeight });
    };
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure);
    observer?.observe(parent);
    window.addEventListener('resize', measure);
    measure();
    return () => { observer?.disconnect(); window.removeEventListener('resize', measure); };
  }, []);

  const resetDefaults = useRef(defaults);
  useEffect(() => {
    const reset = (event: Event): void => {
      if (!storageKey.startsWith(`${(event as CustomEvent<string>).detail}:panel:`)) return;
      gesture.current = null;
      setDraft(null);
      setPreferred(resetDefaults.current);
    };
    window.addEventListener('isosui:monitor-layout-reset', reset);
    return () => window.removeEventListener('isosui:monitor-layout-reset', reset);
  }, [storageKey]);

  const save = (next: Geometry): void => {
    setPreferred(next);
    try { localStorage.setItem(storageKey, JSON.stringify(next)); } catch { /* Optional persistence. */ }
  };
  const adjust = (origin: Geometry, x: number, y: number, resize: boolean): Geometry => resize
    ? { ...origin, width: Math.min(canvas.width - origin.x, Math.max(280, origin.width + x)), height: Math.min(canvas.height - origin.y, Math.max(180, origin.height + y)) }
    : { ...origin, x: Math.max(0, Math.min(origin.x + x, canvas.width - origin.width)), y: Math.max(0, Math.min(origin.y + y, canvas.height - origin.height)) };
  const controls = (resize: boolean): React.ButtonHTMLAttributes<HTMLButtonElement> => ({
    onPointerDown: (event) => {
      if (event.button !== 0 || gesture.current) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      gesture.current = { startX: event.clientX, startY: event.clientY, origin: geometry, latest: geometry };
    },
    onPointerMove: (event) => {
      const active = gesture.current;
      if (!active || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
      active.latest = adjust(active.origin, event.clientX - active.startX, event.clientY - active.startY, resize);
      setDraft(active.latest);
    },
    onLostPointerCapture: () => {
      const active = gesture.current;
      gesture.current = null;
      setDraft(null);
      if (active && active.origin !== active.latest) save(active.latest);
    },
    onKeyDown: (event) => {
      const steps: Record<string, [number, number]> = { ArrowLeft: [-20, 0], ArrowRight: [20, 0], ArrowUp: [0, -20], ArrowDown: [0, 20] };
      const delta = steps[event.key];
      if (!delta) return;
      event.preventDefault();
      save(adjust(geometry, ...delta, resize));
    },
  });
  return <section ref={panel} className="monitor-panel" aria-label={title} style={{ left: geometry.x, top: geometry.y, width: geometry.width, height: geometry.height }}>
    <header>
      <button type="button" className="monitor-panel__drag" aria-label={lang === 'cn' ? `移动${title}` : `Move ${title}`} {...controls(false)}>⠿ {title}</button>
      {onClose && <button type="button" aria-label={lang === 'cn' ? `关闭${title}` : `Close ${title}`} onClick={onClose}>×</button>}
    </header>
    <div className="monitor-panel__content">{children}</div>
    <button type="button" className="monitor-panel__resize" aria-label={lang === 'cn' ? `调整${title}大小` : `Resize ${title}`} {...controls(true)}>◢</button>
  </section>;
}
