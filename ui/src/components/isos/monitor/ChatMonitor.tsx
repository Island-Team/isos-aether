import { StructuredText } from '@/components/ui/StructuredValue';
import React, { useEffect, useRef, useState } from 'react';
import { newEventId } from '../../../services/isos/node-events';
import { getTextMonitorSnapshot } from '../../../services/isos/monitor';
import type { NodeInstance } from '../../../services/isos/node-graph';
import { sendTextInput } from '../../../services/isos/node-events';
import type { Language } from '../../../types';
import { MonitorPanel } from './MonitorPanel';
import { inputSources } from '../graph/node-graph-edits';

interface Endpoint {
  path: string;
  peer: string;
}
interface Bindings {
  senders: Endpoint[];
  receivers: Endpoint[];
}
interface Message {
  id: string;
  text: string;
  outgoing?: boolean;
}

/** A chat is a Monitor view over independent edges. No graph connection is inferred. */
export function chatBindings(entries: { path: string; node: NodeInstance }[]): Bindings {
  const nodes = new Map(
    entries.filter((entry) => !entry.node.package).map((entry) => [entry.path, entry.node]),
  );
  const targets = new Map<string, string[]>();
  const receivers: Endpoint[] = [];
  for (const [path, node] of nodes) {
    if (node.node_type === 'ei.cognition.context.environment@v0.2') {
      for (const input of inputSources(node.inputs?.hear_text || [])) {
        if (
          input.output === 'text' &&
          nodes.get(input.node)?.node_type === 'isos.ui.text.speak_text@v0.2'
        ) {
          targets.set(input.node, [...(targets.get(input.node) || []), path]);
        }
      }
    }
    if (node.node_type === 'isos.ui.text.hear_text@v0.2') {
      const inputs = inputSources(node.inputs?.text || []);
      if (
        inputs.length === 1 &&
        inputs[0].output === 'speak_text' &&
        nodes.get(inputs[0].node)?.node_type === 'ei.cognition.output.speak@v0.2'
      ) {
        receivers.push({ path, peer: inputs[0].node });
      }
    }
  }
  const senders = [...targets].flatMap(([path, peers]) =>
    peers.length === 1 ? [{ path, peer: peers[0] }] : [],
  );
  return { senders, receivers };
}

interface Props {
  lang: Language;
  bindings: Bindings;
  storageKey: string;
  runId?: string | null;
  revision: string;
  active: boolean;
  visible: boolean;
}

export function ChatMonitor({
  lang,
  bindings: { senders, receivers },
  storageKey,
  runId,
  revision,
  active,
  visible,
}: Props): React.ReactElement | null {
  const [sendPath, setSendPath] = useState('');
  const [receivePath, setReceivePath] = useState('');
  if (!senders.length && !receivers.length) return null;
  const sender = senders.length === 1 ? senders[0] : senders.find((item) => item.path === sendPath);
  const receiver =
    receivers.length === 1 ? receivers[0] : receivers.find((item) => item.path === receivePath);
  const cn = lang === 'cn';
  const title =
    senders.length && receivers.length
      ? cn
        ? '对话'
        : 'Chat'
      : senders.length
        ? cn
          ? '发送消息'
          : 'Send text'
        : cn
          ? '消息监控'
          : 'Text monitor';
  const selector = (
    label: string,
    options: Endpoint[],
    selected: string,
    change: (path: string) => void,
  ) =>
    options.length > 1 && (
      <label>
        {label}
        <select value={selected} onChange={(event) => change(event.target.value)}>
          <option value="">{cn ? '请选择节点' : 'Choose a node'}</option>
          {options.map(({ path }) => (
            <option key={path} value={path}>
              {path}
            </option>
          ))}
        </select>
      </label>
    );
  return (
    <MonitorPanel lang={lang} id="chat" storageKey={storageKey} title={title}>
      <div className="monitor-chat">
        {selector(cn ? '发送' : 'Send via', senders, sendPath, setSendPath)}
        {selector(cn ? '接收' : 'Receive via', receivers, receivePath, setReceivePath)}
        <Conversation
          key={JSON.stringify([runId, revision, active, sender, receiver])}
          lang={lang}
          sender={sender}
          receiver={receiver}
          runId={active ? runId : null}
          revision={revision}
          visible={visible}
        />
      </div>
    </MonitorPanel>
  );
}

function Conversation({
  lang,
  sender,
  receiver,
  runId,
  revision,
  visible,
}: Pick<Props, 'lang' | 'runId' | 'revision' | 'visible'> & {
  sender?: Endpoint;
  receiver?: Endpoint;
}): React.ReactElement {
  const [messages, setMessages] = useState<Message[]>([]);
  const [unavailable, setUnavailable] = useState(false);
  const [draft, setDraft] = useState('');
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);
  const previous = useRef<{ id: string; text: string } | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const seen = useRef(new Set<string>());
  const monitor = receiver?.path;
  const speaker = receiver?.peer;
  const cn = lang === 'cn';
  const tooLong = [...draft].length > 16384;
  useEffect(() => {
    if (!monitor || !visible || !runId || !revision) return;
    const controller = new AbortController();
    let timer: number | undefined;
    const poll = async (): Promise<void> => {
      try {
        const snapshot = await getTextMonitorSnapshot(controller.signal);
        if (controller.signal.aborted) return;
        const match = snapshot.monitors.find(
          (item) => item.monitor_path === monitor && item.source_path === speaker,
        );
        if (snapshot.run_id !== runId || snapshot.revision !== revision || !match?.messages) {
          setMessages((previous) => previous.filter((item) => item.outgoing));
          seen.current.clear();
          setUnavailable(true);
        } else {
          const next = new Set<string>();
          const additions: Message[] = [];
          for (const message of match.messages) {
            const id = JSON.stringify([message.source_id, message.message_id]);
            if (!seen.current.has(id) && !next.has(id)) additions.push({ id, text: message.text });
            next.add(id);
          }
          seen.current = next;
          if (additions.length) setMessages((previous) => [...previous, ...additions].slice(-64));
          setUnavailable(false);
        }
      } catch {
        if (!controller.signal.aborted) setUnavailable(true);
      }
      if (!controller.signal.aborted) timer = window.setTimeout(() => void poll(), 1000);
    };
    void poll();
    return () => {
      controller.abort();
      window.clearTimeout(timer);
    };
  }, [monitor, speaker, runId, revision, visible]);
  useEffect(() => {
    if (list.current) list.current.scrollTop = list.current.scrollHeight;
  }, [messages]);

  const canSend = !!runId && !!revision && visible && !!draft.trim() && !tooLong && !pending;
  const send = async (): Promise<void> => {
    if (!sender || !runId || !canSend) return;
    setPending(true);
    setError('');
    try {
      const id = previous.current?.text === draft ? previous.current.id : newEventId();
      previous.current = { id, text: draft };
      await sendTextInput({
        schema_version: 1,
        run_id: runId,
        active_revision: revision,
        node: sender.path,
        event_id: id,
        text: draft,
      });
      previous.current = null;
      setMessages((items) => [...items, { id, text: draft, outgoing: true }].slice(-64));
      setDraft((current) => (current === draft ? '' : current));
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setPending(false);
    }
  };

  return (
    <>
      <ol
        className="monitor-chat__messages"
        role="log"
        aria-label={cn ? '消息记录' : 'Conversation'}
        ref={list}
      >
        {messages.map((item) => (
          <li key={item.id} className={item.outgoing ? 'is-outgoing' : undefined}>
            <strong>{item.outgoing ? (cn ? '我' : 'You') : cn ? '机器人' : 'Robot'}</strong>
            <StructuredText text={item.text} />
          </li>
        ))}
      </ol>
      {!runId && <small>{cn ? '等待所选图启动' : 'Waiting for the selected graph to run'}</small>}
      {runId && receiver && (unavailable || !messages.length) && (
        <small>
          {unavailable
            ? cn
              ? '暂时无法接收消息'
              : 'Messages unavailable'
            : cn
              ? '等待机器人消息'
              : 'Waiting for robot messages'}
        </small>
      )}
      {sender && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void send();
          }}
        >
          <textarea
            rows={2}
            aria-label={cn ? '消息' : 'Message'}
            value={draft}
            disabled={!runId}
            onChange={(event) => setDraft(event.target.value)}
            placeholder={cn ? '输入消息…' : 'Type a message…'}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault();
                void send();
              }
            }}
          />
          <button type="submit" disabled={!canSend}>
            {cn ? '发送' : 'Send'}
          </button>
        </form>
      )}
      {tooLong && (
        <small role="alert">
          {cn ? '消息不能超过 16,384 个字符' : 'Message exceeds 16,384 characters'}
        </small>
      )}
      {error && <small role="alert">{error}</small>}
    </>
  );
}
