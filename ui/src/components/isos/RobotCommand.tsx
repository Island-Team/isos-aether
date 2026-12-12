import React, { useEffect, useRef, useState } from 'react';
import { newEventId } from '../../services/isos/event-identity';
import { robotInput } from '../../services/isos/robot';
import type { Language } from '../../types';

interface Props { lang: Language; source: string; target?: string; runId?: string | null; revision?: string | null; current: boolean; statusCurrent?: boolean }

export function RobotCommand({ lang, source, target, runId, revision, current, statusCurrent = current }: Props): React.ReactElement {
  const [text, setText] = useState('');
  const [pending, setPending] = useState(false);
  const [operatorStopped, setOperatorStopped] = useState(false);
  const [feedback, setFeedback] = useState('');
  const [session, setSession] = useState('');
  const [sessionDetails, setSessionDetails] = useState('');
  const [taskMode, setTaskMode] = useState(false);
  const [question, setQuestion] = useState('');
  const [questionId, setQuestionId] = useState('');
  const [queueCount, setQueueCount] = useState(0);
  const [taskBlocked, setTaskBlocked] = useState(false);
  const [taskMessage, setTaskMessage] = useState('');
  const [queuedGoals, setQueuedGoals] = useState<string[]>([]);
  const previous = useRef<{ text: string; id: string; fence: string } | null>(null);
  const fence = `${runId}:${revision}`;
  const currentFence = useRef(fence); currentFence.current = fence;
  const enabled = current && !!runId && !!revision && !!target;
  const send = async (op: 'goal' | 'start' | 'stop', clarify = false): Promise<void> => {
    if (!enabled || !runId || !revision || !target) return;
    setPending(true); setFeedback('');
    try {
      const prior = previous.current;
      const submittedText = clarify ? JSON.stringify({ protocol: 'robot_clarification/1', request_id: questionId, text }) : text;
      const id = op === 'goal' && prior?.text === submittedText && prior.fence === fence ? prior.id : newEventId();
      if (op === 'goal') previous.current = { text: submittedText, id, fence };
      await robotInput({ schema_version: 2, run_id: runId, active_revision: revision, node: op === 'goal' ? source : target, op, event_id: id, ...(op === 'goal' ? { text: submittedText } : {}) });
      if (currentFence.current === fence) { setFeedback(lang === 'cn' ? '已接收' : 'Accepted'); if (op === 'stop') setOperatorStopped(true); if (op === 'goal' && taskMode) { previous.current = null; setText(''); } }
    } catch (caught) { if (currentFence.current === fence) setFeedback(caught instanceof Error ? caught.message : String(caught)); }
    finally { setPending(false); }
  };
  useEffect(() => {
    setFeedback(''); setSession(''); setSessionDetails(''); setOperatorStopped(false); setTaskMode(false); setQuestion(''); setQuestionId(''); setQueueCount(0); setTaskBlocked(false); setTaskMessage(''); setQueuedGoals([]);
    if (!statusCurrent || !target || !runId || !revision) return;
    const controller = new AbortController();
    let timer: number | undefined;
    const poll = async (): Promise<void> => {
      try {
        const reply = await robotInput({ schema_version: 2, run_id: runId, active_revision: revision, node: target, op: 'status', event_id: newEventId() }, controller.signal);
        if (!controller.signal.aborted && currentFence.current === fence) {
          const status = reply.status;
          const value = status && typeof status === 'object' ? status as Record<string, unknown> : {};
          const labels: Record<string, string> = lang === 'cn' ? { idle: '等待目标', running: '正在控制', model_done: '模型已结束（任务成功未验证）', iteration_limit: '已达到动作迭代上限', stopped: '控制已停止', failed: '控制失败' } : { idle: 'Waiting for a goal', running: 'Controlling', model_done: 'Model finished (goal success unverified)', iteration_limit: 'Iteration limit reached', stopped: 'Control stopped', failed: 'Control failed' };
          const state = String(value.state ?? '');
          const taskLabels: Record<string, string> = lang === 'cn' ? { planning: '正在评估下一步', observing: '等待新观测', waiting: '正在等待', awaiting_clarification: '等待补充参数', executing: '正在执行动作', verifying: '正在验证效果', task_completed: '计划效果已验证（整体任务成功未独立验证）', commands_accepted: '命令已受理（动作效果未验证）', unsupported: '当前能力不支持此任务', cancelled: '任务已停止' } : { planning: 'Assessing next step', observing: 'Waiting for a new observation', waiting: 'Waiting', awaiting_clarification: 'Waiting for clarification', executing: 'Executing action', verifying: 'Verifying effect', task_completed: 'Plan effects verified (overall goal unverified)', commands_accepted: 'Commands accepted (physical effect unverified)', unsupported: 'Task unsupported', cancelled: 'Task stopped' };
          if (value.task_verify_effects === false) taskLabels.executing = lang === 'cn' ? '等待设备回执' : 'Waiting for device receipt';
          if (state === 'failed' && value.command_outcome === 'unknown') taskLabels.failed = lang === 'cn' ? '命令结果未知（未自动重试）' : 'Command outcome unknown (no automatic retry)';
          if (state === 'failed' && value.command_outcome === 'rejected') taskLabels.failed = lang === 'cn' ? '命令被拒绝' : 'Command rejected';
          setTaskMode(value.task_control === true);
          setTaskBlocked(value.task_blocked === true);
          setTaskMessage(!['commands_accepted', 'task_completed', 'model_done', 'failed', 'cancelled'].includes(state) && typeof value.message === 'string' ? value.message : '');
          setQuestion(state === 'awaiting_clarification' && typeof value.question === 'string' ? value.question : '');
          setQuestionId(state === 'awaiting_clarification' && typeof value.clarification_request_id === 'string' ? value.clarification_request_id : '');
          setQueueCount(Array.isArray(value.queued_tasks) ? value.queued_tasks.length : 0);
          setQueuedGoals(Array.isArray(value.queued_tasks) ? value.queued_tasks.filter((item): item is { text: string } => !!item && typeof item === 'object' && typeof item.text === 'string').map(item => item.text) : []);
          setOperatorStopped(value.operator_stopped === true);
          const step = typeof value.iteration === 'number' ? ` · ${lang === 'cn' ? '迭代' : 'Iteration'} ${value.iteration}` : '';
          const failure = value.operator_stopped === true
            ? value.stop_error : state === 'failed' ? value.error : undefined;
          const reason = typeof failure === 'string' && failure ? ` · ${failure}` : '';
          setSession((value.operator_stopped === true ? (lang === 'cn' ? '控制已停止，需重新运行部署' : 'Control stopped; start a new deployment Run') : taskLabels[state] || labels[state] || state || (lang === 'cn' ? '状态未知' : 'Unknown state')) + step + reason);
          setSessionDetails(JSON.stringify(reply.session ?? reply.status ?? reply.state ?? reply));
        }
      } catch (caught) { if (!controller.signal.aborted && currentFence.current === fence) setSession(caught instanceof Error ? caught.message : String(caught)); }
      if (!controller.signal.aborted) timer = window.setTimeout(() => { void poll(); }, 1000);
    };
    void poll();
    return () => { controller.abort(); if (timer !== undefined) window.clearTimeout(timer); };
  }, [statusCurrent, target, runId, revision, lang]);
  return <section className="robot-command nodrag nowheel" aria-label={lang === 'cn' ? '机器人指令' : 'Robot command'} onKeyDown={(event) => event.stopPropagation()} onPointerDown={(event) => event.stopPropagation()}>
    <label>{lang === 'cn' ? '目标' : 'Goal'}<textarea rows={3} value={text} onChange={(event) => setText(event.target.value)} placeholder={lang === 'cn' ? '输入机器人任务…' : 'Type a task for the robot…'} /></label>
    <div><button type="button" disabled={!enabled || pending || (taskMode && (operatorStopped || taskBlocked)) || !text.trim() || [...text].length > 16384} onClick={() => void send('goal')}>{lang === 'cn' ? '发送目标' : 'Send goal'}</button>
      {questionId && <button type="button" disabled={!enabled || pending || operatorStopped || !text.trim() || new TextEncoder().encode(text).length > 4096} onClick={() => void send('goal', true)}>{lang === 'cn' ? '回答当前问题' : 'Answer current question'}</button>}
      {target && <><button type="button" disabled={!enabled || pending || operatorStopped || taskBlocked} onClick={() => void send('start')}>{lang === 'cn' ? '开始' : 'Start'}</button><button type="button" disabled={!enabled} onClick={() => void send('stop')}>{lang === 'cn' ? '停止控制' : 'Stop control'}</button></>}
    </div><small role="status">{feedback}</small><small role="status">{session}</small>{question && <p aria-live="polite">{question}</p>}{!question && taskMessage && <p>{taskMessage}</p>}{taskMode && <small>{lang === 'cn' ? '排队任务：' : 'Queued tasks: '}{queueCount}</small>}{queuedGoals.length > 0 && <ol>{queuedGoals.map((goal, index) => <li key={index}>{goal}</li>)}</ol>}{sessionDetails && <details><summary>{lang === 'cn' ? '详情' : 'Details'}</summary><small>{sessionDetails}</small></details>}
  </section>;
}
