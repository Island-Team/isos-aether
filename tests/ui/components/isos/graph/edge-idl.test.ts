import { describe, expect, it } from 'vitest';
import { edgeContracts, edgeInputDiagnostics } from '@/components/isos/graph/edge-editing';
import type { DataTypeDefinition } from '@/services/isos/node-graph';
import type { GraphNode } from '@/components/isos/graph/node-graph-edits';

const descriptors: DataTypeDefinition[] = ['camera_frame', 'vision_frame'].map((id) => ({
  id,
  version: '2.0.0',
  purpose: id,
  media_type: 'application/json',
  codec: 'json',
  schema: { type: 'object' },
  max_payload_bytes: 1000,
}));
const entries: GraphNode[] = [
  {
    path: 'source',
    node: { id: 'source', node_type: 'isos.eos_hardware.camera@v0.2', label: '', description: '' },
    definition: {
      id: 'isos.eos_hardware.camera@v0.2',
      core: 'isos',
      layer: 'eos_hardware',
      group: 'driver',
      kind: 'camera',
      lifecycle: 'adapter',
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [{ name: 'frame', data_type: 'camera_frame', required: true }],
    },
  },
  {
    path: 'target',
    node: { id: 'target', node_type: 'isos.eos_interface.gate@v0.2', label: '', description: '' },
    definition: {
      id: 'isos.eos_interface.gate@v0.2',
      core: 'isos',
      layer: 'eos_interface',
      group: 'gate',
      kind: 'software',
      lifecycle: 'internal',
      capabilities: [],
      settings: [],
      inputs: [{ name: 'frame', data_type: 'vision_frame', required: true }],
      outputs: [],
    },
  },
];

describe('edge IDL resolution', () => {
  it('shows both declared payload types when endpoints differ', () => {
    expect(
      edgeContracts(
        entries,
        { source: 'source', target: 'target', outputPort: 'frame', inputPort: 'frame' },
        descriptors,
      ),
    ).toMatchObject({
      sourceType: 'camera_frame',
      targetType: 'vision_frame',
      sourceIdl: descriptors[0],
      targetIdl: descriptors[1],
    });
  });
  it('keeps missing endpoint descriptors explicit', () => {
    expect(
      edgeContracts(
        entries,
        {
          source: 'source',
          target: 'target',
          outputPort: 'frame',
          inputPort: 'missing',
        },
        descriptors,
      ),
    ).toMatchObject({ sourceType: 'camera_frame', targetType: '' });
  });
});

describe('edge input diagnostics', () => {
  it('selects only diagnostics for the destination input, including slash and dot paths', () => {
    const target = 'isos/eos_interface/gate/front';
    const diagnostics = [
      {
        path: '/nodes/isos~1eos_interface~1gate~1front/inputs/frame',
        code: 'type_mismatch',
        message: 'Frame type mismatch',
      },
      {
        path: 'cores.isos.layers.eos_interface.groups.gate.nodes.front.inputs.other',
        message: 'Other input',
      },
      {
        path: 'cores.isos.layers.eos_interface.groups.gate.nodes.other.inputs.frame',
        message: 'Other node',
      },
    ];
    expect(
      edgeInputDiagnostics({ source: 'camera', target, inputPort: 'frame' }, diagnostics),
    ).toEqual([diagnostics[0]]);
    expect(
      edgeInputDiagnostics({ source: 'camera', target, inputPort: null }, diagnostics),
    ).toEqual([]);
  });
  it('keeps two source indices and similarly named ports distinct', () => {
    const target = 'isos/eos_interface/gate/front';
    const pointer = '/cores/isos/layers/eos_interface/groups/gate/nodes/front';
    const diagnostics = [
      { path: `${pointer}/inputs/frame/0`, message: 'First source rejected' },
      { path: `${pointer}/inputs/frame/1`, message: 'Second source rejected' },
      { path: `${pointer}/inputs/frame_extra/1`, message: 'Other port' },
      { path: `${pointer}/inputs/frame`, message: 'Whole port' },
      { path: `${pointer}2/inputs/frame/1`, message: 'Other node' },
    ];
    expect(
      edgeInputDiagnostics(
        {
          source: 'camera_a',
          target,
          inputPort: 'frame',
          inputIndex: 0,
          inputCount: 2,
        },
        diagnostics,
      ),
    ).toEqual([diagnostics[0], diagnostics[3]]);
    expect(
      edgeInputDiagnostics(
        {
          source: 'camera_b',
          target,
          inputPort: 'frame',
          inputIndex: 1,
          inputCount: 2,
        },
        diagnostics,
      ),
    ).toEqual([diagnostics[1], diagnostics[3]]);
  });
  it('matches a flat node input diagnostic', () => {
    const target = 'eos/primary/dispatcher/parts/control';
    const diagnostic = {
      path: '/nodes/eos~1primary~1dispatcher~1parts~1control/inputs/left_arm',
      message: 'Part input rejected',
    };
    expect(
      edgeInputDiagnostics({ source: 'skill', target, inputPort: 'left_arm' }, [diagnostic]),
    ).toEqual([diagnostic]);
  });
});
