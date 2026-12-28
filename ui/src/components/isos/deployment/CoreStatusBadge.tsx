import React, { useEffect, useRef, useState } from 'react';
import {
  type CoreSetupIdentity,
  type CoreReadinessEntry,
  type SystemHealth,
} from '@/services/isos/deployment';
import { hoverDelay } from '@/components/ui/HoverDetail';
import type { Language } from '@/types';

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

export type ReadinessCheck = 'checking' | 'unavailable' | 'complete';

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
          hoverTimer.current = window.setTimeout(() => setHover(true), hoverDelay);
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
