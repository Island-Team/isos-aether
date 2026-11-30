import React, { useEffect, useRef, useState } from 'react';

/** Presentation geometry is scoped to the robot and never changes graph bytes. */
export function MonitorPanel({ id, storageKey, title, children, onClose }: { id: string; storageKey: string; title: string; children: React.ReactNode; onClose: () => void }): React.ReactElement {
  const panel = useRef<HTMLElement>(null);
  const key = `${storageKey}:panel:${id}`;
  const [position, setPosition] = useState({ x: id === 'logs' ? 24 : 460, y: 64 });
  useEffect(() => { try { const saved = JSON.parse(localStorage.getItem(key) || 'null'); if (saved && Number.isFinite(saved.x) && Number.isFinite(saved.y)) setPosition(clamp(saved.x, saved.y)); } catch { /* Optional persistence. */ } }, [key]);
  const clamp = (x: number, y: number): { x: number; y: number } => {
    const parent = panel.current?.parentElement;
    return { x: Math.max(0, Math.min(x, Math.max(0, (parent?.clientWidth || 800) - (panel.current?.offsetWidth || 400)))), y: Math.max(0, Math.min(y, Math.max(0, (parent?.clientHeight || 600) - (panel.current?.offsetHeight || 400)))) };
  };
  useEffect(() => {
    const resize = (): void => setPosition((previous) => { const next = clamp(previous.x, previous.y); return next.x === previous.x && next.y === previous.y ? previous : next; });
    const reset = (): void => setPosition(clamp(id === 'logs' ? 24 : 460, 64));
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(resize);
    if (panel.current) { observer?.observe(panel.current); if (panel.current.parentElement) observer?.observe(panel.current.parentElement); }
    window.addEventListener('monitor-layout-reset', reset); window.addEventListener('resize', resize); resize();
    return () => { observer?.disconnect(); window.removeEventListener('resize', resize); window.removeEventListener('monitor-layout-reset', reset); };
  }, [key]);
  const save = (next: { x: number; y: number }): void => { setPosition(next); try { localStorage.setItem(key, JSON.stringify(next)); } catch { /* Optional persistence. */ } };
  const drag = (event: React.PointerEvent<HTMLButtonElement>): void => {
    if (event.button !== 0) return;
    event.preventDefault();
    const handle = event.currentTarget; const start = { x: event.clientX, y: event.clientY }; const origin = position;
    handle.setPointerCapture(event.pointerId);
    const move = (next: PointerEvent): void => save(clamp(origin.x + next.clientX - start.x, origin.y + next.clientY - start.y));
    const end = (): void => { handle.removeEventListener('pointermove', move); handle.removeEventListener('lostpointercapture', end); };
    handle.addEventListener('pointermove', move); handle.addEventListener('lostpointercapture', end);
  };
  return <section ref={panel} className="monitor-panel" aria-label={title} style={{ left: position.x, top: position.y }}>
    <header><button type="button" className="monitor-panel__drag" aria-label={`Move ${title}`} onPointerDown={drag} onKeyDown={(event) => { const steps: Record<string, [number, number]> = { ArrowLeft: [-20, 0], ArrowRight: [20, 0], ArrowUp: [0, -20], ArrowDown: [0, 20] }; const delta = steps[event.key]; if (delta) { event.preventDefault(); save(clamp(position.x + delta[0], position.y + delta[1])); } }}>⠿ {title}</button><button type="button" aria-label={`Close ${title}`} onClick={onClose}>×</button></header>
    <div className="monitor-panel__content">{children}</div>
  </section>;
}
