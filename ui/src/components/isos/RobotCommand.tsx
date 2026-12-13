import React, { useEffect, useRef, useState } from 'react';
import { newEventId } from '../../services/isos/event-identity';
import { robotInput } from '../../services/isos/robot';
import { IsosApiError } from '../../services/isos/api-client';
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
  const [queueDuringQuestion, setQueueDuringQuestion] = useState(false);
  const [queueCount, setQueueCount] = useState(0);
  const [taskBlocked, setTaskBlocked] = useState(false);
  const [taskMessage, setTaskMessage] = useState('');
  const [queuedGoals, setQueuedGoals] = useState<string[]>([]);
  const previous = useRef<{ text: string; id: string; fence: string } | null>(null);
  const fence = `${runId}:${revision}:${source}:${target}`;
  const currentFence = useRef(fence);
  currentFence.current = fence;
  const enabled = current && !!runId && !!revision && !!target;
  const replying = !!questionId && !queueDuringQuestion;
  const send = async (): Promise<void> => {
    if (!enabled || !runId || !revision || !target || pending) return;
    const draft = text;
    const submittedText = replying ? JSON.stringify({ protocol: 'robot_clarification/1', request_id: questionId, text: draft }) : draft;
    let goalAccepted = false;
    setPending(true);
    setFeedback('');
    try {
      const prior = previous.current;
      const id = prior?.text === submittedText && prior.fence === fence ? prior.id : newEventId();
      previous.current = { text: submittedText, id, fence };
      const identity = { schema_version: 2 as const, run_id: runId, active_revision: revision, event_id: id };
      const reply = await robotInput({ ...identity, node: source, op: 'goal', text: submittedText });
      if (currentFence.current !== fence) return;
      goalAccepted = true;
      const status = reply.status as { session_active?: boolean } | undefined;
      if (!replying && status?.session_active !== true) {
        try {
          await robotInput({ ...identity, node: target, op: 'start' });
        } catch (error) {
          if (!(error instanceof IsosApiError && error.code === 'robot_input_rejected'
            && (error.details as { reason?: string } | undefined)?.reason === 'robot session already active')) throw error;
        }
      }
      if (currentFence.current === fence) {
        previous.current = null;
        setText((value) => value === draft ? '' : value);
        setFeedback(lang === 'cn' ? '已接收' : 'Accepted');
      }
    } catch (caught) {
      if (currentFence.current === fence) {
        const reason = caught instanceof Error ? caught.message : String(caught);
        setFeedback(goalAccepted ? (lang === 'cn' ? `目标已接收，启动失败：${reason}` : `Goal received. Could not start: ${reason}`) : reason);
      }
    } finally {
      setPending(false);
    }
  };
  useEffect(() => setQueueDuringQuestion(false), [questionId]);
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
  }, [statusCurrent, target, runId, revision, lang, fence]);
  return <section className="robot-command nodrag nowheel" aria-label={lang === 'cn' ? '机器人指令' : 'Robot command'} onKeyDown={(event) => event.stopPropagation()} onPointerDown={(event) => event.stopPropagation()}>
    <label>{replying ? (lang === 'cn' ? '回答' : 'Answer') : (lang === 'cn' ? '目标' : 'Goal')}<textarea rows={3} value={text} onChange={(event) => setText(event.target.value)} placeholder={replying ? undefined : (lang === 'cn' ? '输入机器人任务…' : 'Type a task for the robot…')} /></label>
    {questionId && <label>{lang === 'cn' ? '提交类型' : 'Send as'}<select value={queueDuringQuestion ? 'goal' : 'answer'} onChange={(event) => setQueueDuringQuestion(event.target.value === 'goal')}><option value="answer">{lang === 'cn' ? '答复当前问题' : 'Answer current question'}</option><option value="goal">{lang === 'cn' ? '新目标' : 'New goal'}</option></select></label>}
    <div><button type="button" disabled={!enabled || pending || operatorStopped || taskBlocked || !text.trim() || (replying ? new TextEncoder().encode(text).length > 4096 : [...text].length > 16384)} onClick={() => void send()}>{lang === 'cn' ? '发送' : 'Send'}</button></div>
    {!target && <small>{lang === 'cn' ? '将文本输出连接到一个机器人目标输入。' : 'Connect the text output to one robot goal input.'}</small>}
    {target && !enabled && <small>{lang === 'cn' ? '等待所选部署允许输入。' : 'Waiting for the selected deployment to accept input.'}</small>}<small role="status">{feedback}</small><small role="status">{session}</small>{question && <p aria-live="polite">{question}</p>}{!question && taskMessage && <p>{taskMessage}</p>}{taskMode && <small>{lang === 'cn' ? '排队任务：' : 'Queued tasks: '}{queueCount}</small>}{queuedGoals.length > 0 && <ol>{queuedGoals.map((goal, index) => <li key={index}>{goal}</li>)}</ol>}{sessionDetails && <details><summary>{lang === 'cn' ? '详情' : 'Details'}</summary><small>{sessionDetails}</small></details>}
  </section>;
}
