import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { useUpdateNodeInternals, type NodeProps } from 'reactflow';
import type { GraphRunIdentity } from '@/services/isos/deployment';
import { type DataTypeDefinition } from '@/services/isos/node-graph';
import { type Language } from '@/types';
import { type GraphNode } from './node-graph-edits';
import { GraphPorts, portLabel, type PoolReadPort } from './GraphPorts';
import type { PortDirection, PortOrder } from './port-presentation';
import { nodeVisualStyle } from './node-visuals';
import { newEventId } from '@/services/isos/node-events';
import {
  getButtonActivationResult,
  sendButtonActivation,
  type ButtonActivationResult,
} from '@/services/isos/node-events';
import ArrowUpRight from 'lucide-react/icons/arrow-up-right';
import type { PassageData } from './GraphPlanes';
import { workbenchComponent } from './node-extensions';
import { IsosApiError } from '@/services/isos/transport';
import { MissingEndpointNotice, NodeEndpointDetails, NodeIdentity } from './NodeDetails';

export interface FlowData {
  connectedOutputs?: string[];
  poolReads?: readonly PoolReadPort[];
  passage?: PassageData;
  entry: GraphNode;
  compatiblePorts?: ReadonlySet<string>;
  error: boolean;
  mirrored: boolean;
  portOrder?: PortOrder;
  onPortOrder?: (direction: PortDirection, names: string[]) => void;
  lang: Language;
  dataTypes: DataTypeDefinition[];
  interactionRun?: GraphRunIdentity | null;
  onSelect?: (path: string) => void;
}
const activationPending = ({ status }: ButtonActivationResult): boolean =>
  status === 'accepted' || status === 'running';

export function FlowNode({
  id,
  data,
  selected,
  isConnectable,
}: NodeProps<FlowData>): React.ReactElement {
  const { entry, interactionRun } = data;
  const updateNodeInternals = useUpdateNodeInternals();
  useLayoutEffect(() => {
    updateNodeInternals(id);
  }, [
    id,
    data.mirrored,
    data.portOrder,
    entry.definition,
    data.connectedOutputs,
    data.poolReads,
    updateNodeInternals,
  ]);
  const [open, setOpen] = useState(false);
  const [pendingEvent, setPendingEvent] = useState<string | null>(null);
  const [lastEventId, setLastEventId] = useState<string | null>(null);
  const [eventResult, setEventResult] = useState<ButtonActivationResult | null>(null);
  const [eventError, setEventError] = useState('');
  const [eventUncertain, setEventUncertain] = useState(false);
  const [submittedFence, setSubmittedFence] = useState<string | null>(null);
  const eventPollAbort = useRef<AbortController | null>(null);
  const [location, setLocation] = useState({ left: 8, top: 8 });
  const hideTimer = useRef<number | null>(null);
  const hoverTimer = useRef<number | null>(null);
  const pointerFocus = useRef(false);
  const cardRef = useRef<HTMLElement | null>(null);
  const currentFence = interactionRun ? `${interactionRun.runId}:${interactionRun.revision}` : null;
  const currentFenceRef = useRef(currentFence);
  currentFenceRef.current = currentFence;
  const place = (x: number, y: number): void =>
    setLocation(clampInfoCard(x + 16, y + 16, 340, 340, window.innerWidth, window.innerHeight));
  const cancelHover = (): void => {
    if (hoverTimer.current !== null) {
      window.clearTimeout(hoverTimer.current);
      hoverTimer.current = null;
    }
  };
  const show = (x: number, y: number): void => {
    cancelHover();
    if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
    place(x, y);
    setOpen(true);
  };
  const showAfterPause = (x: number, y: number): void => {
    if (open || pointerFocus.current) return;
    cancelHover();
    hoverTimer.current = window.setTimeout(() => show(x, y), 550);
  };
  const hideSoon = (): void => {
    cancelHover();
    hideTimer.current = window.setTimeout(() => setOpen(false), 120);
  };
  useEffect(
    () => () => {
      cancelHover();
      if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
    },
    [],
  );
  useEffect(() => () => eventPollAbort.current?.abort(), []);
  useEffect(() => {
    if (!open) return;
    const clamp = (): void =>
      setLocation((value) =>
        clampInfoCard(value.left, value.top, 340, 340, window.innerWidth, window.innerHeight),
      );
    window.addEventListener('resize', clamp);
    return () => window.removeEventListener('resize', clamp);
  }, [open]);
  const labels =
    data.lang === 'cn'
      ? {
          info: '节点信息',
          type: '定义说明',
          instance: '实例描述',
          input: '输入',
          output: '输出',
          missing: '目录无描述',
          close: '关闭',
        }
      : {
          info: 'Node information',
          type: 'Definition description',
          instance: 'Instance description',
          input: 'Inputs',
          output: 'Outputs',
          missing: 'No catalog description',
          close: 'Close',
        };
  const component = entry.node.package ? undefined : workbenchComponent(entry.definition);
  const buttonNode = component === 'button';
  const activate = async (): Promise<void> => {
    if (!buttonNode || !interactionRun || !currentFence || pendingEvent) return;
    let eventId: string;
    try {
      eventId = newEventId();
    } catch {
      setEventError(data.lang === 'cn' ? '无法分配事件 ID。' : 'Could not allocate an event ID.');
      return;
    }
    const fence = currentFence;
    const identity = {
      schema_version: '0.2.0' as const,
      source_node: entry.path,
      run_id: interactionRun.runId,
      active_revision: interactionRun.revision,
    };
    const query = { ...identity, event_id: eventId };
    const controller = new AbortController();
    const current = () => !controller.signal.aborted && currentFenceRef.current === fence;
    eventPollAbort.current = controller;
    setSubmittedFence(fence);
    setPendingEvent(eventId);
    setLastEventId(eventId);
    setEventResult(null);
    setEventError('');
    setEventUncertain(false);
    try {
      let result = await sendButtonActivation({
        ...identity,
        output: 'activation',
        data_type: 'button_activation@v0.2',
        payload: { event_id: eventId, kind: 'activate' },
      });
      if (controller.signal.aborted) return;
      if (current()) {
        setEventResult(result);
        if (result.status === 'outcome_unknown') setEventUncertain(true);
      } else {
        setEventError(
          data.lang === 'cn'
            ? '运行已改变；旧结果仅用于排查。'
            : 'Run changed; the prior result is stale.',
        );
      }
      for (let attempt = 0; attempt < 100 && activationPending(result) && current(); attempt += 1) {
        await new Promise<void>((resolve) => window.setTimeout(resolve, 300));
        if (!current()) break;
        try {
          result = await getButtonActivationResult(query, controller.signal);
          if (!current()) break;
          setEventResult(result);
          if (result.status === 'outcome_unknown') setEventUncertain(true);
        } catch (error) {
          if (error instanceof IsosApiError && error.status < 500) throw error;
        }
      }
      if (activationPending(result) && current()) {
        setEventUncertain(true);
        setEventError(
          data.lang === 'cn'
            ? '结果仍在处理中；请用同一事件 ID 查询。'
            : 'Result still pending; query with the same event ID.',
        );
      }
    } catch (error) {
      if (controller.signal.aborted) return;
      const uncertain = !(
        error instanceof IsosApiError &&
        error.status < 500 &&
        error.code !== 'owner_outcome_unknown'
      );
      if (uncertain) {
        for (let attempt = 0; attempt < 100 && current(); attempt += 1) {
          try {
            const result = await getButtonActivationResult(query, controller.signal);
            if (!current()) break;
            setEventResult(result);
            if (result.status === 'outcome_unknown') setEventUncertain(true);
            if (!activationPending(result)) return;
          } catch (resultError) {
            if (resultError instanceof IsosApiError && resultError.status === 409) break;
          }
          await new Promise<void>((resolve) => window.setTimeout(resolve, 300));
        }
      }
      if (controller.signal.aborted) return;
      setEventUncertain(uncertain);
      setEventError(error instanceof Error ? error.message : String(error));
    } finally {
      eventPollAbort.current = null;
      setPendingEvent(null);
    }
  };
  return (
    <div
      className={`canvas-card node-graph-card${data.passage ? ' node-graph-card--passage' : ''}${data.compatiblePorts?.size ? ' node-graph-card--compatible' : ''}${selected ? ' node-graph-card--selected' : ''}${data.error ? ' node-graph-card--error' : ''}${data.mirrored ? ' node-graph-card--mirrored' : ''}`}
      style={nodeVisualStyle(entry.definition) as React.CSSProperties}
      tabIndex={0}
      role="group"
      aria-label={`${entry.node.label || entry.node.id}: ${entry.path}. ${entry.node.node_type}. ${data.lang === 'cn' ? '按 Enter 编辑' : 'Press Enter to edit'}`}
      onMouseEnter={(event) => {
        if (!(event.target as Element).closest('.graph-port-anchor'))
          showAfterPause(event.clientX, event.clientY);
      }}
      onMouseMove={(event) => {
        if ((event.target as Element).closest('.graph-port-anchor') || data.compatiblePorts?.size) {
          cancelHover();
          setOpen(false);
        } else showAfterPause(event.clientX, event.clientY);
      }}
      onMouseLeave={() => {
        pointerFocus.current = false;
        hideSoon();
      }}
      onPointerDown={() => {
        pointerFocus.current = true;
        cancelHover();
        setOpen(false);
      }}
      onPointerUp={() => {
        pointerFocus.current = false;
      }}
      onPointerCancel={() => {
        pointerFocus.current = false;
      }}
      onFocus={(event) => {
        if (pointerFocus.current || event.target !== event.currentTarget) return;
        const bounds = event.currentTarget.getBoundingClientRect();
        show(bounds.right, bounds.top);
      }}
      onBlur={(event) => {
        if (!cardRef.current?.contains(event.relatedTarget as globalThis.Node)) hideSoon();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          setOpen(false);
          event.stopPropagation();
        } else if (
          event.target === event.currentTarget &&
          (event.key === 'Enter' || event.key === ' ')
        ) {
          event.preventDefault();
          event.stopPropagation();
          setOpen(false);
          data.onSelect?.(entry.path);
        }
      }}
    >
      <div className="node-graph-card__body">
        <code className="node-graph-card__path">
          {entry.node.node_type.replace(/^[^@]+/, (catalog) => catalog.split('.').join(' > '))}
        </code>
        <strong>{data.passage ? entry.node.label : entry.node.id}</strong>
        {data.passage && (
          <button
            type="button"
            className="node-graph-passage__jump icon-only nodrag nopan"
            aria-label={data.passage.jumpLabel}
            title={data.passage.peer}
            onClick={(event) => {
              event.stopPropagation();
              data.passage?.jump?.();
            }}
          >
            <ArrowUpRight aria-hidden="true" />
          </button>
        )}
        <MissingEndpointNotice entry={entry} lang={data.lang} />
        {buttonNode && (
          <div className="node-graph-card__actions nodrag nowheel">
            <small className="node-graph-card__command-route">
              {data.lang === 'cn' ? 'IsOS → EI · 激活事件' : 'IsOS → EI · activation event'}
            </small>
            <button
              type="button"
              disabled={!interactionRun || !!pendingEvent}
              onPointerDown={(event) => event.stopPropagation()}
              onClick={(event) => {
                event.stopPropagation();
                void activate();
              }}
            >
              {pendingEvent
                ? data.lang === 'cn'
                  ? '发送中…'
                  : 'Sending…'
                : data.lang === 'cn'
                  ? '触发'
                  : 'Activate'}
            </button>
          </div>
        )}
        {buttonNode && (eventResult || eventError) && (
          <small
            className="node-graph-card__result"
            role={
              eventError || eventUncertain || submittedFence !== currentFence ? 'alert' : 'status'
            }
          >
            {lastEventId && <code>{lastEventId}</code>} ·{' '}
            {submittedFence !== currentFence
              ? data.lang === 'cn'
                ? '旧运行的结果；当前状态已改变'
                : 'Prior run result; current state changed'
              : eventError
                ? `${eventUncertain ? (data.lang === 'cn' ? '结果不确定；请勿自动重试' : 'Outcome uncertain; do not retry automatically') : ''} · ${eventError}`
                : eventResult
                  ? `${eventResult.status}${eventResult.joint_positions_rad ? ` · ${eventResult.joint_positions_rad.join(', ')} rad` : ''}${eventUncertain ? (data.lang === 'cn' ? ' · 结果不确定；请勿自动重试' : ' · Outcome uncertain; do not retry automatically') : ''}`
                  : ''}
          </small>
        )}
        <div className="node-graph-card__badges">
          {!data.passage && entry.node.label && entry.node.label !== entry.node.id && (
            <span>{entry.node.label}</span>
          )}
          {!data.passage && entry.definition?.kind && <span>{entry.definition.kind}</span>}
          {entry.node.package && (
            <span>
              {entry.node.package.id}@{entry.node.package.version}
            </span>
          )}
        </div>
      </div>
      <GraphPorts
        order={data.portOrder}
        onOrder={data.onPortOrder}
        poolReads={data.poolReads}
        compatiblePorts={data.compatiblePorts}
        entry={entry}
        isConnectable={isConnectable}
        mirrored={data.mirrored}
        lang={data.lang}
      />
      {open &&
        createPortal(
          <aside
            ref={cardRef}
            className="node-graph-info-card nodrag nowheel"
            role="note"
            aria-label={`${labels.info}: ${entry.node.label || entry.node.id}`}
            style={location}
            onMouseEnter={(event) => {
              event.stopPropagation();
              if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
            }}
            onMouseLeave={(event) => {
              event.stopPropagation();
              hideSoon();
            }}
            onPointerDown={(event) => event.stopPropagation()}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                setOpen(false);
                event.stopPropagation();
              }
            }}
          >
            <button
              type="button"
              className="icon-only"
              onClick={() => setOpen(false)}
              aria-label={labels.close}
            >
              ×
            </button>
            <h3>{entry.node.label || entry.node.id}</h3>
            <NodeIdentity entry={entry} lang={data.lang} />
            <p>
              <strong>{labels.type}:</strong> {entry.definition?.description || labels.missing}
            </p>
            <p>
              <strong>{labels.instance}:</strong> {entry.node.description || '—'}
            </p>
            <NodeEndpointDetails entry={entry} lang={data.lang} />
            {(
              [
                ['input', entry.definition?.inputs],
                ['output', entry.definition?.outputs],
              ] as const
            ).map(([direction, ports]) => (
              <section key={direction}>
                <h4>{labels[direction]}</h4>
                <ul>
                  {ports?.map((port) => {
                    const payload = data.dataTypes.find((item) => item.id === port.data_type);
                    const schema = payload?.schema;
                    const units = [
                      ...new Set(
                        Object.values(schema?.properties || {})
                          .map((field) => field['x-unit'])
                          .filter(Boolean),
                      ),
                    ];
                    return (
                      <li key={port.name}>
                        <code>{port.name}</code> ·{' '}
                        {portLabel(entry.definition!, direction, port, data.lang)} ·{' '}
                        {port.data_type}
                        {units.length ? ` · ${units.join(', ')}` : ''}
                        {port.description ? ` · ${port.description}` : ''}
                        {port.transport ? ` · ${port.transport}` : ''}
                        {port.delivery_mode ? ` · ${port.delivery_mode}` : ''}
                        {port.contract
                          ? ` · ${port.contract.owner}/${port.contract.id}@${port.contract.version}`
                          : ' · static declaration'}
                        {payload
                          ? ` · ${payload.codec} · ${payload.media_type} · ${payload.max_payload_bytes} bytes · fields: ${Object.keys(schema?.properties || {}).join(', ') || '—'}`
                          : ''}
                      </li>
                    );
                  })}
                </ul>
              </section>
            ))}
          </aside>,
          document.body,
        )}
    </div>
  );
}

/** Keep a floating inspector inside the viewport while leaving the node ports accessible. */
export function clampInfoCard(
  x: number,
  y: number,
  width: number,
  height: number,
  viewportWidth: number,
  viewportHeight: number,
): { left: number; top: number } {
  const margin = 8;
  return {
    left: Math.max(margin, Math.min(x, Math.max(margin, viewportWidth - width - margin))),
    top: Math.max(margin, Math.min(y, Math.max(margin, viewportHeight - height - margin))),
  };
}
