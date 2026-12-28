import React, { useRef } from 'react';
import { Handle as PortAnchor, Position } from 'reactflow';
import { type Language } from '@/types';
import { type PortDefinition } from '@/services/isos/node-graph';
import { type GraphNode } from './node-graph-edits';
import { carrierShape, portVisual } from './node-visuals';
import {
  isActionCaller,
  movePort,
  orderedPorts,
  portLabel,
  portTypes,
  type PortDirection,
  type PortOrder,
} from './port-presentation';

export { portLabel, portTypes } from './port-presentation';
export type { PortType } from '@/services/isos/node-graph';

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
  compatiblePorts?: ReadonlySet<string>;
  isConnectable?: boolean;
  order?: PortOrder;
  onOrder?: (direction: PortDirection, names: string[]) => void;
}

export function GraphPorts({
  entry,
  poolReads,
  mirrored,
  lang,
  compatiblePorts,
  isConnectable,
  order,
  onOrder,
}: Props): React.ReactElement {
  const { definition } = entry;
  const drag = useRef<{ direction: PortDirection; name: string }>();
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
      <div className="node-graph-card__pair">
        {(['input', 'output'] as const).map((direction) => {
          const input = direction === 'input';
          const rows: Array<{
            name: string;
            port: PortDefinition;
            pool?: string;
            caller?: boolean;
          }> = (
            input
              ? definition.inputs.filter((port) => !isActionCaller(definition, port.name))
              : definition.outputs
          ).map((port) => ({ name: port.name, port }));
          if (!input)
            for (const port of definition.inputs)
              if (isActionCaller(definition, port.name))
                rows.push({ name: `call:${port.name}`, port, caller: true });
          if (input)
            for (const { resource, pool, dataType } of poolReads ?? [])
              rows.push({
                name: `pool:${resource}`,
                pool,
                port: { name: resource, data_type: dataType, required: false },
              });
          const ordered = orderedPorts(rows, order?.[direction]);
          const names = ordered.map(({ name }) => name);
          const movable = Boolean(onOrder && ordered.length > 1);
          return (
            <div
              className="node-graph-card__side"
              key={direction}
              data-side={input !== mirrored ? 'left' : 'right'}
            >
              {ordered.map(({ name, port, pool, caller }, index) => {
                const receiving = input && !caller;
                const left = receiving !== mirrored;
                const role = pool
                  ? cn
                    ? '读取池'
                    : 'Pool read'
                  : portLabel(definition, caller ? 'input' : direction, port, lang);
                const title = [
                  role,
                  port.name,
                  port.data_type,
                  port.transport || 'in_process',
                  port.delivery_mode || 'snapshot',
                ].join(' · ');
                const portId = pool
                  ? name
                  : `${caller ? 'call' : input ? 'in' : 'out'}:${port.name}`;
                const visual = portVisual(port);
                return (
                  <div
                    key={name}
                    className={`graph-port ${visual.className}`}
                    style={visual.style as React.CSSProperties}
                    data-tooltip={title}
                    data-shape={receiving ? 'notch' : 'tab'}
                    data-carrier-shape={carrierShape(port.transport)}
                    data-port-types={
                      pool ? 'sub' : portTypes(definition, direction, port).join(' ')
                    }
                    onDragOver={
                      movable
                        ? (event) => {
                            if (drag.current?.direction === direction) event.preventDefault();
                          }
                        : undefined
                    }
                    onDrop={
                      movable
                        ? (event) => {
                            if (drag.current?.direction !== direction) return;
                            event.preventDefault();
                            event.stopPropagation();
                            onOrder?.(direction, movePort(names, drag.current.name, name));
                            drag.current = undefined;
                          }
                        : undefined
                    }
                  >
                    <PortAnchor
                      type={receiving ? 'target' : 'source'}
                      position={left ? Position.Left : Position.Right}
                      id={portId}
                      isConnectable={!pool && isConnectable}
                      className="graph-port-anchor"
                      data-compatible={compatiblePorts?.has(portId) || undefined}
                      role="img"
                      aria-label={title}
                    />
                    {movable && (
                      <button
                        className="graph-port__reorder nodrag nopan"
                        type="button"
                        draggable
                        data-tooltip={
                          cn ? '拖动或使用上下方向键排序' : 'Drag or use Up and Down to reorder'
                        }
                        aria-label={cn ? `移动端口 ${name}` : `Reorder port ${name}`}
                        onClick={(event) => event.stopPropagation()}
                        onDragStart={(event) => {
                          drag.current = { direction, name };
                          event.dataTransfer.setData('text/plain', name);
                          event.dataTransfer.effectAllowed = 'move';
                        }}
                        onDragEnd={() => {
                          drag.current = undefined;
                        }}
                        onKeyDown={(event) => {
                          if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
                          event.preventDefault();
                          event.stopPropagation();
                          const target = names[index + (event.key === 'ArrowUp' ? -1 : 1)];
                          if (target) onOrder?.(direction, movePort(names, name, target));
                        }}
                      >
                        ⠿
                      </button>
                    )}
                    <span>{role}</span>
                    <code>
                      {pool ?? port.name}
                      {input && port.required ? ' *' : ''}
                    </code>
                    <small>{port.data_type}</small>
                  </div>
                );
              })}
            </div>
          );
        })}
      </div>
    </div>
  );
}
