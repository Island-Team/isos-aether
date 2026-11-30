// Load the shared CJK face separately from the initial app chunk.
void import('@fontsource/noto-sans-sc/400.css');
import React, { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { GraphErrorBoundary } from '@/components/isos/GraphErrorBoundary';
import { UiMessages } from '@/components/isos/UiMessages';
import { SettingsPage } from '@/components/isos/SettingsPage';
import { applyAppearance, readPreferences, resolveLanguage, resolveStartPage, updatePreferences, writePreferences, type AppPreferences } from '@/components/isos/preferences';
import { getProcessStatus, type NodeGraph, type ProcessStatus } from '@/services/isos/node-graph';
import { subscribeSavedGraph } from '@/services/isos/saved-graph';
import { GraphVision } from '@/components/isos/GraphVision';
import { stopDeploymentConverged } from '@/components/isos/deployment-control';
import { stopFailureFeedback, stopReplyFeedback } from '@/components/isos/stop-feedback';
import { beginRunStopFence, observeRunStopFence, settleRunStopFence, type RunStopFence } from '@/components/isos/run-stop-fence';
import '@/components/isos/workbench.scss';
import type { Language } from '@/types';
import { installBrowserErrorLogging } from '@/services/isos/browser-logs';
import { publishUiMessage } from '@/services/isos/ui-messages';
import '@/styles/fonts.css';
import '@/styles/global.scss';

const NodeGraphManager = lazy(async () => ({ default: (await import('@/components/isos/NodeGraphManager')).NodeGraphManager }));
const IsosHome = lazy(async () => ({ default: (await import('@/components/isos/IsosHome')).IsosHome }));
const EosWorkbench = lazy(async () => ({ default: (await import('@/components/isos/EosWorkbench')).EosWorkbench }));

type Page = 'home' | 'graph' | 'monitor' | 'settings';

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
  if (segment !== null && ['monitor', 'vision', 'ei', 'eos'].includes(segment)) return 'monitor';
  if (query.get('logs') === '1') return 'monitor';
  return null;
}

function applyDocumentLanguage(lang: Language): void {
  rootElement.lang = lang === 'cn' ? 'zh-CN' : 'en';
  document.title = lang === 'cn' ? 'IsOS 配置' : 'IsOS Configuration';
}

const initialLanguage = resolveLanguage(initialPreferences, window.location.pathname, navigator.language);
applyDocumentLanguage(initialLanguage);

function App(): React.ReactElement {
  const [lang, setLang] = useState<Language>(initialLanguage);
  const [preferences, setPreferences] = useState<AppPreferences>(initialPreferences);
  const updatePreferenceState = useCallback((patch: Partial<Omit<AppPreferences, 'version'>>): void => { setPreferences((current) => writePreferences(updatePreferences(current, patch))); }, []);
  useEffect(() => {
    applyAppearance(preferences);
    if (preferences.theme !== 'system') return;
    const onChange = (): void => applyAppearance(preferences);
    systemTheme.addEventListener('change', onChange);
    return () => systemTheme.removeEventListener('change', onChange);
  }, [preferences]);
  const [graphDirty, setGraphDirty] = useState(false);
  const [graphNotices, setGraphNotices] = useState<{ text: string; alert: boolean }[]>([]);
  const [status, setStatus] = useState<ProcessStatus | null>(null);
  const [visionGraph, setVisionGraph] = useState<{ revision: string; graph: NodeGraph } | null>(null);
  useEffect(() => subscribeSavedGraph(setVisionGraph), []);
  const [connectionError, setConnectionError] = useState('');
  useEffect(() => { if (connectionError) publishUiMessage(connectionError, 'error'); }, [connectionError]);
  const [stopFeedback, setStopFeedback] = useState('');
  const [stopAlert, setStopAlert] = useState(false);
  const statusRef = useRef<ProcessStatus | null>(null);
  const stopFence = useRef<RunStopFence | null>(null);
  const [stopFenceEpoch, setStopFenceEpoch] = useState(0);
  const onStatus = useCallback((next: ProcessStatus | null): void => { statusRef.current = next; setStatus(next); setConnectionError(next ? '' : lang === 'cn' ? 'IsOS 连接失败' : 'IsOS connection unavailable'); }, [lang]);
  const onConnectionError = useCallback((message: string): void => setConnectionError(message), []);
  const onStopIntent = useCallback((runId: string | null): void => { stopFence.current = beginRunStopFence(runId, statusRef.current, stopFence.current); setStopFenceEpoch((value) => value + 1); setStopFeedback(lang === 'cn' ? '停止请求已发送；等待 IsOS 确认。' : 'Stop requested; waiting for IsOS confirmation.'); setStopAlert(false); }, [lang]);
  const onStopOutcome = useCallback((feedback: { text: string; alert: boolean }, terminalRun: string | null = null): void => { if (stopFence.current) { stopFence.current = settleRunStopFence(stopFence.current, terminalRun, !feedback.alert); setStopFenceEpoch((value) => value + 1); } if (stopFence.current?.phase === 'pending') { setStopFeedback(lang === 'cn' ? '仍有停止请求待确认。' : 'A Stop request is still pending.'); setStopAlert(false); } else { setStopFeedback(feedback.alert ? feedback.text : ''); setStopAlert(feedback.alert); } }, [lang]);
  const isRunStopFenced = useCallback((_runId: string | null): boolean => stopFence.current !== null, []);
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
        if (!next) { setStopFeedback(''); setStopAlert(false); setStopFenceEpoch((value) => value + 1); }
        else if (next !== fence) { setStopFenceEpoch((value) => value + 1); }
      } catch { /* An unavailable owner identity keeps the Stop fence. */ }
      finally { pending = false; }
    };
    void poll();
    const timer = window.setInterval(() => { void poll(); }, 3000);
    const onVisible = (): void => { if (document.visibilityState === 'visible') void poll(); };
    document.addEventListener('visibilitychange', onVisible);
    return () => { disposed = true; window.clearInterval(timer); document.removeEventListener('visibilitychange', onVisible); };
  }, [stopFenceEpoch, onStatus]);
  const stopDeployment = async (): Promise<void> => { const before = status; onStopIntent(before?.run_id || null); try { const reply = await stopDeploymentConverged(); const after = await getProcessStatus().catch(() => null); const feedback = stopReplyFeedback(reply, before, lang, after); publishUiMessage(feedback.text, feedback.alert ? 'error' : 'info'); onStopOutcome(feedback, reply.terminal?.run_id || null); onStatus(after); } catch (error) { const feedback = stopFailureFeedback(error, lang); publishUiMessage(feedback.text, 'error'); onStopOutcome(feedback); } };
  const [monitorSettings, setMonitorSettings] = useState(false);
  const [logsRequest, setLogsRequest] = useState(0);
  const [page, setPage] = useState<Page>(() => pageFromQuery() ?? resolveStartPage(initialPreferences));
  const openPage = (next: Page): void => {
    window.history.pushState({ page: next }, '', `/${lang}/isos${next === 'graph' ? '' : `?page=${next}`}`);
    setPage(next);
    if (next === 'graph' || next === 'monitor' || next === 'home') updatePreferenceState({ lastPage: next });
  };
  const changeLanguage = (value: Language): void => {
    window.history.replaceState(window.history.state, '', `/${value}/isos${page === 'graph' ? '' : `?page=${page}`}`);
    applyDocumentLanguage(value);
    setLang(value);
    updatePreferenceState({ language: value });
  };
  React.useEffect(() => {
    const onPop = (): void => setPage(pageFromQuery() ?? resolveStartPage(readPreferences()));
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);
  const labels = lang === 'cn' ? { home: '首页', graph: '节点图', eos: 'EOS', ei: 'EI', settings: '设置', language: '语言', stop: '停止部署', logs: '日志', monitor: '监控', vision: '视觉', control: '控制', connection: '连接', revision: '运行中修订', stale: '保存修订与运行中修订不同', unknownRun: '运行身份未知', draft: '有未应用的节点图修改' } : { home: 'Home', graph: 'Graph', eos: 'EOS', ei: 'EI', settings: 'Settings', language: 'Language', stop: 'Stop deployment', logs: 'Logs', monitor: 'Monitor', vision: 'Vision', control: 'Control', connection: 'Connection', revision: 'Active revision', stale: 'Saved and active revisions differ', unknownRun: 'Run identity unknown', draft: 'Unapplied graph edits' };
  const showLogs = (): void => { openPage('monitor'); setLogsRequest((value) => value + 1); };
  const panelMenu = <button type="button" onClick={showLogs}>{labels.logs}</button>;
  const visibleGraphNotices = page === 'graph' ? graphNotices.filter((notice) => !connectionError || !notice.text.includes(connectionError)) : [];
  return <div className="isos-workbench"><UiMessages lang={lang} /><nav className="isos-workbench__nav" aria-label="IsOS"><a className="isos-workbench__brand" href="https://www.os-island.com" aria-label="Island website">ISOS<span> / Aether</span></a><div role="group" aria-label="Pages">{(['graph', 'monitor'] as Page[]).map((name) => <button type="button" key={name} className={page === name ? 'active' : ''} aria-current={page === name ? 'page' : undefined} onClick={() => openPage(name)}>{labels[name]}</button>)}</div><button type="button" aria-expanded={monitorSettings} onClick={() => { openPage('monitor'); setMonitorSettings((value) => !value); }}>{lang === 'cn' ? '监控设置' : 'Monitor settings'}</button><button type="button" className={page === 'settings' ? 'active' : ''} aria-current={page === 'settings' ? 'page' : undefined} onClick={() => openPage('settings')}>{labels.settings}</button><button type="button" className="isos-workbench__stop" onClick={() => void stopDeployment()}>{labels.stop}</button><button type="button" onClick={() => changeLanguage(lang === 'en' ? 'cn' : 'en')} aria-label={labels.language}>{lang === 'en' ? '中文' : 'EN'}</button></nav>
    {(connectionError || status?.saved_revision && status.active_revision && status.saved_revision !== status.active_revision || status?.run_id_state === 'unavailable' || graphDirty || stopFeedback || visibleGraphNotices.length > 0) && <div className="isos-workbench__safety" role="region" aria-label={lang === 'cn' ? '工作台提示' : 'Workbench notices'}>{connectionError && <span role="alert">{connectionError}</span>}{status?.saved_revision && status.active_revision && status.saved_revision !== status.active_revision && <span role="alert">{labels.stale}</span>}{status?.run_id_state === 'unavailable' && <span role="alert">{labels.unknownRun}</span>}{graphDirty && <span role="status">{labels.draft}</span>}{stopFeedback && <span role={stopAlert ? 'alert' : 'status'}>{stopFeedback}</span>}{visibleGraphNotices.map((notice, index) => <span key={`${notice.text}:${index}`} role={notice.alert ? 'alert' : 'status'}>{notice.text}</span>)}</div>}

    {page === 'home' && <Suspense fallback={<p role="status">{lang === 'cn' ? '正在加载首页…' : 'Loading Home…'}</p>}><IsosHome lang={lang} onOpenGraph={() => openPage('graph')} onOpenLogs={showLogs} onStopIntent={onStopIntent} onStopOutcome={onStopOutcome} graphDirty={graphDirty} /></Suspense>}
    <div className="isos-workbench__graph-view" hidden={page !== 'graph'}><GraphErrorBoundary lang={lang} onOpenLogs={showLogs}><Suspense fallback={<p role="status">{lang === 'cn' ? '正在加载节点图…' : 'Loading node graph…'}</p>}><NodeGraphManager lang={lang} visible={page === 'graph'} panelMenu={panelMenu} onDirtyChange={setGraphDirty} onNoticesChange={setGraphNotices} onOpenPanel={showLogs} onOpenPage={() => openPage('monitor')} onStopIntent={onStopIntent} onStopOutcome={onStopOutcome} /></Suspense></GraphErrorBoundary></div>
    <Suspense fallback={null}><EosWorkbench lang={lang} onOpenGraph={() => openPage('graph')} pageVisible={false} graphDirty={graphDirty} onStatus={onStatus} onConnectionError={onConnectionError} /></Suspense>
    {page === 'monitor' && <GraphVision lang={lang} graph={visionGraph?.graph || null} revision={visionGraph?.revision || ''} status={status} visible={!isRunStopFenced(status?.run_id || null) && !graphDirty} settingsOpen={monitorSettings} onSettingsClose={() => setMonitorSettings(false)} logsRequest={logsRequest} onStop={stopDeployment} />}
    {page === 'settings' && <SettingsPage lang={lang} preferences={preferences} onChange={updatePreferenceState} onLanguage={changeLanguage} />}

  </div>;
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing IsOS root element.');
createRoot(root).render(<App />);
