import { describe, expect, it } from 'vitest';
import type { NodeGraph } from '@/services/isos/node-graph';
import { edgeSource, parsePriority, updateEdgeQos } from '@/components/isos/graph/edge-editing';

const target = 'isos/ui/monitor/front';
const graph: NodeGraph = {
  version: '0.2.2',
  robot: { id: 'r', name: 'r' },
  future: { keep: true },
  cores: {
    isos: {
      layers: {
        ui: {
          groups: {
            monitor: {
              nodes: {
                front: {
                  id: 'front',
                  label: 'front',
                  description: '',
                  node_type: 'isos.ui.monitor.camera@v0.2',
                  inputs: {
                    frame: [
                      {
                        node: 'eos/primary/hardware/camera/a',
                        output: 'frame',
                        extension: 'a',
                      },
                      {
                        node: 'eos/primary/hardware/camera/b',
                        output: 'frame',
                        extension: 'b',
                      },
                    ],
                    single: {
                      node: 'eos/primary/hardware/camera/a',
                      output: 'frame',
                      extension: 'single',
                    },
                  },
                },
              },
            },
          },
        },
      },
    },
  },
};
describe('selected edge QoS', () => {
  it('edits one source and preserves siblings, unknown fields, and omitted optional values', () => {
    const next = updateEdgeQos(graph, target, 'frame', 1, { priority: -20 });
    expect(edgeSource(next, target, 'frame', 1)?.source).toMatchObject({
      priority: -20,
      extension: 'b',
    });
    expect(edgeSource(next, target, 'frame', 0)?.source).toEqual(
      edgeSource(graph, target, 'frame', 0)?.source,
    );
    expect(edgeSource(graph, target, 'frame', 1)?.source.priority).toBeUndefined();
    expect((next as Record<string, unknown>).future).toEqual({ keep: true });
    expect(
      Array.isArray(
        updateEdgeQos(graph, target, 'single', 0, { priority: 19 }).cores.isos.layers.ui.groups
          .monitor.nodes.front.inputs?.single,
      ),
    ).toBe(false);
  });
  it('preserves authored numbers and rejects malformed input', () => {
    expect([-21, 0, 20].map((value) => parsePriority(String(value)))).toEqual([-21, 0, 20]);
    for (const value of ['1.5', '', 'Infinity']) expect(parsePriority(value)).toBeNull();
  });
});
