import { subscribeRuntimeStatus } from '@/services/isos/runtime-status-stream';
import Network from 'lucide-react/icons/network';
import Languages from 'lucide-react/icons/languages';
import Settings from 'lucide-react/icons/settings';
import Square from 'lucide-react/icons/square';
import React, { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { GraphErrorBoundary } from '@/components/isos/graph/GraphErrorBoundary';
import { UiMessages } from '@/components/isos/monitor/UiMessages';
import { SettingsPage } from '@/components/isos/SettingsPage';
import {
  applyAppearance,
  readPreferences,
  resolveLanguage,
  resolveStartPage,
  updatePreferences,
  writePreferences,
  type AppPreferences,
} from '@/components/isos/preferences';
import {
  getIsosVersion,
  getProcessStatus,
  type NodeGraph,
  type NodeGraphDiagnostic,
  type ProcessStatus,
} from '@/services/isos/node-graph';
import { subscribeSavedGraph } from '@/services/isos/saved-graph';
import { stopDeploymentConverged } from '@/components/isos/deployment/deployment-control';
import { stopFailureFeedback, stopReplyFeedback } from '@/components/isos/deployment/stop-feedback';
import {
  beginRunStopFence,
  observeRunStopFence,
  settleRunStopFence,
  type RunStopFence,
} from '@/components/isos/deployment/run-stop-fence';
import '@/components/isos/workbench.scss';
import '@/components/isos/graph/canvas-card.scss';
import type { Language } from '@/types';
import { installBrowserErrorLogging } from '@/services/isos/browser-logs';
import { publishUiMessage, type UiMessageLevel } from '@/services/isos/ui-messages';
import '@/styles/fonts.css';
import '@/styles/global.scss';

// Load shared CJK font declarations separately from the initial app chunk.
void import('@fontsource/noto-sans-sc/400.css');
void import('@fontsource/noto-sans-sc/700.css');
void import('@fontsource/noto-serif-sc/400.css');
void import('@fontsource/noto-serif-sc/700.css');

const GraphVision = lazy(async () => ({
  default: (await import('@/components/isos/monitor/GraphVision')).GraphVision,
}));
const NodeGraphManager = lazy(async () => ({
  default: (await import('@/components/isos/graph/NodeGraphManager')).NodeGraphManager,
}));
const IsosHome = lazy(async () => ({
  default: (await import('@/components/isos/IsosHome')).IsosHome,
}));

type Page = 'home' | 'graph' | 'settings';

installBrowserErrorLogging();

/** The one preference record, read once before the first paint so the theme never flashes. */
const initialPreferences = readPreferences();
applyAppearance(initialPreferences);
const systemTheme = window.matchMedia('(prefers-color-scheme: dark)');
const rootElement = document.documentElement;

/** A page named by the URL, or `null` when the launch should follow the preferences. */
function pageFromQuery(): Page | null {
  const query = new URLSearchParams(window.location.search);
  const segment = query.get('page');
  if (segment === 'home' || segment === 'graph' || segment === 'settings') return segment;
  return null;
}

function applyDocumentLanguage(lang: Language): void {
  rootElement.lang = lang === 'cn' ? 'zh-CN' : 'en';
  document.title = lang === 'cn' ? 'IsOS 配置' : 'IsOS Configuration';
}

const initialLanguage = resolveLanguage(
  initialPreferences,
  window.location.pathname,
  navigator.language,
);
applyDocumentLanguage(initialLanguage);

function App(): React.ReactElement {
  const [lang, setLang] = useState<Language>(initialLanguage);
  const [preferences, setPreferences] = useState<AppPreferences>(initialPreferences);
  const updatePreferenceState = useCallback(
    (patch: Partial<Omit<AppPreferences, 'version'>>): void => {
      setPreferences((current) => writePreferences(updatePreferences(current, patch)));
    },
    [],
  );
  useEffect(() => {
    applyAppearance(preferences);
    if (preferences.theme !== 'system') return;
    const onChange = (): void => applyAppearance(preferences);
    systemTheme.addEventListener('change', onChange);
    return () => systemTheme.removeEventListener('change', onChange);
  }, [preferences]);
  const [graphDirty, setGraphDirty] = useState(false);
  const [graphNotices, setGraphNotices] = useState<{ text: string; level: UiMessageLevel }[]>([]);
  const [monitorDiagnostics, setMonitorDiagnostics] = useState<NodeGraphDiagnostic[]>([]);
  const [layerFocusRequest, setLayerFocusRequest] = useState(0);
  const [monitorWindows, setMonitorWindows] = useState<Record<string, boolean>>({});
  const [status, setStatus] = useState<ProcessStatus | null>(null);
  const [savedGraph, setSavedGraph] = useState<{ revision: string; graph: NodeGraph } | null>(null);
  useEffect(() => subscribeSavedGraph(setSavedGraph), []);
  const [editorGraph, setEditorGraph] = useState<{ revision: string; graph: NodeGraph } | null>(
    null,
  );
  const visionGraph = editorGraph ?? savedGraph;
  const [isosVersion, setIsosVersion] = useState('');
  useEffect(() => {
    let active = true;
    void getIsosVersion()
      .then((version) => {
        if (active) setIsosVersion(version);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);
  const [connectionError, setConnectionError] = useState('');
  useEffect(() => {
    if (connectionError) publishUiMessage(connectionError, 'error');
  }, [connectionError]);
  const [stopFeedback, setStopFeedback] = useState('');
  const [stopAlert, setStopAlert] = useState(false);
  const statusRef = useRef<ProcessStatus | null>(null);
  const stopFence = useRef<RunStopFence | null>(null);
  const [stopFenceEpoch, setStopFenceEpoch] = useState(0);
  const onStatus = useCallback(
    (next: ProcessStatus | null): void => {
      statusRef.current = next;
      setStatus(next);
      setConnectionError(
        next ? '' : lang === 'cn' ? 'IsOS 连接失败' : 'IsOS connection unavailable',
      );
    },
    [lang],
  );
  useEffect(() => {
    const controller = new AbortController();
    let streamReady = false;
    let pending = false;
    const unsubscribe = subscribeRuntimeStatus((snapshot) => {
      streamReady = snapshot !== null;
      if (snapshot) onStatus(snapshot.process_status);
    });
    const refresh = async (): Promise<void> => {
      if (streamReady || pending) return;
      pending = true;
      try {
        const next = await getProcessStatus(controller.signal);
        if (!controller.signal.aborted && !streamReady) onStatus(next);
      } catch (error) {
        if (!controller.signal.aborted && !streamReady) {
          onStatus(null);
          if (error instanceof Error) setConnectionError(error.message);
        }
      } finally {
        pending = false;
      }
    };
    void refresh();
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void refresh();
    }, 1500);
    return () => {
      controller.abort();
      unsubscribe();
      window.clearInterval(timer);
    };
  }, [onStatus]);
  const onStopIntent = useCallback(
    (runId: string | null): void => {
      stopFence.current = beginRunStopFence(runId, statusRef.current, stopFence.current);
      setStopFenceEpoch((value) => value + 1);
      setStopFeedback(
        lang === 'cn'
          ? '停止请求已发送；等待 IsOS 确认。'
          : 'Stop requested; waiting for IsOS confirmation.',
      );
      setStopAlert(false);
    },
    [lang],
  );
  const onStopOutcome = useCallback(
    (feedback: { text: string; alert: boolean }, terminalRun: string | null = null): void => {
      if (stopFence.current) {
        stopFence.current = settleRunStopFence(stopFence.current, terminalRun, !feedback.alert);
        setStopFenceEpoch((value) => value + 1);
      }
      if (stopFence.current?.phase === 'pending') {
        setStopFeedback(
          lang === 'cn' ? '仍有停止请求待确认。' : 'A Stop request is still pending.',
        );
        setStopAlert(false);
      } else {
        setStopFeedback(feedback.alert ? feedback.text : '');
        setStopAlert(feedback.alert);
      }
    },
    [lang],
  );
  const isRunStopFenced = useCallback(
    (_runId: string | null): boolean => stopFence.current !== null,
    [],
  );
  useEffect(() => {
    const fence = stopFence.current;
    if (!fence || fence.phase !== 'settled') return;
    let disposed = false;
    let pending = false;
    const poll = async (): Promise<void> => {
      if (disposed || pending || document.visibilityState !== 'visible') return;
      pending = true;
      try {
        const fresh = await getProcessStatus();
        if (disposed || stopFence.current !== fence) return;
        onStatus(fresh);
        const next = observeRunStopFence(fence, fresh);
        stopFence.current = next;
        if (!next) {
          setStopFeedback('');
          setStopAlert(false);
          setStopFenceEpoch((value) => value + 1);
        } else if (next !== fence) {
          setStopFenceEpoch((value) => value + 1);
        }
      } catch {
        /* An unavailable owner identity keeps the Stop fence. */
      } finally {
        pending = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => {
      void poll();
    }, 3000);
    const onVisible = (): void => {
      if (document.visibilityState === 'visible') void poll();
    };
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      disposed = true;
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, [stopFenceEpoch, onStatus]);
  const stopDeployment = async (): Promise<void> => {
    const before = status;
    onStopIntent(before?.run_id || null);
    try {
      const reply = await stopDeploymentConverged();
      const after = await getProcessStatus().catch(() => null);
      const feedback = stopReplyFeedback(reply, before, lang, after);
      publishUiMessage(feedback.text, feedback.alert ? 'error' : 'info');
      onStopOutcome(feedback, reply.terminal?.run_id || null);
      onStatus(after);
    } catch (error) {
      const feedback = stopFailureFeedback(error, lang);
      publishUiMessage(feedback.text, 'error');
      onStopOutcome(feedback);
    }
  };
  const [page, setPage] = useState<Page>(
    () => pageFromQuery() ?? resolveStartPage(initialPreferences),
  );
  const openPage = (next: Page): void => {
    window.history.pushState(
      { page: next },
      '',
      `/${lang}/isos${next === 'graph' ? '' : `?page=${next}`}`,
    );
    setPage(next);
    if (next !== 'settings') updatePreferenceState({ lastPage: next });
  };
  const changeLanguage = (value: Language): void => {
    window.history.replaceState(
      window.history.state,
      '',
      `/${value}/isos${page === 'graph' ? '' : `?page=${page}`}`,
    );
    applyDocumentLanguage(value);
    setLang(value);
    updatePreferenceState({ language: value });
  };
  React.useEffect(() => {
    const onPop = (): void => setPage(pageFromQuery() ?? resolveStartPage(readPreferences()));
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);
  const labels =
    lang === 'cn'
      ? {
          graph: '节点图',
          settings: '设置',
          language: '语言',
          stop: '停止部署',
          stale: '保存修订与运行中修订不同',
          unknownRun: '运行身份未知',
          draft: '有未应用的节点图修改',
        }
      : {
          graph: 'Graph',
          settings: 'Settings',
          language: 'Language',
          stop: 'Stop deployment',
          stale: 'Saved and active revisions differ',
          unknownRun: 'Run identity unknown',
          draft: 'Unapplied graph edits',
        };
  const showLogs = (): void => {
    setMonitorWindows((current) => ({ ...current, logs: true }));
    setLayerFocusRequest((request) => request + 1);
    openPage('graph');
  };
  const [toolbarHost, setToolbarHost] = useState<HTMLDivElement | null>(null);
  const visibleGraphNotices =
    page !== 'home'
      ? graphNotices.filter((notice) => !connectionError || !notice.text.includes(connectionError))
      : [];
  return (
    <div className="isos-workbench">
      <main className="isos-workbench__rotate-screen" aria-labelledby="isos-rotate-title">
        <h1 id="isos-rotate-title">{lang === 'cn' ? '请旋转设备' : 'Rotate your device'}</h1>
        <p>
          {lang === 'cn'
            ? '请切换到横屏，或在屏幕更大的设备上打开工作台。'
            : 'Switch to landscape or open Workbench on a device with a larger screen.'}
        </p>
        <button
          type="button"
          className="isos-workbench__stop"
          onClick={() => void stopDeployment()}
        >
          <Square aria-hidden="true" />
          {labels.stop}
        </button>
      </main>
      <nav className="isos-workbench__nav" aria-label="IsOS">
        <a
          className="isos-workbench__brand"
          href="https://www.os-island.com"
          aria-label="Island website"
        >
          IsOS
        </a>
        <span className="isos-workbench__versions" aria-label={lang === 'cn' ? '版本' : 'Versions'}>
          <span>
            {lang === 'cn' ? '图' : 'Graph'} {visionGraph?.graph.version || '—'}
          </span>
          <span>IsOS {isosVersion || '—'}</span>
        </span>
        <div className="isos-workbench__toolbar-slot" ref={setToolbarHost} />
        <button
          type="button"
          className="isos-workbench__top-stop isos-workbench__stop icon-only"
          aria-label={labels.stop}
          title={labels.stop}
          onClick={() => void stopDeployment()}
        >
          <Square aria-hidden="true" />
        </button>
        {page === 'home' && (
          <button
            type="button"
            className="icon-only"
            aria-label={labels.graph}
            title={labels.graph}
            onClick={() => openPage('graph')}
          >
            <Network aria-hidden="true" />
          </button>
        )}
        <button
          type="button"
          aria-label={labels.settings}
          title={labels.settings}
          className="icon-only"
          aria-current={page === 'settings' ? 'page' : undefined}
          onClick={() => {
            setLayerFocusRequest((request) => request + 1);
            openPage('settings');
          }}
        >
          <Settings aria-hidden="true" />
        </button>
        <button
          type="button"
          className="icon-only"
          aria-label={labels.language}
          title={lang === 'en' ? 'Switch to Chinese' : '切换为英文'}
          onClick={() => changeLanguage(lang === 'en' ? 'cn' : 'en')}
        >
          <Languages aria-hidden="true" />
        </button>
      </nav>

      <div className="isos-workbench__workspace">
        <div className="isos-workbench__page">
          {page === 'home' && (
            <Suspense
              fallback={<p role="status">{lang === 'cn' ? '正在加载首页…' : 'Loading Home…'}</p>}
            >
              <IsosHome
                lang={lang}
                onOpenGraph={() => openPage('graph')}
                onOpenLogs={showLogs}
                onStopIntent={onStopIntent}
                onStopOutcome={onStopOutcome}
                graphDirty={graphDirty}
              />
            </Suspense>
          )}
          <div className="isos-workbench__graph-view" hidden={page === 'home'}>
            <GraphErrorBoundary lang={lang} onOpenLogs={showLogs}>
              <Suspense
                fallback={
                  <p role="status">{lang === 'cn' ? '正在加载节点图…' : 'Loading node graph…'}</p>
                }
              >
                <NodeGraphManager
                  lang={lang}
                  visible={page !== 'home'}
                  showSettings={page === 'settings'}
                  layerFocusRequest={layerFocusRequest}
                  monitor={
                    <Suspense
                      fallback={
                        <p role="status">{lang === 'cn' ? '正在加载监控…' : 'Loading Monitor…'}</p>
                      }
                    >
                      <GraphVision
                        diagnostics={monitorDiagnostics}
                        windows={monitorWindows}
                        onToggleWindows={(id, checked) =>
                          setMonitorWindows((current) => ({ ...current, [id]: checked }))
                        }
                        lang={lang}
                        graph={visionGraph?.graph || null}
                        revision={visionGraph?.revision || ''}
                        status={status}
                        visible={
                          page !== 'home' && !isRunStopFenced(status?.run_id || null) && !graphDirty
                        }
                        preferences={preferences}
                        onChange={updatePreferenceState}
                        onStop={stopDeployment}
                      />
                    </Suspense>
                  }
                  settings={
                    <SettingsPage
                      lang={lang}
                      robotId={visionGraph?.graph.robot.id}
                      preferences={preferences}
                      onChange={updatePreferenceState}
                      onLanguage={changeLanguage}
                    />
                  }
                  onDirtyChange={setGraphDirty}
                  onMonitorGraphChange={setEditorGraph}
                  onMonitorDiagnostics={setMonitorDiagnostics}
                  onNoticesChange={setGraphNotices}
                  onOpenPanel={showLogs}
                  toolbarHost={toolbarHost}
                  onStopIntent={onStopIntent}
                  onStopOutcome={onStopOutcome}
                />
              </Suspense>
            </GraphErrorBoundary>
          </div>
        </div>
      </div>

      <footer
        className="isos-workbench__safety"
        tabIndex={0}
        aria-label={lang === 'cn' ? '工作台提示' : 'Workbench notices'}
      >
        {connectionError && (
          <span className="isos-workbench__notice" data-level="error" role="alert">
            {connectionError}
          </span>
        )}
        {status?.saved_revision &&
          status.active_revision &&
          status.saved_revision !== status.active_revision && (
            <span className="isos-workbench__notice" data-level="warn" role="alert">
              {labels.stale}
            </span>
          )}
        {status?.run_id_state === 'unavailable' && (
          <span className="isos-workbench__notice" data-level="warn" role="alert">
            {labels.unknownRun}
          </span>
        )}
        {graphDirty && (
          <span className="isos-workbench__notice" data-level="warn" role="status">
            {labels.draft}
          </span>
        )}
        {stopFeedback && (
          <span
            className="isos-workbench__notice"
            data-level={stopAlert ? 'error' : 'info'}
            role={stopAlert ? 'alert' : 'status'}
          >
            {stopFeedback}
          </span>
        )}
        {visibleGraphNotices.map((notice, index) => (
          <span
            key={`${notice.text}:${index}`}
            className="isos-workbench__notice"
            data-level={notice.level}
            role={notice.level === 'error' ? 'alert' : 'status'}
            title={notice.text}
          >
            {notice.text}
          </span>
        ))}
        <UiMessages lang={lang} />
      </footer>
    </div>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing IsOS root element.');
createRoot(root).render(<App />);
