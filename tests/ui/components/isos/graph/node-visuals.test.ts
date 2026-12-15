import { describe, expect, it } from 'vitest';
import {
  dataTypeColor,
  interfaceVisual,
  portGroups,
  nodeVisualStyle,
  portFamily,
  portVisual,
  nodeSummary,
  priorityColor,
} from '@/components/isos/graph/node-visuals';
import type { NodeTypeDefinition } from '@/services/isos/node-graph';

const definition = (core: string, layer: string, group: string): NodeTypeDefinition => ({
  id: `${core}.${layer}.${group}@v0.2`,
  core,
  layer,
  group,
  kind: 'software',
  lifecycle: 'internal',
  capabilities: [],
  settings: [],
  inputs: [],
  outputs: [],
});
describe('node visual semantics', () => {
  it('groups shared requests once and keeps independent publication ports', () => {
    const port = (name: string) => ({
      name,
      data_type: 'text',
      required: false,
    });
    const base: NodeTypeDefinition = {
      ...definition('ei', 'bridge', 'command'),
      inputs: ['request', 'goal', 'other'].map(port),
      outputs: ['reply', 'result', 'progress', 'other'].map(port),
      endpoints: [
        { role: 'service', name: 'read', input: 'request', output: 'reply' },
        {
          role: 'action',
          name: 'move',
          input: 'goal',
          output: 'result',
          feedback: 'progress',
        },
        { role: 'service', name: 'shared', input: 'request', output: 'result' },
      ],
    };
    const groups = portGroups(base);
    expect(groups).toHaveLength(3);
    expect(groups[0].endpoints.map((item) => item.name)).toEqual(['read', 'shared']);
    expect(groups[0].inputs.map((item) => item.name)).toEqual(['request']);
    expect(groups[0].outputs.map((item) => item.name)).toEqual(['reply', 'result']);
    expect(groups[1].endpoints.map((item) => item.name)).toEqual(['move']);
    expect(groups[1].inputs.map((item) => item.name)).toEqual(['goal']);
    expect(groups[1].outputs.map((item) => item.name)).toEqual(['result', 'progress']);
    expect(groups[2]).toEqual({
      endpoints: [],
      inputs: [port('other')],
      outputs: [port('other')],
    });
    const wired = portGroups(base, ['result', 'result', 'unknown']);
    expect(wired[2].outputs.map((item) => item.name)).toEqual(['result', 'other']);
  });
  it('keeps transport metadata, exact type colors, and rate patterns', () => {
    const slow = {
      name: 'preview',
      data_type: 'vision_frame',
      required: false,
      transport: 'websocket',
    } as const;
    expect(portVisual(slow).className).toContain('transport--websocket');
    expect(portVisual({ ...slow, transport: 'http', delivery_mode: 'event' }).className).toContain(
      'transport--http',
    );
    expect(portVisual({ ...slow, transport: 'http', delivery_mode: 'event' }).className).toContain(
      'delivery--event',
    );
    expect(portVisual(slow).style['--port']).toBe(dataTypeColor('vision_frame'));
    expect(dataTypeColor('vision_frame')).not.toBe(dataTypeColor('camera_frame'));
    expect(interfaceVisual(slow).style['--wire']).toBe(interfaceVisual(slow, 60).style['--wire']);
    expect(interfaceVisual(slow, 10, -20).style['--wire']).toBe(priorityColor(-20));
    expect(interfaceVisual(slow, 10, 19).style['--wire']).toBe(priorityColor(19));
    expect(priorityColor(-20)).not.toBe(priorityColor(19));
    expect(interfaceVisual(slow, 10, -20).label).toContain('priority -20');
  });
  it('keeps port colors tied to typed payloads', () => {
    expect(portFamily('CameraFrame')).toBe('camera');
    expect(portFamily('BaseMovementCommand')).toBe('movement');
    expect(portFamily('HealthSample')).toBe('health');
  });
  it('uses a stable layer hue and group shade without changing port semantics', () => {
    const camera = nodeVisualStyle(definition('eos', 'hardware', 'camera'));
    const driver = nodeVisualStyle(definition('eos', 'hardware', 'base'));
    expect(camera['--node-layer']).toBe(driver['--node-layer']);
    expect(camera['--node-group-light']).not.toBe(driver['--node-group-light']);
    expect(nodeVisualStyle(definition('eos', 'hardware', 'base'))).toEqual(driver);
    expect(nodeVisualStyle(definition('ei', 'common', 'base'))['--node-layer']).not.toBe(
      driver['--node-layer'],
    );
    expect(driver['--node-group-dark']).toMatch(/^hsl\(194 /);
    expect(portFamily('CameraFrame')).toBe('camera');
  });
  it('summarizes only declared settings, exact pins, and typed connections', () => {
    const process = {
      ...definition('eos', 'process', 'backend'),
      lifecycle: 'process' as const,
      settings: [{ name: 'scene', data_type: 'string' as const, required: true }],
    };
    expect(
      nodeSummary(process, {
        id: 'sim',
        node_type: process.id,
        label: 'sim',
        description: '',
        package: { id: 'example/sim', version: '1.0.0' },
        settings: { scene: 'default', payload: 'hidden' },
      }),
    ).toEqual(['package: example/sim@1.0.0', 'scene: default']);
    const other = {
      ...definition('eos', 'hardware', 'base'),
      settings: [{ name: 'gain', data_type: 'number' as const, required: true }],
    };
    expect(
      nodeSummary(other, {
        id: 'drive',
        node_type: other.id,
        label: 'Drive',
        description: '',
        settings: { gain: 0.5, secret: 'hidden' },
        inputs: {
          command: {
            node: 'isos/eos_dispatcher/base/velocity',
            output: 'command',
          },
        },
      }),
    ).toEqual(['gain: 0.5', 'connections: 1']);
  });
});
