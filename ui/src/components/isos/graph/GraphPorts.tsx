import React from 'react';
import { Handle as PortAnchor, Position } from 'reactflow';
import { type Language } from '@/types';
import {
  type NodeEndpointDefinition,
  type NodeTypeDefinition,
  type PortDefinition,
  type PortType,
} from '@/services/isos/node-graph';
import { type GraphNode } from './node-graph-edits';
import { carrierShape, dataTypeColor, portGroups, portVisual } from './node-visuals';

const labels = {
  en: {
    sub: 'Sub',
    pub: 'Pub',
    action: 'Action',
    service: 'Service',
    request: 'Request',
    reply: 'Reply',
    goal: 'Goal',
    result: 'Result',
    feedback: 'Feedback',
  },
  cn: {
    sub: '订阅',
    pub: '发布',
    action: '动作',
    service: '服务',
    request: '请求',
    reply: '应答',
    goal: '目标',
    result: '结果',
    feedback: '反馈',
  },
};

type Direction = 'input' | 'output';

export function portLabel(
  definition: NodeTypeDefinition,
  direction: Direction,
  port: PortDefinition,
  lang: Language,
  scope?: NodeEndpointDefinition[],
): string {
  const text = labels[lang];
  return portTypes(definition, direction, port)
    .map((type) => {
      if (type === 'sub' || type === 'pub') return text[type];
      const parts = new Set<string>();
      for (const endpoint of scope ?? definition.endpoints ?? []) {
        if (endpoint.role !== type) continue;
        if (direction === 'input' && port.name === endpoint.input)
          parts.add(type === 'service' ? text.request : text.goal);
        if (direction === 'output' && port.name === endpoint.output)
          parts.add(type === 'service' ? text.reply : text.result);
        if (direction === 'output' && port.name === endpoint.feedback) parts.add(text.feedback);
      }
      return parts.size ? [...parts].join(' / ') : scope ? '' : text[type];
    })
    .filter(Boolean)
    .join(' / ');
}

/** One drag target. Its lobes are part of the outline and never receive pointer events. */
function EndpointShape({
  endpoints,
  input,
  outputs,
}: {
  endpoints: NodeEndpointDefinition[];
  input: PortDefinition;
  outputs: PortDefinition[];
}): React.ReactElement {
  const action = endpoints.find((endpoint) => endpoint.role === 'action');
  const primary = action || endpoints[0];
  const result = outputs.find((port) => port.name === primary.output);
  const feedback = outputs.find((port) => port.name === action?.feedback);
  const count = action ? 3 : 2;
  const height = count * 10;
  const mark = (port: PortDefinition | undefined, y: number, outline: boolean) => {
    const color = port && port !== input ? dataTypeColor(port.data_type) : 'var(--port)';
    const style = {
      fill: outline ? 'none' : color,
      stroke: outline ? color : 'none',
      strokeWidth: 2,
    };
    const shape = carrierShape((port ?? input).transport);
    if (shape === 'square') return <rect x="1" y={y - 4} width="8" height="8" {...style} />;
    if (shape === 'diamond')
      return <path d={`M5 ${y - 4} L9 ${y} L5 ${y + 4} L1 ${y} Z`} {...style} />;
    if (port === input) return <path d="M5 1a4 4 0 0 1 0 8" {...style} />;
    return <circle cx="5" cy={y} r={outline ? 4 : 5} {...style} />;
  };
  return (
    <svg
      className="graph-port__socket"
      aria-hidden="true"
      viewBox={`0 0 10 ${height}`}
      data-lobes={count}
    >
      {mark(input, 5, true)}
      {mark(result, 15, false)}
      {action && mark(feedback, 25, !feedback)}
    </svg>
  );
}

export interface PoolReadPort {
  resource: string;
  pool: string;
  dataType: string;
  source: string;
  sourcePort: string;
}

interface Props {
  entry: GraphNode;
  poolReads?: readonly PoolReadPort[];
  mirrored: boolean;
  lang: Language;
  connectedOutputs?: readonly string[];
  compatiblePorts?: ReadonlySet<string>;
  isConnectable?: boolean;
}

export function GraphPorts({
  entry,
  poolReads,
  mirrored,
  lang,
  connectedOutputs,
  compatiblePorts,
  isConnectable,
}: Props): React.ReactElement {
  const { definition } = entry;
  const cn = lang === 'cn';
  if (!definition)
    return (
      <div className="node-graph-card__no-ports" role="alert">
        {cn ? '目录定义不可用，无法显示端口' : 'Definition unavailable, ports cannot be shown'}
      </div>
    );
  if (!definition.inputs.length && !definition.outputs.length && !poolReads?.length)
    return (
      <div className="node-graph-card__no-ports">
        {cn ? '无图端口' : 'No graph ports'}
        {entry.node.node_type.endsWith('.health@v0.2') &&
          (cn ? ' · 归属方健康' : ' · owner health')}
      </div>
    );

  return (
    <div className="node-graph-card__ports">
      {poolReads?.map(({ resource, pool, dataType }) => (
        <div
          key={resource}
          className="graph-port"
          data-carrier-shape="round"
          style={{ '--port': dataTypeColor(dataType) } as React.CSSProperties}
        >
          <PortAnchor
            type="target"
            position={mirrored ? Position.Right : Position.Left}
            id={`pool:${resource}`}
            className="graph-port-anchor"
            isConnectable={false}
          />
          <span>{cn ? '读取池' : 'Pool read'}</span>
          <code>{pool}</code>
          <small>{dataType}</small>
        </div>
      ))}
      {portGroups(definition, connectedOutputs).map(({ endpoints, inputs, outputs }) => {
        const group = endpoints
          .map((endpoint) => `${labels[lang][endpoint.role]} ${endpoint.name}`)
          .join(' · ');
        const details = group
          ? outputs.map((port) => ({
              port,
              label: portLabel(definition, 'output', port, lang, endpoints),
            }))
          : [];
        return (
          <div
            className="node-graph-card__group"
            key={JSON.stringify(endpoints.map((endpoint) => endpoint.name))}
            role="group"
            aria-label={group || (cn ? '端口' : 'Ports')}
          >
            {group && <div className="node-graph-card__endpoint">{group}</div>}
            <div className="node-graph-card__pair">
              {(['input', 'output'] as const).map((direction) => {
                const input = direction === 'input';
                if (group && !input) return null;
                const left = input !== mirrored;
                return (
                  <div
                    className="node-graph-card__side"
                    key={direction}
                    data-side={left ? 'left' : 'right'}
                  >
                    {(input ? inputs : outputs).map((port) => {
                      const types = portTypes(definition, direction, port);
                      const role = portLabel(definition, direction, port, lang);
                      const visual = portVisual(port);
                      const title = [
                        group,
                        role,
                        port.name,
                        port.data_type,
                        port.transport || 'in_process',
                        port.delivery_mode || 'snapshot',
                        ...details.map(
                          (detail) =>
                            `${detail.label} ${detail.port.name} · ${detail.port.data_type}`,
                        ),
                      ]
                        .filter(Boolean)
                        .join(' · ');
                      const portId = `${input ? 'in' : 'out'}:${port.name}`;
                      return (
                        <div
                          key={port.name}
                          className={`graph-port ${visual.className}`}
                          style={visual.style as React.CSSProperties}
                          data-shape={input ? 'notch' : 'tab'}
                          data-carrier-shape={carrierShape(port.transport)}
                          data-endpoint={group ? types[0] : undefined}
                          data-port-types={types.join(' ')}
                        >
                          <PortAnchor
                            type={input ? 'target' : 'source'}
                            position={left ? Position.Left : Position.Right}
                            id={portId}
                            isConnectable={isConnectable}
                            className="graph-port-anchor"
                            data-compatible={compatiblePorts?.has(portId) || undefined}
                            role="img"
                            aria-label={title}
                            title={title}
                          >
                            {group && (
                              <EndpointShape endpoints={endpoints} input={port} outputs={outputs} />
                            )}
                          </PortAnchor>
                          <span>{role}</span>
                          <code>
                            {port.name}
                            {input && port.required ? ' *' : ''}
                          </code>
                          <small>{port.data_type}</small>
                          {details.map((detail) => (
                            <small className="graph-port__response" key={detail.port.name}>
                              {detail.label} <code>{detail.port.name}</code> ·{' '}
                              {detail.port.data_type}
                            </small>
                          ))}
                        </div>
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </div>
        );
      })}
    </div>
  );
}

export type { PortType } from '@/services/isos/node-graph';

/** The catalog owns port roles. When port metadata is omitted, endpoint declarations supply the roles. */
export function portTypes(
  definition: NodeTypeDefinition,
  direction: 'input' | 'output',
  port: PortDefinition,
): PortType[] {
  if (port.port_types?.length) return port.port_types;
  if (port.port_type) return [port.port_type];
  const roles = new Set(
    definition.endpoints
      ?.filter((endpoint) =>
        direction === 'input'
          ? endpoint.input === port.name
          : endpoint.output === port.name || endpoint.feedback === port.name,
      )
      .map((endpoint) => endpoint.role),
  );
  if (roles.size) return (['action', 'service'] as const).filter((role) => roles.has(role));
  return [direction === 'input' ? 'sub' : 'pub'];
}
