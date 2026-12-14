import { describe, expect, it } from 'vitest';
import type { Edge, Node } from 'reactflow';
import { projectGraphPlane } from '@/components/isos/graph/GraphPlanes';
import { GRAPH_GRID } from '@/components/isos/graph/graph-canvas-state';

describe('graph planes', () => {
  const source: Node = { id: 'source', position: { x: 50, y: 50 }, data: {} };
  const target: Node = { id: 'target', position: { x: 400, y: 55 }, data: {} };
  const edge: Edge = { id: 'data', source: source.id, sourceHandle: 'out:sample', target: target.id, targetHandle: 'in:sample' };

  it('opens existing graphs on Main with Memory and Pool empty', () => {
    expect(projectGraphPlane([source, target], [edge], {}, 'main', 'en')).toEqual({ nodes: [source, target], edges: [edge] });
    for (const plane of ['memory', 'pool'] as const) {
      expect(projectGraphPlane([source, target], [edge], {}, plane, 'en')).toEqual({ nodes: [], edges: [] });
    }
  });

  it('projects both ends of a cross-plane wire through fixed, grid-aligned vias', () => {
    const planes = { [target.id]: 'pool' } as const;
    const main = projectGraphPlane([source, target], [edge], planes, 'main', 'en');
    const pool = projectGraphPlane([source, target], [edge], planes, 'pool', 'en');

    expect(main.edges).toEqual([{ ...edge, target: 'via:main:data', targetHandle: 'via' }]);
    expect(pool.edges).toEqual([{ ...edge, source: 'via:pool:data', sourceHandle: 'via' }]);
    expect(main.nodes[1].data.caption).toBe('→ Pool');
    expect(pool.nodes[1].data.caption).toBe('Main →');
    for (const via of [main.nodes[1], pool.nodes[1]]) {
      expect(via).toMatchObject({ draggable: false, selectable: false, focusable: false, connectable: false });
      expect(via.position.x % GRAPH_GRID[0]).toBe(0);
      expect(via.position.y % GRAPH_GRID[1]).toBe(0);
    }
  });
});
