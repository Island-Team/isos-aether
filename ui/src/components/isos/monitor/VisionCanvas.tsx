import React, { useEffect, useRef, useState } from 'react';
import { stopReplyFeedback } from '../deployment/deployment-feedback';
import { getProcessStatus, stopProcesses } from '../../../services/isos/deployment';
import { MonitorPanel } from './MonitorPanel';

import { controlCamera, cameraRateLimited } from '../../../services/isos/vision';
import type { Language } from '../../../types';

import type {
  FreeCameraCapability,
  CameraPose as Pose,
  CameraControlReply as ControlReply,
} from '../../../../../contract/isos/client/monitor.v0.2.0';
export type { FreeCameraCapability } from '../../../../../contract/isos/client/monitor.v0.2.0';
/** Time-based local integration; the owner receives bounded absolute poses only. */
export function integrateCamera(
  pose: Pose,
  keys: Set<string>,
  seconds: number,
  speed: number,
): Pose {
  const forward = Number(keys.has('KeyW')) - Number(keys.has('KeyS'));
  const side = Number(keys.has('KeyD')) - Number(keys.has('KeyA'));
  const length = Math.hypot(forward, side) || 1;
  const yaw = (pose.yaw_deg * Math.PI) / 180;
  const pitch = (pose.pitch_deg * Math.PI) / 180;
  const distance = (speed * Math.min(0.05, Math.max(0, seconds))) / length;
  return {
    ...pose,
    position: [
      pose.position[0] +
        distance * (forward * Math.cos(pitch) * Math.cos(yaw) + side * Math.sin(yaw)),
      pose.position[1] +
        distance * (forward * Math.cos(pitch) * Math.sin(yaw) - side * Math.cos(yaw)),
      pose.position[2] + distance * forward * Math.sin(pitch),
    ],
  };
}
export function CameraControl({
  lang,
  capability,
  runId,
  revision,
  uiPath,
  sourcePath,
  children,
}: {
  lang: Language;
  capability?: FreeCameraCapability;
  runId: string;
  revision: string;
  uiPath: string;
  sourcePath: string;
  children: React.ReactNode;
}): React.ReactElement {
  const surface = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(false);
  const [dragLook, setDragLook] = useState(false);
  const [error, setError] = useState('');
  const take = useRef<() => void>(() => undefined);
  const release = useRef<() => void>(() => undefined);
  useEffect(() => {
    let disposed = false;
    let controlling = false;
    let acquiring = false;
    let pending = false;
    let animation = 0;
    let sequence = 0;
    let lastTime = 0;
    let lastSend = 0;
    let epoch = 0;
    let fallback = false;
    let captureTimer = 0;
    let acquiredReply: ControlReply | null = null;
    let pose: Pose = { position: [0, 0, 0], yaw_deg: 0, pitch_deg: 0 };
    let session = '';
    const keys = new Set<string>();
    const post = (operation: 'acquire' | 'pose' | 'release', value?: Pose): Promise<ControlReply> =>
      controlCamera({
        run_id: runId,
        revision,
        ui_path: uiPath,
        control_node: capability?.control_node || '',
        source_path: sourcePath,
        operation,
        session_id: session,
        sequence: sequence++,
        ...value,
      });
    const stop = (): void => {
      epoch++;
      controlling = false;
      acquiring = false;
      acquiredReply = null;
      keys.clear();
      cancelAnimationFrame(animation);
      window.clearTimeout(captureTimer);
      setActive(false);
      setDragLook(false);
      const releasedSession = session;
      session = '';
      if (releasedSession)
        void controlCamera({
          run_id: runId,
          revision,
          ui_path: uiPath,
          control_node: capability?.control_node || '',
          source_path: sourcePath,
          operation: 'release',
          session_id: releasedSession,
          sequence: sequence++,
        }).catch(() => undefined);
      if (surface.current && document.pointerLockElement === surface.current)
        document.exitPointerLock();
    };
    const fail = (caught: unknown): void => {
      if (!disposed) {
        setError(caught instanceof Error ? caught.message : String(caught));
        stop();
      }
    };
    const tick = (now: number): void => {
      if (!controlling || disposed || !capability) return;
      pose = integrateCamera(
        pose,
        keys,
        lastTime ? (now - lastTime) / 1000 : 0,
        keys.has('ShiftLeft') || keys.has('ShiftRight')
          ? Math.min(capability.max_speed, capability.default_speed * 4)
          : capability.default_speed,
      );
      lastTime = now;
      pose.position = pose.position.map((value) =>
        Math.max(-capability.position_limit, Math.min(capability.position_limit, value)),
      ) as Pose['position'];
      if (!pending && now - lastSend >= 1000 / Math.min(25, capability.max_rate_hz)) {
        pending = true;
        lastSend = now;
        const sentEpoch = epoch;
        void post('pose', { ...pose, position: [...pose.position] })
          .catch((caught) => {
            if (sentEpoch === epoch && !cameraRateLimited(caught)) fail(caught);
          })
          .finally(() => {
            pending = false;
            lastSend = performance.now();
          });
      }
      animation = requestAnimationFrame(tick);
    };
    const begin = (): void => {
      if (
        !acquiring ||
        !acquiredReply ||
        (!fallback && document.pointerLockElement !== surface.current) ||
        disposed
      )
        return;
      acquiring = false;
      window.clearTimeout(captureTimer);
      session = acquiredReply.session_id;
      pose = {
        position: acquiredReply.position,
        yaw_deg: acquiredReply.yaw_deg,
        pitch_deg: acquiredReply.pitch_deg,
      };
      acquiredReply = null;
      controlling = true;
      lastTime = 0;
      lastSend = performance.now();
      setActive(true);
      setDragLook(fallback);
      animation = requestAnimationFrame(tick);
    };
    const captureFallback = (): void => {
      fallback = true;
      if (!disposed) {
        setError('');
        begin();
      }
    };
    take.current = (): void => {
      if (!capability || disposed || acquiring || controlling) return;
      acquiring = true;
      fallback = false;
      acquiredReply = null;
      surface.current?.focus({ preventScroll: true });
      const acquiredEpoch = ++epoch;
      captureTimer = window.setTimeout(() => {
        if (acquiring) captureFallback();
      }, 3000);
      setError('');
      sequence = 0;
      session = crypto.randomUUID();
      // Capture must be requested synchronously from the click gesture.
      try {
        if (!surface.current?.requestPointerLock)
          throw new Error(
            lang === 'cn' ? '浏览器不支持鼠标捕获' : 'Mouse capture is unavailable in this browser',
          );
        const capture = surface.current.requestPointerLock();
        if (capture)
          void Promise.resolve(capture).catch((caught) => {
            if (acquiredEpoch === epoch) captureFallback();
          });
      } catch {
        captureFallback();
      }
      const acquiringSession = session;
      void post('acquire')
        .then((reply) => {
          if (disposed || acquiredEpoch !== epoch) {
            void controlCamera({
              run_id: runId,
              revision,
              ui_path: uiPath,
              control_node: capability?.control_node || '',
              source_path: sourcePath,
              operation: 'release',
              session_id: acquiringSession,
              sequence: 1,
            }).catch(() => undefined);
            return;
          }
          if (
            reply.session_id !== acquiringSession ||
            reply.sequence !== 0 ||
            !Array.isArray(reply.position) ||
            reply.position.length !== 3 ||
            !reply.position.every(Number.isFinite) ||
            !Number.isFinite(reply.yaw_deg) ||
            !Number.isFinite(reply.pitch_deg)
          )
            throw new Error('camera_pose_invalid');
          acquiredReply = reply;
          begin();
        })
        .catch((caught) => {
          if (acquiredEpoch === epoch) {
            acquiring = false;
            fail(caught);
          }
        });
    };
    release.current = stop;
    const lock = (): void => {
      if (document.pointerLockElement !== surface.current) stop();
      else if (acquiring) begin();
      else if (!controlling) document.exitPointerLock();
    };
    const captureError = (): void => {
      if (acquiring) captureFallback();
    };
    const blur = (): void => stop();
    const focus = (event: FocusEvent): void => {
      if (
        controlling &&
        document.pointerLockElement !== surface.current &&
        event.target instanceof Node &&
        !surface.current?.contains(event.target)
      )
        stop();
    };
    const visibility = (): void => {
      if (document.visibilityState === 'hidden') stop();
    };
    const keyboard = (event: KeyboardEvent): void => {
      if (!controlling) return;
      if (event.key === 'Escape') {
        stop();
        return;
      }
      if (
        event.ctrlKey ||
        event.metaKey ||
        event.altKey ||
        (event.target instanceof Element &&
          event.target.closest('input,textarea,select,[contenteditable="true"],[role="dialog"]'))
      ) {
        keys.clear();
        return;
      }
      if (['KeyW', 'KeyA', 'KeyS', 'KeyD', 'ShiftLeft', 'ShiftRight'].includes(event.code)) {
        event.preventDefault();
        if (event.type === 'keydown') keys.add(event.code);
        else keys.delete(event.code);
      }
    };
    const mouse = (event: MouseEvent): void => {
      if (
        controlling &&
        capability &&
        (document.pointerLockElement === surface.current ||
          (event.buttons === 1 &&
            event.target instanceof Node &&
            surface.current?.contains(event.target)))
      ) {
        pose.yaw_deg = ((((pose.yaw_deg - event.movementX * 0.12 + 180) % 360) + 360) % 360) - 180;
        pose.pitch_deg = Math.max(
          -capability.pitch_limit_deg,
          Math.min(capability.pitch_limit_deg, pose.pitch_deg - event.movementY * 0.12),
        );
      }
    };
    document.addEventListener('focusin', focus);
    document.addEventListener('pointerlockchange', lock);
    document.addEventListener('pointerlockerror', captureError);
    window.addEventListener('blur', blur);
    document.addEventListener('visibilitychange', visibility);
    document.addEventListener('keydown', keyboard);
    document.addEventListener('keyup', keyboard);
    document.addEventListener('mousemove', mouse);
    return () => {
      disposed = true;
      stop();
      document.removeEventListener('focusin', focus);
      document.removeEventListener('pointerlockchange', lock);
      document.removeEventListener('pointerlockerror', captureError);
      window.removeEventListener('blur', blur);
      document.removeEventListener('visibilitychange', visibility);
      document.removeEventListener('keydown', keyboard);
      document.removeEventListener('keyup', keyboard);
      document.removeEventListener('mousemove', mouse);
    };
  }, [capability, runId, revision, uiPath, sourcePath, lang]);
  return (
    <div
      ref={surface}
      tabIndex={capability ? 0 : undefined}
      aria-label={capability ? (lang === 'cn' ? '自由相机控制' : 'Free camera control') : undefined}
      className={`camera-control${active ? ' camera-control--active' : ''}`}
      onClick={() => take.current()}
    >
      {children}
      {capability && (
        <div className="camera-control__hint">
          <button
            type="button"
            onClick={(event) => {
              event.stopPropagation();
              if (active) release.current();
              else take.current();
            }}
          >
            {active
              ? lang === 'cn'
                ? `退出控制 (Esc)${dragLook ? ' · 拖动转向' : ''}`
                : `Release control (Esc)${dragLook ? ' · Drag to look' : ''}`
              : lang === 'cn'
                ? '点击控制 · WASD · Shift 加速'
                : 'Click to control · WASD · Shift boost'}
          </button>
        </div>
      )}
      {error && (
        <p className="camera-control__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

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
