import {
  Handle,
  Position,
  type Edge,
  type Node,
  type NodeProps,
  Background,
  BackgroundVariant,
} from 'reactflow';
import { type Language } from '@/types';
import { GRAPH_GRID, type GraphPlane, type NodePlanes } from './graph-canvas-state';
import 'reactflow/dist/style.css';

export function planeLabel(plane: GraphPlane, lang: Language): string {
  if (plane === 'main') return lang === 'cn' ? '主平面' : 'Main';
  if (plane === 'memory') return lang === 'cn' ? '记忆' : 'Memory';
  if (plane === 'pool') return lang === 'cn' ? '池' : 'Pool';
  return plane;
}

interface ViaData {
  incoming: boolean;
  mirrored: boolean;
  peer: string;
  caption: string;
}

export function GraphVia({ data }: NodeProps<ViaData>): React.ReactElement {
  return (
    <div className="node-graph-via" title={data.peer}>
      <Handle
        id="via"
        className="graph-port-handle"
        type={data.incoming ? 'source' : 'target'}
        position={data.incoming === data.mirrored ? Position.Left : Position.Right}
        isConnectable={false}
      />
      {data.caption}
    </div>
  );
}

/** Project each cross-plane wire onto its visible endpoint. Keep the executable edge ID. */
export function projectGraphPlane(
  nodes: Node[],
  edges: Edge[],
  planes: NodePlanes,
  plane: GraphPlane,
  lang: Language,
): { nodes: Node[]; edges: Edge[] } {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const visible = new Map([...byId].filter(([id]) => (planes[id] ?? 'main') === plane));
  const projectedNodes = [...visible.values()];
  const projectedEdges: Edge[] = [];
  const viaCounts = new Map<string, number>();
  for (const edge of edges) {
    const source = visible.get(edge.source);
    const target = visible.get(edge.target);
    if (source && target) {
      projectedEdges.push(edge);
      continue;
    }
    const local = source ?? target;
    if (!local) continue;
    const incoming = Boolean(target);
    const peer = incoming ? edge.source : edge.target;
    const peerHandle = incoming ? edge.sourceHandle : edge.targetHandle;
    if (!byId.has(peer)) continue;
    const remotePlane = planes[peer] ?? 'main';
    const id = `via:${plane}:${edge.id}`;
    const mirrored = Boolean(local.data.mirrored);
    const onLeft = incoming !== mirrored;
    const lane = `${local.id}:${onLeft}`;
    const count = viaCounts.get(lane) ?? 0;
    viaCounts.set(lane, count + 1);
    const [stepX, stepY] = GRAPH_GRID;
    const caption = planeLabel(remotePlane, lang);
    projectedNodes.push({
      id,
      type: 'via',
      data: {
        incoming,
        mirrored,
        peer: `${peer} · ${peerHandle?.split(':').at(-1) ?? ''}`,
        caption: incoming ? `${caption} →` : `→ ${caption}`,
      } satisfies ViaData,
      position: {
        x:
          stepX *
          Math.round((local.position.x + (onLeft ? -180 : (local.width ?? 270) + 60)) / stepX),
        y: stepY * Math.round(local.position.y / stepY) + count * 2 * stepY,
      },
      draggable: false,
      selectable: false,
      focusable: false,
      connectable: false,
      deletable: false,
    });
    projectedEdges.push(
      incoming
        ? { ...edge, source: id, sourceHandle: 'via' }
        : { ...edge, target: id, targetHandle: 'via' },
    );
  }
  return { nodes: projectedNodes, edges: projectedEdges };
}

export function CanvasGrid(): React.ReactElement {
  return (
    <Background
      variant={BackgroundVariant.Dots}
      gap={GRAPH_GRID}
      size={1.5}
      color="var(--border-hover)"
      id="graph-grid"
    />
  );
}
