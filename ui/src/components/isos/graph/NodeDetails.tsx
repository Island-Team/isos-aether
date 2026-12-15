import { portLabel } from './port-presentation';
import React, { useEffect, useRef, useState } from 'react';
import { getNodeDebugCapabilities } from '@/services/isos/node-graph';
import type { Language } from '@/types';
import { type GraphNode } from './node-graph-edits';

export function MissingEndpointNotice({
  entry,
  lang,
}: {
  entry: GraphNode;
  lang: Language;
}): React.ReactElement | null {
  if (!entry.definition || !Array.isArray(entry.node.debug_endpoints)) return null;
  const missing = entry.node.debug_endpoints.filter(
    (name) => !entry.definition?.endpoints?.some((endpoint) => endpoint.name === name),
  );
  if (!missing.length) return null;
  return (
    <p className="node-graph-card__endpoint-warning" role="alert">
      {lang === 'cn'
        ? '所选定义缺少图中启用的端点'
        : 'Selected definition lacks endpoints enabled in the graph'}{' '}
      · <code>{missing.join(', ')}</code>
    </p>
  );
}

export function NodeEndpointDetails({
  entry,
  lang,
}: {
  entry: GraphNode;
  lang: Language;
}): React.ReactElement | null {
  const definition = entry.definition;
  if (!definition?.endpoints?.length) return null;
  const cn = lang === 'cn';
  const debugEndpoints = entry.node.debug_endpoints;
  return (
    <section className="node-graph-port-details">
      <h4>{cn ? '服务与动作端点' : 'Service and action endpoints'}</h4>
      <ul>
        {definition.endpoints.map((endpoint) => {
          const service = endpoint.role === 'service';
          const fields = [
            {
              name: endpoint.input,
              ports: definition.inputs,
              direction: 'input' as const,
            },
            {
              name: endpoint.output,
              ports: definition.outputs,
              direction: 'output' as const,
            },
            { name: endpoint.feedback, ports: definition.outputs, direction: 'output' as const },
          ];
          const optedIn = Array.isArray(debugEndpoints) && debugEndpoints.includes(endpoint.name);
          return (
            <li key={endpoint.name}>
              <strong>{service ? (cn ? '服务' : 'Service') : cn ? '动作' : 'Action'}</strong>{' '}
              <code>{endpoint.name}</code>
              <ul>
                {fields.map(({ name, ports, direction }) => {
                  if (!name) return null;
                  const port = ports.find((item) => item.name === name);
                  return (
                    <li key={`${direction}:${name}`}>
                      {port && portLabel(definition, direction, port, lang, [endpoint])}{' '}
                      <code>{name}</code> ·{' '}
                      {port?.data_type ?? (cn ? '端口不可用' : 'Port unavailable')}
                    </li>
                  );
                })}
              </ul>
              <small>
                {optedIn
                  ? cn
                    ? '图已允许调试 · 由归属方准入'
                    : 'Debug enabled in graph · subject to owner admission'
                  : cn
                    ? '图未开启调试'
                    : 'Debug disabled in graph'}
              </small>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function NodeEndpointAvailability({
  path,
  runId,
  revision,
  lang,
}: {
  path: string;
  runId: string;
  revision: string;
  lang: Language;
}): React.ReactElement {
  const [reply, setReply] = useState<Awaited<ReturnType<typeof getNodeDebugCapabilities>>>();
  const [state, setState] = useState<'idle' | 'pending' | 'error'>('idle');
  const pending = useRef<AbortController>();
  const cn = lang === 'cn';
  useEffect(() => () => pending.current?.abort(), []);
  async function check(): Promise<void> {
    const controller = new AbortController();
    pending.current = controller;
    setState('pending');
    setReply(undefined);
    try {
      const operations = await getNodeDebugCapabilities(path, runId, revision, controller.signal);
      if (controller.signal.aborted) return;
      setReply(operations);
      setState('idle');
    } catch {
      if (!controller.signal.aborted) setState('error');
    }
  }
  return (
    <div>
      <button type="button" onClick={() => void check()} disabled={state === 'pending'}>
        {cn ? '检查实时调试可用性' : 'Check live debug availability'}
      </button>
      {state === 'pending' && <p role="status">{cn ? '正在检查' : 'Checking availability'}</p>}
      {state === 'error' && (
        <p role="alert">
          {cn
            ? '无法获取当前运行的调试可用性'
            : 'Debug availability could not be verified for the current run'}
        </p>
      )}
      {reply && (
        <ul>
          {reply.map((operation) => (
            <li key={JSON.stringify([operation.role, operation.name, operation.op])}>
              <code>
                {operation.name} · {operation.op}
              </code>{' '}
              ·{' '}
              {operation.available
                ? cn
                  ? '检查时可用'
                  : 'Available when checked'
                : cn
                  ? '不可用'
                  : 'Unavailable'}
              {operation.reason && (
                <>
                  {' '}
                  · <code>{operation.reason}</code>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function NodeIdentity({
  entry,
  lang,
}: {
  entry: GraphNode;
  lang: Language;
}): React.ReactElement {
  return (
    <dl className="node-graph-identity">
      <dt>{lang === 'cn' ? '节点路径' : 'Node path'}</dt>
      <dd>
        <code>{entry.path}</code>
      </dd>
      <dt>{lang === 'cn' ? '节点类型' : 'Node type'}</dt>
      <dd>
        <code>{entry.node.node_type}</code>
      </dd>
    </dl>
  );
}
