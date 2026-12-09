import React, { useEffect, useRef, useState } from 'react';
import type { Language } from '../../types';
import { stopProcesses } from '../../services/isos/node-graph';

export interface CanvasBox { x: number; y: number; width: number; height: number }
export function clampCanvasBox(box: CanvasBox): CanvasBox {
  const width = Math.min(1, Math.max(0.15, box.width));
  const height = Math.min(1, Math.max(0.15, box.height));
  return { width, height, x: Math.min(1 - width, Math.max(0, box.x)), y: Math.min(1 - height, Math.max(0, box.y)) };
}
export function VisionCanvas({ lang, views, storageKey, children, overlays, onStop }: { lang: Language; views: { path: string; label: string; content: React.ReactNode }[]; storageKey: string; children?: React.ReactNode; overlays?: React.ReactNode; onStop?: () => Promise<void> }): React.ReactElement {
  const shell = useRef<HTMLElement>(null);
  const canvas = useRef<HTMLDivElement>(null);
  const [boxes, setBoxes] = useState<Record<string, CanvasBox>>({});
  const [fill, setFill] = useState(false);
  const [error, setError] = useState('');
  const [stopping, setStopping] = useState(false);
  const [loadedKey, setLoadedKey] = useState('');
  useEffect(() => {
    let restored: Record<string, CanvasBox> = {};
    try {
      const value: unknown = JSON.parse(localStorage.getItem(storageKey) || '{}');
      if (value && typeof value === 'object') for (const [key, box] of Object.entries(value)) {
        if (box && typeof box === 'object' && ['x', 'y', 'width', 'height'].every((name) => Number.isFinite(box[name]))) restored[key] = clampCanvasBox(box);
      }
    } catch { /* Layout persistence is optional on privacy-restricted browsers. */ }
    setBoxes(restored); setLoadedKey(storageKey);
  }, [storageKey]);
  useEffect(() => { if (loadedKey === storageKey) try { localStorage.setItem(storageKey, JSON.stringify(boxes)); } catch { /* Keep the in-memory layout. */ } }, [boxes, storageKey, loadedKey]);
  const boxFor = (path: string, index: number): CanvasBox => views.length === 1 ? { x: 0, y: 0, width: 1, height: 1 } : boxes[path] || { x: index % 2 / 2, y: Math.floor(index / 2) / Math.ceil(views.length / 2), width: 0.5, height: 1 / Math.ceil(views.length / 2) };
  const drag = (event: React.PointerEvent<HTMLButtonElement>, path: string, box: CanvasBox, resize: boolean): void => {
    if (views.length === 1 || event.button !== 0) return;
    event.preventDefault();
    const bounds = canvas.current?.getBoundingClientRect();
    if (!bounds?.width || !bounds.height) return;
    const handle = event.currentTarget;
    const origin = { x: event.clientX, y: event.clientY };
    handle.setPointerCapture(event.pointerId);
    const move = (next: PointerEvent): void => {
      const dx = (next.clientX - origin.x) / bounds.width;
      const dy = (next.clientY - origin.y) / bounds.height;
      setBoxes((previous) => ({ ...previous, [path]: clampCanvasBox(resize ? { ...box, width: Math.min(1 - box.x, box.width + dx), height: Math.min(1 - box.y, box.height + dy) } : { ...box, x: box.x + dx, y: box.y + dy }) }));
    };
    const end = (): void => { handle.removeEventListener('pointermove', move); handle.removeEventListener('lostpointercapture', end); };
    handle.addEventListener('pointermove', move); handle.addEventListener('lostpointercapture', end);
  };
  const fullscreen = async (): Promise<void> => {
    try {
      const target = shell.current?.closest('.isos-workbench') || shell.current;
      if (target && document.fullscreenElement === target) await document.exitFullscreen();
      else if (target?.requestFullscreen) await target.requestFullscreen();
      else throw new Error(lang === 'cn' ? '浏览器不支持全屏；可使用填满窗口。' : 'Browser fullscreen is unavailable; use Fill window.');
      setError('');
    } catch (caught) { setError(caught instanceof Error ? caught.message : String(caught)); }
  };
  const stop = async (): Promise<void> => {
    setStopping(true);
    try { if (onStop) await onStop(); else { const reply = await stopProcesses(); setError(JSON.stringify(reply)); } }
    catch (caught) { setError(caught instanceof Error ? caught.message : String(caught)); }
    finally { setStopping(false); }
  };
  return <main ref={shell} className={`isos-vision-page${fill ? ' isos-vision-page--fill' : ''}`} aria-label={lang === 'cn' ? '监控' : 'Monitor'}>
    <div className="isos-vision-page__toolbar"><button type="button" aria-pressed={fill} onClick={() => setFill(!fill)}>{lang === 'cn' ? '填满窗口' : 'Fill window'}</button><button type="button" onClick={() => void fullscreen()}>{lang === 'cn' ? '全屏' : 'Fullscreen'}</button><button type="button" disabled={stopping} onClick={() => void stop()}>{lang === 'cn' ? '停止部署' : 'Stop deployment'}</button>{error && <small role="alert">{error}</small>}</div>
    <div ref={canvas} className="isos-vision-page__canvas">{views.map((view, index) => { const box = boxFor(view.path, index); return <div key={view.path} className="isos-vision-page__view" style={{ left: `${box.x * 100}%`, top: `${box.y * 100}%`, width: `${box.width * 100}%`, height: `${box.height * 100}%` }}>
      {view.content}{views.length > 1 && <><button className="isos-vision-page__move" type="button" aria-label={`${lang === 'cn' ? '移动' : 'Move'} ${view.label}`} onPointerDown={(event) => drag(event, view.path, box, false)} onKeyDown={(event) => { const directions: Record<string, [number, number]> = { ArrowLeft: [-0.02, 0], ArrowRight: [0.02, 0], ArrowUp: [0, -0.02], ArrowDown: [0, 0.02] }; const delta = directions[event.key]; if (delta) { event.preventDefault(); setBoxes((previous) => ({ ...previous, [view.path]: clampCanvasBox({ ...box, x: box.x + delta[0], y: box.y + delta[1] }) })); } }}>⠿</button><button className="isos-vision-page__resize" type="button" aria-label={`${lang === 'cn' ? '调整尺寸' : 'Resize'} ${view.label}`} onPointerDown={(event) => drag(event, view.path, box, true)} onKeyDown={(event) => { const signs: Record<string, [number, number]> = { ArrowLeft: [-0.02, 0], ArrowRight: [0.02, 0], ArrowUp: [0, -0.02], ArrowDown: [0, 0.02] }; const delta = signs[event.key]; if (delta) { event.preventDefault(); setBoxes((previous) => ({ ...previous, [view.path]: clampCanvasBox({ ...box, width: Math.min(1 - box.x, box.width + delta[0]), height: Math.min(1 - box.y, box.height + delta[1]) }) })); } }}>◢</button></>}
    </div>; })}{overlays}</div>{children && <aside className="isos-vision-page__command">{children}</aside>}
  </main>;
}
