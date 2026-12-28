import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  claimHoverDetail,
  HoverDetail,
  hoverDelay,
  releaseHoverDetail,
} from '@/components/ui/HoverDetail';
import { useUpdateNodeInternals, type NodeProps } from 'reactflow';
import { getNodeProfile } from '@/services/isos/node-graph';
import type { GraphRunIdentity } from '@/services/isos/deployment';
import { type Language } from '@/types';
import { nodeDescription, type GraphNode } from './node-graph-edits';
import { GraphPorts, type PoolReadPort } from './GraphPorts';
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
import { MissingEndpointNotice } from './NodeDetails';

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
  const [location, setLocation] = useState<{ left: number; top: number } | null>(null);
  const tooltipId = React.useId();
  const localDescription = nodeDescription(entry);
  const definition = entry.definition;
  const profileKey =
    definition && 'key' in definition && typeof definition.key === 'string' ? definition.key : '';
  const [detail, setDetail] = useState<{ key: string; description: string } | null>(null);
  const [failed, setFailed] = useState<{ key: string; location: typeof location } | null>(null);
  const unavailable =
    !profileKey ||
    detail?.key === profileKey ||
    (failed?.key === profileKey && failed.location === location);
  const description =
    nodeDescription(entry, detail?.key === profileKey ? detail.description : undefined) ||
    (unavailable
      ? data.lang === 'cn'
        ? '未提供节点描述。'
        : 'No node description available.'
      : '');
  useEffect(() => {
    if (!location || localDescription || !profileKey || detail?.key === profileKey) return;
    const controller = new AbortController();
    void getNodeProfile(profileKey, controller.signal)
      .then((profile) => {
        if (!controller.signal.aborted)
          setDetail({ key: profileKey, description: profile.description?.trim() || '' });
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailed({ key: profileKey, location });
      });
    return () => controller.abort();
  }, [location, localDescription, profileKey, detail]);
  const [pendingEvent, setPendingEvent] = useState<string | null>(null);
  const [lastEventId, setLastEventId] = useState<string | null>(null);
  const [eventResult, setEventResult] = useState<ButtonActivationResult | null>(null);
  const [eventError, setEventError] = useState('');
  const [eventUncertain, setEventUncertain] = useState(false);
  const [submittedFence, setSubmittedFence] = useState<string | null>(null);
  const eventPollAbort = useRef<AbortController | null>(null);
  const hoverTimer = useRef<number | null>(null);
  const pointerFocus = useRef(false);
  const currentFence = interactionRun ? `${interactionRun.runId}:${interactionRun.revision}` : null;
  const currentFenceRef = useRef(currentFence);
  currentFenceRef.current = currentFence;
  const cancelHover = React.useCallback((): void => {
    if (hoverTimer.current !== null) {
      window.clearTimeout(hoverTimer.current);
      hoverTimer.current = null;
    }
  }, []);
  const hide = React.useCallback((): void => {
    cancelHover();
    releaseHoverDetail(hide);
    setLocation(null);
  }, [cancelHover]);
  useEffect(
    () => () => {
      releaseHoverDetail(hide);
      cancelHover();
    },
    [hide, cancelHover],
  );
  const show = (x: number, y: number): void => {
    claimHoverDetail(hide);
    cancelHover();
    setLocation({ left: x + 16, top: y + 16 });
  };
  const previewOnHover = (event: React.MouseEvent): void => {
    if (
      pointerFocus.current ||
      event.buttons ||
      data.compatiblePorts?.size ||
      (event.target as Element).closest('.graph-port-anchor, [data-tooltip]')
    ) {
      hide();
      return;
    }
    if (!location && hoverTimer.current === null) {
      claimHoverDetail(hide);
      const { clientX, clientY } = event;
      hoverTimer.current = window.setTimeout(() => show(clientX, clientY), hoverDelay);
    }
  };
  useEffect(() => () => eventPollAbort.current?.abort(), []);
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
      aria-describedby={location && description ? tooltipId : undefined}
      onMouseOver={previewOnHover}
      onMouseLeave={() => {
        pointerFocus.current = false;
        hide();
      }}
      onPointerDown={() => {
        pointerFocus.current = true;
        hide();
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
      onBlur={hide}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          hide();
          event.stopPropagation();
        } else if (
          event.target === event.currentTarget &&
          (event.key === 'Enter' || event.key === ' ')
        ) {
          event.preventDefault();
          event.stopPropagation();
          hide();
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
            data-tooltip={data.passage.peer}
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
      {location && description && (
        <HoverDetail id={tooltipId} position={location} text={description} compact />
      )}
    </div>
  );
}
