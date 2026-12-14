import { describe, expect, it } from 'vitest';
import type { NodeGraph, ValidatedEdge } from '@/services/isos/node-graph';
import {
  edgeSource,
  parseFrequency,
  parsePriority,
  updateEdgeQos,
  validatedSource,
} from '@/components/isos/graph/edge-qos';
import { inputSources, updateDesiredRate } from '@/components/isos/graph/node-graph-edits';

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
                      { node: 'isos/eos_hardware/camera/a', output: 'frame', extension: 'a' },
                      { node: 'isos/eos_hardware/camera/b', output: 'frame', extension: 'b' },
                    ],
                    single: {
                      node: 'isos/eos_hardware/camera/a',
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
const admitted: ValidatedEdge[] = [0, 1].map((index) => ({
  path: `/cores/isos/layers/ui/groups/monitor/nodes/front/inputs/frame/${index}`,
  source: `isos/eos_hardware/camera/${index}`,
  target,
  input: 'frame',
  route_class: 'eos_local',
  fixed: false,
  routed: true,
  qos_eligible: true,
  priority: 0,
  data_type: 'camera_frame',
  transport: 'in_process',
}));

describe('selected edge QoS', () => {
  it('matches exact IsOS source pointers for object and array shapes', () => {
    const single = { ...admitted[0], path: '/nodes/isos~1ui~1monitor~1front/inputs/single' };
    expect(validatedSource(admitted, target, 'frame', 1, true)).toBe(admitted[1]);
    expect(validatedSource(admitted, target, 'single', 0, false)).toBeUndefined();
    expect(validatedSource([...admitted, single], target, 'single', 0, false)).toBe(single);
  });
  it('matches a wrapped source in a flat EOS node', () => {
    const edge = {
      ...admitted[0],
      path: '/nodes/eos~1primary~1dispatcher~1parts~1control/inputs/left_arm/sources/0',
    };
    expect(
      validatedSource([edge], 'eos/primary/dispatcher/parts/control', 'left_arm', 0, true, true),
    ).toBe(edge);
  });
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
  it('validates nice bounds and optional finite positive cap', () => {
    expect([-20, 0, 19].map((value) => parsePriority(String(value)))).toEqual([-20, 0, 19]);
    for (const value of ['-21', '20', '1.5', '', 'Infinity'])
      expect(parsePriority(value)).toBeNull();
    expect(parseFrequency('')).toBeUndefined();
    expect(parseFrequency('0.01')).toBe(0.01);
    for (const value of ['0', '-1', 'Infinity', 'NaN']) expect(parseFrequency(value)).toBeNull();
  });
  it('wraps an input with a port range while preserving its sources and priority edits', () => {
    const ranged = updateDesiredRate(graph, target, 'frame', { min: 2, max: 24 });
    const binding = ranged.cores.isos.layers.ui.groups.monitor.nodes.front.inputs?.frame;
    expect(binding).toMatchObject({ desired_rate_hz: { min: 2, max: 24 } });
    expect(binding && inputSources(binding)).toEqual(
      inputSources(graph.cores.isos.layers.ui.groups.monitor.nodes.front.inputs!.frame),
    );
    const prioritized = updateEdgeQos(ranged, target, 'frame', 1, { priority: 5 });
    expect(prioritized.cores.isos.layers.ui.groups.monitor.nodes.front.inputs?.frame).toMatchObject(
      { desired_rate_hz: { min: 2, max: 24 } },
    );
    expect(edgeSource(prioritized, target, 'frame', 1)?.source.priority).toBe(5);
  });
});
