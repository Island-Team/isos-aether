import Scan from 'lucide-react/icons/scan';
import Layers from 'lucide-react/icons/layers';
import Upload from 'lucide-react/icons/upload';
import RefreshCw from 'lucide-react/icons/refresh-cw';
import FolderPlus from 'lucide-react/icons/folder-plus';
import FilePlus from 'lucide-react/icons/file-plus';
import Info from 'lucide-react/icons/info';
import { WorkspaceLayers, type WorkspaceModule } from '../WorkspaceLayers';
import Play from 'lucide-react/icons/play';
import Square from 'lucide-react/icons/square';
import Network from 'lucide-react/icons/network';
import Package from 'lucide-react/icons/package';
import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import ReactFlow, {
  MiniMap,
  ReactFlowProvider,
  SelectionMode,
  type Connection,
  type Edge,
  type Node,
  type NodeChange,
  type ReactFlowInstance,
} from 'reactflow';
import {
  GRAPH_VERSION,
  catalogTypeKey,
  graphSnapshotMatches,
  getGraphLibrarySnapshot,
  getNodeTypes,
  getNodeProfile,
  applyNodeGraph,
  putGraphPoolEntry,
  getGraphPool,
  getGraphPoolEntry,
  getGraphLayout,
  putGraphLayout,
  graphLibraryNotice,
  graphPackageSlots,
  profilesForGraph,
  nodeGraphHasEditableShape,
  nodeGraphReadOnlyReason,
  type DataTypeDefinition,
  type GraphPoolEntry,
  type NodeGraph,
  type NodeGraphDiagnostic,
  type NodeTypeCatalog,
  type NodeTypeDefinition,
  type WebUiGraphLayoutDocument,
} from '@/services/isos/node-graph';
import {
  getInstalledPackages,
  installedPackageKey,
  installedPackageLabel,
  installedPackageSelectionCandidate,
  isUuidInstalledPackage,
  type InstalledPackage,
} from '@/services/isos/packages';
import {
  getProcessStatus,
  graphRunForRevision,
  getCoreReadiness,
  getCoreSetupIdentity,
  type CoreSetupIdentity,
  type CoreReadiness,
} from '@/services/isos/deployment';
import { type Language } from '@/types';
import {
  hasActiveDeployment,
  processRunFeedback,
  stopReplyFeedback,
  stopFailureFeedback,
} from '../deployment/deployment-feedback';
import {
  addNode,
  eosNodeInstance,
  addableTypes,
  nodeIdPattern,
  connectNodes,
  DraftConnectionMismatch,
  draftConnectionIssue,
  connectionPorts,
  disconnectInput,
  graphNodes,
  inputSources,
  nextNodeId,
  nodePath,
  packageGraphDraft,
  removeNode,
  renameNode,
  updateNode,
} from './node-graph-edits';
import { type PoolReadPort } from './GraphPorts';
import { actionRequestPort, isActionCaller, type PortDirection } from './port-presentation';
import { projectionDirection } from './node-extensions';
import { GraphPoolExplorer } from './GraphPoolExplorer';
import {
  CanvasGrid,
  nodePlane,
  planeLabel,
  projectGraphPlane,
  type PassageData,
} from './GraphPlanes';
import { portRateEdgeTypes } from './PortRateEdge';
import { portRateKey, usePortRates } from './port-rates';
import { interfaceVisual, dataTypeColor } from './node-visuals';
import {
  applyNodeDimensions,
  applyNodeSelection,
  GRAPH_GRID,
  isPassageId,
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
import { edgeInputDiagnostics, updateEdgeQos } from './edge-editing';
import {
  requestRunStop,
  deploymentStopEpoch,
  setWorkbenchProcessStatus as setProcessStatus,
  useWorkbenchStatus,
  runDeployment,
  stopDeploymentConverged,
} from '../deployment/deployment-control';
import { browserLog } from '@/services/isos/logs';
import { publishUiMessage } from '@/services/isos/ui-messages';
import { diagnosticTargetsNode, graphApplyDiagnostics } from './graph-validation';
import { CatalogBrowser, packageAccent, packagePin } from '../packages/CatalogBrowser';
import { PackageLibrary } from '../packages/PackageLibrary';
import { PackageConfigPanel } from '../packages/PackageConfigPanel';
import { NoticeItems, type WorkbenchNotice } from '../monitor/UiMessages';
import { ArmMonitorView, useArmMonitor } from '../monitor/ArmMonitor';
import { DEFAULT_MONITOR_REFRESH_HZ } from '@/services/isos/monitor';
import { catalogReloadGraph, catalogReloadIsCurrent, draftAdapterOptions } from './CatalogSelector';
import { CollapsibleFieldset } from '@/components/ui/CollapsibleFieldset';
import { IsosApiError } from '@/services/isos/transport';
import './node-graph-manager.scss';
import './graph-card.scss';
import { FlowNode, type FlowData } from './FlowNode';
import { CoreStatusBadge, type ReadinessCheck } from '../deployment/CoreStatusBadge';
import { EdgeInspector } from './EdgeInspector';
import { GraphInspector } from './GraphInspector';

interface Props {
  monitor?: React.ReactNode;
  settings?: React.ReactNode;
  showSettings?: boolean;
  layerFocusRequest?: number;
  lang: Language;
  visible?: boolean;
  onDirtyChange?: (dirty: boolean) => void;
  launchRef?: React.MutableRefObject<((operation?: 'run' | 'restart') => Promise<void>) | null>;
  onLaunchAvailability?: (available: boolean) => void;
  onMonitorGraphChange?: (document: { graph: NodeGraph; revision: string } | null) => void;
  onMonitorDiagnostics?: (items: NodeGraphDiagnostic[]) => void;
  onNoticesChange?: (notices: WorkbenchNotice[]) => void;
  onOpenPanel?: (name: 'logs') => void;
  toolbarHost?: HTMLElement | null;
  onStopIntent?: (runId: string | null) => void;
  onStopOutcome?: (feedback: { text: string; alert: boolean }, terminalRun?: string | null) => void;
}
type InspectorTarget = 'none' | 'package' | 'type' | 'node' | 'edge' | 'multi';
const COPY = {
  en: {
    title: 'Node graph',
    connect: 'Connect to local IsOS',
    add: 'Add node',
    refresh: 'Refresh',
    apply: 'Apply graph',
    savedBeforeApply: 'Graph draft saved.',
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
    hint: 'Box-select nodes from empty canvas with the left button in front or the right button behind Control. Drag with the middle button to pan while Graph has keyboard focus. Delete removes selected nodes.',
    savedRevision: 'Saved',
    activeRevision: 'Active',
  },
  cn: {
    title: '节点图',
    connect: '连接本机 IsOS',
    add: '添加节点',
    refresh: '刷新',
    apply: '应用节点图',
    savedBeforeApply: '图草稿已保存。',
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
    hint: '从画布空白处拖动可框选节点。图层在前景时用左键，在控制层后方时用右键。图层拥有键盘焦点时，中键拖动可平移。Delete 删除选中节点。',
    savedRevision: '已保存',
    activeRevision: '运行中',
  },
} as const;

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

const POOL_WIRE_DISPLAY_PRIORITY = -10;

const nodeTypes = { profile: FlowNode };
export function NodeGraphManager({
  monitor,
  settings,
  showSettings = false,
  layerFocusRequest,
  lang,
  visible = true,
  onDirtyChange,
  launchRef,
  onLaunchAvailability,
  onMonitorGraphChange,
  onMonitorDiagnostics,
  onNoticesChange,
  onOpenPanel,
  toolbarHost,
  onStopIntent,
  onStopOutcome,
}: Props): React.ReactElement {
  const copy = COPY[lang];
  const [connectionStart, setConnectionStart] = useState<{
    nodeId: string;
    portId: string;
    direction: 'input' | 'output';
  } | null>(null);
  const [graph, setGraph] = useState<NodeGraph | null>(null);
  const [checkpoint, setCheckpoint] = useState({
    saved: '',
    revision: '',
    poolName: '',
    poolRevision: '',
  });
  const { saved, revision, poolName, poolRevision } = checkpoint;
  const recordCheckpoint = useCallback(
    ({ graph, revision }: { graph: NodeGraph; revision: string }, poolName = '') => {
      setCheckpoint({
        saved: JSON.stringify(graph),
        revision,
        poolName,
        poolRevision: poolName ? revision : '',
      });
    },
    [],
  );
  const [graphNotice, setGraphNotice] = useState<string | null>(null);
  const [types, setTypes] = useState<NodeTypeDefinition[]>([]);
  const [adapterCatalog, setAdapterCatalog] = useState<NodeTypeCatalog | null>(null);
  const [dataTypes, setDataTypes] = useState<DataTypeDefinition[]>([]);
  const setCatalog = useCallback((catalog: NodeTypeCatalog | null) => {
    setTypes(catalog?.types || []);
    setDataTypes(catalog?.data_types || []);
    setAdapterCatalog(catalog);
  }, []);
  const {
    process: processStatus,
    health: ownerHealth,
    healthStale: ownerHealthStale,
  } = useWorkbenchStatus(visible);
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
  const [backgroundSelection, setBackgroundSelection] = useState<React.CSSProperties | null>(null);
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
  const [validationCurrent, setValidationCurrent] = useState(false);
  const clearValidation = useCallback(() => {
    setDiagnostics([]);
    setWarnings([]);
    setValidationCurrent(false);
  }, []);
  const [edgeInputInvalid, setEdgeInputInvalid] = useState(false);
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const [frontNode, setFrontNode] = useState<string | null>(null);
  const setMessage = (text: string, error = false): void => {
    publishUiMessage(text, error ? 'error' : 'info');
  };
  const showApplyError = (error: unknown, generation: number): void => {
    const diagnostics = graphApplyDiagnostics(error);
    if (diagnostics.length && generation === editGeneration.current) {
      clearValidation();
      setDiagnostics(diagnostics);
      setDiagnosticsOpen(true);
    }
    const recorded = error instanceof IsosApiError && !!error.correlationId;
    publishUiMessage(error instanceof Error ? error.message : String(error), 'error', !recorded);
  };
  const catalogReloadRequest = useRef(0);
  const readinessRequest = useRef(0);
  const readinessRevision = useRef<string | null>(null);
  const lastDeploymentFailure = useRef('');
  const openedPoolFile = useRef(false);
  const openingCatalogRequest = useRef<number | null>(null);
  const graphForCatalog = useRef(graph);
  const checkpointForCatalog = useRef(checkpoint);
  const noticeForCatalog = useRef(graphNotice);
  graphForCatalog.current = graph;
  checkpointForCatalog.current = checkpoint;
  noticeForCatalog.current = graphNotice;
  const [busy, setBusy] = useState(false);
  const [runPending, setRunPending] = useState(false);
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
  const [poolEntries, setPoolEntries] = useState<GraphPoolEntry[]>([]);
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
  const [positions, setPositions] = useState<NodePositions>({});
  const [nodeSizes, setNodeSizes] = useState<NodeSizes>({});
  const [portOrders, setPortOrders] = useState<
    NonNullable<WebUiGraphLayoutDocument['layout']['port_order']>
  >({});
  const reorderPorts = useCallback((path: string, direction: PortDirection, names: string[]) => {
    setPortOrders((prev) => ({ ...prev, [path]: { ...prev[path], [direction]: names } }));
  }, []);
  const [mirrors, setMirrors] = useState<NodeMirrors>({});
  const loadLayout = useCallback(
    (name = '', document?: WebUiGraphLayoutDocument, destination: GraphPlane = 'main') => {
      const { positions, mirrors } = document
        ? restoredGraphLayout(document)
        : { positions: {}, mirrors: {} };
      const planes = document?.layout.planes ?? {};
      const customPlanes = document?.layout.custom_planes ?? [];
      initialFitDone.current = false;
      setViewLost(false);
      setPositions(positions);
      setMirrors(mirrors);
      const portOrders = document?.layout.port_order ?? {};
      setPortOrders(portOrders);
      setPlanes(planes);
      setCustomPlanes(customPlanes);
      setPlane(planeIds(customPlanes).includes(destination) ? destination : 'main');
      setSavedLayout(JSON.stringify({ positions, mirrors, planes, customPlanes, portOrders }));
      layoutFileRef.current = { name, revision: document?.revision ?? '' };
    },
    [],
  );
  const draftKey = useMemo(() => (graph ? JSON.stringify(graph) : ''), [graph]);
  const dirty = !!graph && draftKey !== saved;
  useEffect(() => {
    onMonitorGraphChange?.(graph ? { graph, revision: dirty ? '' : revision } : null);
  }, [graph, dirty, revision, onMonitorGraphChange]);
  const layoutDirty = Boolean(
    savedLayout &&
      savedLayout !== JSON.stringify({ positions, mirrors, planes, customPlanes, portOrders }),
  );
  useEffect(
    () => onMonitorDiagnostics?.([...diagnostics, ...warnings]),
    [diagnostics, warnings, onMonitorDiagnostics],
  );
  const currentGraphFormat = graph?.version === GRAPH_VERSION;
  const readOnly = !currentGraphFormat;
  const syncedPackages = dirty ? undefined : adapterCatalog?.graph_packages?.[revision];
  const selectedTypes = useMemo(
    () => profilesForGraph(graph, types, syncedPackages),
    [graph, types, syncedPackages],
  );
  const displayOptions =
    graph && adapterCatalog
      ? draftAdapterOptions(graph, { ...adapterCatalog, types: selectedTypes })
      : null;
  useEffect(() => {
    onDirtyChange?.(dirty || layoutDirty);
  }, [dirty, layoutDirty, onDirtyChange]);
  const entries = useMemo(
    () => (graph ? graphNodes(graph, selectedTypes) : []),
    [graph, selectedTypes],
  );
  const graphPlanes = planeIds(customPlanes);

  const monitorReading = useArmMonitor(
    visible && entries.some((entry) => entry.node.node_type === 'eos.hardware.status.pool@v0.2'),
    DEFAULT_MONITOR_REFRESH_HZ,
  );
  const startupNotice =
    processStatus?.state === 'stopping'
      ? lang === 'cn'
        ? '正在停止启动…'
        : 'Stopping startup…'
      : processStatus?.state === 'starting' || runPending
        ? lang === 'cn'
          ? '正在启动部署'
          : 'Starting deployment'
        : null;

  const notices = useMemo(() => {
    const items: (WorkbenchNotice | null)[] = [
      startupNotice
        ? {
            text: startupNotice,
            level: 'info',
            logsLabel: lang === 'cn' ? '查看日志' : 'View Logs',
          }
        : null,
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
      ownerHealthStale
        ? {
            text:
              lang === 'cn'
                ? '暂时无法更新 EI 和 EOS 状态。'
                : 'Waiting for an updated EI and EOS status.',
            level: 'warn',
          }
        : null,
      graphLoadError
        ? {
            text:
              lang === 'cn'
                ? '无法打开已保存的节点图。请在图库中选择图。'
                : 'The saved graph cannot be opened. Choose a graph from the pool.',
            level: 'error',
          }
        : null,
      processStatus?.last_error ? { text: processStatus.last_error, level: 'error' } : null,
    ];
    return items.filter((notice) => notice !== null);
  }, [
    startupNotice,
    fallbackNotice,
    graphNotice,
    viewLost,
    ownerHealthStale,
    graphLoadError,
    processStatus?.last_error,
    lang,
  ]);
  useEffect(() => onNoticesChange?.(notices), [notices, onNoticesChange]);
  useEffect(() => () => onNoticesChange?.([]), [onNoticesChange]);
  useEffect(() => {
    if (graphNotice) {
      for (const notice of graphNotice.split('\n'))
        browserLog('warn', notice, 'graph_catalog_notice');
    }
  }, [graphNotice, revision]);
  useEffect(() => {
    if (graph)
      browserLog(
        'debug',
        `Graph revision ${revision.slice(0, 8) || 'unsaved'}: ${entries.length} nodes; visible=${visible}`,
      );
  }, [graph, revision, visible]);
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
  const availableTypes = useMemo(() => addableTypes(selectedTypes), [selectedTypes]);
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
  const chosenBrief = entries.find((entry) => entry.path === inspectedNode);
  const selectedProfile =
    inspectorTarget === 'node'
      ? chosenBrief?.definition
      : inspectorTarget === 'type'
        ? selectedLibraryType
        : undefined;
  const selectedProfileKey =
    selectedProfile && 'key' in selectedProfile && typeof selectedProfile.key === 'string'
      ? selectedProfile.key
      : '';
  const [profileDetails, setProfileDetails] = useState<Record<string, NodeTypeDefinition>>({});
  const [profileError, setProfileError] = useState('');
  const selectedDetails = profileDetails[selectedProfileKey];
  useEffect(() => {
    setProfileError('');
    if (!selectedProfileKey || selectedDetails) return;
    let active = true;
    void getNodeProfile(selectedProfileKey)
      .then((profile) => {
        if (active) setProfileDetails((current) => ({ ...current, [selectedProfileKey]: profile }));
      })
      .catch((error: unknown) => {
        if (active) setProfileError(error instanceof Error ? error.message : String(error));
      });
    return () => {
      active = false;
    };
  }, [selectedProfileKey, selectedDetails]);
  const inspectable = chosenBrief?.definition;
  const detailPorts = (
    ports: NodeTypeDefinition['inputs'],
    details: NodeTypeDefinition['inputs'],
  ) => ports.map((port) => ({ ...details.find((detail) => detail.name === port.name), ...port }));
  const chosen =
    chosenBrief && inspectable && selectedDetails && inspectorTarget === 'node'
      ? {
          ...chosenBrief,
          definition: {
            ...selectedDetails,
            inputs: detailPorts(inspectable.inputs, selectedDetails.inputs),
            outputs: detailPorts(inspectable.outputs, selectedDetails.outputs),
          },
        }
      : chosenBrief;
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
    snapshot: Awaited<ReturnType<typeof getGraphLibrarySnapshot>> | null,
    library = snapshot?.library || null,
  ): void => {
    const matching =
      snapshot && graphSnapshotMatches(snapshot, name, fileRevision) ? snapshot : null;
    const catalog = matching?.library || library;
    const reason =
      (matching && graphLibraryNotice(matching)) ||
      nodeGraphReadOnlyReason({ revision: fileRevision, graph: fileGraph }, catalog?.types || null);
    setGraphNotice(reason);
    setCatalog(catalog);
  };
  const readPoolCatalog = async () => {
    const library = getNodeTypes().catch(() => null);
    const snapshot = await getGraphLibrarySnapshot(library).catch(() => null);
    return { snapshot, library: await library };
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
      recordCheckpoint(entry, entry.name);
      setGraphLoadError('');
      updatePoolCatalog(entry.name, entry.revision, entry.graph, null);
      openingCatalogRequest.current = requestId;
      void readPoolCatalog()
        .then(({ snapshot, library }) => {
          if (requestId === catalogReloadRequest.current)
            updatePoolCatalog(entry.name, entry.revision, entry.graph, snapshot, library);
        })
        .finally(() => {
          if (openingCatalogRequest.current === requestId) openingCatalogRequest.current = null;
        });
      clearValidation();
      setSelected([]);
      setSelectedEdge('');
      setInspectorTarget('none');
      setUndoStack([]);
      setRedoStack([]);
      loadLayout(name, layout, destinationPlane);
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
    const layout = persistedGraphLayout(
      snapshot,
      positions,
      mirrors,
      planes,
      customPlanes,
      portOrders,
    );
    const prior =
      layoutFileRef.current.name === name ? layoutFileRef.current : await getGraphLayout(name);
    const document = await putGraphLayout(name, prior.revision, layout);
    layoutFileRef.current = { name, revision: document.revision };
    setSavedLayout(JSON.stringify({ positions, mirrors, planes, customPlanes, portOrders }));
  };
  const listSaveTargets = async () => {
    const { graphs } = await getGraphPool();
    setPoolEntries(graphs);
    return graphs;
  };
  const newSaveTarget = (
    entries: GraphPoolEntry[],
    suggestion: string,
    deleted: boolean,
  ): string | undefined => {
    const name = window
      .prompt(
        deleted
          ? lang === 'cn'
            ? '原文件已删除。请输入新文件名：'
            : 'The file was deleted. Name a new graph file:'
          : lang === 'cn'
            ? '原文件不存在。请输入新文件名：'
            : 'The original file is missing. Name a new graph file:',
        suggestion,
      )
      ?.trim();
    if (!name) return;
    if (entries.some((entry) => entry.name === name)) {
      setMessage(
        lang === 'cn'
          ? '该文件名已存在。请选择其他名称。'
          : 'That file name already exists. Choose another name.',
        true,
      );
      return;
    }
    return name;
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
      setCheckpoint({ saved: '', revision: '', poolName: '', poolRevision: '' });
      setCatalog(catalog);
      setGraphNotice(null);
      setGraphLoadError('');
      clearValidation();
      setSelected([]);
      setSelectedEdge('');
      setInspectorTarget('none');
      setUndoStack([]);
      setRedoStack([]);
      loadLayout();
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
      if (checkReadiness) void refreshReadiness();
      setBusy(true);
      clearValidation();
      setEdgeInputInvalid(false);
      try {
        const snapshot = await getGraphLibrarySnapshot();
        const { graph: document } = snapshot;
        const catalog = snapshot.library;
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
            loadLayout(document.pool_name, layout);
          } else loadLayout();
        }
        openedPoolFile.current = false;
        setGraph(shaped ? document.graph : null);
        recordCheckpoint(document, document.pool_name);
        setCatalog(catalog);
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
        setGraphNotice(graphLibraryNotice(snapshot));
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
    [
      dirty,
      layoutDirty,
      copy.discard,
      copy.disconnected,
      lang,
      refreshReadiness,
      loadLayout,
      clearValidation,
      setCatalog,
      recordCheckpoint,
    ],
  );
  const refreshForCatalog = useRef(refresh);
  refreshForCatalog.current = refresh;
  useEffect(() => {
    void (async () => {
      let checkReadiness = true;
      try {
        const pool = await getGraphPool();
        setPoolEntries(pool.graphs);
        const remembered = localStorage.getItem('isosui-graph-pool-last-name');
        if (remembered && !pool.graphs.length) {
          await refresh();
          setCheckpoint((saved) => ({ ...saved, poolName: remembered, poolRevision: '' }));
          return;
        }
        const name =
          pool.graphs.find((entry) => entry.name === remembered)?.name ||
          pool.graphs.find((entry) => entry.name === 'demo')?.name ||
          pool.graphs.find((entry) => entry.name === 'demo-mujoco')?.name ||
          pool.graphs[0]?.name;
        if (name) {
          checkReadiness = false;
          if (await loadPoolGraph(name, true)) {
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
      await refresh(false, checkReadiness);
    })();
  }, []);
  useEffect(() => {
    if (!visible) return;
    let active = true;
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
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') pollIdentity();
    }, 1500);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [visible]);
  useEffect(() => {
    if (!visible) return;
    let pending = 0;
    const reloadCatalog = (): void => {
      pending += 1;
      const requestId = ++catalogReloadRequest.current;
      setAdapterCatalog(null);
      const namedPool = openedPoolFile.current;
      const read = namedPool
        ? readPoolCatalog()
        : getGraphLibrarySnapshot().then((snapshot) => ({ snapshot, library: snapshot.library }));
      void read
        .then(({ snapshot, library }) => {
          if (!catalogReloadIsCurrent(requestId, catalogReloadRequest.current)) return;
          if (namedPool && graphForCatalog.current) {
            updatePoolCatalog(
              checkpointForCatalog.current.poolName,
              checkpointForCatalog.current.revision,
              graphForCatalog.current,
              snapshot,
              library,
            );
            return;
          }
          if (!snapshot) return;
          const { graph: document } = snapshot;
          const catalog = snapshot.library;
          setCatalog(catalog);
          const currentGraph = catalogReloadGraph(
            document.revision,
            checkpointForCatalog.current.revision,
            graphForCatalog.current,
            document.graph,
          );
          const savedReason = graphLibraryNotice(snapshot);
          if (currentGraph && !savedReason && noticeForCatalog.current) {
            setGraphLoadError('');
            setDiagnostics(document.diagnostics || []);
          }
          setGraphNotice(
            savedReason ||
              (currentGraph
                ? nodeGraphReadOnlyReason(
                    { ...document, graph: currentGraph },
                    catalog?.types || null,
                  )
                : 'Saved graph revision changed. Reload before saving if the server reports a conflict.'),
          );
        })
        .catch((error: unknown) => {
          if (!catalogReloadIsCurrent(requestId, catalogReloadRequest.current)) return;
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
    clearValidation();
  };
  const undo = (): void => {
    if (!graph || readOnly || !undoStack.length) return;
    editGeneration.current += 1;
    setRedoStack((stack) => [...stack, graph]);
    setGraph(undoStack[undoStack.length - 1]);
    clearValidation();
    setUndoStack(undoStack.slice(0, -1));
  };
  const redo = (): void => {
    if (!graph || readOnly || !redoStack.length) return;
    editGeneration.current += 1;
    setUndoStack((stack) => [...stack, graph]);
    setGraph(redoStack[redoStack.length - 1]);
    clearValidation();
    setRedoStack(redoStack.slice(0, -1));
  };
  const assignPlane = (path: string, destination: GraphPlane): boolean => {
    if (nodePlane(path, planes) === destination) return true;
    if (nodePlane(path, {}) === 'pool') return false;
    layoutGeneration.current += 1;
    setPlanes((current) => {
      const next = { ...current };
      if (destination === 'main') delete next[path];
      else next[path] = destination;
      return next;
    });
    return true;
  };
  const openPlane = useCallback((destination: GraphPlane): void => {
    setConnectionStart(null);
    setPlane(destination);
    setSelected([]);
    setSelectedEdge('');
    setEdgeInputInvalid(false);
    setInspectorTarget('none');
  }, []);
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
    if (!graph || readOnly || !selectedLibraryType || projectionDirection(selectedLibraryType))
      return;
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
    if (edge.data?.poolRead) return;
    setSelectedEdge(edge.id);
    setSelected([]);
    setInspectorTarget('edge');
    setControlTab('graph');
  };
  const inspectNode = useCallback((path: string): void => {
    setFrontNode(path);
    setSelected([path]);
    setSelectedEdge('');
    setInspectedNode(path);
    setInspectorTarget('node');
    setControlTab('graph');
    setEdgeInputInvalid(false);
  }, []);
  const connect = (connection: Connection): void => {
    if (!graph || readOnly || !connection.source || !connection.target) return;
    const fromPassage = canvas.nodes.find((node) => node.id === connection.source)?.data.passage as
      | PassageData
      | undefined;
    const toPassage = canvas.nodes.find((node) => node.id === connection.target)?.data.passage as
      | PassageData
      | undefined;
    const from = fromPassage?.edge.source ?? connection.source;
    const to = toPassage?.edge.target ?? connection.target;
    const output =
      (fromPassage?.edge.sourceHandle ?? connection.sourceHandle)?.replace(/^out:/, '') || '';
    const input =
      (toPassage?.edge.targetHandle ?? connection.targetHandle)?.replace(/^in:/, '') || '';
    const passage = fromPassage ?? toPassage;
    try {
      if (output.startsWith('call:') && !passage) {
        const caller = entries.find((entry) => entry.path === from);
        const target = entries.find((entry) => entry.path === to);
        const binding = output.slice(5);
        const actions =
          target?.definition?.endpoints?.filter(
            (endpoint) => endpoint.role === 'action' && endpoint.input === input,
          ) ?? [];
        if (!isActionCaller(caller?.definition, binding) || actions.length !== 1)
          throw new Error(
            lang === 'cn' ? '请选择动作请求端口。' : 'Choose an action request port.',
          );
        edit(() => connectNodes(graph, types, to, actions[0].output, from, binding));
        setMessage('');
        return;
      }
      if (passage) {
        if (passage.edge.data?.poolRead || passage.edge.data?.actionCall) return;
        const sourcePort = entries
          .find((entry) => entry.path === from)
          ?.definition?.outputs.find((port) => port.name === output);
        const targetPort = entries
          .find((entry) => entry.path === to)
          ?.definition?.inputs.find((port) => port.name === input);
        if (
          !passage.port.data_type ||
          sourcePort?.data_type !== passage.port.data_type ||
          targetPort?.data_type !== passage.port.data_type ||
          (toPassage && toPassage.port.data_type !== passage.port.data_type)
        )
          throw new Error(
            lang === 'cn'
              ? '通道端口需要相同的载荷类型。'
              : 'Passage ports require the same datatype.',
          );
        const draft = toPassage
          ? disconnectInput(
              graph,
              to,
              input,
              toPassage.edge.source,
              toPassage.edge.sourceHandle?.replace(/^out:/, ''),
            )
          : graph;
        edit(() => connectNodes(draft, types, from, output, to, input));
        setMessage('');
        return;
      }
      let candidate;
      try {
        candidate = connectNodes(graph, types, from, output, to, input);
      } catch (error) {
        if (!(error instanceof DraftConnectionMismatch)) throw error;
        const prompt =
          lang === 'cn'
            ? '在草稿中保留此连线？应用时将验证此连线。'
            : 'Keep this connection in the draft? Apply will validate it.';
        if (!window.confirm(`${error.message} ${prompt}`)) return;
        candidate = connectNodes(graph, types, from, output, to, input, true);
      }
      edit(() => candidate);
      setMessage('');
    } catch (error) {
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
      const selectedNodes = selected.filter((id) => !isPassageId(id));
      if (
        event.key.toLowerCase() === 'r' &&
        !event.ctrlKey &&
        !event.metaKey &&
        selectedNodes.length
      ) {
        event.preventDefault();
        layoutGeneration.current += 1;
        setMirrors((current) => {
          const next = { ...current };
          for (const path of selectedNodes) next[path] = !next[path];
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
      } else if ((event.key === 'Delete' || event.key === 'Backspace') && selectedNodes.length) {
        event.preventDefault();
        edit((current) => removeSelectedNodes(current, selectedNodes));
        setPositions((current) =>
          Object.fromEntries(
            Object.entries(current).filter(([path]) => !selectedNodes.includes(path)),
          ),
        );
        setSelected([]);
        setInspectorTarget('none');
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [graph, undoStack, redoStack, selected, visible, front, readOnly]);
  const applyDraft = async (
    snapshot: NodeGraph,
    current: () => boolean,
  ): Promise<string | undefined> => {
    const entries = await listSaveTargets();
    if (!current()) return;
    const bound = entries.some((entry) => entry.name === poolName);
    const name = bound ? poolName : newSaveTarget(entries, poolName, !!poolRevision);
    if (!name) return;
    const savedDraft = await putGraphPoolEntry(name, bound ? poolRevision : '', snapshot);
    if (!current()) return;
    recordCheckpoint(savedDraft, name);
    localStorage.setItem('isosui-graph-pool-last-name', name);
    setGraph(savedDraft.graph);
    clearValidation();
    setMessage(copy.savedBeforeApply);
    void refreshPool();
    await saveLayout(name, savedDraft.graph);
    if (!current()) return;

    const document = await applyNodeGraph(name, savedDraft.revision, savedDraft.graph);
    if (!current()) return;
    recordCheckpoint(document, name);
    readinessRevision.current = document.revision;
    void refreshReadiness();
    void refreshPool();
    setGraph(document.graph);
    setWarnings(document.warnings || []);
    setValidationCurrent(true);
    return document.revision;
  };
  const apply = async (): Promise<void> => {
    if (!graph || readOnly || busy || edgeInputInvalid) return;
    const generation = editGeneration.current;
    setBusy(true);
    try {
      const applied = await applyDraft(graph, () => generation === editGeneration.current);
      if (applied) setMessage(copy.saved);
    } catch (error) {
      showApplyError(error, generation);
    } finally {
      setBusy(false);
    }
  };
  const running = hasActiveDeployment(processStatus);
  const primaryLabel = running
    ? lang === 'cn'
      ? '重启'
      : 'Restart'
    : lang === 'cn'
      ? '启动'
      : 'Launch';
  const launchAvailable = Boolean(graph && !readOnly && !busy && !stopping && !edgeInputInvalid);
  const runPrimary = async (requested?: 'run' | 'restart'): Promise<void> => {
    if (!graph || readOnly || busy || stopping || edgeInputInvalid) return;
    setBusy(true);
    setRunPending(true);
    onOpenPanel?.('logs');
    const generation = editGeneration.current;
    const stopAtStart = deploymentStopEpoch();
    const current = () =>
      stopAtStart === deploymentStopEpoch() && generation === editGeneration.current;
    try {
      const appliedRevision = await applyDraft(graph, current);
      if (!appliedRevision || !current()) return;
      const latestStatus = await getProcessStatus();
      if (!current()) return;
      const operation = requested ?? (hasActiveDeployment(latestStatus) ? 'restart' : 'run');
      await runDeployment(operation, appliedRevision);
      if (!current()) return;
      const status = await getProcessStatus();
      if (!current()) return;
      setProcessStatus(status);
      setMessage(processRunFeedback(status, operation, lang));
    } catch (error) {
      if (current()) showApplyError(error, generation);
    } finally {
      setRunPending(false);
      setBusy(false);
    }
  };
  useEffect(() => {
    if (!launchRef) return;
    launchRef.current = runPrimary;
    return () => {
      launchRef.current = null;
    };
  });
  useEffect(() => {
    onLaunchAvailability?.(launchAvailable);
  }, [launchAvailable, onLaunchAvailability]);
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
  const displayedPositions = useMemo(
    () =>
      preserveNodePositions(
        entries.map((entry) => entry.path),
        positions,
      ),
    [entries, positions],
  );
  const compatiblePorts = useMemo(() => {
    const matches = new Map<string, Set<string>>();
    if (!connectionStart || readOnly) return matches;
    const { nodeId, portId, direction } = connectionStart;
    const origin = entries.find((entry) => entry.path === nodeId);
    if (!origin) return matches;
    const originPort = portId.replace(/^(?:in|out|call):/, '');
    const actionCall = portId.startsWith('call:');
    const fromOutput = direction === 'output';
    for (const entry of entries) {
      if (entry === origin || nodePlane(entry.path, planes) !== plane || !entry.definition)
        continue;
      if (!fromOutput) {
        const result =
          origin.definition?.endpoints?.filter(
            (endpoint) => endpoint.role === 'action' && endpoint.input === originPort,
          ) ?? [];
        if (result.length === 1) {
          for (const binding of entry.definition.inputs) {
            if (!isActionCaller(entry.definition, binding.name)) continue;
            try {
              connectionPorts(origin, result[0].output, entry, binding.name);
              const portsForNode = matches.get(entry.path) ?? new Set<string>();
              portsForNode.add(`call:${binding.name}`);
              matches.set(entry.path, portsForNode);
            } catch {
              continue;
            }
          }
        }
      }
      const ports = fromOutput ? entry.definition.inputs : entry.definition.outputs;
      for (const port of ports) {
        try {
          if (actionCall) {
            const actions =
              entry.definition.endpoints?.filter(
                (endpoint) => endpoint.role === 'action' && endpoint.input === port.name,
              ) ?? [];
            if (actions.length !== 1) continue;
            connectionPorts(entry, actions[0].output, origin, originPort);
          } else if (fromOutput) {
            if (isActionCaller(entry.definition, port.name)) continue;
            connectionPorts(origin, originPort, entry, port.name);
          } else connectionPorts(entry, port.name, origin, originPort);
        } catch {
          continue;
        }
        const portsForNode = matches.get(entry.path) ?? new Set<string>();
        portsForNode.add(`${fromOutput ? 'in' : 'out'}:${port.name}`);
        matches.set(entry.path, portsForNode);
      }
    }
    return matches;
  }, [connectionStart, entries, plane, planes, readOnly]);
  const interactionRun = useMemo(
    () =>
      !dirty && currentGraphFormat
        ? graphRunForRevision(processStatus, revision, 'interaction')
        : null,
    [dirty, currentGraphFormat, processStatus, revision],
  );
  const measurementRun =
    !dirty && currentGraphFormat ? graphRunForRevision(processStatus, revision, 'monitor') : null;
  const rates = usePortRates(measurementRun, visible);
  const singleEosInstance = useMemo(() => {
    const owners = new Set(
      entries.filter(({ path }) => path.startsWith('eos/')).map(({ path }) => path.split('/')[1]),
    );
    return owners.size === 1 ? owners.values().next().value : undefined;
  }, [entries]);
  const poolReads = useMemo(() => {
    const byPath = new Map(entries.map((entry) => [entry.path, entry]));
    const reads = new Map<string, PoolReadPort[]>();
    for (const { path, node } of entries) {
      const [owner, instance] = path.split('/');
      const pools = owner === 'eos' ? graph?.eos_instances?.[instance]?.pools : undefined;
      if (!pools) continue;
      for (const [resource, binding] of Object.entries(node.resources ?? {})) {
        const pool = pools[binding.pool];
        if (
          !pool ||
          !byPath
            .get(pool.source_node)
            ?.definition?.outputs.some((port) => port.name === pool.source_port)
        )
          continue;
        const nodeReads = reads.get(path) ?? [];
        nodeReads.push({
          resource,
          pool: binding.pool,
          dataType: pool.type_id,
          source: pool.source_node,
          sourcePort: pool.source_port,
        });
        reads.set(path, nodeReads);
      }
    }
    return reads;
  }, [entries, graph]);
  const poolEdges = useMemo<Edge[]>(
    () =>
      Array.from(poolReads).flatMap(([target, reads]) =>
        reads.map(({ resource, pool, dataType, source, sourcePort }) => ({
          id: `pool:${target}:${resource}`,
          source,
          sourceHandle: `out:${sourcePort}`,
          target,
          targetHandle: `pool:${resource}`,
          label: pool,
          ariaLabel: `${lang === 'cn' ? '池绑定' : 'Pool binding'} · ${pool} · ${dataType} · ${lang === 'cn' ? '显示优先级' : 'display priority'} ${POOL_WIRE_DISPLAY_PRIORITY}`,
          type: 'portRate',
          className: 'node-graph-rate-edge',
          style: interfaceVisual(undefined, undefined, POOL_WIRE_DISPLAY_PRIORITY)
            .style as React.CSSProperties,
          data: { poolRead: true, dataType },
          selectable: false,
          deletable: false,
        })),
      ),
    [poolReads, lang],
  );
  const nodes = useMemo<Node<FlowData>[]>(
    () =>
      entries
        .map((entry) => ({
          id: entry.path,
          type: 'profile',
          position: displayedPositions[entry.path],
          ...nodeSizes[entry.path],
          zIndex: frontNode === entry.path ? 2000 : selected.includes(entry.path) ? 1 : 0,
          data: {
            entry,
            poolReads: poolReads.get(entry.path),
            compatiblePorts: compatiblePorts.get(entry.path),
            error: diagnostics.some((item) => diagnosticTargetsNode(item, entry.path)),
            mirrored: mirrors[entry.path] ?? false,
            portOrder: portOrders[entry.path],
            onPortOrder: (direction: PortDirection, names: string[]) =>
              reorderPorts(entry.path, direction, names),
            lang,
            dataTypes,
            interactionRun,
            onSelect: inspectNode,
          },
          selected: selected.includes(entry.path),
        }))
        .sort((a, b) => Number(a.id === frontNode) - Number(b.id === frontNode)),
    [
      graph,
      entries,
      poolReads,
      compatiblePorts,
      displayedPositions,
      nodeSizes,
      selected,
      frontNode,
      diagnostics,
      mirrors,
      portOrders,
      reorderPorts,
      lang,
      dataTypes,
      readOnly,
      interactionRun,
      types,
    ],
  );
  const edges = useMemo(
    () =>
      entries.flatMap((entry) =>
        Object.entries(entry.node.inputs || {}).flatMap(([input, sources]) => {
          const sourceList = inputSources(sources);
          return sourceList.map((source, inputIndex) => {
            const port = entries
              .find((candidate) => candidate.path === source.node)
              ?.definition?.outputs.find((item) => item.name === source.output);
            const readRate = (path: string, direction: 'input' | 'output', name: string) => {
              const ownerLocalPath = singleEosInstance
                ? path.replace(`eos/${singleEosInstance}/`, 'eos/')
                : path;
              return (
                rates.get(portRateKey(path, direction, name)) ??
                rates.get(portRateKey(ownerLocalPath, direction, name))
              );
            };
            const outputRate = readRate(source.node, 'output', source.output);
            const inputRate = readRate(entry.path, 'input', input);
            const visual = interfaceVisual(port, outputRate ?? inputRate, source.priority ?? 0);
            const id = `${entry.path}:${input}:${inputIndex}:${source.node}:${source.output}`;
            const label = port?.data_type || source.output;
            const edge = {
              source: source.node,
              outputPort: source.output,
              inputPort: input,
              inputIndex,
              inputCount: sourceList.length,
              sourceHandle: `out:${source.output}`,
              target: entry.path,
              targetHandle: `in:${input}`,
              data: {
                source,
                dataType: port?.data_type,
                sourcePort: port,
                outputRate,
                inputRate,
              },
            };
            const provider = entries.find((candidate) => candidate.path === source.node);
            let localIssue: string | undefined;
            if (provider && entry.definition && provider.definition) {
              try {
                localIssue = draftConnectionIssue(provider, source.output, entry, input);
              } catch (error) {
                localIssue = error instanceof Error ? error.message : String(error);
              }
            }
            const issue = edgeInputDiagnostics(edge, diagnostics)[0];
            const reason = issue?.message || localIssue || '';
            return {
              id,
              ...edge,
              type: 'portRate',
              label: reason ? `${label} · ${reason}` : label,
              ariaLabel: `${visual.label}${reason ? ` · ${reason}` : ''}`,
              interactionWidth: 24,
              focusable: true,
              selected: selectedEdge === id,
              className: `node-graph-rate-edge${reason ? ' node-graph-edge--invalid' : ''}`,
              style: visual.style as React.CSSProperties,
              animated: false,
            };
          });
        }),
      ),
    [entries, selectedEdge, diagnostics, rates, singleEosInstance],
  );
  const selectPassage = useCallback((id: string): void => {
    setSelected([id]);
    setFrontNode(id);
    setSelectedEdge('');
    setInspectorTarget('none');
    setEdgeInputInvalid(false);
  }, []);
  const jumpToPassagePeer = useCallback(
    (path: string, destination: GraphPlane): void => {
      const position = displayedPositions[path];
      if (!position) return;
      initialFitDone.current = true;
      openPlane(destination);
      inspectNode(path);
      setFront('canvas');
      const size = nodeSizes[path];
      void flowInstance?.setCenter(
        position.x + (size?.width ?? 270) / 2,
        position.y + (size?.height ?? 90) / 2,
        { zoom: Math.max(flowInstance.getZoom(), 0.65) },
      );
    },
    [displayedPositions, flowInstance, inspectNode, nodeSizes, openPlane],
  );
  const canvasEdges = useMemo(() => {
    const byPath = new Map(entries.map((entry) => [entry.path, entry.definition]));
    return edges.map((edge) => {
      const request = actionRequestPort(
        byPath.get(edge.target),
        edge.inputPort,
        byPath.get(edge.source),
        edge.outputPort,
      );
      if (!request) return edge;
      return {
        ...edge,
        source: edge.target,
        sourceHandle: `call:${edge.inputPort}`,
        target: edge.source,
        targetHandle: `in:${request.name}`,
        data: { ...edge.data, actionCall: true, sourcePort: request, dataType: request.data_type },
      };
    });
  }, [edges, entries]);
  const canvas = useMemo(
    () =>
      projectGraphPlane(nodes, [...canvasEdges, ...poolEdges], planes, plane, lang, {
        profiles: types,
        positions,
        selected,
        jump: jumpToPassagePeer,
        select: selectPassage,
        frontNode,
      }),
    [
      nodes,
      canvasEdges,
      poolEdges,
      planes,
      plane,
      lang,
      types,
      positions,
      selected,
      jumpToPassagePeer,
      selectPassage,
      frontNode,
    ],
  );
  useEffect(() => {
    if (!visible || !flowInstance || !canvas.nodes.length || initialFitDone.current) return;
    const expectedIds = new Set(canvas.nodes.map((node) => node.id));
    let frame = 0;
    let attempts = 0;
    const fitWhenReady = (): void => {
      if (initialFitDone.current) return;
      const element = canvasRef.current;
      const measured = flowInstance.getNodes();
      if (
        element?.clientWidth &&
        element.clientHeight &&
        measured.length === expectedIds.size &&
        measured.every((node) => expectedIds.has(node.id) && node.width && node.height) &&
        flowInstance.fitView({ padding: 0.15 })
      ) {
        initialFitDone.current = true;
        setViewLost(false);
      } else if (++attempts < 120) {
        frame = requestAnimationFrame(fitWhenReady);
      } else {
        browserLog('warn', 'Graph initial fit skipped because the canvas or nodes were not ready');
      }
    };
    frame = requestAnimationFrame(fitWhenReady);
    return () => cancelAnimationFrame(frame);
  }, [visible, flowInstance, canvas.nodes]);
  const actionDetail = canvasEdges.find(
    (edge) => edge.id === selectedEdge && 'actionCall' in edge.data && edge.data.actionCall,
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
    if (changes.some((change) => change.type === 'dimensions'))
      setNodeSizes((current) => applyNodeDimensions(current, changes));
    if (changes.some((change) => change.type === 'select')) {
      const next = applyNodeSelection(selected, changes);
      setSelected(next);
      if (next.filter((id) => !isPassageId(id)).length > 1) {
        setInspectorTarget('multi');
        setControlTab('graph');
        setSelectedEdge('');
      }
    }
    const moved = changes.filter(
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
      initialFitDone.current = true;
      void flowInstance.setViewport({
        x: viewport.x + dx,
        y: viewport.y + dy,
        zoom: viewport.zoom,
      });
    };
  };
  const startBackgroundSelection = (target: Element, startX: number, startY: number) => {
    const canvas = canvasRef.current;
    if (
      !canvas ||
      !flowInstance ||
      !canvas.contains(target) ||
      !target.matches('.react-flow__pane')
    )
      return undefined;
    initialFitDone.current = true;
    const bounds = canvas.getBoundingClientRect();
    const rectangle = (x: number, y: number) => ({
      left: Math.min(startX, x),
      top: Math.min(startY, y),
      width: Math.abs(x - startX),
      height: Math.abs(y - startY),
    });
    return {
      move: (x: number, y: number) => {
        const rect = rectangle(x, y);
        setBackgroundSelection({
          ...rect,
          left: rect.left - bounds.left,
          top: rect.top - bounds.top,
        });
      },
      finish: (x: number, y: number) => {
        setBackgroundSelection(null);
        const rect = rectangle(x, y);
        const origin = flowInstance.flowToScreenPosition({ x: 0, y: 0 });
        const zoom = flowInstance.getZoom();
        const paths = flowInstance
          .getIntersectingNodes(
            {
              x: (rect.left - origin.x) / zoom,
              y: (rect.top - origin.y) / zoom,
              width: rect.width / zoom,
              height: rect.height / zoom,
            },
            true,
          )
          .filter((node) => node.selectable !== false && !node.hidden)
          .map((node) => node.id);
        setSelected(paths);
        setSelectedEdge('');
        setEdgeInputInvalid(false);
        const actual = paths.filter((path) => !isPassageId(path));
        if (actual.length === 1) {
          setInspectedNode(actual[0]);
          setInspectorTarget('node');
          setControlTab('graph');
        } else {
          setInspectorTarget(actual.length > 1 ? 'multi' : 'none');
          if (actual.length > 1) setControlTab('graph');
        }
      },
      cancel: () => setBackgroundSelection(null),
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
                ? `当前编辑：${poolName}${poolFileExists ? '。应用将更新此文件。' : '。应用时需要新文件名。'}`
                : `Editing: ${poolName}${poolFileExists ? '. Apply will update this file.' : '. Apply will ask for a new name.'}`
              : lang === 'cn'
                ? '尚未绑定图库文件；保存时需要文件名。'
                : 'Apply will ask for a graph name.'}
          </small>
        </div>
      </details>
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
            if (flowInstance?.fitView({ padding: 0.15, duration: 200 }))
              initialFitDone.current = true;
          }}
        >
          <Scan aria-hidden="true" />
          <span className="sr-only">{lang === 'cn' ? '显示全图' : 'Fit graph'}</span>
        </button>
        <button
          type="button"
          className="node-graph-primary-action icon-only"
          onClick={() => void runPrimary()}
          disabled={!launchAvailable}
          title={primaryLabel}
        >
          <Play aria-hidden="true" />
          <span className="sr-only">{primaryLabel}</span>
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
        <WorkspaceLayers
          lang={lang}
          enabled={visible}
          front={front}
          back={back}
          onSwap={swapLayers}
          onMiddlePanStart={startMiddlePan}
          onBackgroundDragStart={startBackgroundSelection}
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
                          ? '进程内端口为圆形，外部端口为方形，仅声明端口为菱形。服务和动作各用一个连接点，分别显示两个和三个标记。'
                          : 'In-process ports are round, external ports are square, and declaration-only ports are diamonds. Services and actions use one connection point with two and three marks, respectively.'}
                      </span>
                      <span>
                        {lang === 'cn'
                          ? '实线上的主题色圆点表示实测速率。较快的一端点更密，连线越长圆点越多。'
                          : 'Theme-colored dots show measured port rates. Dots are denser at the faster end, and longer wires carry more dots.'}
                      </span>
                      <span>
                        {lang === 'cn'
                          ? '连线颜色表示数据传输优先级：红色较高，蓝色较低。'
                          : 'Wire color shows data priority. Red is higher and blue is lower.'}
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
                        disabled={
                          readOnly ||
                          !graph ||
                          !selectedLibraryType ||
                          Boolean(projectionDirection(selectedLibraryType))
                        }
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
                        <EdgeInspector
                          key={edgeDetail.id}
                          edge={edgeDetail}
                          entries={entries}
                          dataTypes={dataTypes}
                          diagnostics={diagnostics}
                          processStatus={processStatus}
                          lang={lang}
                          outputRate={edgeDetail.data.outputRate}
                          inputRate={edgeDetail.data.inputRate}
                          actionCall={
                            actionDetail
                              ? {
                                  caller: `${edgeDetail.target}.${edgeDetail.inputPort}`,
                                  request: `${actionDetail.target}.${actionDetail.targetHandle.replace(/^in:/, '')}`,
                                }
                              : undefined
                          }
                          qos={
                            actionDetail
                              ? undefined
                              : {
                                  source: edgeDetail.data.source,
                                  readOnly,
                                  onInvalidChange: setEdgeInputInvalid,
                                  onChange: (change) =>
                                    edit((current) =>
                                      updateEdgeQos(
                                        current,
                                        edgeDetail.target,
                                        edgeDetail.inputPort,
                                        edgeDetail.inputIndex,
                                        change,
                                      ),
                                    ),
                                }
                          }
                        />
                        <button
                          type="button"
                          disabled={readOnly}
                          onClick={() => {
                            edit((current) =>
                              disconnectInput(
                                current,
                                edgeDetail.target,
                                edgeDetail.inputPort,
                                edgeDetail.source,
                                edgeDetail.outputPort,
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
                      selectedProfileKey && !selectedDetails ? (
                        <p role="status">
                          {profileError ||
                            (lang === 'cn' ? '正在读取节点资料…' : 'Loading node profile…')}
                        </p>
                      ) : (
                        <GraphInspector
                          key={chosen.path}
                          graph={graph!}
                          onGraphChange={edit}
                          entry={chosen}
                          entries={entries}
                          dataTypes={dataTypes}
                          lang={lang}
                          options={displayOptions}
                          interactionRun={interactionRun}
                          types={types}
                          onEditMessage={setMessage}
                          onChange={(change) =>
                            edit((current) => updateNode(current, chosen.path, change))
                          }
                          onRename={(id) => {
                            try {
                              edit((current) => renameNode(current, chosen.path, id));
                              const newPath = `${chosen.path.slice(0, chosen.path.lastIndexOf('/') + 1)}${id}`;
                              assignPlane(newPath, nodePlane(chosen.path, planes));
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
                              <CollapsibleFieldset
                                title={lang === 'cn' ? '实时状态' : 'Live status'}
                              >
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
                          plane={nodePlane(chosen.path, planes)}
                          graphPlanes={
                            nodePlane(chosen.path, {}) === 'pool' ? ['pool'] : graphPlanes
                          }
                          onMoveToPlane={(destination) => {
                            if (assignPlane(chosen.path, destination)) openPlane(destination);
                          }}
                        />
                      )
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
                        <p>
                          {selectedDetails?.description ||
                            profileError ||
                            (lang === 'cn' ? '正在读取节点资料…' : 'Loading node profile…')}
                        </p>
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
                      {validationCurrent || diagnostics.length || warnings.length ? (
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
                        <p>{lang === 'cn' ? '当前草稿尚未检查。' : 'Apply validates the draft.'}</p>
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
                  // A delayed first fit must not move the canvas after interaction begins.
                  initialFitDone.current = true;
                  if (
                    canvasFocused &&
                    event.button === 0 &&
                    (event.target as HTMLElement).classList.contains('react-flow__pane')
                  )
                    event.currentTarget.parentElement?.focus({ preventScroll: true });
                }}
                onPointerCancelCapture={() => setConnectionStart(null)}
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
                    edgeTypes={portRateEdgeTypes}
                    nodesConnectable={!readOnly}
                    elementsSelectable
                    elevateNodesOnSelect={false}
                    onInit={(instance) => {
                      setFlowInstance(instance);
                      browserLog('debug', 'Graph canvas initialized');
                    }}
                    onEdgeClick={inspectEdge}
                    onMoveStart={(event) => {
                      if (event) initialFitDone.current = true;
                    }}
                    onMove={revealOverview}
                    onNodesChange={onNodesChange}
                    onConnectStart={(_, { nodeId, handleId: portId, handleType }) => {
                      if (nodeId && portId && handleType)
                        setConnectionStart({
                          nodeId,
                          portId,
                          direction: handleType === 'source' ? 'output' : 'input',
                        });
                    }}
                    onConnectEnd={() => setConnectionStart(null)}
                    onConnect={connect}
                    onNodeClick={(_, node) => {
                      if (!isPassageId(node.id)) {
                        inspectNode(node.id);
                        return;
                      }
                      selectPassage(node.id);
                    }}
                    onNodeDragStart={(_, node) => setFrontNode(node.id)}
                    selectionKeyCode={null}
                    selectionOnDrag={canvasFocused}
                    autoPanOnNodeDrag={false}
                    autoPanOnConnect={false}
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
                {backgroundSelection && (
                  <div
                    className="node-graph-background-selection"
                    style={backgroundSelection}
                    aria-hidden="true"
                  />
                )}
                {graph && !canvas.nodes.length && (
                  <p className="node-graph-empty">{copy.noNodes}</p>
                )}
                {monitor}
              </div>
            ),
          }}
        />
        {!onNoticesChange && (
          <NoticeItems
            notices={notices}
            onOpenLogs={onOpenPanel ? () => onOpenPanel('logs') : undefined}
          />
        )}
      </main>
    </ReactFlowProvider>
  );
}
