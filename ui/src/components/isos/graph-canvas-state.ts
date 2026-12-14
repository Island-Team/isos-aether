import type { GraphPlane } from '../../../../contract/isos/client/web-ui-layout.v0.1.0';
import type {
  NodeGraph,
  WebUiGraphLayout,
  WebUiGraphLayoutDocument,
} from '@/services/isos/node-graph';
import type { NodeChange } from 'reactflow';
import { canonicalNodePath, graphNodes, removeNode } from './node-graph-edits';

export type { GraphPlane };
export type NodePlanes = NonNullable<WebUiGraphLayout['planes']>;
export const GRAPH_PLANES: GraphPlane[] = ['main', 'memory', 'pool'];
export function planeIds(customPlanes: readonly GraphPlane[]): GraphPlane[] {
  return [...new Set([...GRAPH_PLANES, ...customPlanes])];
}

export const GRAPH_GRID: [number, number] = [20, 20];

export type NodePositions = Record<string, { x: number; y: number }>;
export type NodeSizes = Record<string, { width: number; height: number }>;
export type NodeMirrors = Record<string, boolean>;

const forwardDemoPath = [
  'isos/ui/button/trigger',
  'ei/bridge/input/trigger',
  'ei/bridge/output/forwarder',
  'eos/interface/ingress/trigger',
  'eos/skill/demo/joint_position',
  'eos/dispatcher/parts/control',
  'eos/hardware/mock/arm',
];
const statusDemoPath = ['eos/hardware/mock/arm_observer', 'eos/hardware/status/arm'];

/** Place the command path and independent status pool; authored positions still win. */
export function asyncDemoLayout(
  paths: string[],
): {
  positions: NodePositions;
  mirrors: NodeMirrors;
  lanes: Record<string, 'forward' | 'return'>;
} | null {
  const byGeneric = new Map(
    paths.map((path) => [
      path.startsWith('eos/') && path.split('/').length === 5
        ? `eos/${path.split('/').slice(2).join('/')}`
        : path,
      path,
    ]),
  );
  if (![...forwardDemoPath, ...statusDemoPath].every((path) => byGeneric.has(path))) return null;
  const positions: NodePositions = {};
  const mirrors: NodeMirrors = {};
  const lanes: Record<string, 'forward' | 'return'> = {};
  forwardDemoPath.forEach((generic, index) => {
    const path = byGeneric.get(generic)!;
    positions[path] = { x: 50 + index * 340, y: 90 };
  });
  statusDemoPath.forEach((generic, index) => {
    const path = byGeneric.get(generic)!;
    positions[path] = { x: 1750 + index * 340, y: 490 };
  });
  return { positions, mirrors, lanes };
}

/** A stable graph identity keeps visual positions separate from graph revisions. */
export function graphLayoutKey(graph: NodeGraph): string {
  const identity = graph.robot.id;
  const base = `isosui-v2-layout:${encodeURIComponent(identity)}`;
  return asyncDemoLayout(graphNodes(graph, []).map((entry) => entry.path))
    ? `${base}:status-pool-v1`
    : base;
}

/** Materialize displayed coordinates before an insertion changes index-based defaults. */
export function preserveNodePositions(paths: string[], positions: NodePositions): NodePositions {
  const demo = asyncDemoLayout(paths);
  const next = { ...positions };
  paths.forEach((path, index) => {
    next[path] ??= demo?.positions[path] ?? {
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
export function parseNodeMirrors(raw: string | null): NodeMirrors {
  try {
    const value: unknown = JSON.parse(raw || '{}');
    return value && !Array.isArray(value) && typeof value === 'object'
      ? Object.fromEntries(
          Object.entries(value)
            .filter((entry): entry is [string, boolean] => typeof entry[1] === 'boolean')
            .map(([path, mirrored]) => [canonicalNodePath(path), mirrored]),
        )
      : {};
  } catch {
    return {};
  }
}

export function parseNodePositions(raw: string | null): NodePositions {
  if (!raw) return {};
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || Array.isArray(parsed) || typeof parsed !== 'object') return {};
    return Object.fromEntries(
      Object.entries(parsed)
        .filter((entry): entry is [string, { x: number; y: number }] => {
          const point = entry[1] as { x?: unknown; y?: unknown } | null;
          return Boolean(
            point &&
              typeof point.x === 'number' &&
              Number.isFinite(point.x) &&
              typeof point.y === 'number' &&
              Number.isFinite(point.y),
          );
        })
        .map(([path, point]) => [canonicalNodePath(path), point]),
    );
  } catch {
    return {};
  }
}

export function removeSelectedNodes(graph: NodeGraph, paths: string[]): NodeGraph {
  return [...new Set(paths)].reduce((current, path) => removeNode(current, path), graph);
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
): WebUiGraphLayout {
  const paths = graphNodes(graph, []).map((entry) => entry.path);
  const displayed = preserveNodePositions(paths, positions);
  const assigned = Object.fromEntries(
    paths.filter((path) => planes[path]).map((path) => [path, planes[path]]),
  );
  return {
    schema_version: '0.1.0',
    ...(Object.keys(assigned).length ? { planes: assigned } : {}),
    ...(customPlanes.length ? { custom_planes: customPlanes } : {}),
    positions: Object.fromEntries(paths.map((path) => [path, displayed[path]])),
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
    positions: parseNodePositions(JSON.stringify(document.layout.positions)),
    mirrors: parseNodeMirrors(JSON.stringify(document.layout.mirrors)),
  };
}
