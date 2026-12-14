import { DescriptionFields, StructuredText } from '@/components/ui/StructuredValue';
import React, { useEffect, useState } from 'react';
import { getModelMonitorSnapshot } from '../../../services/isos/monitor';
import type { Language } from '../../../types';

import type { ModelMonitorSnapshot as ModelSnapshot } from '../../../../../contract/isos/client/monitor.v0.2.0';
export function ModelMonitor({
  lang,
  runId,
  revision,
  visible,
}: {
  lang: Language;
  runId?: string | null;
  revision: string;
  visible: boolean;
}): React.ReactElement {
  const [snapshot, setSnapshot] = useState<ModelSnapshot | null>(null);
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
  return (
    <div className="model-monitor">
      {error && <p role="alert">{error}</p>}
      {!snapshot?.monitors.length && (
        <p role="status">{lang === 'cn' ? '等待推理数据' : 'Waiting for inference data'}</p>
      )}
      {snapshot?.monitors.map((monitor) => (
        <article key={monitor.monitor_path}>
          <strong>{monitor.label}</strong>
          <small>{monitor.source_path}</small>
          <h3>{lang === 'cn' ? '推理结果' : 'Inference result'}</h3>
          <div className="model-monitor__result">
            <StructuredText text={monitor.result?.text ?? '—'} />
          </div>
          <details open>
            <summary>{lang === 'cn' ? '请求信息' : 'Request info'}</summary>
            <dl className="model-monitor__metrics">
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
        </article>
      ))}
    </div>
  );
}
