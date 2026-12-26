import { useCallback, useEffect, useRef, useState } from 'react';
import type { Language } from '@/types';
import { getProcessStatus, type ProcessStatus } from '@/services/isos/deployment';
import { publishUiMessage } from '@/services/isos/ui-messages';
import {
  stopFailureFeedback,
  stopReplyFeedback,
} from '@/components/isos/deployment/deployment-feedback';
import {
  beginRunStopFence,
  observeRunStopFence,
  settleRunStopFence,
  stopDeploymentConverged,
  setWorkbenchProcessStatus,
  type RunStopFence,
} from '@/components/isos/deployment/deployment-control';

export function useDeploymentStop(lang: Language, status: ProcessStatus | null) {
  const [stopFeedback, setStopFeedback] = useState('');
  const [stopAlert, setStopAlert] = useState(false);
  const statusRef = useRef(status);
  statusRef.current = status;
  const stopFence = useRef<RunStopFence | null>(null);
  const [stopFenceEpoch, setStopFenceEpoch] = useState(0);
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
        setWorkbenchProcessStatus(fresh);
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
  }, [stopFenceEpoch]);
  const stopDeployment = async (): Promise<void> => {
    const before = status;
    onStopIntent(before?.run_id || null);
    try {
      const reply = await stopDeploymentConverged();
      const after = await getProcessStatus().catch(() => null);
      const feedback = stopReplyFeedback(reply, before, lang, after);
      publishUiMessage(feedback.text, feedback.alert ? 'error' : 'info');
      onStopOutcome(feedback, reply.terminal?.run_id || null);
      if (after) setWorkbenchProcessStatus(after);
    } catch (error) {
      const feedback = stopFailureFeedback(error, lang);
      publishUiMessage(feedback.text, 'error');
      onStopOutcome(feedback);
    }
  };

  return { stopFeedback, stopAlert, onStopIntent, onStopOutcome, isRunStopFenced, stopDeployment };
}
