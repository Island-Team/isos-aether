import { DescriptionFields, StructuredText } from '@/components/ui/StructuredValue';
import React, { useEffect, useState } from 'react';
import { getModelMonitorSnapshot, type ModelMonitorView } from '../../../services/isos/monitor';
import { MissionMarkdown } from './MissionMarkdown';
import type { Language } from '../../../types';

import type { ModelRequestTrace } from '../../../../../contract/isos/client/model-request-trace.v0.1.0';

function requestContextLabel(lang: Language): string {
  return lang === 'cn' ? '模型请求上下文' : 'Model request context';
}
function RequestTrace({
  lang,
  runId,
  revision,
  monitorPath,
  requestId,
  status,
  expanded = false,
}: {
  lang: Language;
  runId: string;
  revision: string;
  monitorPath: string;
  requestId?: string;
  status?: string;
  expanded?: boolean;
}): React.ReactElement {
  const [open, setOpen] = useState(expanded);
  const [trace, setTrace] = useState<ModelRequestTrace | null>(null);
  const [pending, setPending] = useState(false);
  const cn = lang === 'cn';
  useEffect(() => {
    setTrace(null);
    setPending(false);
    if (!open || !requestId) return;
    const controller = new AbortController();
    setPending(true);
    void getModelMonitorSnapshot({ monitorPath, requestId }, controller.signal)
      .then((snapshot) => {
        if (
          controller.signal.aborted ||
          snapshot.run_id !== runId ||
          snapshot.revision !== revision
        )
          return;
        const value = snapshot.monitors.find(
          (monitor) => monitor.monitor_path === monitorPath,
        )?.request;
        if (value?.request_id === requestId) setTrace(value);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!controller.signal.aborted) setPending(false);
      });
    return () => controller.abort();
  }, [open, runId, revision, monitorPath, requestId, status]);

  return (
    <details open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{requestContextLabel(lang)}</summary>
      {open &&
        (trace && trace.request_id === requestId ? (
          <>
            {trace.truncated && (
              <p role="status">{cn ? '上下文预览已截断。' : 'Context preview truncated.'}</p>
            )}
            {trace.messages.map((message, index) => (
              <section key={index}>
                <h4>{message.role}</h4>
                {message.parts.map((part, partIndex) =>
                  part.type === 'image' ? (
                    <p key={partIndex}>{cn ? '已附加图像' : 'Image attached'}</p>
                  ) : (
                    <MissionMarkdown key={partIndex} text={part.text} />
                  ),
                )}
              </section>
            ))}
          </>
        ) : (
          <p role="status">
            {pending
              ? cn
                ? '正在读取上下文…'
                : 'Loading request context…'
              : cn
                ? '当前请求无可用上下文。'
                : 'Context is unavailable for this request.'}
          </p>
        ))}
    </details>
  );
}

export function ModelMonitor({
  lang,
  runId,
  revision,
  visible,
  monitorPaths,
  contextPaths = [],
}: {
  lang: Language;
  runId?: string | null;
  revision: string;
  visible: boolean;
  monitorPaths?: string[];
  contextPaths?: string[];
}): React.ReactElement {
  const [snapshot, setSnapshot] = useState<ModelMonitorView | null>(null);
  const [error, setError] = useState('');
  useEffect(() => {
    setSnapshot(null);
    setError('');
    if (!visible || !runId) return;
    let disposed = false;
    let pending = false;
    const poll = async (): Promise<void> => {
      if (pending || document.visibilityState === 'hidden') return;
      pending = true;
      try {
        const next = await getModelMonitorSnapshot();
        if (!disposed) {
          if (next.run_id !== runId || next.revision !== revision || !Array.isArray(next.monitors))
            throw new Error('model_monitor_identity_mismatch');
          setSnapshot(next);
          setError('');
        }
      } catch (caught) {
        if (!disposed) {
          setSnapshot(null);
          setError(caught instanceof Error ? caught.message : String(caught));
        }
      } finally {
        pending = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 500);
    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }, [visible, runId, revision]);
  const current =
    visible && snapshot?.run_id === runId && snapshot?.revision === revision ? snapshot : null;
  const monitors = current?.monitors.filter(
    (monitor) => !monitorPaths || monitorPaths.includes(monitor.monitor_path),
  );
  return (
    <div className="model-monitor">
      {error && <p role="alert">{error}</p>}
      {!monitors?.length && (
        <details open>
          <summary>{requestContextLabel(lang)}</summary>
          <p role="status">
            {runId
              ? lang === 'cn'
                ? '等待推理数据'
                : 'Waiting for inference data'
              : lang === 'cn'
                ? '没有活动运行。模型收到请求后，上下文会显示在这里。'
                : 'No active run. Context appears here after the model receives a request.'}
          </p>
        </details>
      )}
      {current &&
        monitors?.map((monitor) => {
          const contextOnly = contextPaths.includes(monitor.monitor_path);
          return (
            <article key={monitor.monitor_path}>
              <strong>{monitor.label}</strong>
              <small>{monitor.source_path}</small>
              {!contextOnly && (
                <>
                  <h3>{lang === 'cn' ? '推理结果' : 'Inference result'}</h3>
                  <div className="model-monitor__result">
                    <StructuredText text={monitor.result?.text ?? '—'} />
                  </div>
                </>
              )}
              <RequestTrace
                key={`${current.run_id}:${current.revision}`}
                lang={lang}
                runId={current.run_id}
                revision={current.revision}
                monitorPath={monitor.monitor_path}
                requestId={monitor.info?.request_id}
                status={monitor.info?.status}
                expanded={contextOnly}
              />
              {!contextOnly && (
                <details open>
                  <summary>{lang === 'cn' ? '请求信息' : 'Request info'}</summary>
                  <dl className="monitor-details">
                    <DescriptionFields
                      fields={[
                        [lang === 'cn' ? '请求' : 'Request', monitor.info?.request_id || '—'],
                        [lang === 'cn' ? '状态' : 'Status', monitor.info?.status || '—'],
                        [lang === 'cn' ? '模型' : 'Model', monitor.info?.model || '—'],
                        [
                          lang === 'cn' ? '耗时' : 'Elapsed',
                          monitor.info?.elapsed_ms == null
                            ? '—'
                            : `${monitor.info.elapsed_ms.toFixed(1)} ms`,
                        ],
                        [
                          `Tokens (${lang === 'cn' ? '输入 / 输出 / 总计' : 'input / output / total'})`,
                          monitor.info?.usage
                            ? `${monitor.info.usage.prompt_tokens} / ${monitor.info.usage.completion_tokens} / ${monitor.info.usage.total_tokens}`
                            : '—',
                        ],
                        [
                          lang === 'cn' ? '结束原因' : 'Finish reason',
                          monitor.info?.finish_reason || '—',
                        ],
                        [
                          lang === 'cn' ? '错误' : 'Error',
                          `${monitor.info?.error_code || '—'}${monitor.info?.http_status ? ` (HTTP ${monitor.info.http_status})` : ''}`,
                        ],
                      ]}
                    />
                  </dl>
                </details>
              )}
            </article>
          );
        })}
    </div>
  );
}
