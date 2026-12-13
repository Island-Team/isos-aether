import React from 'react';
import { Handle, Position } from 'reactflow';
import type { Language } from '@/types';
import type { NodeEndpointDefinition, NodeTypeDefinition, PortDefinition } from '@/services/isos/node-graph';
import type { GraphNode } from './node-graph-edits';
import { dataTypeColor, portGroups, portVisual } from './node-visuals';
import { portTypes } from './port-types';

const labels = {
  en: { sub: 'Sub', pub: 'Pub', action: 'Action', service: 'Service', request: 'Request', reply: 'Reply', goal: 'Goal', result: 'Result', feedback: 'Feedback' },
  cn: { sub: '订阅', pub: '发布', action: '动作', service: '服务', request: '请求', reply: '应答', goal: '目标', result: '结果', feedback: '反馈' },
};

type Direction = 'input' | 'output';

export function portLabel(definition: NodeTypeDefinition, direction: Direction, port: PortDefinition, lang: Language, scope?: NodeEndpointDefinition[]): string {
  const text = labels[lang];
  return portTypes(definition, direction, port).map(type => {
    if (type === 'sub' || type === 'pub') return text[type];
    const parts = new Set<string>();
    for (const endpoint of scope ?? definition.endpoints ?? []) {
      if (endpoint.role !== type) continue;
      if (direction === 'input' && port.name === endpoint.input) parts.add(type === 'service' ? text.request : text.goal);
      if (direction === 'output' && port.name === endpoint.output) parts.add(type === 'service' ? text.reply : text.result);
      if (direction === 'output' && port.name === endpoint.feedback) parts.add(text.feedback);
    }
    return parts.size ? [...parts].join(' / ') : scope ? '' : text[type];
  }).filter(Boolean).join(' / ');
}

/** One drag target. Its lobes are part of the outline and never receive pointer events. */
function EndpointShape({ endpoints, outputs }: { endpoints: NodeEndpointDefinition[]; outputs: PortDefinition[] }): React.ReactElement {
  const action = endpoints.find(endpoint => endpoint.role === 'action');
  const primary = action || endpoints[0];
  const result = outputs.find(port => port.name === primary.output);
  const feedback = outputs.find(port => port.name === action?.feedback);
  const color = result ? dataTypeColor(result.data_type) : 'var(--port)';
  return <svg className="node-graph-card__socket" aria-hidden="true" viewBox="0 0 22 48" data-lobes={action ? 2 : 1}>
    <path d={action ? 'M11 15a9 9 0 0 1 0 18' : 'M11 15h9v18h-9'} fill="none" stroke="var(--port)" strokeWidth="3" strokeLinejoin="round" />
    {action && <path d="M11 0a8 8 0 0 0 0 16Z" fill={color} />}
    {feedback
      ? <path d="M10 33a7 7 0 0 0 0 14Z" fill="var(--bg-elevated)" stroke={dataTypeColor(feedback.data_type)} strokeWidth="2" />
      : <path d="M11 32a8 8 0 0 0 0 16Z" fill={color} />}
  </svg>;
}

interface Props {
  entry: GraphNode;
  mirrored: boolean;
  lang: Language;
  connectedOutputs?: readonly string[];
}

export function GraphPorts({ entry, mirrored, lang, connectedOutputs }: Props): React.ReactElement {
  const { definition } = entry;
  const cn = lang === 'cn';
  if (!definition) return <div className="node-graph-card__no-ports" role="alert">{cn ? '目录定义不可用，无法显示端口' : 'Definition unavailable, ports cannot be shown'}</div>;
  if (!definition.inputs.length && !definition.outputs.length) return <div className="node-graph-card__no-ports">
    {cn ? '无图端口' : 'No graph ports'}{entry.node.node_type.endsWith('.health@v0.2') && (cn ? ' · 归属方健康' : ' · owner health')}
  </div>;

  return <div className="node-graph-card__ports">
    {portGroups(definition, connectedOutputs).map(({ endpoints, inputs, outputs }) => {
      const group = endpoints.map(endpoint => `${labels[lang][endpoint.role]} ${endpoint.name}`).join(' · ');
      const details = group ? outputs.map(port => ({
        port, label: portLabel(definition, 'output', port, lang, endpoints),
      })) : [];
      return <div className="node-graph-card__group" key={JSON.stringify(endpoints.map(endpoint => endpoint.name))} role="group" aria-label={group || (cn ? '端口' : 'Ports')}>
        {group && <div className="node-graph-card__endpoint">{group}</div>}
        <div className="node-graph-card__pair">
          {(['input', 'output'] as const).map(direction => {
            const input = direction === 'input';
            if (group && !input) return null;
            const left = input !== mirrored;
            return <div className="node-graph-card__side" key={direction} data-side={left ? 'left' : 'right'}>
              {(input ? inputs : outputs).map(port => {
                const types = portTypes(definition, direction, port);
                const role = portLabel(definition, direction, port, lang);
                const visual = portVisual(port);
                const title = [group, role, port.name, port.data_type, port.transport || 'in_process', port.delivery_mode || 'snapshot',
                  ...details.map(detail => `${detail.label} ${detail.port.name} · ${detail.port.data_type}`)].filter(Boolean).join(' · ');
                return <div key={port.name} className={`node-graph-card__port ${visual.className}`} style={visual.style as React.CSSProperties}
                  data-shape={input ? 'notch' : 'tab'} data-endpoint={group ? types[0] : undefined} data-port-types={types.join(' ')}>
                  <Handle type={input ? 'target' : 'source'} position={left ? Position.Left : Position.Right} id={`${input ? 'in' : 'out'}:${port.name}`}
                    role="img" aria-label={title} title={title}>
                    {group && <EndpointShape endpoints={endpoints} outputs={outputs} />}
                  </Handle>
                  <span>{role}</span>
                  <code>{port.name}{input && port.required ? ' *' : ''}</code>
                  <small>{port.data_type}</small>
                  {details.map(detail => <small className="node-graph-card__response" key={detail.port.name}>
                    {detail.label} <code>{detail.port.name}</code> · {detail.port.data_type}
                  </small>)}
                </div>;
              })}
            </div>;
          })}
        </div>
      </div>;
    })}
  </div>;
}
