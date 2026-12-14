import React, { useEffect, useRef, useState } from 'react';
import type { Language } from '../../../types';
import { stopReplyFeedback } from '../deployment/stop-feedback';
import { getProcessStatus, stopProcesses } from '../../../services/isos/node-graph';
import { MonitorPanel } from './MonitorPanel';

export function VisionCanvas({
  lang,
  sidebar,
  children,
  onStop,
  opacity,
  storageKey = 'isos-monitor-v1:unknown',
}: {
  lang: Language;
  sidebar?: React.ReactNode;
  children?: React.ReactNode;
  onStop?: () => Promise<void>;
  opacity?: number;
  storageKey?: string;
}): React.ReactElement {
  const shell = useRef<HTMLElement>(null);
  const [error, setError] = useState('');
  const [stopping, setStopping] = useState(false);
  const [windowsHidden, setWindowsHidden] = useState(false);
  useEffect(() => {
    const toggleWindows = (event: KeyboardEvent): void => {
      if (
        event.key.toLowerCase() !== 'h' ||
        event.defaultPrevented ||
        event.repeat ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        event.isComposing
      )
        return;
      if (
        event.target instanceof HTMLElement &&
        (event.target.isContentEditable ||
          event.target.closest(
            'input, textarea, select, [contenteditable]:not([contenteditable="false"])',
          ))
      )
        return;
      const monitor = shell.current;
      if (!monitor || monitor.parentElement?.closest('[hidden]')) return;
      event.preventDefault();
      if (monitor.contains(document.pointerLockElement)) document.exitPointerLock();
      if (monitor.contains(document.activeElement))
        monitor.closest<HTMLElement>('.workspace-layer')?.focus({ preventScroll: true });
      setWindowsHidden((hidden) => !hidden);
    };
    document.addEventListener('keydown', toggleWindows);
    return () => document.removeEventListener('keydown', toggleWindows);
  }, []);
  const fullscreen = async (): Promise<void> => {
    try {
      const target = shell.current?.closest('.isos-workbench');
      if (target && document.fullscreenElement === target) await document.exitFullscreen();
      else if (target?.requestFullscreen) await target.requestFullscreen();
      else
        throw new Error(
          lang === 'cn' ? '浏览器不支持全屏。' : 'Browser fullscreen is unavailable.',
        );
      setError('');
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    }
  };
  const stop = async (): Promise<void> => {
    setStopping(true);
    try {
      if (onStop) await onStop();
      else {
        const before = await getProcessStatus().catch(() => null);
        const reply = await stopProcesses();
        const feedback = stopReplyFeedback(reply, before, lang);
        setError(feedback.alert ? feedback.text : '');
      }
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setStopping(false);
    }
  };
  return (
    <section
      ref={shell}
      hidden={windowsHidden}
      className="monitor-overlays"
      aria-label={lang === 'cn' ? '监控' : 'Monitor'}
      style={
        opacity === undefined
          ? undefined
          : ({ '--monitor-opacity': `${opacity}%` } as React.CSSProperties)
      }
    >
      {children}
      <MonitorPanel
        lang={lang}
        id="windows"
        storageKey={storageKey}
        title={lang === 'cn' ? '窗口控制' : 'Window controls'}
        initial={{ x: 12, y: 12, width: 280, height: 320 }}
      >
        <div className="monitor-controls">
          {sidebar}
          <div className="monitor-controls__actions">
            <button type="button" onClick={() => void fullscreen()}>
              {lang === 'cn' ? '全屏' : 'Fullscreen'}
            </button>
            <button type="button" disabled={stopping} onClick={() => void stop()}>
              {lang === 'cn' ? '停止部署' : 'Stop deployment'}
            </button>
            {error && <small role="alert">{error}</small>}
          </div>
        </div>
      </MonitorPanel>
    </section>
  );
}
