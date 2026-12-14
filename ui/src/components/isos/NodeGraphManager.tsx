import { ToggleButton } from '@/components/ui/ToggleButton';
import Scan from 'lucide-react/icons/scan';
import Layers from 'lucide-react/icons/layers';
import Upload from 'lucide-react/icons/upload';
import Check from 'lucide-react/icons/check';
import RefreshCw from 'lucide-react/icons/refresh-cw';
import Save from 'lucide-react/icons/save';
import FolderPlus from 'lucide-react/icons/folder-plus';
import FilePlus from 'lucide-react/icons/file-plus';
import Info from 'lucide-react/icons/info';
import { WorkspaceLayers, type WorkspaceModule } from './WorkspaceLayers';
import { CanvasGrid } from './CanvasGrid';
import Play from 'lucide-react/icons/play';
import Square from 'lucide-react/icons/square';
import Network from 'lucide-react/icons/network';
import Package from 'lucide-react/icons/package';
import { ControlInput } from '@/components/ui/ControlInput';
import React, { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import ReactFlow, {
  MiniMap,
  ReactFlowProvider,
  SelectionMode,
  useUpdateNodeInternals,
  type Connection,
  type Edge,
  type Node,
  type NodeChange,
  type OnConnectStartParams,
  type NodeProps,
  type ReactFlowInstance,
} from 'reactflow';
import {
  GRAPH_VERSION,
  catalogTypeKey,
  combineNodeTypeCatalogs,
  type NodeOptions,
  getGraphCatalogSnapshot,
  getNodeDebugCapabilities,
  getNodeTypes,
  getGraphPool,
  getGraphPoolEntry,
  putGraphPoolEntry,
  getGraphLayout,
  putGraphLayout,
  getNodeGraph,
  getInstalledPackages,
  getProcessStatus,
  getSystemHealth,
  getCoreReadiness,
  getCoreSetupIdentity,
  type CoreSetupIdentity,
  getNodeOptions,
  graphCatalogReadOnlyReason,
  graphPackageSlots,
  installedPackageKey,
  installedPackageLabel,
  installedPackageSelectionCandidate,
  isUuidInstalledPackage,
  nodeGraphHasEditableShape,
  nodeGraphReadOnlyReason,
  validateConnection,
  validateNodeGraph,
  type CoreReadiness,
  type CoreReadinessEntry,
  type DataTypeDefinition,
  type GraphPoolEntry,
  type InstalledPackage,
  type NodeGraph,
  type NodeGraphDiagnostic,
  type NodeInstance,
  type NodeTypeCatalog,
  type NodeTypeDefinition,
  type ProcessStatus,
  type SystemHealth,
  type ValidatedEdge,
} from '@/services/isos/node-graph';
import { subscribeRuntimeStatus } from '@/services/isos/runtime-status-stream';
import type { Language } from '@/types';
import { hasActiveDeployment } from './deployment-phase';
import {
  isMultiDispatcher,
  addNode,
  eosNodeInstance,
  addableTypes,
  nodeIdPattern,
  admittedConnection,
  bindPrimitiveTarget,
  canonicalNodePath,
  connectNodes,
  connectionPorts,
  disconnectInput,
  graphNodes,
  inputSources,
  nextNodeId,
  nodePath,
  packageGraphDraft,
  portInput,
  removeNode,
  renameNode,
  sameNodePath,
  dispatcherBindings,
  poolWriterType,
  setWriterPool,
  partNodeType,
  setPartBinding,
  setDispatcherParts,
  updateDesiredRate,
  updateNode,
  type WriterPoolLimits,
  type DispatcherPart,
  type PartBinding,
  type GraphNode,
} from './node-graph-edits';
import { GraphPorts, portLabel } from './GraphPorts';
import { GraphPoolExplorer } from './GraphPoolExplorer';
import { GraphVia, planeLabel, projectGraphPlane } from './GraphPlanes';
import { interfaceVisual, nodeVisualStyle, dataTypeColor, portGroups } from './node-visuals';
import {
  applyNodeDimensions,
  applyNodeSelection,
  asyncDemoLayout,
  GRAPH_GRID,
  planeIds,
  type GraphPlane,
  type NodePlanes,
  persistedGraphLayout,
  restoredGraphLayout,
  preserveNodePositions,
  removeSelectedNodes,
  type NodeMirrors,
  type NodePositions,
  type NodeSizes,
} from './graph-canvas-state';
import { edgeContracts, edgeInputDiagnostics } from './edge-idl';
import { validatedApply } from './validated-apply';
import { clampInfoCard } from './node-info-card';
import { processRunFeedback } from './process-run-feedback';
import { stopReplyFeedback, stopFailureFeedback } from './stop-feedback';
import { requestRunStop } from './run-stop-fence';
import { deploymentStopEpoch, runDeployment, stopDeploymentConverged } from './deployment-control';
import { browserLog } from '@/services/isos/browser-logs';
import { publishUiMessage, type UiMessageLevel } from '@/services/isos/ui-messages';
import { newEventId } from '@/services/isos/event-identity';
import {
  getButtonActivationResult,
  sendButtonActivation,
  type ButtonActivationResult,
} from '@/services/isos/node-events';
import {
  draftValidationStamp,
  validationDisplayIsCurrent,
  validationResponseIsCurrent,
  type DraftValidationStamp,
} from './draft-validation';
import { CatalogSelector, settingOptionGroup, unavailableSelections } from './CatalogSelector';
import { CatalogBrowser, packageAccent, packagePin } from './CatalogBrowser';
import { PackageLibrary } from './PackageLibrary';
import { PackageConfigPanel } from './PackageConfigPanel';
import { ArmMonitorView, useArmMonitor } from './ArmMonitor';
import { DEFAULT_MONITOR_REFRESH_HZ } from '@/services/isos/arm-monitor';
import {
  catalogErrorIsStable,
  catalogReloadGraph,
  catalogReloadIsCurrent,
  catalogSelectionBlocks,
  displayNodeOptions,
  draftAdapterOptions,
  optionResponseIsCurrent,
  type OptionSnapshot,
} from './catalog-options';
import {
  nodeExtensionError,
  nodeExtensionSupport,
  stringConstraintError,
  workbenchComponent,
  type StringPresentation,
  type StringConstraints,
} from './node-extensions';
import { PoolWriterEditor } from './PoolWriterEditor';
import {
  ConfigValues,
  defaultSchema,
  NodeProfileFields,
  NodeProfileInfo,
  ValueEditor,
} from './NodeLimitsInspector';
import { CollapsibleFieldset } from '@/components/ui/CollapsibleFieldset';
import { PartBindingEditor } from './PartBindingEditor';
import { IsosApiError } from '@/services/isos/transport';
import './node-graph-manager.scss';
import './graph-card.scss';

interface Props {
  monitor?: React.ReactNode;
  settings?: React.ReactNode;
  showSettings?: boolean;
  layerFocusRequest?: number;
  lang: Language;
  visible?: boolean;
  onDirtyChange?: (dirty: boolean) => void;
  onMonitorGraphChange?: (document: { graph: NodeGraph; revision: string } | null) => void;
  onMonitorDiagnostics?: (items: NodeGraphDiagnostic[]) => void;
  onNoticesChange?: (notices: { text: string; level: UiMessageLevel }[]) => void;
  onOpenPanel?: (name: 'logs') => void;
  toolbarHost?: HTMLElement | null;
  onStopIntent?: (runId: string | null) => void;
  onStopOutcome?: (feedback: { text: string; alert: boolean }, terminalRun?: string | null) => void;
}
type InspectorTarget = 'none' | 'package' | 'type' | 'node' | 'edge' | 'multi';
interface FlowData {
  connectedOutputs?: string[];
  entry: GraphNode;
  compatibleHandles?: ReadonlySet<string>;
  error: boolean;
  mirrored: boolean;
  lang: Language;
  dataTypes: DataTypeDefinition[];
  currentRun?: boolean;
  runId?: string | null;
  activeRevision?: string | null;
  onSelect?: (path: string) => void;
}
const COPY = {
  en: {
    title: 'Node graph',
    connect: 'Connect to local IsOS',
    add: 'Add node',
    refresh: 'Refresh',
    validate: 'Check graph',
    apply: 'Apply graph',
    saved: 'Graph file applied and core configuration generated. Restart to use this revision.',
    valid: 'Graph is valid.',
    dirty: 'Unsaved changes',
    clean: 'Saved',
    catalog: 'Node library',
    inspector: 'Node configuration',
    diagnostics: 'Diagnostics',
    noSelection: 'Select a node to edit it.',
    selectedCount: 'nodes selected',
    noNodes: 'Add a registered definition to start.',
    id: 'Node ID',
    label: 'Label',
    description: 'Description',
    settings: 'Settings',
    gui: 'Show package service window when available',
    remove: 'Remove node',
    capabilities: 'Capabilities',
    source: 'Source',
    target: 'Target',
    duplicate: 'Node ID already exists or is invalid.',
    port: 'Connect matching typed ports by dragging from an output to an input.',
    robot: 'Robot',
    name: 'Name',
    lifecycle: 'Lifecycle',
    type: 'Type',
    disconnected: 'IsOS node graph API is unavailable.',
    stale: 'Graph changed on the server. Refresh and retry.',
    discard: 'Discard unsaved changes?',
    choose: 'Choose a definition',
    undo: 'Undo',
    redo: 'Redo',
    disconnect: 'Disconnect line',
    hint: 'Drag with the left button to select nodes. Drag with the middle button to pan while Graph has keyboard focus. Delete removes selected nodes.',
    savedRevision: 'Saved',
    activeRevision: 'Active',
  },
  cn: {
    title: '节点图',
    connect: '连接本机 IsOS',
    add: '添加节点',
    refresh: '刷新',
    validate: '检查节点图',
    apply: '应用节点图',
    saved: '图库文件已应用，核心配置已生成。重启后使用此修订。',
    valid: '节点图有效。',
    dirty: '未保存更改',
    clean: '已保存',
    catalog: '节点库',
    inspector: '节点配置',
    diagnostics: '诊断',
    noSelection: '选择节点后编辑配置。',
    selectedCount: '个节点已选中',
    noNodes: '添加已注册的定义以开始。',
    id: '节点 ID',
    label: '标签',
    description: '描述',
    settings: '设置',
    gui: '可用时显示软件包服务窗口',
    remove: '删除节点',
    capabilities: '能力',
    source: '来源',
    target: '目标',
    duplicate: '节点 ID 已存在或无效。',
    port: '从输出端口拖到类型相同的输入端口以连接。',
    robot: '机器人',
    name: '名称',
    lifecycle: '生命周期',
    type: '类型',
    disconnected: 'IsOS 节点图 API 不可用。',
    stale: '服务器上的图已更改。刷新后重试。',
    discard: '放弃未保存的更改？',
    choose: '选择定义',
    undo: '撤销',
    redo: '重做',
    disconnect: '断开连线',
    hint: '左键拖动框选节点。图层拥有键盘焦点时，中键拖动可平移。Delete 删除选中节点。',
    savedRevision: '已保存',
    activeRevision: '运行中',
  },
} as const;

const PROCESS_LABELS = {
  en: {
    setup: 'Setup server',
    'ei-runtime': 'EI runtime',
    'eos-runtime': 'EOS runtime',
    'mock-runtime': 'Mock runtime',
    'package-worker': 'Package worker',
    queued: 'Queued',
    starting: 'Starting',
    ready: 'Ready',
    failed: 'Failed',
    exited: 'Exited',
    stopped: 'Stopped',
  },
  cn: {
    setup: '设置服务器',
    'ei-runtime': 'EI 运行进程',
    'eos-runtime': 'EOS 运行进程',
    'mock-runtime': '模拟运行进程',
    'package-worker': '软件包工作进程',
    queued: '排队中',
    starting: '正在启动',
    ready: '就绪',
    failed: '失败',
    exited: '已退出',
    stopped: '已停止',
  },
} as const;

function processLabel(id: string, lang: Language): string {
  const labels = PROCESS_LABELS[lang];
  if (Object.prototype.hasOwnProperty.call(labels, id)) return labels[id as keyof typeof labels];
  if (id.startsWith('dispatcher:'))
    return `${lang === 'cn' ? '调度器' : 'Dispatcher'} ${id.slice('dispatcher:'.length)}`;
  return id;
}

function HistoryArrow({ redo = false }: { redo?: boolean }): React.ReactElement {
  return (
    <svg
      width="18"
      height="18"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path
        d="M9 5 4 10l5 5M4 10h10a5 5 0 0 1 0 10h-3"
        transform={redo ? 'translate(24 0) scale(-1 1)' : undefined}
      />
    </svg>
  );
}

type ReadinessCheck = 'checking' | 'unavailable' | 'complete';

export function CoreStatusBadge({
  name,
  core,
  health,
  identity,
  readinessCheck,
  lang,
}: {
  identity?: CoreSetupIdentity;
  readinessCheck?: ReadinessCheck;
  name: 'EI' | 'EOS';
  core?: CoreReadinessEntry;
  health?: SystemHealth | null;
  lang: Language;
}): React.ReactElement {
  const owners = health?.owners.filter((owner) => owner.core === name.toLowerCase());
  const liveState = owners
    ? !owners.length ||
      owners.some((owner) => ['unavailable', 'failed', 'exited', 'degraded'].includes(owner.state))
      ? 'unavailable'
      : owners.some((owner) => owner.state === 'starting')
        ? 'starting'
        : owners.some((owner) => owner.state === 'running' || owner.state === 'ready')
          ? 'running'
          : 'idle'
    : null;
  const state =
    liveState ??
    (!core ? 'unknown' : core.enabled === false ? 'disabled' : core.ready ? 'ready' : 'attention');
  const labels =
    lang === 'cn'
      ? {
          starting: '正在启动',
          idle: '空闲',
          unavailable: '不可用',
          ready: '就绪',
          attention: '需处理',
          disabled: '未启用',
          unknown: '未知',
          running: '运行中',
          stopped: '已停止',
          path: '程序路径',
          version: '版本',
          reason: '原因',
          action: '建议',
        }
      : {
          starting: 'Starting',
          idle: 'Idle',
          unavailable: 'Unavailable',
          ready: 'Ready',
          attention: 'Attention',
          disabled: 'Disabled',
          unknown: 'Unknown',
          running: 'Running',
          stopped: 'Stopped',
          path: 'Binary path',
          version: 'Version',
          reason: 'Reason',
          action: 'Action',
        };
  const processes = owners?.flatMap((owner) => owner.processes ?? []) ?? [];
  const runtime = processes.filter(
    (process) => process.id !== 'setup' && process.state !== 'stopped',
  );
  const targets = runtime.length ? runtime : processes.filter((process) => process.id === 'setup');
  const current =
    owners
      ?.map((owner) => owner.processes?.find((process) => process.id === owner.current_process))
      .find(Boolean) ??
    targets.find((process) => process.state === 'starting') ??
    (state === 'starting' ? targets.find((process) => process.state === 'queued') : undefined) ??
    targets.find((process) => process.state === 'failed' || process.state === 'exited');
  const checkingText = lang === 'cn' ? '正在检查部署就绪状态' : 'Checking deployment readiness';
  const unavailableText = lang === 'cn' ? '无法检查部署就绪状态' : 'Readiness check unavailable';
  const readinessText =
    readinessCheck === 'checking'
      ? checkingText
      : readinessCheck === 'unavailable'
        ? unavailableText
        : core
          ? labels[core.enabled === false ? 'disabled' : core.ready ? 'ready' : 'attention']
          : null;
  let statusText: string = labels[state];
  if (current) {
    statusText = `${PROCESS_LABELS[lang][current.state]} · ${processLabel(current.id, lang)}`;
  } else if (state === 'idle' || state === 'unknown') {
    if (readinessCheck !== 'complete' && readinessText) statusText = readinessText;
    else if (core?.reason) statusText = labels.attention;
  }
  const identityPlaceholder = identity || core ? '—' : lang === 'cn' ? '正在获取' : 'Loading…';
  const hasLaunchTargets =
    targets.length > 0 &&
    !(
      state === 'starting' &&
      !runtime.length &&
      targets.every((process) => process.state === 'ready')
    );
  const percent = hasLaunchTargets
    ? Math.min(
        state === 'starting' || state === 'unavailable' ? 99 : 100,
        Math.floor(
          (100 * targets.filter((process) => process.state === 'ready').length) / targets.length,
        ),
      )
    : 0;
  const hoverTimer = useRef<number>();
  const [hover, setHover] = useState(false);
  const [pinned, setPinned] = useState(false);
  const cancelHover = (): void => {
    window.clearTimeout(hoverTimer.current);
    setHover(false);
  };
  useEffect(() => () => window.clearTimeout(hoverTimer.current), []);
  return (
    <details
      open={hover || pinned}
      onPointerEnter={(event) => {
        if (event.pointerType === 'mouse')
          hoverTimer.current = window.setTimeout(() => setHover(true), 500);
      }}
      onPointerLeave={cancelHover}
      onFocus={(event) => {
        if (event.target.matches(':focus-visible')) setHover(true);
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) cancelHover();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          cancelHover();
          setPinned(false);
        }
      }}
      className={`node-graph-core-status node-graph-core-status--${state}`}
    >
      <summary
        aria-label={`${name}: ${statusText}`}
        onClick={(event) => {
          event.preventDefault();
          cancelHover();
          setPinned(!pinned);
        }}
      >
        <span className="node-graph-core-status__dot" aria-hidden="true" />
        <strong>{name}</strong>
      </summary>
      <div className="node-graph-core-status__detail" role="note">
        <strong>
          {name} · {statusText}
        </strong>
        <p>
          {labels[state]}
          {!liveState && (
            <> · {core ? (core.running ? labels.running : labels.stopped) : labels.unknown}</>
          )}
        </p>
        {(runtime.length > 0 || state === 'starting') && targets.length > 0 && (
          <span className="node-graph-core-status__progress">
            <progress
              value={percent}
              max={100}
              aria-label={lang === 'cn' ? `${name} 启动进度` : `${name} launch progress`}
            />
            {percent}%
          </span>
        )}
        {owners
          ?.filter((owner) => owner.reason)
          .map((owner, index) => (
            <p key={index}>
              {labels.reason}: {owner.reason}
            </p>
          ))}
        {owners?.map(
          (owner, index) =>
            !!owner.processes?.length && (
              <div className="node-graph-core-status__processes" key={owner.id ?? index}>
                <strong>
                  {lang === 'cn' ? '进程和托管节点' : 'Processes and hosted nodes'}
                  {owners.length > 1 && owner.id ? ` · ${owner.id}` : ''}
                </strong>
                <ul>
                  {owner.processes.map((process) => (
                    <li key={process.id}>
                      <span>
                        {processLabel(process.id, lang)}
                        {process.pid ? ` · PID ${process.pid}` : ''}
                      </span>
                      <span>{PROCESS_LABELS[lang][process.state] ?? process.state}</span>
                    </li>
                  ))}
                </ul>
              </div>
            ),
        )}
        {readinessText && <p role="status">{readinessText}</p>}
        <p>
          {labels.version}: {core?.version ?? identity?.version ?? identityPlaceholder}
        </p>
        <p>
          {labels.path}: <code>{core?.path ?? identity?.path ?? identityPlaceholder}</code>
        </p>
        {!core?.version && identity?.reason && (
          <p>
            {labels.reason}: {identity.reason}
          </p>
        )}
        {core?.reason && (
          <p>
            {labels.reason}:{' '}
            {core.reason === 'pending_apply'
              ? lang === 'cn'
                ? '图库文件已保存，等待应用以更新部署配置'
                : 'Graph file saved; Apply to update deployment configuration'
              : core.reason}
          </p>
        )}
        {core?.action && (
          <p>
            {labels.action}: {core.action}
          </p>
        )}
      </div>
    </details>
  );
}

function MissingEndpointNotice({
  entry,
  lang,
}: {
  entry: GraphNode;
  lang: Language;
}): React.ReactElement | null {
  if (!entry.definition || !Array.isArray(entry.node.debug_endpoints)) return null;
  const missing = entry.node.debug_endpoints.filter(
    (name) => !entry.definition?.endpoints?.some((endpoint) => endpoint.name === name),
  );
  if (!missing.length) return null;
  return (
    <p className="node-graph-card__endpoint-warning" role="alert">
      {lang === 'cn'
        ? '所选定义缺少图中启用的端点'
        : 'Selected definition lacks endpoints enabled in the graph'}{' '}
      · <code>{missing.join(', ')}</code>
    </p>
  );
}

function NodeEndpointDetails({
  entry,
  lang,
}: {
  entry: GraphNode;
  lang: Language;
}): React.ReactElement | null {
  const definition = entry.definition;
  if (!definition?.endpoints?.length) return null;
  const cn = lang === 'cn';
  const debugEndpoints = entry.node.debug_endpoints;
  return (
    <section className="node-graph-port-details">
      <h4>{cn ? '服务与动作端点' : 'Service and action endpoints'}</h4>
      <ul>
        {definition.endpoints.map((endpoint) => {
          const service = endpoint.role === 'service';
          const fields = [
            {
              name: endpoint.input,
              ports: definition.inputs,
              label: service ? (cn ? '请求' : 'Request') : cn ? '目标' : 'Goal',
            },
            {
              name: endpoint.output,
              ports: definition.outputs,
              label: service ? (cn ? '应答' : 'Reply') : cn ? '结果' : 'Result',
            },
            { name: endpoint.feedback, ports: definition.outputs, label: cn ? '反馈' : 'Feedback' },
          ];
          const optedIn = Array.isArray(debugEndpoints) && debugEndpoints.includes(endpoint.name);
          return (
            <li key={endpoint.name}>
              <strong>{service ? (cn ? '服务' : 'Service') : cn ? '动作' : 'Action'}</strong>{' '}
              <code>{endpoint.name}</code>
              <ul>
                {fields.map(
                  ({ name, ports, label }) =>
                    name && (
                      <li key={label}>
                        {label} <code>{name}</code> ·{' '}
                        {ports.find((port) => port.name === name)?.data_type ??
                          (cn ? '端口不可用' : 'Port unavailable')}
                      </li>
                    ),
                )}
              </ul>
              <small>
                {optedIn
                  ? cn
                    ? '图已允许调试 · 由归属方准入'
                    : 'Debug enabled in graph · subject to owner admission'
                  : cn
                    ? '图未开启调试'
                    : 'Debug disabled in graph'}
              </small>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function NodeEndpointAvailability({
  path,
  runId,
  revision,
  lang,
}: {
  path: string;
  runId: string;
  revision: string;
  lang: Language;
}): React.ReactElement {
  const [reply, setReply] = useState<Awaited<ReturnType<typeof getNodeDebugCapabilities>>>();
  const [state, setState] = useState<'idle' | 'pending' | 'error'>('idle');
  const pending = useRef<AbortController>();
  const cn = lang === 'cn';
  useEffect(() => () => pending.current?.abort(), []);
  async function check(): Promise<void> {
    const controller = new AbortController();
    pending.current = controller;
    setState('pending');
    setReply(undefined);
    try {
      const operations = await getNodeDebugCapabilities(path, runId, revision, controller.signal);
      if (controller.signal.aborted) return;
      setReply(operations);
      setState('idle');
    } catch {
      if (!controller.signal.aborted) setState('error');
    }
  }
  return (
    <div>
      <button type="button" onClick={() => void check()} disabled={state === 'pending'}>
        {cn ? '检查实时调试可用性' : 'Check live debug availability'}
      </button>
      {state === 'pending' && <p role="status">{cn ? '正在检查' : 'Checking availability'}</p>}
      {state === 'error' && (
        <p role="alert">
          {cn
            ? '无法获取当前运行的调试可用性'
            : 'Debug availability could not be verified for the current run'}
        </p>
      )}
      {reply && (
        <ul>
          {reply.map((operation) => (
            <li key={JSON.stringify([operation.role, operation.name, operation.op])}>
              <code>
                {operation.name} · {operation.op}
              </code>{' '}
              ·{' '}
              {operation.available
                ? cn
                  ? '检查时可用'
                  : 'Available when checked'
                : cn
                  ? '不可用'
                  : 'Unavailable'}
              {operation.reason && (
                <>
                  {' '}
                  · <code>{operation.reason}</code>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function NodeIdentity({ entry, lang }: { entry: GraphNode; lang: Language }): React.ReactElement {
  return (
    <dl className="node-graph-identity">
      <dt>{lang === 'cn' ? '节点路径' : 'Node path'}</dt>
      <dd>
        <code>{entry.path}</code>
      </dd>
      <dt>{lang === 'cn' ? '节点类型' : 'Node type'}</dt>
      <dd>
        <code>{entry.node.node_type}</code>
      </dd>
    </dl>
  );
}

export function FlowNode({ id, data, selected }: NodeProps<FlowData>): React.ReactElement {
  const { entry } = data;
  const updateNodeInternals = useUpdateNodeInternals();
  useLayoutEffect(() => {
    updateNodeInternals(id);
  }, [id, data.mirrored, entry.definition, data.connectedOutputs, updateNodeInternals]);
  const [open, setOpen] = useState(false);
  const [pendingEvent, setPendingEvent] = useState<string | null>(null);
  const [lastEventId, setLastEventId] = useState<string | null>(null);
  const [eventResult, setEventResult] = useState<ButtonActivationResult | null>(null);
  const [eventError, setEventError] = useState('');
  const [eventUncertain, setEventUncertain] = useState(false);
  const [submittedFence, setSubmittedFence] = useState<string | null>(null);
  const eventPollAbort = useRef<AbortController | null>(null);
  const [location, setLocation] = useState({ left: 8, top: 8 });
  const hideTimer = useRef<number | null>(null);
  const hoverTimer = useRef<number | null>(null);
  const pointerFocus = useRef(false);
  const cardRef = useRef<HTMLElement | null>(null);
  const currentFence =
    data.currentRun && data.runId && data.activeRevision
      ? `${data.runId}:${data.activeRevision}`
      : null;
  const currentFenceRef = useRef(currentFence);
  currentFenceRef.current = currentFence;
  const place = (x: number, y: number): void =>
    setLocation(clampInfoCard(x + 16, y + 16, 340, 340, window.innerWidth, window.innerHeight));
  const cancelHover = (): void => {
    if (hoverTimer.current !== null) {
      window.clearTimeout(hoverTimer.current);
      hoverTimer.current = null;
    }
  };
  const show = (x: number, y: number): void => {
    cancelHover();
    if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
    place(x, y);
    setOpen(true);
  };
  const showAfterPause = (x: number, y: number): void => {
    if (open || pointerFocus.current) return;
    cancelHover();
    hoverTimer.current = window.setTimeout(() => show(x, y), 550);
  };
  const hideSoon = (): void => {
    cancelHover();
    hideTimer.current = window.setTimeout(() => setOpen(false), 120);
  };
  useEffect(
    () => () => {
      cancelHover();
      if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
    },
    [],
  );
  useEffect(() => () => eventPollAbort.current?.abort(), []);
  useEffect(() => {
    if (!open) return;
    const clamp = (): void =>
      setLocation((value) =>
        clampInfoCard(value.left, value.top, 340, 340, window.innerWidth, window.innerHeight),
      );
    window.addEventListener('resize', clamp);
    return () => window.removeEventListener('resize', clamp);
  }, [open]);
  const labels =
    data.lang === 'cn'
      ? {
          info: '节点信息',
          type: '定义说明',
          instance: '实例描述',
          input: '输入',
          output: '输出',
          missing: '目录无描述',
          close: '关闭',
        }
      : {
          info: 'Node information',
          type: 'Definition description',
          instance: 'Instance description',
          input: 'Inputs',
          output: 'Outputs',
          missing: 'No catalog description',
          close: 'Close',
        };
  const component = entry.node.package ? undefined : workbenchComponent(entry.definition);
  const buttonNode = component === 'button';
  const activate = async (): Promise<void> => {
    if (!buttonNode || !data.currentRun || !data.runId || !data.activeRevision || pendingEvent)
      return;
    let eventId: string;
    try {
      eventId = newEventId();
    } catch {
      setEventError(data.lang === 'cn' ? '无法分配事件 ID。' : 'Could not allocate an event ID.');
      return;
    }
    const fence = `${data.runId}:${data.activeRevision}`;
    const query = {
      schema_version: '0.2.0' as const,
      source_node: entry.path,
      run_id: data.runId,
      active_revision: data.activeRevision,
      event_id: eventId,
    };
    const controller = new AbortController();
    eventPollAbort.current = controller;
    setSubmittedFence(fence);
    setPendingEvent(eventId);
    setLastEventId(eventId);
    setEventResult(null);
    setEventError('');
    setEventUncertain(false);
    try {
      let result = await sendButtonActivation({
        schema_version: '0.2.0',
        source_node: entry.path,
        output: 'activation',
        data_type: 'button_activation@v0.2',
        run_id: data.runId,
        active_revision: data.activeRevision,
        payload: { event_id: eventId, kind: 'activate' },
      });
      if (currentFenceRef.current === fence) {
        setEventResult(result);
        if (result.status === 'outcome_unknown') setEventUncertain(true);
      } else {
        setEventError(
          data.lang === 'cn'
            ? '运行已改变；旧结果仅用于排查。'
            : 'Run changed; the prior result is stale.',
        );
      }
      for (
        let attempt = 0;
        attempt < 100 &&
        ['accepted', 'running'].includes(result.status) &&
        currentFenceRef.current === fence &&
        !controller.signal.aborted;
        attempt += 1
      ) {
        await new Promise<void>((resolve) => window.setTimeout(resolve, 300));
        if (controller.signal.aborted || currentFenceRef.current !== fence) break;
        try {
          result = await getButtonActivationResult(query, controller.signal);
          if (currentFenceRef.current === fence) setEventResult(result);
          if (result.status === 'outcome_unknown') setEventUncertain(true);
        } catch (error) {
          if (error instanceof IsosApiError && error.status < 500) throw error;
        }
      }
      if (
        ['accepted', 'running'].includes(result.status) &&
        !controller.signal.aborted &&
        currentFenceRef.current === fence
      ) {
        setEventUncertain(true);
        setEventError(
          data.lang === 'cn'
            ? '结果仍在处理中；请用同一事件 ID 查询。'
            : 'Result still pending; query with the same event ID.',
        );
      }
    } catch (error) {
      if (controller.signal.aborted) return;
      const uncertain = !(
        error instanceof IsosApiError &&
        error.status < 500 &&
        error.code !== 'owner_outcome_unknown'
      );
      if (uncertain && currentFenceRef.current === fence) {
        for (
          let attempt = 0;
          attempt < 100 && !controller.signal.aborted && currentFenceRef.current === fence;
          attempt += 1
        ) {
          try {
            const result = await getButtonActivationResult(query, controller.signal);
            setEventResult(result);
            if (result.status === 'outcome_unknown') setEventUncertain(true);
            if (!['accepted', 'running'].includes(result.status)) return;
          } catch (resultError) {
            if (resultError instanceof IsosApiError && resultError.status === 409) break;
          }
          await new Promise<void>((resolve) => window.setTimeout(resolve, 300));
        }
      }
      setEventUncertain(uncertain);
      setEventError(error instanceof Error ? error.message : String(error));
    } finally {
      eventPollAbort.current = null;
      setPendingEvent(null);
    }
  };
  return (
    <div
      className={`canvas-card node-graph-card${data.compatibleHandles?.size ? ' node-graph-card--compatible' : ''}${selected ? ' node-graph-card--selected' : ''}${data.error ? ' node-graph-card--error' : ''}${data.mirrored ? ' node-graph-card--mirrored' : ''}`}
      style={nodeVisualStyle(entry.definition) as React.CSSProperties}
      tabIndex={0}
      role="group"
      aria-label={`${entry.node.label || entry.node.id}: ${entry.path}. ${entry.node.node_type}. ${data.lang === 'cn' ? '按 Enter 编辑' : 'Press Enter to edit'}`}
      onMouseEnter={(event) => {
        if (!(event.target as Element).closest('.graph-port-handle'))
          showAfterPause(event.clientX, event.clientY);
      }}
      onMouseMove={(event) => {
        if (
          (event.target as Element).closest('.graph-port-handle') ||
          data.compatibleHandles?.size
        ) {
          cancelHover();
          setOpen(false);
        } else showAfterPause(event.clientX, event.clientY);
      }}
      onMouseLeave={() => {
        pointerFocus.current = false;
        hideSoon();
      }}
      onPointerDown={() => {
        pointerFocus.current = true;
        cancelHover();
        setOpen(false);
      }}
      onPointerUp={() => {
        pointerFocus.current = false;
      }}
      onPointerCancel={() => {
        pointerFocus.current = false;
      }}
      onFocus={(event) => {
        if (pointerFocus.current || event.target !== event.currentTarget) return;
        const bounds = event.currentTarget.getBoundingClientRect();
        show(bounds.right, bounds.top);
      }}
      onBlur={(event) => {
        if (!cardRef.current?.contains(event.relatedTarget as globalThis.Node)) hideSoon();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          setOpen(false);
          event.stopPropagation();
        } else if (
          event.target === event.currentTarget &&
          (event.key === 'Enter' || event.key === ' ')
        ) {
          event.preventDefault();
          event.stopPropagation();
          setOpen(false);
          data.onSelect?.(entry.path);
        }
      }}
    >
      <div className="node-graph-card__body">
        <code className="node-graph-card__path">
          {entry.node.node_type.replace(/^[^@]+/, (catalog) => catalog.split('.').join(' > '))}
        </code>
        <strong>{entry.node.id}</strong>
        <MissingEndpointNotice entry={entry} lang={data.lang} />
        {buttonNode && (
          <div className="node-graph-card__actions nodrag nowheel">
            <small className="node-graph-card__command-route">
              {data.lang === 'cn' ? 'IsOS → EI · 激活事件' : 'IsOS → EI · activation event'}
            </small>
            <button
              type="button"
              disabled={!data.currentRun || !!pendingEvent}
              onPointerDown={(event) => event.stopPropagation()}
              onClick={(event) => {
                event.stopPropagation();
                void activate();
              }}
            >
              {pendingEvent
                ? data.lang === 'cn'
                  ? '发送中…'
                  : 'Sending…'
                : data.lang === 'cn'
                  ? '触发'
                  : 'Activate'}
            </button>
          </div>
        )}
        {buttonNode && (eventResult || eventError) && (
          <small
            className="node-graph-card__result"
            role={
              eventError || eventUncertain || submittedFence !== currentFence ? 'alert' : 'status'
            }
          >
            {lastEventId && <code>{lastEventId}</code>} ·{' '}
            {submittedFence !== currentFence
              ? data.lang === 'cn'
                ? '旧运行的结果；当前状态已改变'
                : 'Prior run result; current state changed'
              : eventError
                ? `${eventUncertain ? (data.lang === 'cn' ? '结果不确定；请勿自动重试' : 'Outcome uncertain; do not retry automatically') : ''} · ${eventError}`
                : eventResult
                  ? `${eventResult.status}${eventResult.joint_positions_rad ? ` · ${eventResult.joint_positions_rad.join(', ')} rad` : ''}${eventUncertain ? (data.lang === 'cn' ? ' · 结果不确定；请勿自动重试' : ' · Outcome uncertain; do not retry automatically') : ''}`
                  : ''}
          </small>
        )}
        <div className="node-graph-card__badges">
          {entry.node.label && entry.node.label !== entry.node.id && (
            <span>{entry.node.label}</span>
          )}
          {entry.definition?.kind && <span>{entry.definition.kind}</span>}
          {entry.node.package && (
            <span>
              {entry.node.package.id}@{entry.node.package.version}
            </span>
          )}
        </div>
      </div>
      <GraphPorts
        connectedOutputs={data.connectedOutputs}
        compatibleHandles={data.compatibleHandles}
        entry={entry}
        mirrored={data.mirrored}
        lang={data.lang}
      />
      {open &&
        createPortal(
          <aside
            ref={cardRef}
            className="node-graph-info-card nodrag nowheel"
            role="note"
            aria-label={`${labels.info}: ${entry.node.label || entry.node.id}`}
            style={location}
            onMouseEnter={(event) => {
              event.stopPropagation();
              if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
            }}
            onMouseLeave={(event) => {
              event.stopPropagation();
              hideSoon();
            }}
            onPointerDown={(event) => event.stopPropagation()}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                setOpen(false);
                event.stopPropagation();
              }
            }}
          >
            <button
              type="button"
              className="icon-only"
              onClick={() => setOpen(false)}
              aria-label={labels.close}
            >
              ×
            </button>
            <h3>{entry.node.label || entry.node.id}</h3>
            <NodeIdentity entry={entry} lang={data.lang} />
            <p>
              <strong>{labels.type}:</strong> {entry.definition?.description || labels.missing}
            </p>
            <p>
              <strong>{labels.instance}:</strong> {entry.node.description || '—'}
            </p>
            <NodeEndpointDetails entry={entry} lang={data.lang} />
            {(
              [
                ['input', entry.definition?.inputs],
                ['output', entry.definition?.outputs],
              ] as const
            ).map(([direction, ports]) => (
              <section key={direction}>
                <h4>{labels[direction]}</h4>
                <ul>
                  {ports?.map((port) => {
                    const payload = data.dataTypes.find((item) => item.id === port.data_type);
                    const schema = payload?.schema;
                    const units = [
                      ...new Set(
                        Object.values(schema?.properties || {})
                          .map((field) => field['x-unit'])
                          .filter(Boolean),
                      ),
                    ];
                    return (
                      <li key={port.name}>
                        <code>{port.name}</code> ·{' '}
                        {portLabel(entry.definition!, direction, port, data.lang)} ·{' '}
                        {port.data_type}
                        {units.length ? ` · ${units.join(', ')}` : ''}
                        {port.description ? ` · ${port.description}` : ''}
                        {port.transport ? ` · ${port.transport}` : ''}
                        {port.delivery_mode ? ` · ${port.delivery_mode}` : ''}
                        {port.contract
                          ? ` · ${port.contract.owner}/${port.contract.id}@${port.contract.version}`
                          : ' · static declaration'}
                        {payload
                          ? ` · ${payload.codec} · ${payload.media_type} · ${payload.max_payload_bytes} bytes · fields: ${Object.keys(schema?.properties || {}).join(', ') || '—'}`
                          : ''}
                      </li>
                    );
                  })}
                </ul>
              </section>
            ))}
          </aside>,
          document.body,
        )}
    </div>
  );
}
const nodeTypes = { profile: FlowNode, via: GraphVia };
export function EdgeIdlPanel({
  edge,
  entries,
  dataTypes = [],
  diagnostics,
  validated,
  processStatus,
  lang,
}: {
  edge: Edge;
  entries: GraphNode[];
  dataTypes?: DataTypeDefinition[];
  diagnostics: NodeGraphDiagnostic[];
  validated: boolean;
  processStatus: ProcessStatus | null;
  lang: Language;
}): React.ReactElement {
  const { sourceType, targetType, sourcePort, targetPort, sourceIdl } = edgeContracts(
    entries,
    edge,
    dataTypes,
  );
  const binding = entries.find((item) => sameNodePath(item.path, edge.target))?.node.inputs?.[
    String(edge.targetHandle).replace(/^in:/, '')
  ];
  const desired = binding ? portInput(binding).desired_rate_hz : undefined;
  const declaration =
    sourcePort?.delivery_mode === 'declaration' && targetPort?.delivery_mode === 'declaration';
  const protocol = sourcePort?.contract;
  const units = [
    ...new Set(
      Object.values(sourceIdl?.schema?.properties || {})
        .map((field) => field['x-unit'])
        .filter(Boolean),
    ),
  ];
  const issues = validated
    ? edgeInputDiagnostics(
        { ...edge, inputIndex: edge.data?.inputIndex, inputCount: edge.data?.inputCount },
        diagnostics,
      )
    : [];
  return (
    <article className="node-graph-edge-idl workbench-article">
      <header className="workbench-article__intro">
        <h1>
          {declaration
            ? lang === 'cn'
              ? '静态拓扑连接'
              : 'Static topology link'
            : lang === 'cn'
              ? '实时数据连接'
              : 'Live data connection'}
        </h1>
        <p>
          <code>
            {edge.source}.{sourcePort?.name || '—'}
          </code>{' '}
          →{' '}
          <code>
            {edge.target}.{targetPort?.name || '—'}
          </code>
        </p>
      </header>
      <section className="workbench-article__group">
        {declaration ? (
          <p>
            {lang === 'cn'
              ? '此连接只声明节点顺序，不传输数据。'
              : 'This link declares node order and carries no data.'}
          </p>
        ) : (
          <>
            <p>
              {lang === 'cn' ? '通道' : 'Channel'}: {sourcePort?.transport || '—'} ·{' '}
              {lang === 'cn' ? '传送方式' : 'Delivery'}: {sourcePort?.delivery_mode || '—'}
            </p>
            <p>
              {lang === 'cn' ? '源官方频率' : 'Official source frequency'}:{' '}
              {typeof sourcePort?.frequency_hz === 'number' ? `${sourcePort.frequency_hz} Hz` : '—'}
            </p>
            <p>
              {lang === 'cn' ? '目标输入期望范围' : 'Destination input desired range'}:{' '}
              {desired?.min ?? '—'}–{desired?.max ?? '—'} Hz
            </p>
            <p>
              {lang === 'cn' ? '协议' : 'Protocol'}:{' '}
              {protocol ? `${protocol.owner}/${protocol.id}@${protocol.version}` : '—'}
            </p>
            <p>
              {lang === 'cn' ? '数据类型' : 'Payload type'}: {sourceType || '—'}
              {units.length ? ` · ${units.join(', ')}` : ''}
            </p>
            {sourceIdl && (
              <p>
                {sourceIdl.codec} · {sourceIdl.media_type} · {sourceIdl.max_payload_bytes} bytes ·{' '}
                {lang === 'cn' ? '字段' : 'Fields'}:{' '}
                {Object.keys(sourceIdl.schema?.properties || {}).join(', ') || '—'}
              </p>
            )}
          </>
        )}
        {sourceType !== targetType && (
          <p role="alert">{lang === 'cn' ? '载荷类型不匹配。' : 'Payload types do not match.'}</p>
        )}
        {issues.map((issue, index) => (
          <p role="alert" key={index}>
            {issue.message}
          </p>
        ))}
        <p>
          {lang === 'cn' ? '部署状态' : 'Deployment state'}: {processStatus?.state || '—'}
        </p>
      </section>
    </article>
  );
}

export function settingValue(value: unknown, dataType: string): string {
  if (dataType === 'endpoint') return JSON.stringify(value ?? null, null, 2);
  if (dataType === 'string_array') return Array.isArray(value) ? value.join('\n') : '';
  if (
    dataType === 'string_table' ||
    dataType === 'array' ||
    dataType === 'object_array' ||
    dataType === 'object'
  )
    return JSON.stringify(
      value ?? (['array', 'object_array'].includes(dataType) ? [] : {}),
      null,
      2,
    );
  return value === undefined || value === null ? '' : String(value);
}
export function parseSetting(raw: string, dataType: string): unknown {
  if (dataType === 'boolean') {
    if (raw !== 'true' && raw !== 'false') throw new Error('Expected true or false.');
    return raw === 'true';
  }
  if (dataType === 'array' || dataType === 'object_array' || dataType === 'object') {
    const parsed: unknown = JSON.parse(raw);
    if (
      ['array', 'object_array'].includes(dataType)
        ? !Array.isArray(parsed) ||
          (dataType === 'object_array' &&
            parsed.some(
              (item: unknown) => !item || Array.isArray(item) || typeof item !== 'object',
            ))
        : !parsed || Array.isArray(parsed) || typeof parsed !== 'object'
    )
      throw new Error(`Expected a JSON ${dataType}.`);
    return parsed;
  }
  if (dataType === 'string_array')
    return raw
      .split('\n')
      .map((part) => part.trim())
      .filter(Boolean);
  if (dataType === 'string_table') {
    const parsed: unknown = JSON.parse(raw);
    if (
      !parsed ||
      Array.isArray(parsed) ||
      typeof parsed !== 'object' ||
      Object.values(parsed).some((value) => typeof value !== 'string')
    )
      throw new Error('Expected an object of strings.');
    return parsed;
  }
  if (dataType === 'positive_integer' || dataType === 'nonnegative_integer') {
    const number = Number(raw);
    if (
      !raw.trim() ||
      !Number.isSafeInteger(number) ||
      (dataType === 'positive_integer' ? number < 1 : number < 0)
    )
      throw new Error('Expected a valid integer.');
    return number;
  }
  if (dataType === 'positive_number') {
    const number = Number(raw);
    if (!raw.trim() || !Number.isFinite(number) || number <= 0)
      throw new Error('Expected a positive number.');
    return number;
  }
  if (dataType === 'number' || dataType === 'integer') {
    const number = Number(raw);
    if (
      !raw.trim() ||
      !Number.isFinite(number) ||
      (dataType === 'integer' && !Number.isSafeInteger(number))
    )
      throw new Error(`Expected a valid ${dataType}.`);
    return number;
  }
  return raw;
}

export function adapterSettingDataType(name: string): 'positive_number' | 'string' {
  return name === 'frequency_hz' ? 'positive_number' : 'string';
}

interface SettingEditorProps {
  name: string;
  dataType: string;
  required: boolean;
  value: unknown;
  onChange: (value: unknown) => void;
  description?: string;
  unit?: string;
  min?: number;
  max?: number;
  minItems?: number;
  maxItems?: number;
  itemsSchema?: Record<string, unknown>;
  choices?: string[];
  presentation?: StringPresentation;
  constraints?: StringConstraints;
  defaultValue?: unknown;
  lang?: Language;
}

export function SettingEditor({
  name,
  dataType,
  required,
  value,
  onChange,
  description,
  unit,
  min,
  max,
  minItems,
  maxItems,
  itemsSchema,
  choices,
  presentation,
  constraints,
  defaultValue,
  lang = 'en',
}: SettingEditorProps): React.ReactElement {
  const helpId = React.useId();
  const baseline = settingValue(value, dataType);
  const [draft, setDraft] = useState(baseline);
  const [error, setError] = useState('');
  useEffect(() => {
    setDraft(baseline);
    setError('');
  }, [value, baseline, dataType]);

  const reset = (): void => {
    onChange(undefined);
    setDraft('');
    setError('');
  };
  const commit = (): void => {
    if (draft === baseline) {
      setError('');
      return;
    }
    if (!draft.trim() && !required && !(dataType === 'string' && (presentation || constraints))) {
      reset();
      return;
    }
    try {
      const parsed = parseSetting(draft, dataType);
      const constraintError = stringConstraintError(parsed, constraints);
      if (constraintError) throw new Error(constraintError);
      if (
        typeof parsed === 'number' &&
        ((min !== undefined && parsed < min) || (max !== undefined && parsed > max))
      ) {
        throw new Error(`Expected ${min ?? '−∞'}…${max ?? '+∞'}.`);
      }
      if (
        Array.isArray(parsed) &&
        ((minItems !== undefined && parsed.length < minItems) ||
          (maxItems !== undefined && parsed.length > maxItems))
      ) {
        throw new Error(
          lang === 'cn'
            ? `条目数应为 ${minItems ?? 0}…${maxItems ?? '+∞'}。`
            : `Expected ${minItems ?? 0}…${maxItems ?? '+∞'} items.`,
        );
      }
      onChange(parsed);
      setError('');
    } catch (issue) {
      setError(issue instanceof Error ? issue.message : String(issue));
    }
  };

  const invalid = error || stringConstraintError(value, constraints);
  const effectiveChoices = choices;
  const multiline =
    dataType === 'string_array' || (dataType === 'string' && presentation?.widget === 'multiline');
  const decimal = dataType === 'positive_number' || dataType === 'number';
  const defaultRecord =
    defaultValue !== null && typeof defaultValue === 'object' && dataType !== 'string_array';
  const defaultText =
    defaultValue === null ? 'null' : defaultRecord ? '' : settingValue(defaultValue, dataType);
  const input = {
    'aria-describedby': helpId,
    'aria-invalid': !!invalid,
    placeholder: defaultValue === undefined ? presentation?.placeholder : defaultText,
    value: draft,
    onChange: (event: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
      setDraft(event.target.value),
    onBlur: commit,
  };
  const cn = lang === 'cn';
  const resetLabel =
    defaultValue !== undefined ? (cn ? '重置' : 'Reset') : cn ? '取消设置' : 'Unset';
  const canReset =
    dataType !== 'endpoint' &&
    !required &&
    (defaultValue !== undefined ||
      dataType === 'boolean' ||
      (dataType === 'string' && (presentation || constraints)));
  if (['string_table', 'array', 'object_array', 'object'].includes(dataType)) {
    const schema =
      dataType === 'string_table'
        ? { type: 'object', additionalProperties: { type: 'string' } }
        : dataType === 'object'
          ? { ...defaultSchema(defaultValue), type: 'object' }
          : {
              type: 'array',
              minItems,
              maxItems,
              items: itemsSchema ?? (dataType === 'object_array' ? { type: 'object' } : undefined),
            };
    return (
      <ValueEditor name={name} value={value} schema={schema} lang={lang} onChange={onChange} />
    );
  }
  return (
    <div className="node-graph-setting">
      {dataType === 'boolean' ? (
        <ToggleButton
          label={required ? name + ' *' : name}
          checked={(draft || settingValue(defaultValue, dataType)) === 'true'}
          aria-describedby={helpId}
          onChange={(checked) => {
            setDraft(String(checked));
            onChange(checked);
          }}
        />
      ) : (
        <label>
          <span>
            {name}
            {required ? ' *' : ''}
          </span>
          {dataType === 'endpoint' ? (
            <>
              <div aria-describedby={helpId}>
                <ConfigValues value={value} />
              </div>
              <small>
                {cn
                  ? '端点由归属方管理；请在归属方配置中修改。'
                  : 'Owner-managed endpoint; edit the owning configuration.'}
              </small>
            </>
          ) : effectiveChoices?.length ? (
            <select
              aria-describedby={helpId}
              value={draft}
              onChange={(event) => {
                const selected = event.target.value;
                if (selected === '') {
                  if (!required) reset();
                  return;
                }
                setDraft(selected);
                onChange(selected);
              }}
            >
              <option value="" disabled={required}>
                —
              </option>
              {!effectiveChoices.includes(draft) && draft && <option value={draft}>{draft}</option>}
              {effectiveChoices.map((choice) => (
                <option key={choice} value={choice}>
                  {choice}
                </option>
              ))}
            </select>
          ) : multiline ? (
            <textarea {...input} rows={presentation?.rows ?? 3} />
          ) : (
            <ControlInput
              {...input}
              type={dataType?.includes('integer') || decimal ? 'number' : 'text'}
              step={decimal ? 'any' : undefined}
              min={min}
              max={max}
              onKeyDown={(event) => {
                if (event.key === 'Enter') event.currentTarget.blur();
              }}
            />
          )}
        </label>
      )}
      {canReset && (
        <button type="button" aria-label={`${resetLabel} ${name}`} onClick={reset}>
          {resetLabel}
        </button>
      )}
      <small id={helpId} className="node-graph-setting__metadata">
        {defaultValue !== undefined && !defaultRecord && (
          <>
            {cn ? '默认值' : 'Default'} {defaultText} ·{' '}
          </>
        )}
        {dataType}
        {unit ? ` · ${unit}` : ''}
        {description ? ` · ${description}` : ''}
        {min !== undefined || max !== undefined ? ` · ${min ?? '−∞'}…${max ?? '+∞'}` : ''}
        {minItems !== undefined || maxItems !== undefined
          ? ` · ${minItems ?? 0}…${maxItems ?? '+∞'} ${cn ? '个条目' : 'items'}`
          : ''}
        {constraints?.min_length !== undefined || constraints?.max_length !== undefined
          ? ` · ${constraints.min_length ?? 0}…${constraints.max_length ?? '+∞'} ${cn ? '个 Unicode 码点' : 'Unicode code points'}`
          : ''}
      </small>
      {defaultRecord && (
        <div>
          <small>{cn ? '默认值' : 'Default'}</small>
          <ConfigValues value={defaultValue} />
        </div>
      )}
      {itemsSchema && (
        <details>
          <summary>{cn ? '条目约束' : 'Item constraints'}</summary>
          <ConfigValues value={itemsSchema} />
        </details>
      )}
      {invalid && (
        <small role="alert" className="node-graph-error">
          {invalid}
        </small>
      )}
    </div>
  );
}

function HardwareFields({
  node,
  path,
  definition,
  options,
  optionsCurrent = true,
  adapterPreviewAvailable = false,
  lang,
  onChange,
}: {
  node: NodeInstance;
  path: string;
  definition: NodeTypeDefinition;
  options: NodeOptions | null;
  optionsCurrent?: boolean;
  adapterPreviewAvailable?: boolean;
  lang: Language;
  onChange: (change: Partial<NodeInstance>) => void;
}): React.ReactElement {
  const adapter = node.adapter || { type: '', settings: {} };
  const adapterSettings = adapter.settings || {};
  const registryReference =
    typeof node.hardware_id === 'string' && adapterSettings.device_id === undefined
      ? node.hardware_id
      : undefined;
  const setAdapter = (key: string, value: unknown): void => {
    if (key === 'service_instance') {
      onChange({ adapter: { ...adapter, settings: { service_instance: value } } });
      return;
    }
    if (key === 'device_id') {
      const choice = settingOptionGroup(options, path, 'adapter.settings.device_id')?.options.find(
        (item) => item.value === value && item.available,
      );
      const profile = choice?.profile;
      if (profile && (!adapter.type || profile.adapter?.type === adapter.type)) {
        onChange({
          adapter: {
            ...adapter,
            ...profile.adapter,
            settings: {
              ...adapterSettings,
              ...profile.adapter?.settings,
              service_instance: adapterSettings.service_instance,
            },
          },
          frame_id: profile.frame_id,
          capabilities: profile.capabilities,
          health_timing: profile.health_timing,
          observation: profile.observation,
          movement: undefined,
          joint_names: undefined,
        });
        return;
      }
    }
    onChange({ adapter: { ...adapter, settings: { ...adapterSettings, [key]: value } } });
  };
  const adapterTypeGroup = settingOptionGroup(options, path, 'adapter.type');
  const adapterSettingGroups = (options?.setting_options || []).filter(
    (group) => group.node_path === path && group.setting.startsWith('adapter.settings.'),
  );
  const nodeCaptureSetting = definition.settings.some(
    (field) => field.name === 'capture_frequency_hz',
  );
  const adapterSettingNames = [
    ...new Set([
      ...Object.keys(adapterSettings).filter((key) => key !== 'socket_path'),
      ...adapterSettingGroups.map((group) => group.setting.slice('adapter.settings.'.length)),
      ...(adapter.package ? ['service_instance'] : []),
      ...(definition.kind === 'camera' && definition.package
        ? ['service_instance', 'device_id', 'frequency_hz']
        : []),
    ]),
  ]
    .filter(
      (key) =>
        (!registryReference || (key !== 'device_id' && key !== 'service_instance')) &&
        !(key === 'frequency_hz' && nodeCaptureSetting),
    )
    .sort();
  return (
    <div className="node-graph-hardware-fields">
      <h3>Adapter</h3>
      {registryReference && (
        <p>
          {lang === 'cn' ? '机器人硬件引用' : 'Robot hardware reference'}{' '}
          <code>{registryReference}</code>
        </p>
      )}
      {adapterTypeGroup ? (
        <CatalogSelector
          group={adapterTypeGroup}
          disabled={!!registryReference || (!optionsCurrent && !adapterPreviewAvailable)}
          label={lang === 'cn' ? '适配器族' : 'Adapter family'}
          value={adapter.type}
          lang={lang}
          onChange={(value) =>
            onChange({
              adapter: {
                ...adapter,
                type: value,
                ...(definition.package ? { package: definition.package } : {}),
              },
            })
          }
        />
      ) : (
        <p role="status" className={options ? 'node-graph-error' : undefined}>
          {options
            ? lang === 'cn'
              ? '适配器选项不可用。请检查 EOS 服务。'
              : 'Adapter options are unavailable. Check the EOS service.'
            : lang === 'cn'
              ? '正在加载适配器选项…'
              : 'Loading adapter choices…'}
        </p>
      )}
      {adapterSettingNames.map((key) => {
        const group = settingOptionGroup(options, path, `adapter.settings.${key}`);

        const value = adapterSettings[key];
        if (
          !group &&
          value != null &&
          (typeof value === 'object' ||
            typeof value === 'boolean' ||
            (typeof value === 'number' && key !== 'frequency_hz'))
        ) {
          return (
            <ValueEditor
              key={key}
              name={key}
              value={value}
              lang={lang}
              onChange={(next) => setAdapter(key, next)}
            />
          );
        }
        return group ? (
          <CatalogSelector
            key={key}
            group={group}
            disabled={!optionsCurrent}
            pin={adapter.package}
            label={key}
            value={String(adapterSettings[key] || '')}
            lang={lang}
            onChange={(value) => setAdapter(key, value)}
          />
        ) : definition.kind === 'camera' &&
          definition.package &&
          (key === 'service_instance' || key === 'device_id') ? (
          <p key={key} role="status" className={options ? 'node-graph-error' : undefined}>
            {options
              ? lang === 'cn'
                ? `${key} 的已验证选项不可用。请检查软件包配置。`
                : `Verified ${key} choices are unavailable. Check package configuration.`
              : lang === 'cn'
                ? `正在加载 ${key} 选项…`
                : `Loading ${key} choices…`}
          </p>
        ) : (
          <SettingEditor
            key={key}
            name={key}
            dataType={adapterSettingDataType(key)}
            required={
              key === 'service_instance' ||
              (key === 'frequency_hz' && definition.kind === 'camera' && !!definition.package)
            }
            max={key === 'frequency_hz' ? 1000 : undefined}
            value={adapterSettings[key]}
            onChange={(value) => setAdapter(key, value)}
          />
        );
      })}
      <SettingEditor
        name="frame_id"
        dataType="string"
        required
        value={node.frame_id}
        onChange={(value) => onChange({ frame_id: String(value) })}
      />
      {(definition.kind === 'manipulator' || node.joint_names !== undefined) && (
        <SettingEditor
          name="joint_names"
          dataType="string_array"
          required
          value={node.joint_names}
          onChange={(value) => onChange({ joint_names: value as string[] })}
        />
      )}
    </div>
  );
}

function PortRateEditor({
  entry,
  entries,
  lang,
  onChange,
  onDisconnect,
}: {
  entry: GraphNode;
  entries: GraphNode[];
  lang: Language;
  onChange: (input: string, rate: { min?: number; max?: number }) => void;
  onDisconnect: (input: string, source: string, output: string) => void;
}): React.ReactElement {
  const [drafts, setDrafts] = useState<Record<string, { min: string; max: string }>>({});
  const [error, setError] = useState<Record<string, string>>({});
  const cn = lang === 'cn';
  const bindings = Object.entries(entry.node.inputs || {});
  useEffect(() => {
    setDrafts(
      Object.fromEntries(
        bindings.map(([name, binding]) => {
          const rate = portInput(binding).desired_rate_hz;
          return [
            name,
            {
              min: rate?.min === undefined ? '' : String(rate.min),
              max: rate?.max === undefined ? '' : String(rate.max),
            },
          ];
        }),
      ),
    );
    setError({});
  }, [entry.node.inputs]);
  const commit = (name: string): void => {
    const draft = drafts[name];
    if (!draft) return;
    const min = draft.min.trim() ? Number(draft.min) : undefined;
    const max = draft.max.trim() ? Number(draft.max) : undefined;
    if (
      (min !== undefined && (!Number.isFinite(min) || min <= 0)) ||
      (max !== undefined && (!Number.isFinite(max) || max <= 0)) ||
      (min !== undefined && max !== undefined && min > max)
    ) {
      setError((current) => ({
        ...current,
        [name]: cn
          ? '期望频率必须为有限正数，且最小值不能大于最大值。'
          : 'Desired rates must be finite and positive, with minimum no greater than maximum.',
      }));
      return;
    }
    setError((current) => ({ ...current, [name]: '' }));
    onChange(name, {
      ...(min === undefined ? {} : { min }),
      ...(max === undefined ? {} : { max }),
    });
  };
  return (
    <section className="node-graph-port-rates">
      <h3>{cn ? '输入端口期望频率' : 'Input port desired rates'}</h3>
      {bindings.map(([name, binding]) => (
        <CollapsibleFieldset key={name} title={name}>
          <ul aria-label={cn ? '输入连接' : 'Input connections'}>
            {' '}
            {inputSources(binding).map((source) => {
              const producer = entries.find((item) => sameNodePath(item.path, source.node));
              const rate = producer?.definition?.outputs.find(
                (port) => port.name === source.output,
              )?.frequency_hz;
              return (
                <li key={`${source.node}:${source.output}`}>
                  {source.node}.{source.output} · {typeof rate === 'number' ? `${rate} Hz` : '—'}{' '}
                  <button
                    type="button"
                    aria-label={`${COPY[lang].remove} ${name}`}
                    onClick={() => onDisconnect(name, source.node, source.output)}
                  >
                    ×
                  </button>
                </li>
              );
            })}
          </ul>
          {(['min', 'max'] as const).map((bound) => (
            <label key={bound}>
              {bound === 'min'
                ? cn
                  ? '期望最小值（Hz）'
                  : 'Desired minimum (Hz)'
                : cn
                  ? '期望最大值（Hz）'
                  : 'Desired maximum (Hz)'}
              <ControlInput
                type="number"
                min="0"
                step="any"
                value={drafts[name]?.[bound] ?? ''}
                onChange={(event) =>
                  setDrafts((current) => ({
                    ...current,
                    [name]: { ...current[name], [bound]: event.target.value },
                  }))
                }
                onBlur={() => commit(name)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') event.currentTarget.blur();
                }}
              />
            </label>
          ))}
          {error[name] && (
            <p role="alert" className="node-graph-error">
              {error[name]}
            </p>
          )}
        </CollapsibleFieldset>
      ))}
    </section>
  );
}

function DispatcherPartsEditor({
  entry,
  entries,
  lang,
  onParts,
}: {
  entry: GraphNode;
  entries: GraphNode[];
  lang: Language;
  onParts: (parts: DispatcherPart[]) => void;
}): React.ReactElement {
  const [nextHardware, setNextHardware] = useState('');
  const selected = Array.isArray(entry.node.settings?.parts)
    ? (entry.node.settings.parts as DispatcherPart[])
    : [];
  const partsSetting = entry.definition?.settings.find((setting) => setting.name === 'parts');
  const minimum = partsSetting?.min_items;
  const maximum = partsSetting?.max_items;
  const atCapacity = maximum !== undefined && selected.length >= maximum;
  const instance = entry.path.split('/')[1];
  const hardware = entries.filter(
    (candidate) =>
      candidate.path.startsWith(`eos/${instance}/hardware/`) &&
      candidate.definition?.inputs.some((port) => port.data_class === 'command'),
  );
  const claimedElsewhere = new Set(
    entries
      .filter(
        (candidate) => candidate.path !== entry.path && dispatcherBindings(candidate).length > 0,
      )
      .flatMap((candidate) => dispatcherBindings(candidate).map((part) => part.hardware_node)),
  );
  const available = hardware.filter(
    (candidate) =>
      !selected.some((part) => part.hardware_node === candidate.path) &&
      !claimedElsewhere.has(candidate.path),
  );
  const change = (index: number, update: Partial<DispatcherPart>): void =>
    onParts(selected.map((part, position) => (position === index ? { ...part, ...update } : part)));
  return (
    <section className="node-graph-binding">
      <h3>{lang === 'cn' ? '硬件部件端口' : 'Hardware part ports'}</h3>
      <p>
        {lang === 'cn'
          ? '每个硬件节点只能由一个 Dispatcher 拥有；端口继承硬件命令输入的数据契约。'
          : 'One Dispatcher owns each hardware node; ports inherit its command input data contract.'}
      </p>
      {(minimum !== undefined || maximum !== undefined) && (
        <small className="node-graph-setting__metadata">
          {minimum ?? 0}…{maximum ?? '∞'} {lang === 'cn' ? '个部件' : 'parts'}
        </small>
      )}
      {selected.map((part, index) => {
        const candidate = hardware.find((item) => item.path === part.hardware_node);
        const commands =
          candidate?.definition?.inputs.filter((port) => port.data_class === 'command') || [];
        return (
          <fieldset key={`${index}:${part.hardware_node}`}>
            <legend>{part.port || `${index + 1}`}</legend>
            <label>
              {lang === 'cn' ? '端口名称' : 'Port name'}
              <input
                value={part.port}
                onChange={(event) => change(index, { port: event.target.value.toLowerCase() })}
              />
            </label>
            <label>
              {lang === 'cn' ? '硬件节点' : 'Hardware node'}
              <select
                value={part.hardware_node}
                onChange={(event) => {
                  const chosen = hardware.find((item) => item.path === event.target.value);
                  onParts(
                    selected.map((item, position) =>
                      position === index
                        ? {
                            ...item,
                            hardware_node: event.target.value,
                            hardware_input:
                              chosen?.definition?.inputs.find(
                                (port) => port.data_class === 'command',
                              )?.name || '',
                          }
                        : item,
                    ),
                  );
                }}
              >
                <option value="">—</option>
                {hardware
                  .filter(
                    (item) =>
                      item.path === part.hardware_node ||
                      (!selected.some((other) => other.hardware_node === item.path) &&
                        !claimedElsewhere.has(item.path)),
                  )
                  .map((item) => (
                    <option key={item.path} value={item.path}>
                      {item.path}
                    </option>
                  ))}
              </select>
            </label>
            <label>
              {lang === 'cn' ? '命令输入' : 'Command input'}
              <select
                value={part.hardware_input}
                onChange={(event) => change(index, { hardware_input: event.target.value })}
              >
                {commands.map((port) => (
                  <option key={port.name} value={port.name}>
                    {port.name} · {port.data_type}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              onClick={() => onParts(selected.filter((_, position) => position !== index))}
            >
              {lang === 'cn' ? '移除部件' : 'Remove part'}
            </button>
          </fieldset>
        );
      })}
      <label>
        {lang === 'cn' ? '选择硬件部件' : 'Choose hardware part'}
        <select
          value={available.some((item) => item.path === nextHardware) ? nextHardware : ''}
          onChange={(event) => setNextHardware(event.target.value)}
        >
          <option value="">—</option>
          {available.map((item) => (
            <option key={item.path} value={item.path}>
              {item.path}
            </option>
          ))}
        </select>
      </label>
      <button
        type="button"
        disabled={atCapacity || !available.some((item) => item.path === nextHardware)}
        onClick={() => {
          const target = available.find((item) => item.path === nextHardware);
          const input = target?.definition?.inputs.find((port) => port.data_class === 'command');
          if (!target || !input) return;
          const base = target.node.id.replace(/[^a-z0-9_-]/g, '_');
          let port = base;
          for (let index = 2; selected.some((part) => part.port === port); index += 1)
            port = `${base.slice(0, 45)}_${index}`;
          onParts([...selected, { port, hardware_node: target.path, hardware_input: input.name }]);
          setNextHardware('');
        }}
      >
        {lang === 'cn' ? '添加部件端口' : 'Add part port'}
      </button>
    </section>
  );
}

function NodeInspector({
  entry,
  graph,
  onGraphChange,
  entries,
  dataTypes,
  lang,
  options,
  optionsCurrent = true,
  optionsFailed = false,
  adapterPreviewAvailable = false,
  runId,
  activeRevision,
  currentRun,
  onChange,
  onParts,
  onPart,
  onBind,
  onRename,
  onRemove,
  profileTools,
  liveInfo,
  readOnly,
}: {
  entry: GraphNode;
  graph: NodeGraph;
  onGraphChange: (edit: (graph: NodeGraph) => NodeGraph) => void;
  entries: GraphNode[];
  dataTypes: DataTypeDefinition[];
  lang: Language;
  options: NodeOptions | null;
  optionsCurrent?: boolean;
  optionsFailed?: boolean;
  adapterPreviewAvailable?: boolean;
  runId: string | null;
  activeRevision: string | null;
  currentRun: boolean;
  onChange: (change: Partial<NodeInstance>) => void;
  onParts?: (parts: DispatcherPart[]) => void;
  onPart?: (binding: PartBinding) => void;
  onBind: (target: string) => void;
  onRename: (id: string) => void;
  onRemove: () => void;
  profileTools: React.ReactNode;
  liveInfo?: React.ReactNode;
  readOnly: boolean;
}): React.ReactElement {
  const copy = COPY[lang];
  const [id, setId] = useState(entry.node.id);
  const extensionSupport = entry.definition ? nodeExtensionSupport(entry.definition) : null;
  const bindingTarget =
    entries.find((target) => {
      const value = target.node.inputs?.command;
      return value && inputSources(value).some((source) => sameNodePath(source.node, entry.path));
    })?.path || '';
  useEffect(() => setId(entry.node.id), [entry.path, entry.node.id]);
  return (
    <article className="node-graph-inspector workbench-article">
      <header className="workbench-article__intro">
        <h1>{entry.node.label || entry.node.id}</h1>
        <p>
          {entry.definition?.description ||
            (lang === 'cn'
              ? '当前目录没有定义说明。'
              : 'No definition description in this catalog.')}
        </p>
      </header>
      <section
        className="node-graph-profile-info workbench-article__group"
        aria-label={lang === 'cn' ? '节点信息' : 'Node information'}
      >
        {extensionSupport?.error && (
          <p role="alert" className="node-graph-error">
            {extensionSupport.error}
          </p>
        )}
        {(entry.definition?.lifecycle === 'adapter' ||
          entry.definition?.settings.some((field) => field.selector)) &&
          !optionsCurrent && (
            <p role={optionsFailed ? 'alert' : 'status'}>
              {optionsFailed
                ? lang === 'cn'
                  ? '选项刷新失败。请检查拥有方服务并刷新。'
                  : 'Choice refresh failed. Check the owner service and refresh.'
                : lang === 'cn'
                  ? '选项正在刷新；旧选项暂不可用。'
                  : 'Refreshing choices; previous choices are temporarily unavailable.'}
            </p>
          )}
        <NodeIdentity entry={entry} lang={lang} />
        <p>
          <strong>{copy.lifecycle}:</strong> {entry.definition?.lifecycle || '—'}
        </p>
        <MissingEndpointNotice entry={entry} lang={lang} />
        <NodeEndpointDetails entry={entry} lang={lang} />
        {currentRun && runId && activeRevision && (
          <NodeEndpointAvailability
            key={JSON.stringify([entry.path, runId, activeRevision])}
            path={entry.path}
            runId={runId}
            revision={activeRevision}
            lang={lang}
          />
        )}
        <NodeProfileInfo entry={entry} dataTypes={dataTypes} lang={lang} />
        {liveInfo}
      </section>
      <fieldset
        className="node-graph-readonly-fieldset node-graph-profile-settings workbench-article__section"
        disabled={readOnly}
        aria-label={copy.settings}
      >
        <h2>{copy.settings}</h2>
        <CollapsibleFieldset title={lang === 'cn' ? '节点标识' : 'Node identity'}>
          <label>
            {copy.id}
            <input
              value={id}
              onChange={(event) => setId(event.target.value.toLowerCase())}
              onBlur={() => {
                if (id !== entry.node.id) onRename(id.trim());
              }}
              onKeyDown={(event) => {
                if (event.key === 'Enter') event.currentTarget.blur();
              }}
            />
          </label>
          <label>
            {copy.label}
            <input
              value={entry.node.label}
              onChange={(event) => onChange({ label: event.target.value })}
            />
          </label>
          <label>
            {lang === 'cn' ? '实例描述' : 'Instance description'}
            <textarea
              rows={2}
              value={entry.node.description}
              onChange={(event) => onChange({ description: event.target.value })}
            />
          </label>
        </CollapsibleFieldset>
        <CollapsibleFieldset title={copy.capabilities}>
          <div className="node-graph-capabilities">
            {entry.definition?.capabilities.map((capability) => (
              <ToggleButton
                label={capability}
                key={capability}
                checked={entry.node.capabilities?.includes(capability) || false}
                onChange={(checked) =>
                  onChange({
                    capabilities: checked
                      ? [...(entry.node.capabilities || []), capability]
                      : (entry.node.capabilities || []).filter((item) => item !== capability),
                  })
                }
              />
            ))}
          </div>
        </CollapsibleFieldset>
        {/^(?:eos\.dispatcher|isos\.eos_dispatcher)\.primitive_/.test(entry.node.node_type) && (
          <section className="node-graph-binding">
            <h3>{lang === 'cn' ? '原语绑定' : 'Primitive binding'}</h3>
            <p className="node-graph-card__command-route">
              {lang === 'cn'
                ? 'UI → EOS · 直接类型化命令，经 EOS Dispatcher 准入；此控制端点不是图端口。'
                : 'UI → EOS · direct typed command through EOS Dispatcher admission; this control endpoint is not a graph port.'}
            </p>
            <p>
              {options?.primitive_bindings.find(
                (option) => option.node_type === entry.node.node_type,
              )?.reason || ''}
            </p>
            <label>
              {lang === 'cn' ? '目标硬件' : 'Target hardware'}
              <select value={bindingTarget} onChange={(event) => onBind(event.target.value)}>
                <option value="">—</option>
                {bindingTarget &&
                  !options?.targets.some((target) => sameNodePath(target.path, bindingTarget)) && (
                    <option value={bindingTarget}>{bindingTarget}</option>
                  )}
                {options?.targets
                  .filter(
                    (target) =>
                      target.device_kind ===
                      (entry.node.node_type.includes('_base') ? 'base' : 'manipulator'),
                  )
                  .map((target) => (
                    <option key={target.path} value={target.path} disabled={!target.available}>
                      {target.path}
                      {target.available ? '' : ` — ${target.reason || 'unavailable'}`}
                    </option>
                  ))}
              </select>
            </label>
            {!options && (
              <p role="status">
                {lang === 'cn' ? '节点选项服务不可用' : 'Node options service unavailable'}
              </p>
            )}
          </section>
        )}

        {!!entry.definition?.settings.length && (
          <section
            className="node-graph-settings-fields"
            aria-label={lang === 'cn' ? '节点参数' : 'Node parameters'}
          >
            <h3>{lang === 'cn' ? '节点参数' : 'Node parameters'}</h3>
            {entry.definition.settings
              .filter(
                (field) =>
                  !(isMultiDispatcher(entry.node.node_type) && field.name === 'parts') &&
                  !(
                    entry.node.node_type === partNodeType &&
                    ['hardware_node', 'hardware_input', 'input_mode', 'directions'].includes(
                      field.name,
                    )
                  ),
              )
              .map((field) => {
                const group = settingOptionGroup(options, entry.path, field.name);
                const update = (value: unknown): void => {
                  const settings = { ...entry.node.settings };
                  if (value === undefined) delete settings[field.name];
                  else settings[field.name] = value;
                  onChange({ settings });
                };
                const authored = entry.node.settings?.[field.name];
                const value = authored === undefined ? field.default : authored;
                const structured = [
                  'object',
                  'string_table',
                  'array',
                  'object_array',
                  'endpoint',
                ].includes(field.data_type);
                const defaultNote =
                  field.default === undefined || structured
                    ? undefined
                    : `${lang === 'cn' ? '默认值' : 'Default'} ${settingValue(field.default, field.data_type)}`;
                const browserInput = field.selector?.provider === 'ui';
                if (group && !browserInput)
                  return (
                    <CatalogSelector
                      key={field.name}
                      disabled={!optionsCurrent}
                      group={group}
                      pin={entry.node.package}
                      help={[defaultNote, field.description].filter(Boolean).join(' · ')}
                      label={field.name}
                      value={String(value ?? '')}
                      lang={lang}
                      onChange={(next) => {
                        if (next || !field.required) update(next || undefined);
                      }}
                    />
                  );
                if (field.selector)
                  return (
                    <div key={field.name} className="node-graph-catalog-selector">
                      {value !== null && typeof value === 'object' ? (
                        <>
                          <strong>{field.name}</strong>
                          <ConfigValues value={value} />
                        </>
                      ) : (
                        <label>
                          {field.name}
                          <input disabled value={value == null ? '' : String(value)} />
                        </label>
                      )}
                      {defaultNote && <small>{defaultNote}</small>}
                      {field.description && <small>{field.description}</small>}
                      <p role={browserInput ? 'alert' : 'status'} className="node-graph-error">
                        {browserInput
                          ? lang === 'cn'
                            ? '当前图不支持浏览器输入选择器。'
                            : 'Browser input selectors are unsupported by the current graph.'
                          : lang === 'cn'
                            ? '此节点的可用选项尚未就绪。请检查拥有方服务，然后刷新选项。'
                            : 'Options for this node are unavailable. Check the owner service, then refresh options.'}
                      </p>
                    </div>
                  );
                const editor = (
                  <SettingEditor
                    key={field.name}
                    lang={lang}
                    name={field.name}
                    dataType={field.data_type}
                    required={field.required}
                    description={field.description}
                    unit={field.unit}
                    min={field.min}
                    max={field.max}
                    minItems={field.min_items}
                    maxItems={field.max_items}
                    itemsSchema={field.items_schema}
                    choices={field.choices}
                    presentation={extensionSupport?.presentation[field.name]}
                    constraints={extensionSupport?.constraints[field.name]}
                    defaultValue={field.default}
                    value={field.data_type === 'object' ? authored : structured ? value : authored}
                    onChange={update}
                  />
                );
                return editor;
              })}
          </section>
        )}
        {entry.node.node_type === partNodeType && onPart && (
          <CollapsibleFieldset title={lang === 'cn' ? '部件配置' : 'Part configuration'}>
            <PartBindingEditor entry={entry} entries={entries} lang={lang} onChange={onPart} />
          </CollapsibleFieldset>
        )}
        {isMultiDispatcher(entry.node.node_type) && onParts && (
          <DispatcherPartsEditor entry={entry} entries={entries} lang={lang} onParts={onParts} />
        )}
        {entry.definition?.lifecycle === 'adapter' && (
          <CollapsibleFieldset title={lang === 'cn' ? '硬件配置' : 'Hardware configuration'}>
            <HardwareFields
              node={entry.node}
              path={entry.path}
              definition={entry.definition}
              options={options}
              optionsCurrent={optionsCurrent}
              adapterPreviewAvailable={adapterPreviewAvailable}
              lang={lang}
              onChange={onChange}
            />
          </CollapsibleFieldset>
        )}
        {profileTools}
        <NodeProfileFields
          entry={entry}
          graph={graph}
          lang={lang}
          onChange={onChange}
          onGraphChange={onGraphChange}
          writerSizing={entry.node.node_type === poolWriterType}
        />
        <button type="button" className="node-graph-remove" onClick={onRemove}>
          {copy.remove}
        </button>
      </fieldset>
    </article>
  );
}

export function NodeGraphManager({
  monitor,
  settings,
  showSettings = false,
  layerFocusRequest,
  lang,
  visible = true,
  onDirtyChange,
  onMonitorGraphChange,
  onMonitorDiagnostics,
  onNoticesChange,
  onOpenPanel,
  toolbarHost,
  onStopIntent,
  onStopOutcome,
}: Props): React.ReactElement {
  const copy = COPY[lang];
  const [connectionStart, setConnectionStart] = useState<OnConnectStartParams | null>(null);
  const [graph, setGraph] = useState<NodeGraph | null>(null);
  const [saved, setSaved] = useState('');
  const [revision, setRevision] = useState('');
  const [graphNotice, setGraphNotice] = useState<string | null>(null);
  const [types, setTypes] = useState<NodeTypeDefinition[]>([]);
  const [adapterCatalog, setAdapterCatalog] = useState<NodeTypeCatalog | null>(null);
  const [dataTypes, setDataTypes] = useState<DataTypeDefinition[]>([]);
  const [processStatus, setProcessStatus] = useState<ProcessStatus | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [inspectedNode, setInspectedNode] = useState('');
  const [inspectorTarget, setInspectorTarget] = useState<InspectorTarget>('none');
  const [typeId, setTypeId] = useState('');
  const [installedPackages, setInstalledPackages] = useState<InstalledPackage[]>([]);
  const [selectedPackagePin, setSelectedPackagePin] = useState('');
  const [packageConfigDirty, setPackageConfigDirty] = useState(false);
  const [newId, setNewId] = useState('');
  const [selectedEdge, setSelectedEdge] = useState<string>('');
  const [showOverview, setShowOverview] = useState(false);
  const [flowInstance, setFlowInstance] = useState<ReactFlowInstance | null>(null);
  const canvasRef = useRef<HTMLDivElement>(null);
  const graphPicker = useRef<HTMLDetailsElement>(null);
  const [front, setFront] = useState<WorkspaceModule>(showSettings ? 'details' : 'canvas');
  const back = front === 'canvas' ? 'details' : 'canvas';
  const canvasFocused = front === 'canvas';
  const [controlTab, setControlTab] = useState<'graph' | 'library' | 'wiring' | 'settings'>(
    showSettings ? 'settings' : 'graph',
  );
  useEffect(() => {
    setFront(showSettings ? 'details' : 'canvas');
    if (showSettings) setControlTab('settings');
  }, [showSettings, layerFocusRequest]);

  const overviewTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [undoStack, setUndoStack] = useState<NodeGraph[]>([]);
  const [redoStack, setRedoStack] = useState<NodeGraph[]>([]);
  const [diagnostics, setDiagnostics] = useState<NodeGraphDiagnostic[]>([]);
  const [warnings, setWarnings] = useState<NodeGraphDiagnostic[]>([]);
  const [validationStamp, setValidationStamp] = useState<DraftValidationStamp | null>(null);
  const [validatedEdges, setValidatedEdges] = useState<ValidatedEdge[]>([]);
  const [edgeInputInvalid, setEdgeInputInvalid] = useState(false);
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const [frontNode, setFrontNode] = useState<string | null>(null);
  const setMessage = (text: string, error = false): void => {
    publishUiMessage(text, error ? 'error' : 'info');
  };
  const showApplyError = (error: unknown): void => {
    const recorded =
      error instanceof IsosApiError &&
      error.code === 'generated_missing_input' &&
      !!error.correlationId &&
      error.correlationId !== 'correlation_unavailable';
    publishUiMessage(error instanceof Error ? error.message : String(error), 'error', !recorded);
  };
  const [optionSnapshot, setOptionSnapshot] = useState<OptionSnapshot | null>(null);
  const [optionErrorDraft, setOptionErrorDraft] = useState('');
  const [optionErrorReason, setOptionErrorReason] = useState('');
  const optionRequest = useRef(0);
  const optionPendingRequest = useRef<number | null>(null);
  const catalogReloadRequest = useRef(0);
  const statusRequest = useRef(0);
  const statusStreamReady = useRef(false);
  const readinessRequest = useRef(0);
  const readinessRevision = useRef<string | null>(null);
  const [ownerHealth, setOwnerHealth] = useState<SystemHealth | null>(null);
  const lastDeploymentFailure = useRef('');
  const openedPoolFile = useRef(false);
  const openingCatalogRequest = useRef<number | null>(null);
  const graphForCatalog = useRef(graph);
  const revisionForCatalog = useRef(revision);
  const noticeForCatalog = useRef(graphNotice);
  graphForCatalog.current = graph;
  revisionForCatalog.current = revision;
  noticeForCatalog.current = graphNotice;
  const [packageGeneration, setPackageGeneration] = useState(0);
  const [busy, setBusy] = useState(false);
  const [runPending, setRunPending] = useState<'preparing' | 'requesting' | null>(null);
  const [ownerHealthStale, setOwnerHealthStale] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [readiness, setReadiness] = useState<CoreReadiness | null>(null);
  const [readinessCheck, setReadinessCheck] = useState<ReadinessCheck>('checking');
  const [setupIdentity, setSetupIdentity] = useState<
    Partial<Record<'ei' | 'eos', CoreSetupIdentity>>
  >({});
  const refreshReadiness = useCallback(async (): Promise<void> => {
    const requestId = ++readinessRequest.current;
    setReadinessCheck('checking');
    try {
      const result = await getCoreReadiness();
      if (requestId === readinessRequest.current) {
        setReadiness(result);
        setReadinessCheck(result ? 'complete' : 'unavailable');
      }
    } catch {
      if (requestId === readinessRequest.current) setReadinessCheck('unavailable');
    }
  }, []);

  useEffect(() => {
    const packagesChanged = (): void => {
      void refreshReadiness();
    };
    window.addEventListener('isosui:packages-changed', packagesChanged);
    return () => window.removeEventListener('isosui:packages-changed', packagesChanged);
  }, [refreshReadiness]);
  const observedSavedRevision = processStatus?.saved_revision;
  useEffect(() => {
    if (!visible || !observedSavedRevision) return;
    const previous = readinessRevision.current;
    readinessRevision.current = observedSavedRevision;
    if (previous && previous !== observedSavedRevision) void refreshReadiness();
  }, [visible, observedSavedRevision, refreshReadiness]);

  useEffect(() => {
    const failedOwners =
      processStatus?.state === 'degraded'
        ? processStatus.processes
            .filter((process) => !['running', 'ready'].includes(process.state || ''))
            .map(
              (process) =>
                `${process.id}: ${process.error || process.last_error || process.health?.error || process.state || 'unavailable'}`,
            )
            .join('; ')
        : '';
    const failure =
      [processStatus?.last_error, failedOwners].filter(Boolean).join(' — ') ||
      (processStatus?.state === 'degraded'
        ? 'Deployment is degraded; check owner process status.'
        : '');
    const key = failure ? `${processStatus?.run_id || 'unknown'}:${failure}` : '';
    if (key && key !== lastDeploymentFailure.current)
      browserLog('error', `Deployment ${processStatus?.run_id || 'unknown'}: ${failure}`);
    lastDeploymentFailure.current = key;
  }, [processStatus?.run_id, processStatus?.state, processStatus?.last_error]);
  const [graphLoadError, setGraphLoadError] = useState('');
  const [newEmptyDraft, setNewEmptyDraft] = useState(false);
  const [poolEntries, setPoolEntries] = useState<GraphPoolEntry[]>([]);
  const [poolName, setPoolName] = useState('');
  const [poolRevision, setPoolRevision] = useState('');
  const [fallbackNotice, setFallbackNotice] = useState('');
  const poolFileExists = poolEntries.some((entry) => entry.name === poolName);
  const [viewLost, setViewLost] = useState(false);
  const initialFitDone = useRef(false);
  const layoutFileRef = useRef({ name: '', revision: '' });
  const [savedLayout, setSavedLayout] = useState('');
  const [plane, setPlane] = useState<GraphPlane>('main');
  const [planes, setPlanes] = useState<NodePlanes>({});
  const [customPlanes, setCustomPlanes] = useState<GraphPlane[]>([]);
  const editGeneration = useRef(0);
  const layoutGeneration = useRef(0);
  const activeGesture = useRef(false);
  const [positions, setPositions] = useState<NodePositions>({});
  const [nodeSizes, setNodeSizes] = useState<NodeSizes>({});
  const [mirrors, setMirrors] = useState<NodeMirrors>({});
  const dirty = Boolean(graph && JSON.stringify(graph) !== saved);
  useEffect(() => {
    onMonitorGraphChange?.(graph ? { graph, revision: dirty ? '' : revision } : null);
  }, [graph, dirty, revision, onMonitorGraphChange]);
  const layoutDirty = Boolean(
    savedLayout && savedLayout !== JSON.stringify({ positions, mirrors, planes, customPlanes }),
  );
  useEffect(
    () => onMonitorDiagnostics?.([...diagnostics, ...warnings]),
    [diagnostics, warnings, onMonitorDiagnostics],
  );
  const currentGraphFormat = graph?.version === GRAPH_VERSION;
  const readOnly = !currentGraphFormat;
  const layoutOnlySave = Boolean(poolName && !dirty && layoutDirty && currentGraphFormat);
  const draftKey = graph ? JSON.stringify(graph) : '';
  const currentDraft = useRef(draftKey);
  currentDraft.current = draftKey;
  const nodeOptions = optionSnapshot?.draft === draftKey ? optionSnapshot.options : null;
  const unavailableOptionGroups = unavailableSelections(nodeOptions);
  const optionsNeedRetry =
    !!draftKey && (optionErrorDraft === draftKey || unavailableOptionGroups.length > 0);
  const previewOptions =
    graph && adapterCatalog ? draftAdapterOptions(graph, adapterCatalog) : null;
  const displayOptions = displayNodeOptions(
    nodeOptions,
    optionSnapshot?.options || null,
    previewOptions,
  );
  const optionRefreshing = !!graph && !nodeOptions && optionErrorDraft !== draftKey;
  useEffect(() => {
    const requestId = ++optionRequest.current;
    if (!graph || readOnly || !visible) return;
    optionPendingRequest.current = requestId;
    const draft = JSON.stringify(graph);
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 35000);
    const timer = window.setTimeout(() => {
      void getNodeOptions(graph, controller.signal)
        .then((options) => {
          if (
            optionResponseIsCurrent(requestId, optionRequest.current, draft, currentDraft.current)
          ) {
            setOptionSnapshot({ draft, options });
            setOptionErrorDraft('');
            setOptionErrorReason('');
          }
        })
        .catch((error: unknown) => {
          if (
            !optionResponseIsCurrent(requestId, optionRequest.current, draft, currentDraft.current)
          )
            return;
          if (adapterCatalog)
            setOptionSnapshot({ draft, options: draftAdapterOptions(graph, adapterCatalog) });
          setOptionErrorDraft(draft);
          setOptionErrorReason(error instanceof Error ? error.message : String(error));
        })
        .finally(() => {
          window.clearTimeout(timeout);
          if (optionPendingRequest.current === requestId) optionPendingRequest.current = null;
        });
    }, 250);
    return () => {
      window.clearTimeout(timer);
      window.clearTimeout(timeout);
      controller.abort();
      if (optionPendingRequest.current === requestId) optionPendingRequest.current = null;
      optionRequest.current += 1;
    };
  }, [graph, readOnly, packageGeneration, adapterCatalog, visible]);
  useEffect(() => {
    if (!visible || !optionsNeedRetry) return;
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible' && optionPendingRequest.current === null)
        setPackageGeneration((value) => value + 1);
    }, 5000);
    return () => window.clearInterval(timer);
  }, [visible, optionsNeedRetry, draftKey]);
  useEffect(() => {
    onDirtyChange?.(dirty || layoutDirty);
  }, [dirty, layoutDirty, onDirtyChange]);
  const entries = useMemo(() => (graph ? graphNodes(graph, types) : []), [graph, types]);
  const graphPlanes = planeIds(customPlanes);

  const monitorReading = useArmMonitor(
    visible && entries.some((entry) => entry.node.node_type === 'eos.hardware.status.pool@v0.2'),
    DEFAULT_MONITOR_REFRESH_HZ,
  );
  const selectorBlocked = catalogSelectionBlocks(
    graph?.version,
    entries,
    optionErrorDraft === draftKey ? null : nodeOptions,
  );
  const stableCatalogError = catalogErrorIsStable(
    selectorBlocked && optionsNeedRetry,
    draftKey,
    optionSnapshot,
    optionErrorDraft,
  );
  const extensionNotice = entries
    .map((entry) =>
      entry.definition ? nodeExtensionError(entry.definition, entry.node.settings) : undefined,
    )
    .find(Boolean);
  const unavailableOption = unavailableOptionGroups[0];
  const unavailableReason = unavailableOption?.options.find(
    (option) => option.value === unavailableOption.selected,
  )?.reason;
  const optionRepairReason =
    optionErrorDraft === draftKey
      ? optionErrorReason
      : unavailableOption
        ? `${unavailableOption.node_path} · ${unavailableOption.setting} = ${unavailableOption.selected}: ${unavailableReason || (lang === 'cn' ? '所选值不可用。' : 'Selected value is unavailable.')}`
        : '';
  const catalogNotice = stableCatalogError
    ? `${lang === 'cn' ? '当前草稿的目录选项不可用。可继续编辑和保存。正在自动重试。' : 'Catalog options for this draft are unavailable. You can still edit and save the draft. Retrying automatically.'}${optionRepairReason ? ` ${optionRepairReason}` : ''}`
    : null;
  useEffect(() => {
    const notices: ({ text: string; level: UiMessageLevel } | null)[] = [
      extensionNotice ? { text: extensionNotice, level: 'warn' } : null,
      catalogNotice ? { text: catalogNotice, level: 'warn' } : null,
      fallbackNotice ? { text: fallbackNotice, level: 'warn' } : null,
      ...(graphNotice?.split('\n').map((notice) => ({
        text: `${lang === 'cn' ? '节点图提示：' : 'Graph notice: '}${notice}`,
        level: 'warn' as const,
      })) || []),
      viewLost
        ? {
            text:
              lang === 'cn'
                ? '节点可能在视野之外。使用“显示全图”恢复。'
                : 'Nodes may be outside the view. Use Fit graph to recover.',
            level: 'warn',
          }
        : null,
      processStatus?.last_error ? { text: processStatus.last_error, level: 'error' } : null,
    ];
    onNoticesChange?.(notices.filter((notice) => notice !== null));
  }, [
    extensionNotice,
    catalogNotice,
    fallbackNotice,
    graphNotice,
    viewLost,
    processStatus?.last_error,
    lang,
    onNoticesChange,
  ]);
  useEffect(() => () => onNoticesChange?.([]), [onNoticesChange]);
  useEffect(() => {
    if (graphNotice) {
      for (const notice of graphNotice.split('\n'))
        browserLog('warn', notice, 'graph_catalog_notice');
    }
  }, [graphNotice, revision]);
  useEffect(() => {
    for (const diagnostic of diagnostics)
      browserLog('error', `${diagnostic.path}: ${diagnostic.message}`, 'graph_validation_error');
    for (const warning of warnings)
      browserLog('warn', `${warning.path}: ${warning.message}`, 'graph_validation_warning');
  }, [diagnostics, warnings]);
  useEffect(() => {
    if (graph)
      browserLog(
        'debug',
        `Graph revision ${revision.slice(0, 8) || 'unsaved'}: ${entries.length} nodes; visible=${visible}`,
      );
  }, [graph, revision, visible]);
  useEffect(() => {
    if (!visible || !flowInstance || !entries.length || initialFitDone.current) return;
    let frame = 0;
    let cancelled = false;
    let attempts = 0;
    const fitWhenReady = (): void => {
      if (cancelled || initialFitDone.current) return;
      if (activeGesture.current) {
        initialFitDone.current = true;
        return;
      }
      const canvas = canvasRef.current;
      const measured = flowInstance.getNodes().some((node) => Boolean(node.width && node.height));
      if (!canvas?.clientWidth || !canvas.clientHeight || !measured) {
        if (++attempts < 120) frame = requestAnimationFrame(fitWhenReady);
        else
          browserLog(
            'warn',
            'Graph initial fit skipped because the canvas or nodes were not measured',
          );
        return;
      }
      initialFitDone.current = true;
      void flowInstance.fitView({ padding: 0.15 });
    };
    frame = requestAnimationFrame(fitWhenReady);
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
    };
  }, [visible, flowInstance, entries.length]);
  useEffect(() => {
    if (!visible || !flowInstance || !entries.length) return;
    const timer = window.setTimeout(() => {
      const canvas = canvasRef.current;
      if (!canvas || !canvas.clientWidth || !canvas.clientHeight) return;
      const bounds = canvas.getBoundingClientRect();
      const cards = canvas.querySelectorAll('.react-flow__node');
      const onScreen = Array.from(cards).some((card) => {
        const rect = card.getBoundingClientRect();
        return (
          rect.right > bounds.left &&
          rect.left < bounds.right &&
          rect.bottom > bounds.top &&
          rect.top < bounds.bottom
        );
      });
      if (cards.length && !onScreen) {
        browserLog(
          'warn',
          `Graph nodes outside canvas; ${entries.length} graph nodes, ${cards.length} rendered nodes, viewport ${JSON.stringify(flowInstance.getViewport())}`,
        );
        setViewLost(true);
      } else if (onScreen) {
        setViewLost(false);
      }
    }, 100);
    return () => window.clearTimeout(timer);
  }, [graph, visible, flowInstance, entries.length]);
  const availableTypes = useMemo(() => addableTypes(types), [types]);
  const selectedPackage = installedPackages.find(
    (entry) => installedPackageKey(entry) === selectedPackagePin,
  );
  const packageSlots = graph ? graphPackageSlots(graph) : [];
  const packageCheckSelection =
    selectedPackage &&
    graph &&
    !dirty &&
    poolName &&
    poolFileExists &&
    poolRevision &&
    packageSlots.some((slot) => installedPackageSelectionCandidate(selectedPackage, slot))
      ? { graph: poolName, revision: poolRevision }
      : undefined;
  const selectedLibraryType = availableTypes.find((type) => catalogTypeKey(type) === typeId);
  const selectLibraryType = (key: string): void => {
    setTypeId(key);
    setSelected([]);
    setSelectedEdge('');
    setInspectorTarget(key ? 'type' : 'none');
  };
  useEffect(() => {
    if (diagnostics.length) setDiagnosticsOpen(true);
  }, [diagnostics]);
  useEffect(
    () => () => {
      if (overviewTimer.current) clearTimeout(overviewTimer.current);
    },
    [],
  );
  const revealOverview = (): void => {
    setShowOverview(true);
    if (overviewTimer.current) clearTimeout(overviewTimer.current);
    overviewTimer.current = setTimeout(() => setShowOverview(false), 1800);
  };
  const chosen = entries.find((entry) => entry.path === inspectedNode);
  const refreshLibraries = (): void => {
    window.dispatchEvent(new Event('isosui:packages-changed'));
  };
  const refreshPool = async (): Promise<void> => {
    try {
      setPoolEntries((await getGraphPool()).graphs);
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error), true);
    }
  };
  const updatePoolCatalog = (
    name: string,
    fileRevision: string,
    fileGraph: NodeGraph,
    snapshot: Awaited<ReturnType<typeof getGraphCatalogSnapshot>> | null,
    global = snapshot?.global || null,
  ): void => {
    const active = snapshot?.graph;
    const matching =
      snapshot &&
      active?.revision === fileRevision &&
      (!active.pool_name || active.pool_name === name)
        ? snapshot
        : null;
    const catalog = combineNodeTypeCatalogs(matching?.selected || null, global);
    const reason =
      (matching && graphCatalogReadOnlyReason(matching)) ||
      nodeGraphReadOnlyReason(
        { revision: fileRevision, graph: fileGraph },
        matching || global ? catalog.types : null,
      );
    setGraphNotice(reason);
    setTypes(catalog.types);
    setDataTypes(catalog.data_types || []);
    setAdapterCatalog(catalog);
  };
  const loadPoolGraph = async (
    name: string,
    checkReadiness = false,
    destinationPlane: GraphPlane = 'main',
  ): Promise<boolean> => {
    if (!name) return false;
    const generation = editGeneration.current;
    const geometryGeneration = layoutGeneration.current;
    if ((dirty || layoutDirty) && !window.confirm(copy.discard)) return false;
    if (checkReadiness) void refreshReadiness();
    setBusy(true);
    try {
      const requestId = ++catalogReloadRequest.current;
      const [entry, layout] = await Promise.all([getGraphPoolEntry(name), getGraphLayout(name)]);
      if (requestId !== catalogReloadRequest.current) return false;
      if (
        generation !== editGeneration.current ||
        geometryGeneration !== layoutGeneration.current
      ) {
        setMessage(
          lang === 'cn'
            ? '加载期间图或布局已更改，保留未保存的修改。'
            : 'Graph or layout changed during loading; unsaved edits were preserved.',
        );
        return false;
      }
      if (!nodeGraphHasEditableShape(entry.graph))
        throw new Error('Selected pool graph cannot be opened.');
      editGeneration.current += 1;
      openedPoolFile.current = true;
      setGraph(entry.graph);
      setRevision(entry.revision);
      setSaved(JSON.stringify(entry.graph));
      setNewEmptyDraft(false);
      setGraphLoadError('');
      updatePoolCatalog(entry.name, entry.revision, entry.graph, null);
      openingCatalogRequest.current = requestId;
      void getGraphCatalogSnapshot()
        .then((snapshot) => {
          if (requestId === catalogReloadRequest.current)
            updatePoolCatalog(entry.name, entry.revision, entry.graph, snapshot);
        })
        .catch(async () => {
          const global = await getNodeTypes().catch(() => null);
          if (requestId === catalogReloadRequest.current)
            updatePoolCatalog(entry.name, entry.revision, entry.graph, null, global);
        })
        .finally(() => {
          if (openingCatalogRequest.current === requestId) openingCatalogRequest.current = null;
        });
      setDiagnostics([]);
      setWarnings([]);
      setValidatedEdges([]);
      setValidationStamp(null);
      setSelected([]);
      setSelectedEdge('');
      setInspectorTarget('none');
      setUndoStack([]);
      setRedoStack([]);
      const { positions: loadedPositions, mirrors: loadedMirrors } = restoredGraphLayout(layout);
      setPositions(loadedPositions);
      setMirrors(loadedMirrors);
      const loadedPlanes = layout.layout.planes ?? {};
      const loadedCustomPlanes = layout.layout.custom_planes ?? [];
      setPlanes(loadedPlanes);
      setCustomPlanes(loadedCustomPlanes);
      setPlane(planeIds(loadedCustomPlanes).includes(destinationPlane) ? destinationPlane : 'main');
      setSavedLayout(
        JSON.stringify({
          positions: loadedPositions,
          mirrors: loadedMirrors,
          planes: loadedPlanes,
          customPlanes: loadedCustomPlanes,
        }),
      );
      layoutFileRef.current = { name, revision: layout.revision };
      setOptionSnapshot(null);
      setPoolRevision(entry.revision);
      setPoolName(entry.name);
      setFallbackNotice('');
      localStorage.setItem('isosui-graph-pool-last-name', entry.name);
      setMessage(
        lang === 'cn' ? `已打开图库文件“${entry.name}”。` : `Opened graph file “${entry.name}”.`,
      );
      return true;
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error), true);
      return false;
    } finally {
      setBusy(false);
    }
  };
  const saveLayout = async (name: string, snapshot: NodeGraph): Promise<void> => {
    const layout = persistedGraphLayout(snapshot, positions, mirrors, planes, customPlanes);
    const prior =
      layoutFileRef.current.name === name ? layoutFileRef.current : await getGraphLayout(name);
    const document = await putGraphLayout(name, prior.revision, layout);
    layoutFileRef.current = { name, revision: document.revision };
    setSavedLayout(JSON.stringify({ positions, mirrors, planes, customPlanes }));
  };
  const savePoolGraph = async (): Promise<void> => {
    if (!graph || busy || !currentGraphFormat) return;
    setBusy(true);
    try {
      if (layoutOnlySave) {
        await saveLayout(poolName, graph);
        setMessage(lang === 'cn' ? '已保存节点布局。' : 'Saved graph layout.');
        return;
      }
      const latest = (await getGraphPool()).graphs;
      setPoolEntries(latest);
      const bound = latest.find((entry) => entry.name === poolName);
      const name = bound
        ? poolName
        : window
            .prompt(
              lang === 'cn'
                ? '原文件不存在。请输入新文件名：'
                : 'The original file is missing. Name a new graph file:',
              poolName || '',
            )
            ?.trim();
      if (!name) return;
      if (!bound && latest.some((entry) => entry.name === name)) {
        setMessage(
          lang === 'cn'
            ? '该文件名已存在。请选择其他名称。'
            : 'That file name already exists. Choose another name.',
          true,
        );
        return;
      }
      let savedEntry;
      try {
        savedEntry = await putGraphPoolEntry(name, bound ? poolRevision : '', graph);
      } catch (error) {
        const afterFailure = (await getGraphPool()).graphs;
        setPoolEntries(afterFailure);
        if (!bound || afterFailure.some((entry) => entry.name === name)) throw error;
        const newName = window
          .prompt(
            lang === 'cn'
              ? '原文件已删除。请输入新文件名：'
              : 'The file was deleted. Name a new graph file:',
            name,
          )
          ?.trim();
        if (!newName || afterFailure.some((entry) => entry.name === newName)) return;
        savedEntry = await putGraphPoolEntry(newName, '', graph);
      }
      setPoolRevision(savedEntry.revision);
      setPoolName(savedEntry.name);
      setRevision(savedEntry.revision);
      setSaved(JSON.stringify(savedEntry.graph));
      localStorage.setItem('isosui-graph-pool-last-name', savedEntry.name);
      await saveLayout(savedEntry.name, graph);
      setPoolEntries((await getGraphPool()).graphs);
      setMessage(
        lang === 'cn'
          ? `已保存图库文件“${savedEntry.name}”。`
          : `Saved graph file “${savedEntry.name}”.`,
      );
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error), true);
    } finally {
      setBusy(false);
    }
  };
  const newPackageGraph = async (): Promise<void> => {
    if (busy) return;
    if ((dirty || layoutDirty) && !window.confirm(copy.discard)) return;
    setBusy(true);
    try {
      const catalog = await getNodeTypes();
      editGeneration.current += 1;
      catalogReloadRequest.current += 1;
      openedPoolFile.current = false;
      setGraph(packageGraphDraft());
      setRevision('');
      setSaved('');
      setPoolName('');
      setPoolRevision('');
      setNewEmptyDraft(true);
      setTypes(catalog.types);
      setDataTypes(catalog.data_types || []);
      setAdapterCatalog(catalog);
      setGraphNotice(null);
      setGraphLoadError('');
      setDiagnostics([]);
      setWarnings([]);
      setValidatedEdges([]);
      setValidationStamp(null);
      setSelected([]);
      setSelectedEdge('');
      setInspectorTarget('none');
      setUndoStack([]);
      setRedoStack([]);
      const initialPositions = {};
      setPositions(initialPositions);
      setMirrors({});
      setOptionSnapshot(null);
      setPlanes({});
      setCustomPlanes([]);
      setPlane('main');
      setSavedLayout(
        JSON.stringify({ positions: initialPositions, mirrors: {}, planes: {}, customPlanes: [] }),
      );
      layoutFileRef.current = { name: '', revision: '' };
      setMessage(
        lang === 'cn'
          ? '已载入空白软件包图草稿。添加节点后保存到新的图库文件。'
          : 'Empty package graph loaded as a draft. Add nodes, then save it as a new graph file.',
      );
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error), true);
    } finally {
      setBusy(false);
    }
  };
  const refresh = useCallback(
    async (confirm = false, checkReadiness = true): Promise<void> => {
      if (confirm && (dirty || layoutDirty) && !window.confirm(copy.discard)) return;
      const generation = editGeneration.current;
      const geometryGeneration = layoutGeneration.current;
      const catalogRequestId = ++catalogReloadRequest.current;
      const statusRequestId = ++statusRequest.current;
      if (checkReadiness) void refreshReadiness();
      setBusy(true);
      setValidationStamp(null);
      setValidatedEdges([]);
      setEdgeInputInvalid(false);
      setDiagnostics([]);
      setWarnings([]);
      try {
        const snapshot = await getGraphCatalogSnapshot();
        const { graph: document } = snapshot;
        const catalog = combineNodeTypeCatalogs(snapshot.selected, snapshot.global);
        if (catalogRequestId !== catalogReloadRequest.current) return;
        if (
          generation !== editGeneration.current ||
          geometryGeneration !== layoutGeneration.current
        ) {
          setMessage(
            lang === 'cn'
              ? '刷新期间图或布局已更改，保留未保存的修改。'
              : 'Graph or layout changed during refresh; unsaved edits were preserved.',
          );
          return;
        }
        const shaped = nodeGraphHasEditableShape(document.graph);
        if (shaped) {
          if (document.pool_name) {
            const layout = await getGraphLayout(document.pool_name);
            if (
              catalogRequestId !== catalogReloadRequest.current ||
              generation !== editGeneration.current ||
              geometryGeneration !== layoutGeneration.current
            )
              return;
            const { positions: loadedPositions, mirrors: loadedMirrors } =
              restoredGraphLayout(layout);
            setPositions(loadedPositions);
            setMirrors(loadedMirrors);
            const loadedPlanes = layout.layout.planes ?? {};
            const loadedCustomPlanes = layout.layout.custom_planes ?? [];
            setPlanes(loadedPlanes);
            setCustomPlanes(loadedCustomPlanes);
            setPlane('main');
            setSavedLayout(
              JSON.stringify({
                positions: loadedPositions,
                mirrors: loadedMirrors,
                planes: loadedPlanes,
                customPlanes: loadedCustomPlanes,
              }),
            );
            layoutFileRef.current = { name: document.pool_name, revision: layout.revision };
          } else {
            setPlanes({});
            setCustomPlanes([]);
            setPlane('main');
            setPositions({});
            setMirrors({});
            setSavedLayout(
              JSON.stringify({ positions: {}, mirrors: {}, planes: {}, customPlanes: [] }),
            );
            layoutFileRef.current = { name: '', revision: '' };
            setPoolName('');
            setPoolRevision('');
          }
        }
        openedPoolFile.current = false;
        setGraph(shaped ? document.graph : null);
        setNewEmptyDraft(false);
        setSaved(JSON.stringify(document.graph));
        setRevision(document.revision);
        if (document.pool_name) {
          setPoolName(document.pool_name);
          setPoolRevision(document.revision);
        }
        setTypes(catalog?.types || []);
        setDataTypes(catalog?.data_types || []);
        setAdapterCatalog(catalog);
        setOptionSnapshot(null);
        void getProcessStatus()
          .then((status) => {
            if (
              !statusStreamReady.current &&
              catalogRequestId === catalogReloadRequest.current &&
              statusRequestId === statusRequest.current
            )
              setProcessStatus(status);
          })
          .catch(() => undefined);
        setTypeId('');
        setSelected((current) =>
          shaped
            ? current.filter((path) =>
                graphNodes(document.graph, []).some((entry) => entry.path === path),
              )
            : [],
        );
        setDiagnostics(document.diagnostics || []);
        setWarnings(document.warnings || []);
        setGraphNotice(graphCatalogReadOnlyReason(snapshot));
        setGraphLoadError('');
        setUndoStack([]);
        setRedoStack([]);
        setMessage('');
      } catch (error) {
        if (
          catalogRequestId === catalogReloadRequest.current &&
          generation === editGeneration.current
        ) {
          const reason = error instanceof Error ? error.message : copy.disconnected;
          setGraphNotice(reason);
          setGraphLoadError(reason);
          setMessage(reason, true);
        }
      } finally {
        if (catalogRequestId === catalogReloadRequest.current) setBusy(false);
      }
    },
    [dirty, layoutDirty, copy.discard, copy.disconnected, lang, refreshReadiness],
  );
  const refreshForCatalog = useRef(refresh);
  refreshForCatalog.current = refresh;
  useEffect(() => {
    void (async () => {
      try {
        const pool = await getGraphPool();
        setPoolEntries(pool.graphs);
        const remembered = localStorage.getItem('isosui-graph-pool-last-name');
        if (remembered && !pool.graphs.length) {
          await refresh();
          setPoolName(remembered);
          setPoolRevision('');
          return;
        }
        const name =
          pool.graphs.find((entry) => entry.name === remembered)?.name ||
          pool.graphs.find((entry) => entry.name === 'demo')?.name ||
          pool.graphs.find((entry) => entry.name === 'demo-mujoco')?.name ||
          pool.graphs[0]?.name;
        if (name) {
          void refreshReadiness();
          const statusId = ++statusRequest.current;
          void getProcessStatus()
            .then((status) => {
              if (!statusStreamReady.current && statusId === statusRequest.current)
                setProcessStatus(status);
            })
            .catch(() => undefined);
          if (await loadPoolGraph(name)) {
            if (remembered && remembered !== name)
              setFallbackNotice(
                lang === 'cn'
                  ? `上次使用的图库文件“${remembered}”不存在，已打开“${name}”。`
                  : `The last graph file “${remembered}” is missing. Opened “${name}”.`,
              );
            return;
          }
        }
      } catch {
        /* Try the active graph if the pool cannot be listed. */
      }
      await refresh();
    })();
  }, []);
  useEffect(() => {
    if (!visible) return;
    let active = true;
    let statusPending = false;
    let identityPending = false;
    const identified = new Set<'ei' | 'eos'>();
    const pollIdentity = (): void => {
      if (!active || identityPending) return;
      const cores = (['ei', 'eos'] as const).filter((core) => !identified.has(core));
      if (!cores.length) return;
      identityPending = true;
      void Promise.all(
        cores.map(async (core) => {
          const identity = await getCoreSetupIdentity(core).catch((error: unknown) => ({
            path: null,
            version: null,
            reason: error instanceof Error ? error.message : String(error),
          }));
          if (identity.version) identified.add(core);
          if (active) setSetupIdentity((previous) => ({ ...previous, [core]: identity }));
        }),
      ).finally(() => {
        identityPending = false;
      });
    };
    pollIdentity();
    let healthPending = false;
    let healthRequest = 0;
    const pollHealth = (): void => {
      if (!active || document.visibilityState !== 'visible' || healthPending) return;
      healthPending = true;
      const requestId = ++healthRequest;
      void getSystemHealth()
        .then((health) => {
          if (active && requestId === healthRequest) {
            setOwnerHealth(health);
            setOwnerHealthStale(false);
          }
        })
        .catch(() => {
          if (active && requestId === healthRequest) setOwnerHealthStale(true);
        })
        .finally(() => {
          healthPending = false;
        });
    };
    const unsubscribe = subscribeRuntimeStatus((snapshot) => {
      statusStreamReady.current = snapshot !== null;
      if (snapshot) {
        ++statusRequest.current;
        ++healthRequest;
        setProcessStatus(snapshot.process_status);
        setOwnerHealth(snapshot.system_health);
        setOwnerHealthStale(false);
      }
    });
    pollHealth();
    const healthTimer = window.setInterval(() => {
      pollHealth();
      if (document.visibilityState === 'visible') pollIdentity();
    }, 1500);
    const statusTimer = window.setInterval(() => {
      if (document.visibilityState !== 'visible' || statusPending || statusStreamReady.current)
        return;
      statusPending = true;
      const requestId = ++statusRequest.current;
      void getProcessStatus()
        .then((status) => {
          if (active && !statusStreamReady.current && requestId === statusRequest.current)
            setProcessStatus(status);
        })
        .catch(() => undefined)
        .finally(() => {
          statusPending = false;
        });
    }, 1500);
    return () => {
      active = false;
      statusStreamReady.current = false;
      unsubscribe();
      ++statusRequest.current;
      window.clearInterval(statusTimer);
      window.clearInterval(healthTimer);
    };
  }, [visible]);
  useEffect(() => {
    if (!visible) return;
    let pending = 0;
    const reloadCatalog = (): void => {
      pending += 1;
      setValidatedEdges([]);
      const requestId = ++catalogReloadRequest.current;
      optionRequest.current += 1;
      setOptionSnapshot(null);
      setAdapterCatalog(null);
      setPackageGeneration((value) => value + 1);
      void getGraphCatalogSnapshot()
        .then((snapshot) => {
          if (!catalogReloadIsCurrent(requestId, catalogReloadRequest.current)) return;
          if (openedPoolFile.current && graphForCatalog.current) {
            updatePoolCatalog(
              layoutFileRef.current.name,
              revisionForCatalog.current,
              graphForCatalog.current,
              snapshot,
            );
            return;
          }
          const { graph: document } = snapshot;
          const catalog = combineNodeTypeCatalogs(snapshot.selected, snapshot.global);
          setTypes(catalog.types);
          setDataTypes(catalog.data_types || []);
          setAdapterCatalog(catalog);
          const currentGraph = catalogReloadGraph(
            document.revision,
            revisionForCatalog.current,
            graphForCatalog.current,
            document.graph,
          );
          const savedReason = graphCatalogReadOnlyReason(snapshot);
          if (currentGraph && !savedReason && noticeForCatalog.current) {
            setGraphLoadError('');
            setDiagnostics(document.diagnostics || []);
          }
          setGraphNotice(
            savedReason ||
              (currentGraph
                ? nodeGraphReadOnlyReason({ ...document, graph: currentGraph }, catalog.types)
                : 'Saved graph revision changed. Reload before saving if the server reports a conflict.'),
          );
        })
        .catch(async (error: unknown) => {
          if (!catalogReloadIsCurrent(requestId, catalogReloadRequest.current)) return;
          if (openedPoolFile.current) {
            const global = await getNodeTypes().catch(() => null);
            if (
              catalogReloadIsCurrent(requestId, catalogReloadRequest.current) &&
              graphForCatalog.current
            ) {
              updatePoolCatalog(
                layoutFileRef.current.name,
                revisionForCatalog.current,
                graphForCatalog.current,
                null,
                global,
              );
            }
            return;
          }
          setGraphNotice('Graph catalog could not be checked.');
          setMessage(error instanceof Error ? error.message : String(error));
        })
        .finally(() => {
          pending -= 1;
        });
    };
    const retryCatalog = (): void => {
      if (
        document.visibilityState !== 'visible' ||
        pending ||
        !noticeForCatalog.current ||
        openingCatalogRequest.current === catalogReloadRequest.current
      )
        return;
      if (graphForCatalog.current) reloadCatalog();
      else {
        pending += 1;
        void refreshForCatalog.current(false, false).finally(() => {
          pending -= 1;
        });
      }
    };
    const retryTimer = window.setInterval(retryCatalog, 5000);
    window.addEventListener('isosui:packages-changed', reloadCatalog);
    window.addEventListener('focus', retryCatalog);
    document.addEventListener('visibilitychange', retryCatalog);
    return () => {
      window.clearInterval(retryTimer);
      window.removeEventListener('isosui:packages-changed', reloadCatalog);
      window.removeEventListener('focus', retryCatalog);
      document.removeEventListener('visibilitychange', retryCatalog);
      catalogReloadRequest.current += 1;
    };
  }, [visible]);
  useEffect(() => {
    let active = true;
    const load = (): void => {
      void getInstalledPackages(true)
        .then((result) => {
          if (active) setInstalledPackages(result.installed);
        })
        .catch((error: unknown) => {
          if (active) setMessage(error instanceof Error ? error.message : String(error), true);
        });
    };
    load();
    window.addEventListener('isosui:packages-changed', load);
    return () => {
      active = false;
      window.removeEventListener('isosui:packages-changed', load);
    };
  }, []);
  useEffect(() => {
    const beforeUnload = (event: BeforeUnloadEvent): void => {
      if (dirty || layoutDirty) event.preventDefault();
    };
    window.addEventListener('beforeunload', beforeUnload);
    return () => window.removeEventListener('beforeunload', beforeUnload);
  }, [dirty, layoutDirty]);
  const edit = (change: (current: NodeGraph) => NodeGraph): void => {
    if (!graph || readOnly) return;
    const next = change(graph);
    if (next === graph || JSON.stringify(next) === JSON.stringify(graph)) return;
    const oldPaths = graphNodes(graph, []).map((entry) => entry.path);
    if (graphNodes(next, []).some((entry) => !oldPaths.includes(entry.path))) {
      setPositions((current) => preserveNodePositions(oldPaths, current));
    }
    editGeneration.current += 1;
    setUndoStack((stack) => [...stack.slice(-49), graph]);
    setRedoStack([]);
    setGraph(next);
    setValidatedEdges([]);
    setDiagnostics([]);
    setWarnings([]);
    setValidationStamp(null);
  };
  const undo = (): void => {
    if (!graph || readOnly || !undoStack.length) return;
    editGeneration.current += 1;
    setRedoStack((stack) => [...stack, graph]);
    setGraph(undoStack[undoStack.length - 1]);
    setDiagnostics([]);
    setWarnings([]);
    setValidationStamp(null);
    setValidatedEdges([]);
    setUndoStack(undoStack.slice(0, -1));
  };
  const redo = (): void => {
    if (!graph || readOnly || !redoStack.length) return;
    editGeneration.current += 1;
    setUndoStack((stack) => [...stack, graph]);
    setGraph(redoStack[redoStack.length - 1]);
    setDiagnostics([]);
    setWarnings([]);
    setValidationStamp(null);
    setValidatedEdges([]);
    setRedoStack(redoStack.slice(0, -1));
  };
  const assignPlane = (path: string, destination: GraphPlane): boolean => {
    if ((planes[path] ?? 'main') === destination) return true;
    layoutGeneration.current += 1;
    setPlanes((current) => {
      const next = { ...current };
      if (destination === 'main') delete next[path];
      else next[path] = destination;
      return next;
    });
    return true;
  };
  const openPlane = (destination: GraphPlane): void => {
    setConnectionStart(null);
    setPlane(destination);
    setSelected([]);
    setSelectedEdge('');
    setEdgeInputInvalid(false);
    setInspectorTarget('none');
  };
  const newPlane = (): void => {
    if (!graph) return;
    const name = window
      .prompt(lang === 'cn' ? '新平面 ID' : 'New plane ID')
      ?.trim()
      .toLowerCase();
    if (!name) return;
    if (!nodeIdPattern.test(name) || graphPlanes.includes(name) || graphPlanes.length >= 128) {
      setMessage(
        lang === 'cn'
          ? '请选择唯一且有效的平面 ID。'
          : 'Choose a unique, valid plane ID. A graph supports up to 128 planes.',
        true,
      );
      return;
    }
    layoutGeneration.current += 1;
    setCustomPlanes((current) => [...current, name]);
    openPlane(name);
  };
  const add = (): void => {
    if (!graph || readOnly || !selectedLibraryType) return;
    const definition = selectedLibraryType;
    try {
      const id = newId.trim() || nextNodeId(graph, definition);
      const instance = definition.core === 'eos' ? eosNodeInstance(graph) : undefined;
      edit((current) => addNode(current, definition, id));
      const path = nodePath(definition, id, instance);
      assignPlane(path, plane);
      inspectNode(path);
      setNewId('');
      setMessage('');
    } catch (error) {
      setMessage(error instanceof Error ? error.message : copy.duplicate, true);
    }
  };
  const inspectEdge = (event: React.MouseEvent, edge: Edge): void => {
    event.preventDefault();
    event.stopPropagation();
    setEdgeInputInvalid(false);
    setSelectedEdge(edge.id);
    setSelected([]);
    setInspectorTarget('edge');
    setControlTab('graph');
  };
  const inspectNode = (path: string): void => {
    setFrontNode(path);
    setSelected([path]);
    setSelectedEdge('');
    setInspectedNode(path);
    setInspectorTarget('node');
    setControlTab('graph');
    setEdgeInputInvalid(false);
  };
  const connect = async (connection: Connection): Promise<void> => {
    if (!graph || readOnly || !connection.source || !connection.target) return;
    const generation = editGeneration.current;
    const output = connection.sourceHandle?.replace(/^out:/, '') || '';
    const input = connection.targetHandle?.replace(/^in:/, '') || '';
    try {
      const candidate = connectNodes(
        graph,
        types,
        connection.source,
        output,
        connection.target,
        input,
      );
      const result = await validateConnection(
        candidate,
        canonicalNodePath(connection.source),
        output,
        canonicalNodePath(connection.target),
        input,
      );
      if (generation !== editGeneration.current) return;
      if (!result.allowed)
        throw new Error(result.diagnostic?.message || 'IsOS rejected this connection.');
      if (!admittedConnection(result, connection.source, output, connection.target, input))
        throw new Error('No owner-supported route delivers this connection.');
      edit(() => candidate);
      setMessage('');
    } catch (error) {
      if (generation === editGeneration.current)
        setMessage(error instanceof Error ? error.message : String(error), true);
    }
  };
  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      if (!visible) return;
      const focused = document.activeElement?.closest<HTMLElement>(
        '.workspace-layer, [data-keyboard-module]',
      );
      const keyboardModule = focused?.dataset.module || focused?.dataset.keyboardModule || front;
      if (keyboardModule !== 'canvas') return;
      const target = event.target;
      if (
        target instanceof Element &&
        target.closest('input, textarea, select, [contenteditable="true"]')
      )
        return;
      if (event.key.toLowerCase() === 'r' && !event.ctrlKey && !event.metaKey && selected.length) {
        event.preventDefault();
        layoutGeneration.current += 1;
        setMirrors((current) => {
          const next = { ...current };
          for (const path of selected)
            next[path] = !(
              next[path] ??
              asyncDemoLayout(entries.map((entry) => entry.path))?.mirrors[path] ??
              false
            );
          return next;
        });
        return;
      }
      if (readOnly) return;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
        event.preventDefault();
        if (event.shiftKey) redo();
        else undo();
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'y') {
        event.preventDefault();
        redo();
      } else if ((event.key === 'Delete' || event.key === 'Backspace') && selected.length) {
        event.preventDefault();
        edit((current) => removeSelectedNodes(current, selected));
        setPositions((current) =>
          Object.fromEntries(Object.entries(current).filter(([path]) => !selected.includes(path))),
        );
        setSelected([]);
        setInspectorTarget('none');
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [graph, undoStack, redoStack, selected, visible, front, readOnly]);
  const validate = async (): Promise<boolean> => {
    if (!graph || !currentGraphFormat) return false;
    setControlTab('graph');
    const generation = editGeneration.current;
    setBusy(true);
    try {
      const result = await validateNodeGraph(graph);
      if (!validationResponseIsCurrent(generation, editGeneration.current)) return false;
      setDiagnostics(result.diagnostics);
      setWarnings(result.warnings || []);
      setValidatedEdges(result.valid && Array.isArray(result.edges) ? result.edges : []);
      setValidationStamp(draftValidationStamp(graph, generation));
      setMessage(
        result.valid
          ? result.warnings?.length
            ? lang === 'cn'
              ? `节点图有效，存在 ${result.warnings.length} 条警告。`
              : `Graph is valid with ${result.warnings.length} warning(s).`
            : copy.valid
          : `${result.diagnostics.length} ${copy.diagnostics.toLowerCase()}`,
        !result.valid,
      );
      return result.valid;
    } catch (error) {
      if (validationResponseIsCurrent(generation, editGeneration.current)) {
        setValidationStamp(null);
        setWarnings([]);
        setMessage(error instanceof Error ? error.message : String(error), true);
      }
      return false;
    } finally {
      setBusy(false);
    }
  };
  const saveSnapshot = async (snapshot: NodeGraph): Promise<string | null> => {
    if (edgeInputInvalid) {
      setMessage(lang === 'cn' ? '请修复连线服务质量字段。' : 'Repair the edge QoS fields.', true);
      return null;
    }
    const generation = editGeneration.current;
    const latest = (await getGraphPool()).graphs;
    setPoolEntries(latest);
    const bound = latest.find((entry) => entry.name === poolName);
    let name = poolName;
    let fileRevision = poolRevision;
    if (!bound) {
      name =
        window
          .prompt(
            lang === 'cn'
              ? '原文件不存在。请输入新文件名：'
              : 'The original file is missing. Name a new graph file:',
            name,
          )
          ?.trim() || '';
      if (!name) return null;
      const existing = latest.find((entry) => entry.name === name);
      if (existing) {
        setMessage(
          lang === 'cn'
            ? '该文件名已存在。请选择其他名称。'
            : 'That file name already exists. Choose another name.',
          true,
        );
        return null;
      }
      fileRevision = '';
    }
    const applyChecked = (targetName: string, targetRevision: string) =>
      validatedApply(
        snapshot,
        targetName,
        targetRevision,
        () => validationResponseIsCurrent(generation, editGeneration.current),
        (checked) => {
          setDiagnostics(checked.diagnostics);
          setWarnings(checked.warnings || []);
          setValidatedEdges(checked.valid && Array.isArray(checked.edges) ? checked.edges : []);
          setValidationStamp(draftValidationStamp(snapshot, generation));
        },
      );
    let result;
    try {
      result = await applyChecked(name, fileRevision);
    } catch (error) {
      const afterFailure = (await getGraphPool()).graphs;
      setPoolEntries(afterFailure);
      if (!bound || afterFailure.some((entry) => entry.name === name)) {
        const savedFile = await getGraphPoolEntry(name).catch(() => null);
        if (savedFile && JSON.stringify(savedFile.graph) === JSON.stringify(snapshot)) {
          setPoolRevision(savedFile.revision);
          setRevision(savedFile.revision);
          setSaved(JSON.stringify(savedFile.graph));
          setPoolName(savedFile.name);
        }
        throw error;
      }
      const newName = window
        .prompt(
          lang === 'cn'
            ? '原文件已删除。请输入新文件名：'
            : 'The file was deleted. Name a new graph file:',
          name,
        )
        ?.trim();
      if (!newName) return null;
      if (afterFailure.some((entry) => entry.name === newName)) {
        setMessage(
          lang === 'cn'
            ? '该文件名已存在。请选择其他名称。'
            : 'That file name already exists. Choose another name.',
          true,
        );
        return null;
      }
      name = newName;
      result = await applyChecked(name, '');
    }
    if (result.state === 'stale') return null;
    if (result.state === 'rejected') {
      setMessage(
        result.validation.diagnostics.map((item) => item.message).join('; ') ||
          (lang === 'cn' ? '图检查失败。' : 'Graph check failed.'),
        true,
      );
      setDiagnosticsOpen(true);
      return null;
    }
    const document = result.document;
    readinessRevision.current = document.revision;
    void refreshReadiness();
    const catalogRequest = ++catalogReloadRequest.current;
    const newerDraft = editGeneration.current !== generation;
    setSaved(JSON.stringify(document.graph));
    setNewEmptyDraft(false);
    setRevision(document.revision);
    setPoolName(name);
    setPoolRevision(document.revision);
    localStorage.setItem('isosui-graph-pool-last-name', name);
    void refreshPool();
    if (!newerDraft) setGraph(document.graph);
    await saveLayout(name, snapshot);
    void getGraphCatalogSnapshot()
      .then((selected) => {
        if (catalogRequest !== catalogReloadRequest.current) return;
        if (selected.graph.revision !== document.revision) return;
        const reason = graphCatalogReadOnlyReason(selected);
        setGraphNotice(reason);
        const catalog = combineNodeTypeCatalogs(selected.selected, selected.global);
        setTypes(catalog.types);
        setDataTypes(catalog.data_types || []);
        setAdapterCatalog(catalog);
      })
      .catch(() => {
        if (catalogRequest === catalogReloadRequest.current) {
          setGraphNotice(
            lang === 'cn' ? '暂时无法刷新节点目录。' : 'Could not refresh the node catalog.',
          );
        }
      });
    setMessage(
      newerDraft
        ? lang === 'cn'
          ? '已保存先前版本，新的修改仍未保存。'
          : 'Earlier draft saved; newer edits remain unsaved.'
        : copy.saved,
    );
    return newerDraft ? null : document.revision;
  };
  const apply = async (): Promise<void> => {
    if (!graph || readOnly || busy || edgeInputInvalid) return;
    setBusy(true);
    try {
      await saveSnapshot(graph);
    } catch (error) {
      showApplyError(error);
    } finally {
      setBusy(false);
    }
  };
  const running = hasActiveDeployment(processStatus);
  const primaryLabel =
    lang === 'cn'
      ? dirty || layoutDirty
        ? running
          ? '保存并重启'
          : '保存并运行'
        : running
          ? '重启'
          : '保存并运行'
      : dirty || layoutDirty
        ? running
          ? 'Save and Restart'
          : 'Save and Run'
        : running
          ? 'Restart'
          : 'Save and Run';
  const runPrimary = async (): Promise<void> => {
    if (!graph || readOnly || busy || stopping || edgeInputInvalid) return;
    if (newEmptyDraft) {
      await apply();
      return;
    }
    setBusy(true);
    setRunPending('preparing');
    onOpenPanel?.('logs');
    const generation = editGeneration.current;
    const stopAtStart = deploymentStopEpoch();
    try {
      const nextRevision = await saveSnapshot(graph);
      if (!nextRevision) return;
      if (generation !== editGeneration.current || stopAtStart !== deploymentStopEpoch()) {
        setMessage(
          lang === 'cn'
            ? '运行前节点图或停止状态已更改，请再次检查。'
            : 'Graph or Stop state changed before run. Check again.',
          true,
        );
        return;
      }
      const latestStatus = await getProcessStatus();
      if (generation !== editGeneration.current || stopAtStart !== deploymentStopEpoch()) {
        setMessage(
          lang === 'cn'
            ? '运行前节点图或停止状态已更改，请再次检查。'
            : 'Graph or Stop state changed before run. Check again.',
          true,
        );
        return;
      }
      const operation = hasActiveDeployment(latestStatus) ? 'restart' : 'run';
      setRunPending('requesting');
      await runDeployment(operation, nextRevision);
      if (stopAtStart !== deploymentStopEpoch()) return;
      const status = await getProcessStatus();
      if (stopAtStart !== deploymentStopEpoch()) return;
      setProcessStatus(status);
      setMessage(processRunFeedback(status, operation, lang));
    } catch (error) {
      if (stopAtStart === deploymentStopEpoch()) showApplyError(error);
    } finally {
      setRunPending(null);
      setBusy(false);
    }
  };
  const stop = async (): Promise<void> => {
    if (stopping) return;
    const before = processStatus;
    const request = requestRunStop(before, onStopIntent, stopDeploymentConverged);
    setStopping(true);
    setMessage(lang === 'cn' ? '正在停止…' : 'Stopping…');
    try {
      const reply = await request;
      const after = await getProcessStatus().catch(() => null);
      const feedback = stopReplyFeedback(reply, before, lang, after);
      setMessage(feedback.text, feedback.alert);
      onStopOutcome?.(feedback, reply.terminal?.run_id || null);
      if (after) setProcessStatus(after);
    } catch (error) {
      const feedback = stopFailureFeedback(error, lang);
      setMessage(feedback.text, feedback.alert);
      onStopOutcome?.(feedback);
    } finally {
      setStopping(false);
    }
  };
  const validationCurrent =
    !!graph && validationDisplayIsCurrent(validationStamp, graph, editGeneration.current);
  const demoLayout = useMemo(() => asyncDemoLayout(entries.map((entry) => entry.path)), [entries]);
  // Endpoints own replies. Keep a source anchor only for separately authored dataflow.
  const connectedOutputs = useMemo(() => {
    const outputs = new Map<string, string[]>();
    for (const entry of entries) {
      for (const binding of Object.values(entry.node.inputs || {})) {
        for (const source of inputSources(binding)) {
          const path = canonicalNodePath(source.node);
          const names = outputs.get(path) || [];
          if (!names.includes(source.output)) names.push(source.output);
          outputs.set(path, names);
        }
      }
    }
    return outputs;
  }, [entries]);
  const compatibleHandles = useMemo(() => {
    const matches = new Map<string, Set<string>>();
    if (!connectionStart || readOnly) return matches;
    const { nodeId, handleId, handleType } = connectionStart;
    const origin = entries.find((entry) => entry.path === nodeId);
    if (!origin || !handleId || !handleType) return matches;
    const originPort = handleId.replace(/^(?:in|out):/, '');
    const fromOutput = handleType === 'source';
    for (const entry of entries) {
      if (entry === origin || (planes[entry.path] ?? 'main') !== plane || !entry.definition)
        continue;
      const groups = portGroups(entry.definition, connectedOutputs.get(entry.path));
      const ports = groups.flatMap((group) =>
        fromOutput ? group.inputs : group.endpoints.length ? [] : group.outputs,
      );
      for (const port of ports) {
        try {
          if (fromOutput) connectionPorts(origin, originPort, entry, port.name);
          else connectionPorts(entry, port.name, origin, originPort);
        } catch {
          continue;
        }
        const handles = matches.get(entry.path) ?? new Set<string>();
        handles.add(`${fromOutput ? 'in' : 'out'}:${port.name}`);
        matches.set(entry.path, handles);
      }
    }
    return matches;
  }, [connectionStart, connectedOutputs, entries, plane, planes, readOnly]);
  const nodes = useMemo<Node<FlowData>[]>(
    () =>
      entries
        .map((entry, index) => ({
          id: entry.path,
          type: 'profile',
          position: positions[entry.path] ||
            demoLayout?.positions[entry.path] || {
              x: 50 + (index % 3) * 330,
              y: 50 + Math.floor(index / 3) * 220,
            },
          ...nodeSizes[entry.path],
          zIndex: frontNode === entry.path ? 2000 : selected.includes(entry.path) ? 1 : 0,
          data: {
            entry,
            compatibleHandles: compatibleHandles.get(entry.path),
            error: diagnostics.some((item) => item.path.includes(entry.path)),
            mirrored: mirrors[entry.path] ?? demoLayout?.mirrors[entry.path] ?? false,
            lang,
            dataTypes,
            currentRun:
              !dirty &&
              currentGraphFormat &&
              processStatus?.state === 'running' &&
              processStatus.run_id_state === 'known' &&
              processStatus.active_revision === revision &&
              processStatus.saved_revision === revision,
            runId: !processStatus
              ? undefined
              : processStatus.state === 'running' || processStatus.state === 'degraded'
                ? processStatus.run_id || null
                : null,
            activeRevision: !processStatus
              ? undefined
              : processStatus.state === 'running' || processStatus.state === 'degraded'
                ? processStatus.active_revision || null
                : null,
            onSelect: inspectNode,
          },
          selected: selected.includes(entry.path),
        }))
        .sort((a, b) => Number(a.id === frontNode) - Number(b.id === frontNode)),
    [
      graph,
      entries,
      connectedOutputs,
      compatibleHandles,
      positions,
      nodeSizes,
      selected,
      frontNode,
      diagnostics,
      mirrors,
      demoLayout,
      lang,
      dataTypes,
      dirty,
      readOnly,
      processStatus,
      revision,
      types,
    ],
  );
  const edges = useMemo<Edge[]>(
    () =>
      entries.flatMap((entry) =>
        Object.entries(entry.node.inputs || {}).flatMap(([input, sources]) => {
          const sourceList = inputSources(sources);
          return sourceList.map((source, inputIndex) => {
            const port = entries
              .find((candidate) => sameNodePath(candidate.path, source.node))
              ?.definition?.outputs.find((item) => item.name === source.output);
            const admitted = validationCurrent
              ? validatedEdges.find(
                  (candidate) =>
                    candidate.source === canonicalNodePath(source.node) &&
                    candidate.output === source.output &&
                    candidate.target === entry.path &&
                    candidate.input === input,
                )
              : undefined;
            const visual = interfaceVisual(
              port,
              admitted ? admitted.frequency_hz : portInput(sources).desired_rate_hz?.max,
              admitted ? admitted.priority : (source.priority ?? 0),
            );
            const id = `${entry.path}:${input}:${inputIndex}:${canonicalNodePath(source.node)}:${source.output}`;
            const label = port?.data_type || source.output;
            const edge = {
              source: canonicalNodePath(source.node),
              sourceHandle: `out:${source.output}`,
              target: entry.path,
              targetHandle: `in:${input}`,
              data: { inputIndex, inputCount: sourceList.length },
            };
            const destinationType = entry.definition?.inputs.find(
              (item) => item.name === input,
            )?.data_type;
            const mismatch =
              !!port?.data_type && !!destinationType && port.data_type !== destinationType;
            const issue = validationCurrent
              ? edgeInputDiagnostics(
                  { ...edge, inputIndex, inputCount: edge.data.inputCount },
                  diagnostics,
                )[0]
              : undefined;
            const reason = mismatch
              ? lang === 'cn'
                ? '载荷类型不匹配'
                : 'Payload type mismatch'
              : issue?.message || '';
            return {
              id,
              ...edge,
              label: reason ? `${label} · ${reason}` : label,
              ariaLabel: `${visual.label}${reason ? ` · ${reason}` : ''}`,
              interactionWidth: 24,
              focusable: true,
              selected: selectedEdge === id,
              className: `${visual.className}${reason ? ' node-graph-edge--invalid' : ''}`,
              style: visual.style as React.CSSProperties,
              animated: false,
            };
          });
        }),
      ),
    [entries, selectedEdge, diagnostics, validatedEdges, validationCurrent, lang],
  );
  const canvas = useMemo(
    () => projectGraphPlane(nodes, edges, planes, plane, lang),
    [nodes, edges, planes, plane, lang],
  );
  const edgeDetail = selectedEdge ? edges.find((edge) => edge.id === selectedEdge) : undefined;
  const visibleInspectorTarget: InspectorTarget =
    (inspectorTarget === 'package' && !selectedPackage) ||
    (inspectorTarget === 'type' && !selectedLibraryType) ||
    (inspectorTarget === 'node' && !chosen) ||
    (inspectorTarget === 'edge' && !edgeDetail) ||
    (inspectorTarget === 'multi' &&
      selected.filter((path) => entries.some((entry) => entry.path === path)).length < 2)
      ? 'none'
      : inspectorTarget;
  useEffect(() => {
    if (inspectorTarget !== 'none' && visibleInspectorTarget === 'none') setInspectorTarget('none');
  }, [inspectorTarget, visibleInspectorTarget]);
  const onNodesChange = (changes: NodeChange[]): void => {
    const nodeChanges = changes.filter(
      (change) => !('id' in change && change.id.startsWith('via:')),
    );
    if (nodeChanges.some((change) => change.type === 'dimensions'))
      setNodeSizes((current) => applyNodeDimensions(current, nodeChanges));
    if (nodeChanges.some((change) => change.type === 'select')) {
      const next = applyNodeSelection(selected, nodeChanges);
      setSelected(next);
      if (next.length > 1) {
        setInspectorTarget('multi');
        setControlTab('graph');
        setSelectedEdge('');
      }
    }
    const moved = nodeChanges.filter(
      (change): change is Extract<NodeChange, { type: 'position' }> =>
        change.type === 'position' && Boolean(change.position),
    );
    if (
      moved.some(
        (change) =>
          change.position &&
          (positions[change.id]?.x !== change.position.x ||
            positions[change.id]?.y !== change.position.y),
      )
    ) {
      layoutGeneration.current += 1;
      setPositions((current) => {
        const next = { ...current };
        for (const change of moved) if (change.position) next[change.id] = change.position;
        return next;
      });
    }
  };
  const startupNotice =
    processStatus?.state === 'stopping'
      ? lang === 'cn'
        ? '正在停止启动…'
        : 'Stopping startup…'
      : processStatus?.state === 'starting' || runPending === 'requesting'
        ? lang === 'cn'
          ? '正在启动部署'
          : 'Starting deployment'
        : runPending === 'preparing'
          ? lang === 'cn'
            ? '正在准备要启动的图'
            : 'Preparing the graph for launch'
          : null;

  const swapLayers = useCallback(
    (): void => setFront((active) => (active === 'canvas' ? 'details' : 'canvas')),
    [],
  );
  const startMiddlePan = (target: Element): ((dx: number, dy: number) => void) | undefined => {
    if (
      !flowInstance ||
      !target.closest('.node-graph-canvas .react-flow') ||
      target.closest('button, input, select, textarea, .react-flow__minimap')
    )
      return undefined;
    const viewport = flowInstance.getViewport();
    return (dx, dy) => {
      void flowInstance.setViewport({
        x: viewport.x + dx,
        y: viewport.y + dy,
        zoom: viewport.zoom,
      });
    };
  };
  const workspaceControls = (
    <button
      type="button"
      className="icon-only"
      aria-label={lang === 'cn' ? '控制层' : 'Control layer'}
      title={lang === 'cn' ? '控制层' : 'Control layer'}
      aria-pressed={front === 'details'}
      onClick={swapLayers}
    >
      <Layers aria-hidden="true" />
    </button>
  );
  const graphExplorer = (
    <GraphPoolExplorer
      names={poolEntries.map((entry) => entry.name)}
      activeName={poolName}
      hasGraph={!!graph}
      activePlanes={graphPlanes}
      plane={plane}
      lang={lang}
      busy={busy}
      onOpen={(name, destination) => {
        if (graphPicker.current) graphPicker.current.open = false;
        if (graph && name === poolName) openPlane(destination);
        else void loadPoolGraph(name, false, destination);
      }}
    />
  );
  const fileControls = (
    <div
      className="node-graph-file-bar"
      role="toolbar"
      aria-label={lang === 'cn' ? '图文件' : 'Graph files'}
    >
      <details className="node-graph-file-picker" ref={graphPicker}>
        <summary>
          <Network aria-hidden="true" />
          <span>
            {poolName || (lang === 'cn' ? '图库' : 'Graph pool')} / {planeLabel(plane, lang)}
          </span>
        </summary>
        <div className="node-graph-file-menu">
          {graphExplorer}
          <small>
            {poolName
              ? lang === 'cn'
                ? `当前编辑：${poolName}${poolFileExists ? '。保存将替换同名文件。' : '。原文件不存在；保存时需要新文件名。'}`
                : `Editing: ${poolName}${poolFileExists ? '. Save will replace the same file.' : '. The file is missing; Save will ask for a new name.'}`
              : lang === 'cn'
                ? '尚未绑定图库文件；保存时需要文件名。'
                : 'No graph file is bound; Save will ask for a name.'}
          </small>
        </div>
      </details>
      <button
        type="button"
        className="icon-only"
        aria-label={lang === 'cn' ? '保存当前图' : 'Save current graph'}
        title={lang === 'cn' ? '保存当前图' : 'Save current graph'}
        disabled={busy || !currentGraphFormat}
        onClick={() => void savePoolGraph()}
      >
        <Save aria-hidden="true" />
        <span className="sr-only">{lang === 'cn' ? '保存文件' : 'Save file'}</span>
      </button>
      <button
        type="button"
        className="icon-only"
        aria-label={lang === 'cn' ? '刷新当前图' : 'Refresh current graph'}
        title={lang === 'cn' ? '刷新当前图' : 'Refresh current graph'}
        disabled={busy}
        onClick={() => void (poolName ? loadPoolGraph(poolName, true, plane) : refresh(true))}
      >
        <RefreshCw aria-hidden="true" />
        <span className="sr-only">
          {lang === 'cn' ? '重新载入当前文件' : 'Reload current file'}
        </span>
      </button>
      <button
        type="button"
        className="icon-only"
        aria-label={lang === 'cn' ? '新建平面' : 'New plane'}
        title={lang === 'cn' ? '新建平面' : 'New plane'}
        disabled={busy || !graph || !currentGraphFormat}
        onClick={newPlane}
      >
        <FilePlus aria-hidden="true" />
      </button>
      <button
        type="button"
        className="icon-only"
        aria-label={lang === 'cn' ? '新建图库图' : 'New graph in pool'}
        title={lang === 'cn' ? '新建图库图' : 'New graph in pool'}
        disabled={busy}
        onClick={() => void newPackageGraph()}
      >
        <FolderPlus aria-hidden="true" />
        <span className="sr-only">{lang === 'cn' ? '新建软件包图' : 'New package graph'}</span>
      </button>
      <button
        type="button"
        className="icon-only"
        aria-label={copy.validate}
        title={copy.validate}
        disabled={busy || !currentGraphFormat}
        onClick={() => void validate()}
      >
        <Check aria-hidden="true" />
        <span className="sr-only">{copy.validate}</span>
      </button>
    </div>
  );
  const toolbar = (
    <div className="node-graph-toolbar">
      <div className="node-graph-actions" role="toolbar" aria-label={copy.title}>
        <button
          className="node-graph-icon-button icon-only"
          type="button"
          onClick={undo}
          disabled={readOnly || !undoStack.length || busy}
          title={`${copy.undo} (Ctrl+Z)`}
          aria-label={copy.undo}
        >
          <HistoryArrow />
        </button>
        <button
          className="node-graph-icon-button icon-only"
          type="button"
          onClick={redo}
          disabled={readOnly || !redoStack.length || busy}
          title={`${copy.redo} (Ctrl+Shift+Z)`}
          aria-label={copy.redo}
        >
          <HistoryArrow redo />
        </button>
        <button
          type="button"
          className="icon-only"
          title={lang === 'cn' ? '显示全图' : 'Fit graph'}
          onClick={() => {
            browserLog(
              'info',
              `Fit graph requested; ${entries.length} nodes; zoom ${flowInstance?.getViewport().zoom ?? 'unknown'}`,
            );
            setViewLost(false);
            void flowInstance?.fitView({ padding: 0.15, duration: 200 });
          }}
        >
          <Scan aria-hidden="true" />
          <span className="sr-only">{lang === 'cn' ? '显示全图' : 'Fit graph'}</span>
        </button>
        <button
          type="button"
          className="node-graph-primary-action icon-only"
          onClick={() => void runPrimary()}
          disabled={readOnly || busy || !graph || edgeInputInvalid}
          title={
            lang === 'cn'
              ? '保存更改（如有）并启动；运行中则重启'
              : 'Save changes if needed, then start or restart the deployment'
          }
        >
          <Play aria-hidden="true" />
          <span className="sr-only">{newEmptyDraft ? copy.apply : primaryLabel}</span>
        </button>
        {(toolbarHost || running || busy) && (
          <button
            type="button"
            className="isos-workbench__stop icon-only"
            onClick={() => void stop()}
            disabled={stopping}
            aria-label={lang === 'cn' ? '停止部署' : 'Stop deployment'}
            title={lang === 'cn' ? '停止部署' : 'Stop deployment'}
          >
            <Square aria-hidden="true" />
            <span className="sr-only">{lang === 'cn' ? '停止' : 'Stop'}</span>
          </button>
        )}
        <button
          type="button"
          className="icon-only"
          title={copy.apply}
          onClick={() => void apply()}
          disabled={readOnly || busy || !graph || edgeInputInvalid}
        >
          <Upload aria-hidden="true" />
          <span className="sr-only">{copy.apply}</span>
        </button>
        <div className="graph-hover-info">
          <button
            type="button"
            className="icon-only"
            aria-label={lang === 'cn' ? '图修订' : 'Graph revision'}
          >
            <Info aria-hidden="true" />
          </button>
          <span className="graph-hover-info__detail">
            {dirty || layoutDirty ? copy.dirty : copy.clean} · {copy.savedRevision}:{' '}
            {revision.slice(0, 8) || '—'} · {copy.activeRevision}:{' '}
            {processStatus?.active_revision?.slice(0, 8) || '—'}
          </span>
        </div>
      </div>
      <div
        className="node-graph-core-statuses"
        aria-label={lang === 'cn' ? '归属方状态' : 'Owner status'}
      >
        <CoreStatusBadge
          name="EI"
          identity={setupIdentity.ei}
          readinessCheck={readinessCheck}
          health={ownerHealth}
          core={readiness?.cores.find((core) => core.core === 'ei')}
          lang={lang}
        />
        <CoreStatusBadge
          name="EOS"
          identity={setupIdentity.eos}
          readinessCheck={readinessCheck}
          health={ownerHealth}
          core={readiness?.cores.find((core) => core.core === 'eos')}
          lang={lang}
        />
      </div>
      <nav
        className="node-graph-workspace-controls"
        aria-label={lang === 'cn' ? '工作台图层' : 'Workbench layers'}
      >
        {workspaceControls}
      </nav>
    </div>
  );
  return (
    <ReactFlowProvider>
      <main className="node-graph-manager">
        {toolbarHost === undefined
          ? toolbar
          : toolbarHost && visible && createPortal(toolbar, toolbarHost)}
        {!onNoticesChange && (
          <>
            {extensionNotice && (
              <p className="node-graph-error" role="alert">
                {extensionNotice}
              </p>
            )}
            {catalogNotice && (
              <p className="node-graph-error" role="alert">
                {catalogNotice}
              </p>
            )}
            {fallbackNotice && (
              <p className="node-graph-note" role="status">
                {fallbackNotice}
              </p>
            )}
            {graphNotice && (
              <p className="node-graph-error" role="alert">
                {lang === 'cn' ? '节点图提示：' : 'Graph notice: '}
                {graphNotice}
              </p>
            )}
            {viewLost && (
              <p className="node-graph-note" role="status">
                {lang === 'cn'
                  ? '节点可能在视野之外。使用“显示全图”恢复。'
                  : 'Nodes may be outside the view. Use Fit graph to recover.'}
              </p>
            )}
            {processStatus?.last_error && (
              <p className="node-graph-error" role="alert">
                {processStatus.last_error}
              </p>
            )}
          </>
        )}
        {startupNotice && (
          <p className="node-graph-note" role="status">
            {startupNotice}
            {onOpenPanel && (
              <>
                {' '}
                ·{' '}
                <button type="button" onClick={() => onOpenPanel('logs')}>
                  {lang === 'cn' ? '查看日志' : 'View Logs'}
                </button>
              </>
            )}
          </p>
        )}
        {ownerHealthStale && (
          <p className="node-graph-note" role="status">
            {lang === 'cn'
              ? '暂时无法更新 EI 和 EOS 状态。'
              : 'Waiting for an updated EI and EOS status.'}
          </p>
        )}
        {graphLoadError && (
          <p className="node-graph-error" role="alert">
            {lang === 'cn'
              ? '无法打开已保存的节点图。请在图库中选择图。'
              : 'The saved graph cannot be opened. Choose a graph from the pool.'}
          </p>
        )}
        <WorkspaceLayers
          lang={lang}
          enabled={visible}
          front={front}
          back={back}
          onSwap={swapLayers}
          onMiddlePanStart={startMiddlePan}
          modules={{
            details: (
              <div
                id="node-graph-sidebar"
                className="canvas-card node-graph-sidebar"
                aria-label={lang === 'cn' ? '控制层' : 'Control layer'}
              >
                <header className="node-graph-library-context">{fileControls}</header>
                <section id="node-graph-library" className="node-graph-library">
                  <nav
                    className="node-graph-control-tabs"
                    aria-label={lang === 'cn' ? '控制面板' : 'Control panels'}
                  >
                    <button
                      type="button"
                      aria-pressed={controlTab === 'graph'}
                      aria-controls="node-graph-inspector"
                      onClick={() => setControlTab('graph')}
                    >
                      {lang === 'cn' ? '图控制' : 'Graph controls'}
                    </button>
                    <button
                      type="button"
                      aria-pressed={controlTab === 'library'}
                      aria-controls="node-graph-library-panel"
                      onClick={() => setControlTab('library')}
                    >
                      {copy.catalog}
                    </button>
                    <button
                      type="button"
                      aria-pressed={controlTab === 'wiring'}
                      aria-controls="node-graph-wiring"
                      onClick={() => setControlTab('wiring')}
                    >
                      {lang === 'cn' ? '布线指南' : 'Wiring guide'}
                    </button>
                    {settings && (
                      <button
                        type="button"
                        aria-pressed={controlTab === 'settings'}
                        aria-controls="node-graph-settings"
                        onClick={() => setControlTab('settings')}
                      >
                        {lang === 'cn' ? '设置' : 'Settings'}
                      </button>
                    )}
                  </nav>
                </section>
                <div className="node-graph-control-content">
                  {settings && (
                    <div
                      id="node-graph-settings"
                      className="node-graph-control-settings"
                      hidden={controlTab !== 'settings'}
                    >
                      {settings}
                    </div>
                  )}
                  <section
                    id="node-graph-wiring"
                    className="node-graph-guide workbench-article workbench-article--page"
                    aria-label={lang === 'cn' ? '布线指南' : 'Wiring guide'}
                    hidden={controlTab !== 'wiring'}
                  >
                    <header className="workbench-article__intro">
                      <h1>{lang === 'cn' ? '布线指南' : 'Wiring guide'}</h1>
                      <p>{copy.port}</p>
                    </header>
                    <p>{copy.hint}</p>
                    <div
                      className="node-graph-legend"
                      aria-label={lang === 'cn' ? '端口颜色' : 'Port colors'}
                    >
                      <h3>
                        {lang === 'cn' ? '端口颜色：准确数据类型' : 'Port color: exact data type'}
                      </h3>
                      {(dataTypes.length
                        ? dataTypes.slice(0, 5).map((item) => item.id)
                        : ['camera_frame', 'vision_frame', 'base_observation']
                      ).map((id) => (
                        <span
                          key={id}
                          style={{ '--port': dataTypeColor(id) } as React.CSSProperties}
                        >
                          <i aria-hidden="true" />
                          {id}
                        </span>
                      ))}
                    </div>
                    <div
                      className="node-graph-interface-legend"
                      aria-label={lang === 'cn' ? '接口视觉规则' : 'Interface visual rules'}
                    >
                      <strong>{lang === 'cn' ? '接口视觉规则' : 'Interface visual rules'}</strong>
                      <span>
                        {lang === 'cn'
                          ? '订阅端口内凹，发布端口外凸。服务和动作各用一个连接点。服务由两种形状组成，动作由三种形状组成。'
                          : 'Sub ports have notches and Pub ports have tabs. Each service or action uses one connection point, with two shapes for a service and three for an action.'}
                      </span>
                      <span>
                        {lang === 'cn'
                          ? '连线图案表示连线上限：<1 Hz 稀疏点；1–<10 Hz 点线；10–<30 Hz 长划线；≥30 Hz 实线；无限制为长短交替线'
                          : 'Line pattern shows edge cap: <1 Hz sparse dots; 1–<10 Hz dotted; 10–<30 Hz long dashes; ≥30 Hz solid; unlimited alternating dash'}
                      </span>
                      <span>
                        {lang === 'cn'
                          ? '连线颜色表示优先级：红色较高，蓝色较低；具体 nice 值见连线详情'
                          : 'Line color shows priority: red is higher, blue is lower; inspect the line for its exact nice value'}
                      </span>
                    </div>
                  </section>
                  <section
                    id="node-graph-inspector"
                    className="node-graph-side workbench-article workbench-article--page"
                    aria-label={copy.inspector}
                    hidden={controlTab !== 'graph' && controlTab !== 'library'}
                  >
                    <section
                      id="node-graph-library-panel"
                      className="node-graph-library-panel workbench-article"
                      aria-label={copy.catalog}
                      hidden={controlTab !== 'library'}
                    >
                      <header className="workbench-article__intro">
                        <h1>{copy.catalog}</h1>
                        <p>
                          {lang === 'cn'
                            ? '在内置节点和已安装的软件包中选择要添加到当前平面的节点。'
                            : 'Choose a built-in or package node to add to the current plane.'}
                        </p>
                      </header>
                      <CatalogBrowser
                        types={availableTypes.filter((type) => !type.package)}
                        value={typeId}
                        lang={lang}
                        onChange={selectLibraryType}
                      />
                      <PackageLibrary
                        installed={installedPackages}
                        types={availableTypes}
                        graphSlots={packageSlots}
                        selectedPin={selectedPackagePin}
                        selectedType={typeId}
                        lang={lang}
                        onSelectPackage={(pin) => {
                          if (pin !== selectedPackagePin) {
                            if (
                              packageConfigDirty &&
                              !window.confirm(
                                lang === 'cn'
                                  ? '软件包配置有未保存的修改。要切换软件包吗？'
                                  : 'Package configuration has unsaved changes. Switch packages?',
                              )
                            )
                              return false;
                            setPackageConfigDirty(false);
                            setSelectedPackagePin(pin);
                          }
                          setInspectorTarget('package');
                          return true;
                        }}
                        onSelectType={selectLibraryType}
                        onRefresh={() => void refreshLibraries()}
                      />
                      <input
                        aria-label={copy.id}
                        value={newId}
                        placeholder={
                          graph && selectedLibraryType
                            ? nextNodeId(graph, selectedLibraryType)
                            : copy.id
                        }
                        onChange={(event) => setNewId(event.target.value.toLowerCase())}
                      />
                      <button
                        type="button"
                        onClick={add}
                        disabled={readOnly || !graph || !selectedLibraryType}
                      >
                        {copy.add}
                      </button>
                    </section>
                    {selectedPackage && (
                      <div hidden={visibleInspectorTarget !== 'package'}>
                        {/* Keep the configuration draft mounted across inspector selections. */}
                        <section
                          className="node-package-details"
                          style={
                            {
                              '--package-accent': packageAccent(selectedPackagePin),
                            } as React.CSSProperties
                          }
                        >
                          <h2>
                            <Package className="explorer-folder-icon" aria-hidden="true" />
                            {installedPackageLabel(selectedPackage)}
                          </h2>
                          <dl>
                            <dt>{lang === 'cn' ? '来源' : 'Source'}</dt>
                            <dd>
                              {selectedPackage.source_kind === 'local_source'
                                ? lang === 'cn'
                                  ? '源码'
                                  : 'source'
                                : selectedPackage.local_link
                                  ? lang === 'cn'
                                    ? '本机链接'
                                    : 'Local link'
                                  : lang === 'cn'
                                    ? '已安装归档'
                                    : 'Installed archive'}
                            </dd>
                            <dt>{lang === 'cn' ? '源提交' : 'Source commit'}</dt>
                            <dd>
                              <code>{selectedPackage.source_commit || '—'}</code>
                            </dd>
                            <dt>SHA-256</dt>
                            <dd>
                              <code>{selectedPackage.asset_sha256 || '—'}</code>
                            </dd>
                          </dl>
                          {selectedPackage.configurable ? (
                            <PackageConfigPanel
                              key={selectedPackagePin}
                              id={selectedPackage.id}
                              version={selectedPackage.version}
                              packageUuid={
                                isUuidInstalledPackage(selectedPackage)
                                  ? selectedPackage.package_uuid
                                  : undefined
                              }
                              lang={lang}
                              selection={packageCheckSelection}
                              onDirtyChange={setPackageConfigDirty}
                              onSaved={() =>
                                window.dispatchEvent(new Event('isosui:packages-changed'))
                              }
                            />
                          ) : (
                            <p>
                              {lang === 'cn'
                                ? '此软件包没有配置描述。'
                                : 'This package has no configuration descriptor.'}
                            </p>
                          )}
                        </section>
                      </div>
                    )}
                    {controlTab === 'graph' && visibleInspectorTarget === 'edge' && edgeDetail ? (
                      <>
                        <EdgeIdlPanel
                          key={edgeDetail.id}
                          edge={edgeDetail}
                          entries={entries}
                          dataTypes={dataTypes}
                          diagnostics={diagnostics}
                          validated={validationCurrent}
                          processStatus={processStatus}
                          lang={lang}
                        />
                        <button
                          type="button"
                          disabled={readOnly}
                          onClick={() => {
                            edit((current) =>
                              disconnectInput(
                                current,
                                edgeDetail.target,
                                String(edgeDetail.targetHandle).replace(/^in:/, ''),
                                edgeDetail.source,
                                String(edgeDetail.sourceHandle).replace(/^out:/, ''),
                              ),
                            );
                            setSelectedEdge('');
                            setInspectorTarget('none');
                          }}
                        >
                          {copy.disconnect}
                        </button>
                      </>
                    ) : controlTab === 'graph' && visibleInspectorTarget === 'node' && chosen ? (
                      <NodeInspector
                        key={chosen.path}
                        graph={graph!}
                        onGraphChange={edit}
                        entry={chosen}
                        entries={entries}
                        dataTypes={dataTypes}
                        lang={lang}
                        options={displayOptions}
                        optionsCurrent={!!nodeOptions && optionErrorDraft !== draftKey}
                        optionsFailed={
                          !optionRefreshing && (!nodeOptions || optionErrorDraft === draftKey)
                        }
                        adapterPreviewAvailable={!!previewOptions}
                        runId={processStatus?.run_id || null}
                        activeRevision={processStatus?.active_revision || null}
                        currentRun={
                          !dirty &&
                          currentGraphFormat &&
                          processStatus?.state === 'running' &&
                          processStatus.run_id_state === 'known' &&
                          processStatus.active_revision === revision &&
                          processStatus.saved_revision === revision
                        }
                        onPart={(binding) => {
                          try {
                            edit((current) => setPartBinding(current, chosen.path, binding, types));
                            setMessage('');
                          } catch (error) {
                            setMessage(
                              error instanceof Error ? error.message : String(error),
                              true,
                            );
                          }
                        }}
                        onParts={(parts) => {
                          try {
                            edit((current) =>
                              setDispatcherParts(current, chosen.path, parts, types),
                            );
                            setMessage('');
                          } catch (error) {
                            setMessage(
                              error instanceof Error ? error.message : String(error),
                              true,
                            );
                          }
                        }}
                        onBind={(target) => {
                          try {
                            edit((current) =>
                              bindPrimitiveTarget(current, types, chosen.path, target),
                            );
                            setMessage('');
                          } catch (error) {
                            setMessage(
                              error instanceof Error ? error.message : String(error),
                              true,
                            );
                          }
                        }}
                        onChange={(change) =>
                          edit((current) => updateNode(current, chosen.path, change))
                        }
                        onRename={(id) => {
                          try {
                            edit((current) => renameNode(current, chosen.path, id));
                            const newPath = `${chosen.path.slice(0, chosen.path.lastIndexOf('/') + 1)}${id}`;
                            assignPlane(newPath, planes[chosen.path] ?? 'main');
                            setSelected([newPath]);
                            setInspectedNode(newPath);
                            setMessage('');
                          } catch {
                            setMessage(copy.duplicate, true);
                          }
                        }}
                        onRemove={() => {
                          edit((current) => removeNode(current, chosen.path));
                          setPositions((current) =>
                            Object.fromEntries(
                              Object.entries(current).filter(([path]) => path !== chosen.path),
                            ),
                          );
                          setSelected([]);
                          setInspectorTarget('none');
                        }}
                        readOnly={readOnly}
                        liveInfo={
                          chosen.node.node_type === 'eos.hardware.status.pool@v0.2' && (
                            <CollapsibleFieldset title={lang === 'cn' ? '实时状态' : 'Live status'}>
                              <ArmMonitorView
                                lang={lang}
                                reading={monitorReading}
                                expectedRunId={processStatus?.run_id}
                                expectedRevision={processStatus?.active_revision}
                                compact
                              />
                            </CollapsibleFieldset>
                          )
                        }
                        profileTools={
                          <>
                            <CollapsibleFieldset title={lang === 'cn' ? '图平面' : 'Graph plane'}>
                              <label>
                                {lang === 'cn' ? '移动到平面' : 'Move to plane'}
                                <select
                                  value={planes[chosen.path] ?? 'main'}
                                  onChange={(event) => {
                                    const destination = event.target.value as GraphPlane;
                                    if (assignPlane(chosen.path, destination))
                                      openPlane(destination);
                                  }}
                                >
                                  {graphPlanes.map((item) => (
                                    <option value={item} key={item}>
                                      {planeLabel(item, lang)}
                                    </option>
                                  ))}
                                </select>
                              </label>
                            </CollapsibleFieldset>
                            <PortRateEditor
                              entry={chosen}
                              entries={entries}
                              lang={lang}
                              onDisconnect={(input, source, output) =>
                                edit((current) =>
                                  disconnectInput(current, chosen.path, input, source, output),
                                )
                              }
                              onChange={(input, rate) =>
                                edit((current) =>
                                  updateDesiredRate(current, chosen.path, input, rate),
                                )
                              }
                            />
                            {chosen.node.node_type === poolWriterType && (
                              <CollapsibleFieldset
                                title={lang === 'cn' ? '池写入配置' : 'Pool writer configuration'}
                              >
                                <PoolWriterEditor
                                  key={chosen.path}
                                  entry={chosen}
                                  pools={
                                    graph?.eos_instances?.[chosen.path.split('/')[1]]?.pools || {}
                                  }
                                  lang={lang}
                                  disabled={readOnly}
                                  budget={
                                    graph?.eos_instances?.[chosen.path.split('/')[1]]
                                      ?.pool_budget_bytes
                                  }
                                  recommendedBytes={
                                    dataTypes.find(
                                      (type) =>
                                        type.id === chosen.definition?.outputs[0]?.data_type,
                                    )?.max_payload_bytes
                                  }
                                  onChange={(id: string, limits?: WriterPoolLimits) => {
                                    try {
                                      edit((current) =>
                                        setWriterPool(
                                          current,
                                          chosen.path,
                                          id,
                                          types,
                                          dataTypes,
                                          limits,
                                        ),
                                      );
                                      setMessage('');
                                    } catch (error) {
                                      setMessage(
                                        error instanceof Error ? error.message : String(error),
                                        true,
                                      );
                                    }
                                  }}
                                />
                              </CollapsibleFieldset>
                            )}
                          </>
                        }
                      />
                    ) : controlTab === 'graph' &&
                      visibleInspectorTarget === 'multi' &&
                      selected.length > 1 ? (
                      <div className="node-graph-multi-selection workbench-article">
                        <h1>{lang === 'cn' ? '所选节点' : 'Selected nodes'}</h1>
                        <p>
                          <strong>{selected.length}</strong> {copy.selectedCount}
                        </p>
                        <button
                          type="button"
                          disabled={readOnly}
                          onClick={() => {
                            edit((current) => removeSelectedNodes(current, selected));
                            setPositions((current) =>
                              Object.fromEntries(
                                Object.entries(current).filter(
                                  ([path]) => !selected.includes(path),
                                ),
                              ),
                            );
                            setSelected([]);
                            setInspectorTarget('none');
                          }}
                        >
                          {copy.remove}
                        </button>
                      </div>
                    ) : visibleInspectorTarget === 'type' && selectedLibraryType ? (
                      <div className="node-library-type-details workbench-article__section">
                        <h2>{selectedLibraryType.id}</h2>
                        <p>
                          {selectedLibraryType.core} / {selectedLibraryType.layer} /{' '}
                          {selectedLibraryType.group}
                        </p>
                        <p>
                          {packagePin(selectedLibraryType) || (lang === 'cn' ? '内置' : 'Built-in')}
                        </p>
                        <p>{selectedLibraryType.description || '—'}</p>
                      </div>
                    ) : visibleInspectorTarget === 'package' || controlTab === 'library' ? null : (
                      <header className="workbench-article__intro">
                        <h1>{lang === 'cn' ? '图控制' : 'Graph controls'}</h1>
                        <p>{copy.noSelection}</p>
                      </header>
                    )}
                    <details
                      className="node-graph-panel"
                      hidden={controlTab !== 'graph'}
                      open={diagnosticsOpen}
                      onToggle={(event) => setDiagnosticsOpen(event.currentTarget.open)}
                    >
                      <summary>
                        <strong>{copy.diagnostics}</strong>
                        <span>{diagnostics.length + warnings.length || '✓'}</span>
                      </summary>
                      {validationCurrent || warnings.length ? (
                        diagnostics.length || warnings.length ? (
                          <ul>
                            {[...diagnostics, ...warnings].map((item, index) => (
                              <li key={index}>
                                <button
                                  className="node-graph-diagnostic"
                                  type="button"
                                  onClick={() => {
                                    const path = entries.find((entry) =>
                                      item.path.includes(entry.path),
                                    )?.path;
                                    if (path) inspectNode(path);
                                  }}
                                >
                                  <strong>
                                    {index < diagnostics.length
                                      ? lang === 'cn'
                                        ? '错误'
                                        : 'Error'
                                      : lang === 'cn'
                                        ? '警告'
                                        : 'Warning'}
                                  </strong>
                                  <code>{item.path}</code>
                                  <span>{item.message}</span>
                                </button>
                              </li>
                            ))}
                          </ul>
                        ) : (
                          <p>{copy.valid}</p>
                        )
                      ) : (
                        <p>
                          {lang === 'cn'
                            ? '当前草稿尚未检查。'
                            : 'Current draft has not been checked.'}
                        </p>
                      )}
                    </details>
                  </section>
                </div>
              </div>
            ),
            canvas: (
              <div
                className="node-graph-canvas"
                ref={canvasRef}
                aria-label={lang === 'cn' ? '图层' : 'Graph layer'}
                onPointerDownCapture={(event) => {
                  if (
                    canvasFocused &&
                    event.button === 0 &&
                    (event.target as HTMLElement).classList.contains('react-flow__pane')
                  )
                    event.currentTarget.parentElement?.focus();
                  activeGesture.current = event.button === 0;
                }}
                onPointerUpCapture={() => {
                  activeGesture.current = false;
                }}
                onPointerCancelCapture={() => {
                  activeGesture.current = false;
                  setConnectionStart(null);
                }}
                onMouseMove={revealOverview}
                onTouchMove={revealOverview}
              >
                {graph ? (
                  <ReactFlow
                    nodes={canvas.nodes}
                    edges={canvas.edges}
                    snapToGrid
                    snapGrid={GRAPH_GRID}
                    nodeTypes={nodeTypes}
                    nodesConnectable={!readOnly}
                    elementsSelectable
                    elevateNodesOnSelect={false}
                    onInit={(instance) => {
                      setFlowInstance(instance);
                      browserLog('debug', 'Graph canvas initialized');
                    }}
                    onEdgeClick={inspectEdge}
                    onMove={revealOverview}
                    onNodesChange={onNodesChange}
                    onConnectStart={(_, start) => setConnectionStart(start)}
                    onConnectEnd={() => setConnectionStart(null)}
                    onConnect={connect}
                    onNodeClick={(_, node) => {
                      if (node.type !== 'via') inspectNode(node.id);
                    }}
                    onNodeDragStart={(_, node) => setFrontNode(node.id)}
                    onSelectionStart={() => {
                      activeGesture.current = true;
                    }}
                    onSelectionEnd={() => {
                      activeGesture.current = false;
                    }}
                    selectionOnDrag
                    selectionMode={SelectionMode.Partial}
                    panOnDrag={false}
                    deleteKeyCode={null}
                    onPaneClick={() => {
                      setSelected([]);
                      setSelectedEdge('');
                      setInspectorTarget('none');
                      setEdgeInputInvalid(false);
                    }}
                    zoomOnDoubleClick={false}
                    minZoom={0.2}
                    maxZoom={2}
                  >
                    <CanvasGrid />
                    <MiniMap
                      className={
                        showOverview ? 'node-graph-minimap--visible' : 'node-graph-minimap--hidden'
                      }
                      pannable
                      zoomable
                    />
                  </ReactFlow>
                ) : (
                  <div className="node-graph-empty">
                    <p>{copy.disconnected}</p>
                    <button type="button" onClick={() => void refresh()}>
                      {copy.connect}
                    </button>
                  </div>
                )}
                {graph && !canvas.nodes.length && (
                  <p className="node-graph-empty">{copy.noNodes}</p>
                )}
                {monitor}
              </div>
            ),
          }}
        />
      </main>
    </ReactFlowProvider>
  );
}
