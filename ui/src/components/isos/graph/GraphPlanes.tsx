import { type Edge, type Node, Background, BackgroundVariant } from 'reactflow';
import { type Language } from '@/types';
import {
  GRAPH_GRID,
  type GraphPlane,
  type NodePlanes,
  type NodePositions,
} from './graph-canvas-state';
import { projectionDirection } from './node-extensions';
import type { GraphNode } from './node-graph-edits';
import type { NodeTypeDefinition, PortDefinition } from '@/services/isos/node-graph';
import 'reactflow/dist/style.css';

export function planeLabel(plane: GraphPlane, lang: Language): string {
  if (plane === 'main') return lang === 'cn' ? '主平面' : 'Main';
  if (plane === 'memory') return lang === 'cn' ? '记忆' : 'Memory';
  if (plane === 'pool') return lang === 'cn' ? '池' : 'Pool';
  return plane;
}

export function nodePlane(path: string, planes: NodePlanes): GraphPlane {
  return /^eos\/[^/]+\/pool\//.test(path) ? 'pool' : (planes[path] ?? 'main');
}

export interface PassageData {
  peer: string;
  port: PortDefinition;
  jumpLabel: string;
  jump?: () => void;
  edge: Edge<{ poolRead?: boolean; actionCall?: boolean }>;
}

const pinTypeIds = {
  input: 'isos.system.transfer.pin_in@v0.2',
  output: 'isos.system.transfer.pin_out@v0.2',
};

/** Project each cross-plane wire onto its visible endpoint. Keep the executable edge ID. */
export function projectGraphPlane(
  nodes: Node[],
  edges: Edge[],
  planes: NodePlanes,
  plane: GraphPlane,
  lang: Language,
  options: {
    profiles: NodeTypeDefinition[];
    positions?: NodePositions;
    selected?: readonly string[];
    jump?: (path: string, plane: GraphPlane) => void;
    select?: (id: string) => void;
    frontNode?: string | null;
  },
): { nodes: Node[]; edges: Edge[] } {
  const byId = new Map(nodes.map((node) => [node.id, node]));
  const visible = new Map([...byId].filter(([id]) => nodePlane(id, planes) === plane));
  const projectedNodes = [...visible.values()];
  const projectedEdges: Edge[] = [];
  const passageCounts = new Map<string, number>();
  const profiles = new Map(options.profiles.map((profile) => [profile.id, profile]));
  let passageIndex = 0;
  for (const edge of edges) {
    const source = visible.get(edge.source);
    const target = visible.get(edge.target);
    if (source && target) {
      projectedEdges.push(edge);
      continue;
    }
    if (!byId.has(edge.source) || !byId.has(edge.target)) continue;
    if (nodePlane(edge.source, planes) === nodePlane(edge.target, planes)) continue;
    // Count all cross-plane wires before selecting the visible end of the pair.
    passageIndex += 1;
    const local = source ?? target;
    if (!local) continue;
    const incoming = Boolean(target);
    const direction = incoming ? 'output' : 'input';
    const nodeType = pinTypeIds[direction];
    const profile = profiles.get(nodeType);
    const port: PortDefinition = {
      ...edge.data?.sourcePort,
      name: 'passage',
      required: false,
      port_types: undefined,
      port_type: incoming ? 'pub' : 'sub',
      data_type: edge.data?.dataType ?? '',
    };
    const peer = incoming ? edge.source : edge.target;
    const peerPortId = incoming ? edge.sourceHandle : edge.targetHandle;
    const remotePlane = nodePlane(peer, planes);
    const id = `passage:${plane}:${edge.id}`;
    const mirrored = Boolean(local.data.mirrored);
    const onLeft = incoming !== mirrored;
    const lane = `${local.id}:${onLeft}`;
    const count = passageCounts.get(lane) ?? 0;
    passageCounts.set(lane, count + 1);
    const [stepX, stepY] = GRAPH_GRID;
    const caption = planeLabel(remotePlane, lang);
    const entry: GraphNode = {
      path: id,
      node: {
        id: incoming ? 'pin_out' : 'pin_in',
        node_type: nodeType,
        label: `${caption} #${passageIndex}`,
        description: profile?.description ?? '',
      },
      definition:
        profile && projectionDirection(profile) === direction
          ? {
              ...profile,
              inputs: incoming ? [] : [port],
              outputs: incoming ? [port] : [],
            }
          : undefined,
    };
    projectedNodes.push({
      id,
      type: 'profile',
      data: {
        entry,
        mirrored,
        lang,
        error: false,
        onSelect: options.select,
        passage: {
          peer: `${peer} · ${peerPortId?.split(':').at(-1) ?? ''}`,
          port,
          jumpLabel: lang === 'cn' ? `前往 ${caption} 的 ${peer}` : `Go to ${peer} on ${caption}`,
          jump: options.jump ? () => options.jump?.(peer, remotePlane) : undefined,
          edge,
        } satisfies PassageData,
      },
      position: options.positions?.[id] ?? {
        x:
          stepX *
          Math.round((local.position.x + (onLeft ? -280 : (local.width ?? 270) + 60)) / stepX),
        y: stepY * Math.round(local.position.y / stepY) + count * 6 * stepY,
      },
      draggable: true,
      selectable: true,
      focusable: true,
      selected: options.selected?.includes(id) ?? false,
      zIndex: options.frontNode === id ? 2000 : options.selected?.includes(id) ? 1 : 0,
      connectable: Boolean(entry.definition && !edge.data?.poolRead && port.data_type),
      deletable: false,
    });
    projectedEdges.push(
      incoming
        ? { ...edge, source: id, sourceHandle: `out:${port.name}` }
        : { ...edge, target: id, targetHandle: `in:${port.name}` },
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
