import React, { useEffect, useRef, useState } from 'react';
import { robotInput } from '../../services/isos/robot';
import type { Language } from '../../types';

interface Props { lang: Language; source: string; target?: string; runId?: string | null; revision?: string | null; current: boolean }

export function RobotCommand({ lang, source, target, runId, revision, current }: Props): React.ReactElement {
  const [text, setText] = useState('');
  const [pending, setPending] = useState(false);
  const [operatorStopped, setOperatorStopped] = useState(false);
  const [feedback, setFeedback] = useState('');
  const [session, setSession] = useState('');
  const [sessionDetails, setSessionDetails] = useState('');
  const previous = useRef<{ text: string; id: string; fence: string } | null>(null);
  const fence = `${runId}:${revision}`;
  const currentFence = useRef(fence); currentFence.current = fence;
  const enabled = current && !!runId && !!revision;
  const send = async (op: 'goal' | 'start' | 'stop'): Promise<void> => {
    if (!enabled || !runId || !revision || (op !== 'goal' && !target)) return;
    let id = `ui-${crypto.randomUUID()}`;
    if (op === 'goal') {
      if (previous.current?.text === text && previous.current.fence === fence) id = previous.current.id;
      else previous.current = { text, id, fence };
    }
    setPending(true); setFeedback('');
    try {
      const reply = await robotInput({ schema_version: 1, run_id: runId, active_revision: revision, node: op === 'goal' ? source : target!, op, request_id: id, ...(op === 'goal' ? { text } : {}) });
      if (currentFence.current === fence) { setFeedback(lang === 'cn' ? '已接收' : 'Accepted'); if (op === 'stop') setOperatorStopped(true); }
    } catch (caught) { if (currentFence.current === fence) setFeedback(caught instanceof Error ? caught.message : String(caught)); }
    finally { setPending(false); }
  };
  useEffect(() => {
    setFeedback(''); setSession(''); setSessionDetails(''); setOperatorStopped(false);
    if (!enabled || !target || !runId || !revision) return;
    const controller = new AbortController();
    let timer: number | undefined;
    const poll = async (): Promise<void> => {
      try {
        const reply = await robotInput({ schema_version: 1, run_id: runId, active_revision: revision, node: target, op: 'status', request_id: 'ui-status' }, controller.signal);
        if (!controller.signal.aborted && currentFence.current === fence) {
          const status = reply.status;
          const value = status && typeof status === 'object' ? status as Record<string, unknown> : {};
          const labels: Record<string, string> = lang === 'cn' ? { idle: '等待目标', running: '正在控制', model_done: '模型已结束（任务成功未验证）', iteration_limit: '已达到动作迭代上限', stopped: '控制已停止', failed: '控制失败' } : { idle: 'Waiting for a goal', running: 'Controlling', model_done: 'Model finished (goal success unverified)', iteration_limit: 'Iteration limit reached', stopped: 'Control stopped', failed: 'Control failed' };
          const state = String(value.state ?? '');
          setOperatorStopped(value.operator_stopped === true);
          const step = typeof value.iteration === 'number' ? ` · ${lang === 'cn' ? '迭代' : 'Iteration'} ${value.iteration}` : '';
          setSession((value.operator_stopped === true ? (lang === 'cn' ? '控制已停止，需重新运行部署' : 'Control stopped; start a new deployment Run') : labels[state] || state || (lang === 'cn' ? '状态未知' : 'Unknown state')) + step + (value.stop_error ? ` · ${String(value.stop_error)}` : ''));
          setSessionDetails(JSON.stringify(reply.session ?? reply.status ?? reply.state ?? reply));
        }
      } catch (caught) { if (!controller.signal.aborted && currentFence.current === fence) setSession(caught instanceof Error ? caught.message : String(caught)); }
      if (!controller.signal.aborted) timer = window.setTimeout(() => { void poll(); }, 1000);
    };
    void poll();
    return () => { controller.abort(); if (timer !== undefined) window.clearTimeout(timer); };
  }, [enabled, target, runId, revision, lang]);
  return <section className="robot-command nodrag nowheel" aria-label={lang === 'cn' ? '机器人指令' : 'Robot command'} onKeyDown={(event) => event.stopPropagation()} onPointerDown={(event) => event.stopPropagation()}>
    <label>{lang === 'cn' ? '目标' : 'Goal'}<textarea rows={3} maxLength={16384} value={text} onChange={(event) => setText(event.target.value)} placeholder={lang === 'cn' ? '输入机器人任务…' : 'Type a task for the robot…'} /></label>
    <div><button type="button" disabled={!enabled || pending || !text.trim() || [...text].length > 16384} onClick={() => void send('goal')}>{lang === 'cn' ? '发送目标' : 'Send goal'}</button>
      {target && <><button type="button" disabled={!enabled || pending || operatorStopped} onClick={() => void send('start')}>{lang === 'cn' ? '开始' : 'Start'}</button><button type="button" disabled={!enabled} onClick={() => void send('stop')}>{lang === 'cn' ? '停止控制' : 'Stop control'}</button></>}
    </div><small role="status">{feedback}</small><small role="status">{session}</small>{sessionDetails && <details><summary>{lang === 'cn' ? '详情' : 'Details'}</summary><small>{sessionDetails}</small></details>}
  </section>;
}
