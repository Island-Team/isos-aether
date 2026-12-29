import { describe, expect, it } from 'vitest';
import { nodePathParts, type NodeGraph } from '@/services/isos/node-graph';
import {
  applyNodeDimensions,
  applyNodeSelection,
  selectionBox,
  intersectsSelection,
  demoNodePositions,
  persistedGraphLayout,
  restoredGraphLayout,
  preserveNodePositions,
  removeSelectedNodes,
} from '@/components/isos/graph/graph-canvas-state';

const graph = (id: string): NodeGraph => ({ version: '0.2.2', robot: { id, name: id }, cores: {} });
const forwardDemoPaths = [
  'isos/ui/button/trigger',
  'ei/system/transfer/trigger',
  'eos/primary/skill/demo/joint_position',
  'eos/primary/dispatcher/parts/control',
  'eos/primary/hardware/mock/arm',
];
const statusDemoPaths = [
  'eos/primary/hardware/mock/arm_observer',
  'eos/primary/hardware/status/arm',
];

function declaredDemoGraph(): NodeGraph {
  const cores: Record<
    string,
    {
      layers: Record<
        string,
        { groups: Record<string, { nodes: Record<string, { id: string; node_type: string }> }> }
      >;
    }
  > = {};
  for (const path of [...forwardDemoPaths, ...statusDemoPaths]) {
    const [core, layer, group, id] = nodePathParts(path)!;
    const nodes = (((cores[core] ??= { layers: {} }).layers[layer] ??= { groups: {} }).groups[
      group
    ] ??= { nodes: {} });
    nodes.nodes[id] = { id, node_type: `${core}.${layer}.${group}@v0.2` };
  }
  return { ...graph('default'), cores } as NodeGraph;
}

describe('graph canvas state', () => {
  it('persists empty custom planes', () => {
    expect(persistedGraphLayout(graph('rover'), {}, {}, {}, ['survey']).custom_planes).toEqual([
      'survey',
    ]);
  });

  it('places the robot-bound demo chain even with an additional camera node', () => {
    const paths = [...forwardDemoPaths, ...statusDemoPaths];
    const layout = demoNodePositions([...paths, 'eos/primary/hardware/camera/front']);
    expect(layout['eos/primary/dispatcher/parts/control']).toEqual({ x: 1070, y: 90 });
    expect(layout['eos/primary/hardware/camera/front']).toBeUndefined();
  });

  it('preserves displayed coordinates when another node is inserted', () => {
    expect(preserveNodePositions(['b', 'c', 'd'], { c: { x: 17, y: 29 } })).toEqual({
      b: { x: 50, y: 50 },
      c: { x: 17, y: 29 },
      d: { x: 710, y: 50 },
    });
  });

  it('retains measured node sizes across selection rerenders', () => {
    const measured = applyNodeDimensions({}, [
      { id: 'first', type: 'dimensions', dimensions: { width: 140, height: 80 } },
    ]);
    expect(measured).toEqual({ first: { width: 140, height: 80 } });
    expect(applyNodeDimensions(measured, [{ id: 'first', type: 'select', selected: true }])).toBe(
      measured,
    );
    expect(
      applyNodeDimensions(measured, [
        { id: 'second', type: 'dimensions', dimensions: { width: 0, height: 0 } },
      ]),
    ).toBe(measured);
  });

  it('lays out command nodes and the independent status pool', () => {
    const layout = demoNodePositions([...forwardDemoPaths, ...statusDemoPaths]);
    expect(layout[forwardDemoPaths[0]]).toEqual({ x: 50, y: 90 });
    expect(layout[forwardDemoPaths[4]]).toEqual({ x: 1410, y: 90 });
    expect(layout[statusDemoPaths[0]]).toEqual({ x: 1750, y: 490 });
    expect(layout[statusDemoPaths[1]]).toEqual({ x: 2090, y: 490 });
    expect(demoNodePositions([...forwardDemoPaths, statusDemoPaths[0]])).toEqual({});
  });

  it('adds and removes nodes from rectangle selection without changing positions', () => {
    expect(
      applyNodeSelection(
        ['first'],
        [
          { id: 'second', type: 'select', selected: true },
          { id: 'first', type: 'select', selected: false },
        ],
      ),
    ).toEqual(['second']);
    expect(
      applyNodeSelection(
        ['second'],
        [{ id: 'second', type: 'position', position: { x: 4, y: 8 }, dragging: false }],
      ),
    ).toEqual(['second']);
  });

  it('removes several selected nodes in one graph edit', () => {
    const current: NodeGraph = {
      ...graph('alpha'),
      eos_instances: { primary: {} },
      cores: {
        'eos/primary': {
          layers: {
            hardware: {
              groups: {
                camera: {
                  nodes: {
                    first: {
                      id: 'first',
                      node_type: 'eos.hardware.camera.device@v0.2',
                      label: 'First',
                      description: '',
                      settings: {},
                    },
                    second: {
                      id: 'second',
                      node_type: 'eos.hardware.camera.device@v0.2',
                      label: 'Second',
                      description: '',
                      settings: {},
                    },
                  },
                },
              },
            },
          },
        },
      },
    };
    const paths = ['eos/primary/hardware/camera/first', 'eos/primary/hardware/camera/second'];
    const result = removeSelectedNodes(current, paths);
    expect(result.cores).toEqual({ 'eos/primary': { layers: {} } });
  });
});

it('persists displayed positions and mirrors only for nodes in the saved graph', () => {
  const current = declaredDemoGraph();
  const path = forwardDemoPaths[0];
  const layout = persistedGraphLayout(
    current,
    { [path]: { x: -25, y: 85 }, removed: { x: 1, y: 2 } },
    { [path]: true, removed: false },
    {},
    [],
    { [path]: { input: ['status', 'start'] }, removed: { output: ['out'] } },
  );
  expect(layout.positions[path]).toEqual({ x: -25, y: 85 });
  expect(layout.positions[forwardDemoPaths[4]]).toEqual({ x: 1410, y: 90 });
  expect(layout.positions.removed).toBeUndefined();
  expect(layout.mirrors).toEqual({ [path]: true });
  expect(layout.port_order).toEqual({ [path]: { input: ['status', 'start'] } });
});

it('reads geometry from the graph layout document', () => {
  const layout = {
    schema_version: '0.1.0' as const,
    positions: { node: { x: 40, y: 80 }, 'passage:pool:sample': { x: -40, y: 20 } },
    mirrors: { node: true },
  };
  expect(restoredGraphLayout({ revision: 'saved', layout })).toEqual({
    positions: layout.positions,
    mirrors: layout.mirrors,
  });
});

describe('canvas marquee in screen coordinates', () => {
  const viewport = { left: 40, top: 80, right: 740, bottom: 490 };
  it('clips reversed drags and excludes cards beyond the visible canvas', () => {
    const box = selectionBox(viewport, 630, 350, -80, 5)!;
    expect(box).toEqual({ left: 40, top: 80, right: 630, bottom: 350 });
    expect(intersectsSelection(box, { left: -5, top: 92, right: 40, bottom: 100 })).toBe(false);
    expect(intersectsSelection(box, { left: -5, top: 92, right: 40.5, bottom: 100 })).toBe(true);
    expect(intersectsSelection(box, { left: 60, top: 92, right: 60, bottom: 110 })).toBe(false);
  });
  it('ignores tiny and flat drags and clamps a release past the bottom right', () => {
    expect(selectionBox(viewport, 100, 120, 102, 122)).toBeNull();
    expect(selectionBox(viewport, 100, 120, 100, 500)).toBeNull();
    expect(selectionBox(viewport, 100, 120, 920, 700)).toEqual({
      left: 100,
      top: 120,
      right: 740,
      bottom: 490,
    });
  });
});
