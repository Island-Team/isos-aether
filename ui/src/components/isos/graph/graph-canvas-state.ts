import type { GraphPlane } from '../../../../../contract/isos/client/web-ui-layout.v0.1.0';
import type {
  NodeGraph,
  WebUiGraphLayout,
  WebUiGraphLayoutDocument,
} from '@/services/isos/node-graph';
import type { NodeChange } from 'reactflow';
import { graphNodes, removeNode } from './node-graph-edits';

export type { GraphPlane };
export type NodePlanes = NonNullable<WebUiGraphLayout['planes']>;
export const GRAPH_PLANES: GraphPlane[] = ['main', 'memory', 'pool'];
export function planeIds(customPlanes: readonly GraphPlane[]): GraphPlane[] {
  return [...new Set([...GRAPH_PLANES, ...customPlanes])];
}

export const GRAPH_GRID: [number, number] = [20, 20];

export function isPassageId(id: string): boolean {
  return id.startsWith('passage:');
}

export type NodePositions = Record<string, { x: number; y: number }>;
export type NodeSizes = Record<string, { width: number; height: number }>;
export type NodePortOrders = NonNullable<WebUiGraphLayout['port_order']>;
export type NodeMirrors = Record<string, boolean>;

const forwardDemoPath = [
  'isos/ui/button/trigger',
  'ei/system/transfer/trigger',
  'eos/skill/demo/joint_position',
  'eos/dispatcher/parts/control',
  'eos/hardware/mock/arm',
];
const statusDemoPath = ['eos/hardware/mock/arm_observer', 'eos/hardware/status/arm'];

/** Place the command path and independent status pool; authored positions still win. */
export function demoNodePositions(paths: string[]): NodePositions {
  const byGeneric = new Map(
    paths.map((path) => {
      const [core, , ...rest] = path.split('/');
      return [core === 'eos' ? [core, ...rest].join('/') : path, path];
    }),
  );
  if (![...forwardDemoPath, ...statusDemoPath].every((path) => byGeneric.has(path))) return {};
  const positions: NodePositions = {};
  forwardDemoPath.forEach((generic, index) => {
    positions[byGeneric.get(generic)!] = { x: 50 + index * 340, y: 90 };
  });
  statusDemoPath.forEach((generic, index) => {
    positions[byGeneric.get(generic)!] = { x: 1750 + index * 340, y: 490 };
  });
  return positions;
}

/** Materialize displayed coordinates before an insertion changes index-based defaults. */
export function preserveNodePositions(paths: string[], positions: NodePositions): NodePositions {
  const demo = demoNodePositions(paths);
  const next = { ...positions };
  paths.forEach((path, index) => {
    next[path] ??= demo[path] ?? {
      x: 50 + (index % 3) * 330,
      y: 50 + Math.floor(index / 3) * 220,
    };
  });
  return next;
}

export function applyNodeDimensions(current: NodeSizes, changes: NodeChange[]): NodeSizes {
  let next = current;
  for (const change of changes) {
    if (change.type !== 'dimensions' || !change.dimensions?.width || !change.dimensions.height)
      continue;
    const { width, height } = change.dimensions;
    if (current[change.id]?.width === width && current[change.id]?.height === height) continue;
    if (next === current) next = { ...current };
    next[change.id] = { width, height };
  }
  return next;
}
export function removeSelectedNodes(graph: NodeGraph, paths: string[]): NodeGraph {
  return [...new Set(paths)].reduce((current, path) => removeNode(current, path), graph);
}

type Bounds = Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom'>;

/** Client coordinates keep the marquee and the measured cards in the same zoom space. */
export function selectionBox(bounds: Bounds, startX: number, startY: number, x: number, y: number) {
  const left = Math.max(bounds.left, Math.min(startX, x));
  const top = Math.max(bounds.top, Math.min(startY, y));
  const right = Math.min(bounds.right, Math.max(startX, x));
  const bottom = Math.min(bounds.bottom, Math.max(startY, y));
  if (right <= left || bottom <= top || Math.hypot(x - startX, y - startY) < 4) return null;
  return { left, top, right, bottom };
}

export function intersectsSelection(box: Bounds, card: Bounds): boolean {
  return (
    Math.max(box.left, card.left) < Math.min(box.right, card.right) &&
    Math.max(box.top, card.top) < Math.min(box.bottom, card.bottom)
  );
}

export function applyNodeSelection(current: string[], changes: NodeChange[]): string[] {
  const selection = changes.filter(
    (change): change is Extract<NodeChange, { type: 'select' }> => change.type === 'select',
  );
  if (!selection.length) return current;
  const next = new Set(current);
  for (const change of selection)
    if (change.selected) next.add(change.id);
    else next.delete(change.id);
  return [...next];
}

/** Save only nodes in this graph, including displayed fallback coordinates. */
export function persistedGraphLayout(
  graph: NodeGraph,
  positions: NodePositions,
  mirrors: NodeMirrors,
  planes: NodePlanes = {},
  customPlanes: GraphPlane[] = [],
  portOrder: NodePortOrders = {},
): WebUiGraphLayout {
  const paths = graphNodes(graph, []).map((entry) => entry.path);
  const displayed = preserveNodePositions(paths, positions);
  const assigned = Object.fromEntries(
    paths.filter((path) => planes[path]).map((path) => [path, planes[path]]),
  );
  const passagePositions = Object.fromEntries(
    Object.entries(positions).filter(
      ([id]) => isPassageId(id) && planeIds(customPlanes).includes(id.split(':')[1]),
    ),
  );
  const order = Object.fromEntries(
    paths.filter((path) => portOrder[path]).map((path) => [path, portOrder[path]]),
  );
  return {
    ...(Object.keys(order).length ? { port_order: order } : {}),
    schema_version: '0.1.0',
    ...(Object.keys(assigned).length ? { planes: assigned } : {}),
    ...(customPlanes.length ? { custom_planes: customPlanes } : {}),
    positions: {
      ...Object.fromEntries(paths.map((path) => [path, displayed[path]])),
      ...passagePositions,
    },
    mirrors: Object.fromEntries(
      paths.filter((path) => mirrors[path] !== undefined).map((path) => [path, mirrors[path]]),
    ),
  };
}

/** Read geometry from the graph layout document. */
export function restoredGraphLayout(document: WebUiGraphLayoutDocument): {
  positions: NodePositions;
  mirrors: NodeMirrors;
} {
  return {
    positions: Object.fromEntries(
      Object.entries(document.layout.positions).filter(
        ([, point]) => Number.isFinite(point?.x) && Number.isFinite(point?.y),
      ),
    ),
    mirrors: Object.fromEntries(
      Object.entries(document.layout.mirrors).filter(
        ([, mirrored]) => typeof mirrored === 'boolean',
      ),
    ),
  };
}
