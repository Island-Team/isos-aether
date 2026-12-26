import React, { lazy, Suspense, useEffect, useState } from 'react';
import { useNavigation, type Page, type initializePreferences } from '@/hooks/useNavigation';
import { useDeploymentStop } from '@/hooks/useDeploymentStop';
import { WorkbenchMenu } from '@/components/layout/WorkbenchMenu';
import { WorkbenchHeader } from '@/components/layout/WorkbenchHeader';
import { useWorkbenchStatus } from '@/components/isos/deployment/deployment-control';
import { publishUiMessage } from '@/services/isos/ui-messages';
import '@/components/layout/workbench.scss';
import '@/styles/_canvas-card.scss';
import { GraphErrorBoundary } from '@/components/isos/graph/GraphErrorBoundary';
import { UiMessages, type WorkbenchNotice } from '@/components/isos/monitor/UiMessages';
import { SettingsPage } from '@/pages/SettingsPage';
import { getIsosVersion } from '@/services/isos/deployment';
import {
  subscribeSavedGraph,
  type NodeGraph,
  type NodeGraphDiagnostic,
} from '@/services/isos/node-graph';
const GraphVision = lazy(async () => ({
  default: (await import('@/components/isos/monitor/GraphVision')).GraphVision,
}));
const NodeGraphManager = lazy(async () => ({
  default: (await import('@/components/isos/graph/NodeGraphManager')).NodeGraphManager,
}));
const IsosHome = lazy(async () => ({
  default: (await import('@/pages/IsosHome')).IsosHome,
}));

export function App({
  initial,
}: {
  initial: ReturnType<typeof initializePreferences>;
}): React.ReactElement {
  const { lang, page, preferences, updatePreferenceState, openPage, changeLanguage } =
    useNavigation(initial);
  const [graphDirty, setGraphDirty] = useState(false);
  const [graphLaunchAvailable, setGraphLaunchAvailable] = useState(false);
  const graphLaunch = React.useRef<((operation?: 'run' | 'restart') => Promise<void>) | null>(null);
  const [graphNotices, setGraphNotices] = useState<WorkbenchNotice[]>([]);
  const [homeNotices, setHomeNotices] = useState<WorkbenchNotice[]>([]);
  const [monitorDiagnostics, setMonitorDiagnostics] = useState<NodeGraphDiagnostic[]>([]);
  const [layerFocusRequest, setLayerFocusRequest] = useState(0);
  const monitorVisibility = useState(false);
  const [monitorShown, setMonitorShown] = monitorVisibility;
  const [monitorWindows, setMonitorWindows] = useState<Record<string, boolean>>({});
  const { process: status, statusError } = useWorkbenchStatus();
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
  const connectionError =
    statusError === null
      ? ''
      : statusError || (lang === 'cn' ? 'IsOS 连接失败' : 'IsOS connection unavailable');
  useEffect(() => {
    if (connectionError) publishUiMessage(connectionError, 'error');
  }, [connectionError]);

  const { stopFeedback, stopAlert, onStopIntent, onStopOutcome, isRunStopFenced, stopDeployment } =
    useDeploymentStop(lang, status);
  const labels =
    lang === 'cn'
      ? {
          stale: '保存修订与运行中修订不同',
          unknownRun: '运行身份未知',
        }
      : {
          stale: 'Saved and active revisions differ',
          unknownRun: 'Run identity unknown',
        };
  const navigate = (next: Page): void => {
    if (next !== 'home') setLayerFocusRequest((request) => request + 1);
    openPage(next);
  };
  const showLogs = (): void => {
    setMonitorShown(true);
    setMonitorWindows((current) => ({ ...current, logs: true }));
    setLayerFocusRequest((request) => request + 1);
    openPage('graph');
  };
  const [toolbarHost, setToolbarHost] = useState<HTMLDivElement | null>(null);
  const notices: (WorkbenchNotice | null)[] = [
    connectionError ? { text: connectionError, level: 'error' } : null,
    status?.last_error ? { text: status.last_error, level: 'error' } : null,
    status?.saved_revision &&
    status.active_revision &&
    status.saved_revision !== status.active_revision
      ? { text: labels.stale, level: 'warn' }
      : null,
    status?.run_id_state === 'unavailable' ? { text: labels.unknownRun, level: 'warn' } : null,
    stopFeedback ? { text: stopFeedback, level: stopAlert ? 'error' : 'info' } : null,
    ...(page === 'home' ? homeNotices : graphNotices).filter(
      (notice) => !connectionError || !notice.text.includes(connectionError),
    ),
  ];
  return (
    <div className="isos-workbench">
      <WorkbenchMenu lang={lang} onNavigate={navigate} />
      <WorkbenchHeader
        lang={lang}
        page={page}
        graphVersion={visionGraph?.graph.version}
        isosVersion={isosVersion}
        toolbarRef={setToolbarHost}
        monitorShown={monitorShown}
        onMonitor={() => {
          setMonitorShown((current) => page === 'settings' || !current);
          setLayerFocusRequest((request) => request + 1);
          openPage('graph');
        }}
        onStop={stopDeployment}
        onLanguage={changeLanguage}
        onNavigate={navigate}
      />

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
              onLaunch={(operation) => graphLaunch.current?.(operation)}
              launchAvailable={graphLaunchAvailable}
              onNoticesChange={setHomeNotices}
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
                      monitorVisibility={monitorVisibility}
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
                      historyVisible={page !== 'home'}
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
                launchRef={graphLaunch}
                onLaunchAvailability={setGraphLaunchAvailable}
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

      <footer
        className="isos-workbench__safety"
        tabIndex={0}
        aria-label={lang === 'cn' ? '工作台提示' : 'Workbench notices'}
      >
        <UiMessages notices={notices.filter((notice) => notice !== null)} onOpenLogs={showLogs} />
      </footer>
    </div>
  );
}
