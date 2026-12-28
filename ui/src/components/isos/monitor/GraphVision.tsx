import { DescriptionFields } from '@/components/ui/StructuredValue';
import { ToggleButton } from '@/components/ui/ToggleButton';
import React, { useEffect, useRef, useState } from 'react';
import type { NodeGraph, NodeGraphDiagnostic } from '../../../services/isos/node-graph';
import {
  graphRunForRevision,
  type GraphRunIdentity,
  type ProcessStatus,
} from '../../../services/isos/deployment';
import {
  decodeBinaryVisionFrame,
  getGraphVisionBindings,
  graphVisionSocketUrl,
  type VisionBinding,
} from '../../../services/isos/vision';
import type { Language } from '../../../types';
import './monitor-windows.scss';
import { CameraControl, VisionCanvas } from './VisionCanvas';
import { ChatMonitor, chatBindings } from './ChatMonitor';
import { IsosLogsPanel } from './IsosLogsPanel';
import type { AppPreferences } from '../preferences';
import { MonitorPanel, monitorStorageKey } from './MonitorPanel';
import { graphNodes, type GraphNode } from '../graph/node-graph-edits';
import { MissionMonitor } from './MissionMonitor';
import { ModelMonitor } from './ModelMonitor';

export interface VisionMonitor {
  path: string;
  label: string;
}
export function graphVisionMonitors(entries: GraphNode[]): VisionMonitor[] {
  return entries
    .filter(({ node }) => node.node_type === 'isos.ui.monitor.camera@v0.2')
    .map(({ path, node }) => ({
      path,
      label: node.label || path.slice(path.lastIndexOf('/') + 1),
    }));
}

type Phase =
  | 'stopped'
  | 'inactive'
  | 'connecting'
  | 'unwired'
  | 'waiting'
  | 'receiving'
  | 'unavailable'
  | 'disconnected';
function VisionNodeView({
  lang,
  monitor,
  run,
  stopped,
  visible,
}: {
  lang: Language;
  monitor: VisionMonitor;
  run: GraphRunIdentity | null;
  stopped: boolean;
  visible: boolean;
}): React.ReactElement {
  const copy =
    lang === 'cn'
      ? {
          stopped: '已停止',
          inactive: '等待所选图启动',
          connecting: '正在连接',
          unwired: '画面端口未连接',
          waiting: '等待画面',
          receiving: '正在接收画面',
          unavailable: '画面不可用',
          disconnected: '连接已断开',
          retry: '重试',
          received: '收到的画面',
          source: '相机来源',
          format: '格式',
          fps: '接收帧率',
          monitor: '监视节点',
          transfer: '视觉输出',
          controller: '控制节点',
          interval: '传输间隔',
          unbounded: '未设置',
          frame: '帧 ID',
          sequence: '捕获输出序号',
          sourceSequence: '源采样序号',
          clock: '源时钟',
          gap: '跳过的捕获输出',
          sampleInterval: '源采样间隔',
        }
      : {
          stopped: 'Stopped',
          inactive: 'Waiting for the selected graph to run',
          connecting: 'Connecting',
          unwired: 'Frame input is unwired',
          waiting: 'Waiting for frame',
          receiving: 'Receiving frames',
          unavailable: 'Frame unavailable',
          disconnected: 'Disconnected',
          retry: 'Retry',
          received: 'Received frame',
          source: 'Camera source',
          format: 'Format',
          fps: 'Delivered FPS',
          monitor: 'Monitor node',
          transfer: 'Vision output',
          controller: 'Control node',
          interval: 'Transfer interval',
          unbounded: 'Unset',
          frame: 'Frame ID',
          sequence: 'Capture output sequence',
          sourceSequence: 'Source sample sequence',
          clock: 'Source clock',
          gap: 'Skipped capture outputs',
          sampleInterval: 'Source sample interval',
        };
  const [phase, setPhase] = useState<Phase>('stopped');
  const [error, setError] = useState('');
  const [image, setImage] = useState('');
  const [showRgb, setShowRgb] = useState(false);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [details, setDetails] = useState<{
    width: number;
    height: number;
    encoding: string;
    fps: number;
    frameId: string;
    outputSequence: number;
    sourceSequence: number;
    clock: string;
    skipped: number;
    sampleIntervalMs: number | null;
  } | null>(null);
  const [binding, setBinding] = useState<VisionBinding | null>(null);
  const [attempt, setAttempt] = useState(0);
  const retryCount = useRef(0);
  const imageRef = useRef('');
  const runId = run?.runId ?? '';
  const revision = run?.revision ?? '';
  const monitorPath = monitor.path;
  useEffect(() => {
    let disposed = false;
    let socket: WebSocket | null = null;
    let retryTimer: number | null = null;
    let lastSequence = -1;
    let lastSourceTimeNs: number | null = null;
    let lastSourceClock = '';
    let skipped = 0;
    let receivedSnapshot = false;
    let presented = false;
    let pixels: ImageData | undefined;
    let presentation: number | null = null;
    let presentLatest: (() => void) | null = null;
    let lastDetailsAt = -Infinity;
    const frameTimes: number[] = [];
    const clearImage = (): void => {
      if (imageRef.current) URL.revokeObjectURL(imageRef.current);
      imageRef.current = '';
      if (presentation !== null) window.cancelAnimationFrame(presentation);
      presentation = null;
      presentLatest = null;
      frameTimes.length = 0;
      lastDetailsAt = -Infinity;
      setImage('');
      setShowRgb(false);
      presented = false;
      pixels = undefined;
      setDetails(null);
    };
    const retry = (): void => {
      if (disposed || retryTimer !== null) return;
      const delay = Math.min(8000, 500 * 2 ** Math.min(retryCount.current++, 4));
      retryTimer = window.setTimeout(() => {
        retryTimer = null;
        if (!disposed && document.visibilityState === 'visible') setAttempt((value) => value + 1);
      }, delay);
    };
    clearImage();
    setBinding(null);
    setError('');
    if (!runId) {
      retryCount.current = 0;
      setPhase(!visible || stopped ? 'stopped' : 'inactive');
      return () => {
        disposed = true;
      };
    }
    setPhase('connecting');
    void (async () => {
      try {
        const catalog = await getGraphVisionBindings();
        if (disposed) return;
        const matches = catalog.bindings.filter((item) => item.monitor_path === monitorPath);
        if (catalog.run_id !== runId || catalog.revision !== revision || matches.length > 1)
          throw new Error('graph_binding_unavailable');
        const binding: VisionBinding | undefined = matches[0];
        if (!binding || binding.frame_connected === false) {
          setBinding(binding ?? null);
          setPhase('unwired');
          return;
        }
        setBinding(binding);
        const socketUrl = await graphVisionSocketUrl();
        if (disposed) return;
        const ws = new WebSocket(socketUrl);
        ws.binaryType = 'arraybuffer';
        socket = ws;
        ws.onopen = () => {
          if (!disposed) {
            ws.send(JSON.stringify({ monitor_path: monitorPath, run_id: runId, revision }));
          }
        };
        ws.onmessage = (event) => {
          if (disposed || socket !== ws) return;
          try {
            if (!(event.data instanceof ArrayBuffer)) throw new Error('frame_invalid');
            const { value, payload } = decodeBinaryVisionFrame(
              event.data,
              binding,
              runId,
              revision,
            );
            const sequence = value.output_sequence as number;
            if (sequence <= lastSequence) return;
            retryCount.current = 0;
            if (lastSequence >= 0) skipped += Math.max(0, sequence - lastSequence - 1);
            const sourceTimeNs = value.sample.source_time_ns as number;
            const sourceClock = value.sample.clock as string;
            const sourceDeltaNs =
              lastSourceClock === sourceClock &&
              lastSourceTimeNs !== null &&
              Number.isSafeInteger(sourceTimeNs) &&
              sourceTimeNs > lastSourceTimeNs
                ? sourceTimeNs - lastSourceTimeNs
                : null;
            const sampleIntervalMs = sourceDeltaNs === null ? null : sourceDeltaNs / 1_000_000;
            lastSequence = sequence;
            lastSourceTimeNs = Number.isSafeInteger(sourceTimeNs) ? sourceTimeNs : null;
            lastSourceClock = sourceClock;
            const now = performance.now();
            while (frameTimes.length && now - frameTimes[0] >= 2000) frameTimes.shift();
            frameTimes.push(now);
            receivedSnapshot = binding.single_frame === true;
            presentLatest = () => {
              if (imageRef.current) URL.revokeObjectURL(imageRef.current);
              imageRef.current = '';
              if (value.encoding === 'rgb8') {
                const canvas = canvasRef.current;
                const context = canvas?.getContext('2d', { alpha: false });
                if (!canvas || !context) {
                  clearImage();
                  setPhase('unavailable');
                  setError('canvas_unavailable');
                  return;
                }
                if (
                  !pixels ||
                  pixels.width !== value.width_px ||
                  pixels.height !== value.height_px
                ) {
                  canvas.width = value.width_px;
                  canvas.height = value.height_px;
                  pixels = context.createImageData(canvas.width, canvas.height);
                  pixels.data.fill(255);
                }
                const rgba = pixels.data;
                for (let rgb = 0, pixel = 0; rgb < payload.length; rgb += 3, pixel += 4) {
                  rgba[pixel] = payload[rgb];
                  rgba[pixel + 1] = payload[rgb + 1];
                  rgba[pixel + 2] = payload[rgb + 2];
                }
                context.putImageData(pixels, 0, 0);
                setImage('');
                setShowRgb(true);
              } else {
                const url = URL.createObjectURL(new Blob([payload], { type: 'image/jpeg' }));
                imageRef.current = url;
                setImage(url);
                setShowRgb(false);
              }
              presented = true;
              setPhase('receiving');
              setError('');
              if (now - lastDetailsAt < 250) return;
              lastDetailsAt = now;
              const fps =
                frameTimes.length > 1 && now > frameTimes[0]
                  ? ((frameTimes.length - 1) * 1000) / (now - frameTimes[0])
                  : 0;
              setDetails({
                width: value.width_px,
                height: value.height_px,
                encoding: value.encoding.toUpperCase(),
                fps,
                frameId: value.sample.frame_id,
                outputSequence: sequence,
                sourceSequence: value.sample.sequence,
                clock: sourceClock,
                skipped,
                sampleIntervalMs,
              });
            };
            if (!presented) {
              presentLatest();
              presentLatest = null;
            } else if (presentation === null) {
              presentation = window.requestAnimationFrame(() => {
                presentation = null;
                const present = presentLatest;
                presentLatest = null;
                if (!disposed) present?.();
              });
            }
          } catch (caught) {
            if (!disposed) {
              clearImage();
              setPhase('unavailable');
              setError(caught instanceof Error ? caught.message : 'frame_invalid');
            }
          }
        };
        ws.onerror = () => {
          if (!disposed) setError('socket_error');
        };
        ws.onclose = (event) => {
          if (disposed) return;
          socket = null;
          if (event?.code === 1003 && event.reason === 'frame_encoding_mismatch') {
            clearImage();
            setPhase('unavailable');
            setError(event.reason);
            return;
          }
          if (receivedSnapshot) return;
          clearImage();
          setPhase('disconnected');
          retry();
        };
        setPhase('waiting');
      } catch (caught) {
        if (!disposed) {
          setPhase('unavailable');
          setError(caught instanceof Error ? caught.message : 'catalog_unavailable');
          retry();
        }
      }
    })();
    return () => {
      disposed = true;
      if (retryTimer !== null) window.clearTimeout(retryTimer);
      socket?.close();
      clearImage();
    };
  }, [runId, revision, monitorPath, attempt, visible, stopped]);
  return (
    <section className="eos-vision__node" aria-label={monitor.label}>
      <CameraControl
        lang={lang}
        capability={run && !binding?.single_frame ? binding?.control : undefined}
        runId={runId}
        revision={revision}
        uiPath={monitor.path}
        sourcePath={binding?.source_path || ''}
      >
        <div className="eos-vision__image">
          <canvas
            ref={canvasRef}
            hidden={!showRgb || phase !== 'receiving'}
            role="img"
            aria-label={monitor.label}
          />
          {image && phase === 'receiving' && (
            <img draggable={false} src={image} alt={monitor.label} />
          )}
          {((!image && !showRgb) || phase !== 'receiving') && <p role="status">{copy[phase]}</p>}
        </div>
      </CameraControl>
      <div className="eos-vision__overlay">
        <span>
          {monitor.label} · {copy[phase]}
        </span>
        {error && <small role="alert">{error}</small>}
        {phase === 'disconnected' && (
          <button type="button" onClick={() => setAttempt((value) => value + 1)}>
            {copy.retry}
          </button>
        )}
        <details>
          <summary>{lang === 'cn' ? '详情' : 'Details'}</summary>
          <dl className="monitor-details">
            {binding && binding.frame_connected !== false && (
              <DescriptionFields
                fields={[
                  [copy.source, <code>{binding.source_path}</code>],
                  [copy.transfer, <code>{binding.transfer_path}</code>],
                  [
                    copy.interval,
                    binding.interval_ms === null ? copy.unbounded : `${binding.interval_ms} ms`,
                  ],
                ]}
              />
            )}
            {binding?.control && (
              <DescriptionFields
                fields={[[copy.controller, <code>{binding.control.ingress_path}</code>]]}
              />
            )}
            {details && (
              <DescriptionFields
                fields={[
                  [copy.received, `${details.width} × ${details.height} px`],
                  [copy.format, details.encoding],
                  [copy.fps, `${details.fps.toFixed(1)} Hz`],
                  [copy.frame, <code>{details.frameId}</code>],
                  [copy.sequence, details.outputSequence],
                  [copy.sourceSequence, details.sourceSequence],
                  [copy.clock, details.clock],
                  [copy.gap, details.skipped],
                  [
                    copy.sampleInterval,
                    details.sampleIntervalMs === null
                      ? '—'
                      : `${details.sampleIntervalMs.toFixed(1)} ms`,
                  ],
                ]}
              />
            )}
          </dl>
        </details>
      </div>
    </section>
  );
}

export function GraphVision({
  lang,
  graph,
  revision,
  status,
  visible,
  preferences,
  onChange,
  onStop,
  diagnostics = [],
  onToggleWindows,
  historyVisible = visible,
  monitorVisibility,
  windows: windowSettings,
  logsRequest,
}: {
  lang: Language;
  graph: NodeGraph | null;
  revision: string;
  status: ProcessStatus | null;
  visible: boolean;
  preferences: AppPreferences;
  onChange: (patch: Partial<Pick<AppPreferences, 'monitorModel' | 'showShortcutHints'>>) => void;
  onStop?: () => Promise<void>;
  diagnostics?: NodeGraphDiagnostic[];
  monitorVisibility?: React.ComponentProps<typeof VisionCanvas>['monitorVisibility'];
  windows?: Record<string, boolean>;
  logsRequest?: number;
  onToggleWindows?: (id: string, checked: boolean) => void;
  historyVisible?: boolean;
}): React.ReactElement {
  const [tabVisible, setTabVisible] = useState(
    () => typeof document === 'undefined' || document.visibilityState === 'visible',
  );
  useEffect(() => {
    const updateVisibility = (): void => setTabVisible(document.visibilityState === 'visible');
    document.addEventListener('visibilitychange', updateVisibility);
    updateVisibility();
    return () => document.removeEventListener('visibilitychange', updateVisibility);
  }, []);
  const observing = visible && tabVisible;
  const all = graph ? graphNodes(graph, []) : [];
  const monitors = graphVisionMonitors(all);
  const selectedRun = graphRunForRevision(status, revision, 'monitor');
  const observedRun = observing ? selectedRun : null;
  const hasMemory = all.some((entry) => entry.node.node_type === 'ei.mission.memory.history@v0.2');
  const models = all.filter((entry) => entry.node.node_type === 'isos.ui.model.monitor@v0.2');
  const contextMonitors = models.filter((entry) => entry.node.settings?.view === 'context');
  const statusPaths = models
    .filter((entry) => entry.node.settings?.view !== 'context')
    .map((entry) => entry.path);
  const storageKey = monitorStorageKey(graph?.robot.id);
  const [localWindows, setLocalWindows] = useState<Record<string, boolean>>({});
  const bindings = chatBindings(all);
  const cn = lang === 'cn';
  const hasChat = bindings.senders.length > 0 || bindings.receivers.length > 0;
  const missingBinding = (en: string, chinese: string): React.ReactElement => (
    <p className="monitor-readout" role="status">
      {cn ? chinese : en}
    </p>
  );
  const windowVisible = (id: string): boolean =>
    id === 'model'
      ? preferences.monitorModel
      : ((windowSettings ?? localWindows)[id] ??
        (!['process', 'diagnostics', 'mission', 'camera'].includes(id) &&
          (id !== 'model-context' || contextMonitors.length > 0) &&
          (id !== 'chat' || hasChat)));
  const toggleWindow = (id: string, checked: boolean): void => {
    if (id === 'model') onChange({ monitorModel: checked });
    else if (onToggleWindows) onToggleWindows(id, checked);
    else setLocalWindows((current) => ({ ...current, [id]: checked }));
  };
  const windows = [
    {
      id: 'logs',
      title: cn ? '日志' : 'Logs',
      initial: { x: 312, y: 48, width: 560, height: 440 },
      content: <IsosLogsPanel lang={lang} visible={tabVisible} />,
    },
    {
      id: 'mission',
      title: cn ? '使命' : 'Mission',
      initial: { x: 340, y: 72, width: 520, height: 460 },
      content: hasMemory ? (
        <MissionMonitor
          lang={lang}
          visible={historyVisible && tabVisible}
          activeRunId={
            status?.state === 'running' || status?.state === 'degraded' ? status.run_id : null
          }
        />
      ) : (
        missingBinding('This graph has no Mission Memory node.', '当前图没有 Mission Memory 节点。')
      ),
    },
    {
      id: 'model',
      title: cn ? '模型状态' : 'Model status',
      initial: { x: hasChat ? 460 : 888, y: hasChat ? 96 : 48, width: 440, height: 440 },
      content: statusPaths.length ? (
        <ModelMonitor
          lang={lang}
          runId={observedRun?.runId}
          revision={revision}
          visible={!!observedRun}
          monitorPaths={statusPaths}
        />
      ) : (
        missingBinding(
          'This graph has no Model status monitor node.',
          '当前图没有模型状态监视节点。',
        )
      ),
    },
    ...(contextMonitors.length
      ? contextMonitors.map((entry, index) => ({
          id: index === 0 ? 'model-context' : `model-context:${entry.path}`,
          title: entry.node.label || (cn ? '模型请求上下文' : 'Model request context'),
          initial: { x: 336 + index * 36, y: 88 + index * 36, width: 540, height: 430 },
          content: (
            <ModelMonitor
              lang={lang}
              runId={observedRun?.runId}
              revision={revision}
              visible={!!observedRun}
              monitorPaths={[entry.path]}
              contextOnly
            />
          ),
        }))
      : [
          {
            id: 'model-context',
            title: cn ? '模型请求上下文' : 'Model request context',
            content: missingBinding(
              'This graph has no Model request context monitor node.',
              '当前图没有模型请求上下文监视节点。',
            ),
          },
        ]),
    {
      id: 'process',
      title: cn ? '进程状态' : 'Process status',
      content: (
        <div className="monitor-readout">
          <p>{status?.state || '—'}</p>
          {!!status?.processes?.length && (
            <ul>
              {status.processes.map((process) => (
                <li key={process.id}>
                  <strong>{process.id}</strong> · {process.state || '—'}
                  {process.pid && ` · PID ${process.pid}`}
                  <p>
                    {cn ? '重启次数' : 'Restarts'} · {process.restarts}
                  </p>
                  {(process.last_error || process.error || process.health?.error) && (
                    <p>{process.last_error || process.error || process.health?.error}</p>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>
      ),
    },
    {
      id: 'diagnostics',
      title: cn ? '图检查结果' : 'Graph diagnostics',
      content: (
        <div className="monitor-readout">
          {diagnostics.length ? (
            <ul>
              {diagnostics.map((item, index) => (
                <li key={index}>
                  <code>{item.path}</code> · {item.message}
                </li>
              ))}
            </ul>
          ) : (
            <p>{cn ? '没有图诊断。' : 'No graph diagnostics.'}</p>
          )}
        </div>
      ),
    },
    ...(monitors.length
      ? monitors.map((monitor, index) => ({
          id: `camera:${monitor.path}`,
          title: monitor.label,
          initial: { x: 180 + (index % 3) * 56, y: 24 + (index % 6) * 48, width: 480, height: 340 },
          content: (
            <VisionNodeView
              lang={lang}
              monitor={monitor}
              run={observedRun}
              stopped={status?.state === 'stopped'}
              visible={observing}
            />
          ),
        }))
      : [
          {
            id: 'camera',
            title: cn ? '相机' : 'Camera',
            content: missingBinding(
              'This graph has no camera monitor node.',
              '当前图没有相机监视节点。',
            ),
          },
        ]),
    ...(!hasChat
      ? [
          {
            id: 'chat',
            title: cn ? '聊天' : 'Chat',
            content: missingBinding(
              'This graph has no bound chat input or output.',
              '当前图未绑定聊天输入或输出。',
            ),
          },
        ]
      : []),
  ];
  const toggles = hasChat ? [...windows, { id: 'chat', title: cn ? '聊天' : 'Chat' }] : windows;
  return (
    <VisionCanvas
      monitorVisibility={monitorVisibility}
      lang={lang}
      onStop={onStop}
      storageKey={storageKey}
      sidebar={
        <fieldset className="monitor-window-list">
          <legend>{cn ? '窗口' : 'Windows'}</legend>
          {toggles.map(({ id, title }) => (
            <ToggleButton
              label={title}
              key={id}
              checked={windowVisible(id)}
              onChange={(checked) => toggleWindow(id, checked)}
            />
          ))}
          <ToggleButton
            label={cn ? '快捷键提示' : 'Shortcut hints'}
            checked={preferences.showShortcutHints}
            onChange={(showShortcutHints) => onChange({ showShortcutHints })}
          />
        </fieldset>
      }
    >
      {windows.map(
        (window) =>
          windowVisible(window.id) && (
            <MonitorPanel
              key={window.id}
              lang={lang}
              id={window.id}
              raiseRequest={window.id === 'logs' ? logsRequest : undefined}
              storageKey={storageKey}
              title={window.title}
              initial={'initial' in window ? window.initial : undefined}
              onClose={() => toggleWindow(window.id, false)}
            >
              {window.content}
            </MonitorPanel>
          ),
      )}
      {hasChat && windowVisible('chat') && (
        <ChatMonitor
          lang={lang}
          storageKey={storageKey}
          bindings={bindings}
          runId={selectedRun?.runId}
          revision={revision}
          active={!!selectedRun && status?.data_admission_open !== false}
          visible={observing}
        />
      )}
    </VisionCanvas>
  );
}
