import { describe, expect, it, vi } from 'vitest';
import type { Edge, Node } from 'reactflow';
import { projectGraphPlane } from '@/components/isos/graph/GraphPlanes';
import { passageProfiles } from '../../../fixtures/passage-profiles';
import { GRAPH_GRID } from '@/components/isos/graph/graph-canvas-state';

describe('graph planes', () => {
  const source: Node = { id: 'source', position: { x: 50, y: 50 }, data: {} };
  const target: Node = { id: 'target', position: { x: 400, y: 55 }, data: {} };
  const edge: Edge = {
    id: 'data',
    source: source.id,
    sourceHandle: 'out:sample',
    target: target.id,
    targetHandle: 'in:sample',
    data: { dataType: 'sample@v1' },
  };

  it('opens existing graphs on Main with Memory and Pool empty', () => {
    expect(
      projectGraphPlane([source, target], [edge], {}, 'main', 'en', { profiles: passageProfiles }),
    ).toEqual({
      nodes: [source, target],
      edges: [edge],
    });
    for (const plane of ['memory', 'pool'] as const) {
      expect(
        projectGraphPlane([source, target], [edge], {}, plane, 'en', { profiles: passageProfiles }),
      ).toEqual({
        nodes: [],
        edges: [],
      });
    }
  });

  it('matches wire numbers across planes even when each plane sees different wires', () => {
    const pool = { ...target, id: 'pool' };
    const planes = { target: 'memory', pool: 'pool' };
    const wires = [
      { ...edge, id: 'local', target: source.id },
      edge,
      { ...edge, id: 'read', target: pool.id, data: { poolRead: true } },
    ];
    const labels = (plane: string) =>
      projectGraphPlane([source, target, pool], wires, planes, plane, 'en', { profiles: [] })
        .nodes.filter((node) => node.data.passage)
        .map((node) => node.data.entry.node.label);
    expect(labels('main')).toEqual(['Memory #1', 'Pool #2']);
    expect(labels('memory')).toEqual(['Main #1']);
    expect(labels('pool')).toEqual(['Main #2']);
  });

  it('keeps pin cards and their positions when the node library is loading', () => {
    const pin = 'passage:main:data';
    const projected = projectGraphPlane(
      [source, target],
      [edge],
      { target: 'pool' },
      'main',
      'en',
      {
        profiles: [],
        positions: { [pin]: { x: 120, y: -40 } },
      },
    );
    expect(projected.nodes[1]).toMatchObject({
      id: pin,
      type: 'profile',
      position: { x: 120, y: -40 },
      connectable: false,
      data: { entry: { node: { node_type: 'isos.system.transfer.pin_in@v0.2' } } },
    });
  });

  it('pairs typed passage ports across Main and Pool without moving EOS pool nodes to Main', () => {
    const poolReader = { ...target, id: 'eos/primary/pool/vision/read' };
    const wire = { ...edge, target: poolReader.id };
    const planes = { [poolReader.id]: 'main' } as const;
    const main = projectGraphPlane([source, poolReader], [wire], planes, 'main', 'en', {
      profiles: passageProfiles,
    });
    const pin = 'passage:pool:data';
    const jump = vi.fn();
    const pool = projectGraphPlane([source, poolReader], [wire], planes, 'pool', 'en', {
      profiles: passageProfiles,
      positions: { [pin]: { x: 120, y: -40 } },
      selected: [pin],
      jump,
    });

    expect(main.nodes[0]).toBe(source);
    expect(pool.nodes[0]).toBe(poolReader);
    expect(main.edges).toEqual([
      { ...wire, target: 'passage:main:data', targetHandle: 'in:passage' },
    ]);
    expect(pool.edges).toEqual([
      { ...wire, source: 'passage:pool:data', sourceHandle: 'out:passage' },
    ]);
    expect(main.nodes[1].data).toMatchObject({
      entry: {
        node: { node_type: passageProfiles[0].id, label: 'Pool #1' },
        definition: { inputs: [{ data_type: 'sample@v1' }], outputs: [] },
      },
    });
    expect(pool.nodes[1]).toMatchObject({ position: { x: 120, y: -40 }, selected: true });
    pool.nodes[1].data.passage.jump();
    expect(jump).toHaveBeenCalledWith('source', 'main');
    expect(pool.nodes[1].data).toMatchObject({
      entry: {
        node: { node_type: passageProfiles[1].id, label: 'Main #1' },
        definition: { inputs: [], outputs: [{ data_type: 'sample@v1' }] },
      },
    });
    for (const passage of [main.nodes[1], pool.nodes[1]]) {
      expect(passage).toMatchObject({
        type: 'profile',
        draggable: true,
        selectable: true,
        connectable: true,
        data: { passage: { port: { data_type: 'sample@v1' } } },
      });
      expect(passage.position.x % GRAPH_GRID[0]).toBe(0);
      expect(Math.abs(passage.position.y % GRAPH_GRID[1])).toBe(0);
    }
  });
});
