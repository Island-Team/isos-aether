import { describe, expect, it } from 'vitest';
import type { NodeGraph, NodeTypeDefinition } from '@/services/isos/node-graph';
import {
  addNode,
  addableTypes,
  admittedConnection,
  bindPrimitiveTarget,
  canonicalNodePath,
  connectNodes,
  disconnectInput,
  graphNodes,
  inputSources,
  nextNodeId,
  nodePath,
  packageGraphDraft,
  removeNode,
  removedNodePaths,
  renameNode,
  setDispatcherParts,
  updateNode,
} from '@/components/isos/node-graph-edits';

it('keeps legacy types for graph resolution but hides them from new additions', () => {
  const current = { ...camera, id: 'isos.ui.workbench.health@v0.2' };
  const legacy = { ...camera, id: 'isos.ui.workbench.panel@v0.2', deprecated: true };
  expect(addableTypes([legacy, current])).toEqual([current]);
});

describe('robot-bound dispatcher editing', () => {
  const contract = { owner: 'isos', id: 'joint_position_command@v0.2', version: '1.0' };
  const partDispatcher: NodeTypeDefinition = {
    id: 'eos.dispatcher.parts.control_event@v0.2',
    core: 'eos',
    layer: 'dispatcher',
    group: 'parts',
    kind: 'software',
    lifecycle: 'internal',
    capabilities: [],
    settings: [],
    inputs: [],
    outputs: [],
  };
  const hardware: NodeTypeDefinition = {
    id: 'eos.hardware.mock.arm@v0.2',
    core: 'eos',
    layer: 'hardware',
    group: 'mock',
    kind: 'manipulator',
    lifecycle: 'adapter',
    capabilities: [],
    settings: [],
    inputs: [
      {
        name: 'command',
        data_type: 'joint_position_command@v0.2',
        data_class: 'command',
        transport: 'in_process',
        delivery_mode: 'event',
        contract,
        required: true,
      },
    ],
    outputs: [],
  };
  const producer: NodeTypeDefinition = {
    id: 'eos.skill.demo.joint_position@v0.2',
    core: 'eos',
    layer: 'skill',
    group: 'demo',
    kind: 'software',
    lifecycle: 'internal',
    capabilities: [],
    settings: [],
    inputs: [],
    outputs: [{ ...hardware.inputs[0], name: 'command' }],
  };
  const graph = (): NodeGraph => ({
    version: '0.2.2',
    robot: { id: 'r1', name: 'R1' },
    eos_instances: { a: {}, b: {} },
    cores: { isos: { layers: {} }, ei: { layers: {} } },
  });

  it('adds nodes to the selected instance and exposes named ports from the exact hardware command input', () => {
    let draft = addNode(
      addNode(addNode(graph(), partDispatcher, 'control', 'a'), hardware, 'arm', 'a'),
      producer,
      'command',
      'a',
    );
    const dispatcherPath = nodePath(partDispatcher, 'control', 'a');
    const hardwarePath = nodePath(hardware, 'arm', 'a');
    draft = setDispatcherParts(draft, dispatcherPath, [
      { port: 'left_arm', hardware_node: hardwarePath, hardware_input: 'command' },
    ]);
    const entries = graphNodes(draft, [partDispatcher, hardware, producer]);
    expect(entries.find((entry) => entry.path === dispatcherPath)?.definition?.inputs).toEqual([
      { ...hardware.inputs[0], name: 'left_arm', required: false },
    ]);
    expect(entries.find((entry) => entry.path === dispatcherPath)?.definition?.outputs).toEqual([
      { ...hardware.inputs[0], name: 'left_arm', required: false },
    ]);
    expect(entries.find((entry) => entry.path === hardwarePath)?.node.inputs?.command).toEqual({
      node: dispatcherPath,
      output: 'left_arm',
    });
    draft = connectNodes(
      draft,
      [partDispatcher, hardware, producer],
      nodePath(producer, 'command', 'a'),
      'command',
      dispatcherPath,
      'left_arm',
    );
    expect(
      entries.find((entry) => entry.path === dispatcherPath)?.node.inputs?.left_arm,
    ).toBeUndefined();
    expect(
      graphNodes(draft, []).find((entry) => entry.path === dispatcherPath)?.node.inputs?.left_arm,
    ).toEqual({ node: nodePath(producer, 'command', 'a'), output: 'command' });
    const renamed = setDispatcherParts(draft, dispatcherPath, [
      { port: 'arm', hardware_node: hardwarePath, hardware_input: 'command' },
    ]);
    expect(
      graphNodes(renamed, []).find((entry) => entry.path === dispatcherPath)?.node.inputs?.arm,
    ).toEqual({ node: nodePath(producer, 'command', 'a'), output: 'command' });
    expect(
      graphNodes(renamed, []).find((entry) => entry.path === hardwarePath)?.node.inputs?.command,
    ).toEqual({ node: dispatcherPath, output: 'arm' });
  });

  it('keeps same local node IDs separate across EOS instances', () => {
    const draft = addNode(addNode(graph(), hardware, 'arm', 'a'), hardware, 'arm', 'b');
    expect(graphNodes(draft, [hardware]).map((entry) => entry.path)).toEqual([
      'eos/a/hardware/mock/arm',
      'eos/b/hardware/mock/arm',
    ]);
  });

  it('retains static request and receipt ports and the carrier edge when editing hardware bindings', () => {
    const request = {
      name: 'request',
      data_type: 'robot_command@v0.2',
      transport: 'in_process',
      delivery_mode: 'event' as const,
      contract: { owner: 'eos', id: 'robot_command@v0.2', version: '0.2' },
      required: false,
    };
    const receipt = {
      name: 'receipt',
      data_type: 'command_receipt@v0.2',
      transport: 'unix_socket',
      delivery_mode: 'event' as const,
      contract: { owner: 'eos', id: 'command_receipt@v0.2', version: '0.2' },
      required: false,
    };
    const control = { ...partDispatcher, inputs: [request], outputs: [receipt] };
    const ingress = {
      ...producer,
      id: 'eos.interface.ingress.command_event@v0.2',
      layer: 'interface',
      group: 'ingress',
      outputs: [{ ...request, name: 'command' }],
    };
    const types = [control, ingress, hardware];
    const dispatcherPath = nodePath(control, 'control', 'a');
    const hardwarePath = nodePath(hardware, 'arm', 'a');
    const ingressPath = nodePath(ingress, 'command', 'a');
    let draft = addNode(
      addNode(addNode(graph(), control, 'control', 'a'), hardware, 'arm', 'a'),
      ingress,
      'command',
      'a',
    );
    draft = setDispatcherParts(
      draft,
      dispatcherPath,
      [{ port: 'left_arm', hardware_node: hardwarePath, hardware_input: 'command' }],
      types,
    );
    const definition = graphNodes(draft, types).find(
      (entry) => entry.path === dispatcherPath,
    )!.definition!;
    expect(definition.inputs.map((port) => port.name)).toEqual(['request', 'left_arm']);
    expect(definition.outputs.map((port) => port.name)).toEqual(['receipt', 'left_arm']);
    draft = connectNodes(draft, types, ingressPath, 'command', dispatcherPath, 'request');
    const renamed = setDispatcherParts(
      draft,
      dispatcherPath,
      [{ port: 'arm', hardware_node: hardwarePath, hardware_input: 'command' }],
      types,
    );
    expect(
      graphNodes(renamed, types).find((entry) => entry.path === dispatcherPath)?.node.inputs
        ?.request,
    ).toEqual({ node: ingressPath, output: 'command' });
    for (const port of ['request', 'receipt'])
      expect(() =>
        setDispatcherParts(
          draft,
          dispatcherPath,
          [{ port, hardware_node: hardwarePath, hardware_input: 'command' }],
          types,
        ),
      ).toThrow('reserved');
    const wrong = {
      ...ingress,
      outputs: [{ ...request, name: 'command', data_type: 'text_message@v0.1' }],
    };
    expect(() =>
      connectNodes(
        disconnectInput(draft, dispatcherPath, 'request'),
        [control, wrong, hardware],
        ingressPath,
        'command',
        dispatcherPath,
        'request',
      ),
    ).toThrow('same data type');
  });
});

const movementContract = { owner: 'eos', id: 'base-movement', version: '1.0' };
const dispatcher: NodeTypeDefinition = {
  id: 'isos.eos_dispatcher.control@v0.2',
  core: 'isos',
  layer: 'eos_dispatcher',
  group: 'control',
  kind: 'software',
  lifecycle: 'internal',
  capabilities: ['admission'],
  settings: [],
  inputs: [],
  outputs: [
    {
      name: 'base_command',
      data_type: 'base_movement',
      transport: 'in_process',
      contract: movementContract,
      required: false,
    },
  ],
};
const base: NodeTypeDefinition = {
  id: 'isos.eos_hardware.base@v0.2',
  core: 'isos',
  layer: 'eos_hardware',
  group: 'base',
  kind: 'base',
  lifecycle: 'adapter',
  capabilities: ['body_velocity'],
  settings: [],
  inputs: [
    {
      name: 'command',
      data_type: 'base_movement',
      transport: 'in_process',
      contract: movementContract,
      required: true,
    },
  ],
  outputs: [{ name: 'status', data_type: 'status', required: false }],
};
const camera: NodeTypeDefinition = {
  id: 'isos.eos_hardware.camera@v0.2',
  core: 'isos',
  layer: 'eos_hardware',
  group: 'camera',
  kind: 'camera',
  lifecycle: 'adapter',
  capabilities: ['rgb8', 'aligned_depth_u16'],
  settings: [],
  inputs: [],
  outputs: [{ name: 'frame', data_type: 'camera_frame', required: false }],
};
const empty = (): NodeGraph => ({
  version: '0.2.2',
  robot: { id: 'robot', name: 'Robot' },
  eos_instances: { primary: {} },
  cores: {},
});

it('automatically provisions an EOS instance on the first EOS node and preserves an existing instance name', () => {
  const softwareGraph = { ...empty(), eos_instances: {} };
  const first = addNode(softwareGraph, { ...camera, core: 'eos' }, 'front');
  expect(first.eos_instances).toEqual({ primary: {} });
  expect(Object.keys(first.cores)).toEqual(['eos/primary']);
  const existing = addNode(
    { ...softwareGraph, eos_instances: { simulator: {} } },
    { ...camera, core: 'eos' },
    'front',
  );
  expect(existing.eos_instances).toEqual({ simulator: {} });
  expect(Object.keys(existing.cores)).toEqual(['eos/simulator']);
});

describe('current node graph edits', () => {
  it('starts a package graph without carrying over the mock-arm demo', () => {
    const starter = addNode(empty(), camera, 'front');
    const draft = packageGraphDraft(starter);
    expect(draft.version).toBe(starter.version);
    expect(draft.robot).toEqual(starter.robot);
    expect(draft.cores.isos.layers).toEqual({});
    expect(graphNodes(draft, [])).toEqual([]);
    expect(graphNodes(starter, [])).toHaveLength(1);
  });
  it('detects a package preview that removes an existing node', () => {
    const graph = addNode(empty(), camera, 'front');
    expect(removedNodePaths(graph, addNode(graph, camera, 'rear'))).toEqual([]);
    expect(removedNodePaths(graph, empty())).toEqual(['isos/eos_hardware/camera/front']);
  });
  it('uses the final node type and next free index as the default ID', () => {
    const first = nextNodeId(empty(), camera);
    expect(first).toBe('camera_1');
    const graph = addNode(empty(), camera, first);
    expect(nextNodeId(graph, camera)).toBe('camera_2');
    expect(graphNodes(addNode(graph, camera, 'camera_2'), [camera])).toHaveLength(2);
  });
  it('chooses separate arm IDs for hardware from different packages', () => {
    const arm: NodeTypeDefinition = {
      ...camera,
      id: 'eos.hardware.manipulator.arm@v0.2',
      core: 'eos',
      layer: 'hardware',
      group: 'manipulator',
      kind: 'manipulator',
      lifecycle: 'adapter',
      package: { id: 'vendor/first', version: '1.0.0' },
    };
    const first = nextNodeId(empty(), arm);
    expect(first).toBe('arm-0');
    const graph = addNode(empty(), arm, first);
    expect(nextNodeId(graph, { ...arm, package: { id: 'vendor/second', version: '1.0.0' } })).toBe(
      'arm-1',
    );
    expect(graphNodes(graph, [arm])[0].node.adapter).toBeUndefined();
  });
  it('places an instance under its registered core, layer and group', () => {
    const graph = addNode(empty(), camera, 'front');
    const entry = graphNodes(graph, [camera])[0];
    expect(entry.path).toBe('isos/eos_hardware/camera/front');
    expect(canonicalNodePath('cores/isos/layers/eos_hardware/groups/camera/nodes/front')).toBe(
      entry.path,
    );
    expect(entry.node.node_type).toBe('isos.eos_hardware.camera@v0.2');
    expect(entry.node.capabilities).toBeUndefined();
    expect(entry.node.movement).toBeUndefined();
  });
  it('resolves duplicate type IDs by the complete catalog placement', () => {
    const other = { ...camera, group: 'inspection', description: 'Other placement' };
    const graph = addNode(addNode(empty(), camera, 'front'), other, 'second');
    const entries = graphNodes(graph, [other, camera]);
    expect(
      entries.find((entry) => entry.path === 'isos/eos_hardware/camera/front')?.definition,
    ).toBe(camera);
    expect(
      entries.find((entry) => entry.path === 'isos/eos_hardware/inspection/second')?.definition,
    ).toBe(other);
    expect(graphNodes(graph, [camera])[1].definition).toBeUndefined();
  });
  it('preserves the exact package pin when equal type IDs share a placement', () => {
    const first = { ...camera, package: { id: 'one/robot', version: '0.2.1' } };
    const second = { ...camera, package: { id: 'two/robot', version: '0.2.1' } };
    const graph = addNode(empty(), second, 'front');
    const entry = graphNodes(graph, [first, second])[0];
    expect(entry.node.package).toEqual(second.package);
    expect(entry.definition).toBe(second);
  });
  it('does not invent hardware values for a new target type', () => {
    const target = { ...base, id: 'isos.eos_hardware.base@v0.2' };
    const node = graphNodes(addNode(empty(), target, 'new-base'), [target])[0].node;
    expect(node.adapter).toBeUndefined();
    expect(node.movement).toBeUndefined();
    expect(node.observation).toBeUndefined();
    expect(node.settings).toBeUndefined();
    expect(node.capabilities).toBeUndefined();
  });

  it('connects only matching typed ports and admits one source per input', () => {
    const graph = addNode(addNode(empty(), dispatcher, 'control'), base, 'drive');
    const source = nodePath(dispatcher, 'control');
    const target = nodePath(base, 'drive');
    expect(() =>
      connectNodes(graph, [dispatcher, base], source, 'missing', target, 'command'),
    ).toThrow('same data type');
    const connected = connectNodes(
      graph,
      [dispatcher, base],
      source,
      'base_command',
      target,
      'command',
    );
    expect(
      graphNodes(connected, [dispatcher, base]).find((entry) => entry.path === target)?.node.inputs
        ?.command,
    ).toEqual({ node: source, output: 'base_command' });
    expect(() =>
      connectNodes(connected, [dispatcher, base], source, 'base_command', target, 'command'),
    ).toThrow('already has a provider');
    expect(
      graphNodes(disconnectInput(connected, target, 'command'), [dispatcher, base]).find(
        (entry) => entry.path === target,
      )?.node.inputs,
    ).toEqual({});
  });

  it('rejects transport and delivery mismatches before changing the draft', () => {
    const producer = {
      ...dispatcher,
      outputs: [
        {
          name: 'state',
          data_type: 'key_state',
          required: false,
          transport: 'http',
          delivery_mode: 'event',
        },
      ],
    };
    const consumer = {
      ...base,
      inputs: [
        {
          name: 'state',
          data_type: 'key_state',
          required: true,
          transport: 'unix_socket',
          delivery_mode: 'event',
        },
      ],
    };
    const graph = addNode(addNode(empty(), producer, 'keyboard'), consumer, 'gateway');
    expect(() =>
      connectNodes(
        graph,
        [producer, consumer],
        nodePath(producer, 'keyboard'),
        'state',
        nodePath(consumer, 'gateway'),
        'state',
      ),
    ).toThrow('same transport');
    const sameTransport = {
      ...consumer,
      inputs: [{ ...consumer.inputs[0], transport: 'http', delivery_mode: 'request' }],
    };
    expect(() =>
      connectNodes(
        graph,
        [producer, sameTransport],
        nodePath(producer, 'keyboard'),
        'state',
        nodePath(consumer, 'gateway'),
        'state',
      ),
    ).toThrow('same delivery');
    expect(
      graphNodes(graph, []).find((entry) => entry.path === nodePath(consumer, 'gateway'))?.node
        .inputs,
    ).toBeUndefined();
  });

  it('requires an exact owner-admitted output and rejects design-only routes', () => {
    const source = 'isos/ui/source/front',
      target = 'ei/bridge/sink/preview';
    const edge = {
      path: '/inputs/frame',
      source,
      output: 'frame',
      target,
      input: 'frame',
      route_class: 'owner_bridge',
      fixed: false,
      routed: true,
      qos_eligible: false,
      priority: 0,
      data_type: 'camera_frame',
      transport: 'http',
    };
    expect(admittedConnection({ allowed: true, edge }, source, 'frame', target, 'frame')).toBe(
      true,
    );
    expect(admittedConnection({ allowed: true, edge }, source, 'other', target, 'frame')).toBe(
      false,
    );
    expect(
      admittedConnection(
        { allowed: true, edge: { ...edge, route_class: 'design_only' } },
        source,
        'frame',
        target,
        'frame',
      ),
    ).toBe(false);
    expect(
      admittedConnection(
        { allowed: false, edge, diagnostic: { path: '/inputs/frame', message: 'Rejected' } },
        source,
        'frame',
        target,
        'frame',
      ),
    ).toBe(false);
  });

  it('rewrites canonical references on rename and removes inbound connections on delete', () => {
    const initial = addNode(addNode(empty(), dispatcher, 'control'), base, 'drive');
    const source = nodePath(dispatcher, 'control');
    const target = nodePath(base, 'drive');
    const connected = connectNodes(
      initial,
      [dispatcher, base],
      source,
      'base_command',
      target,
      'command',
    );
    const renamed = renameNode(connected, source, 'admission');
    const newSource = nodePath(dispatcher, 'admission');
    expect(
      graphNodes(renamed, [dispatcher, base]).find((entry) => entry.path === target)?.node.inputs
        ?.command &&
        inputSources(
          graphNodes(renamed, [dispatcher, base]).find((entry) => entry.path === target)!.node
            .inputs!.command,
        )[0].node,
    ).toBe(newSource);
    const removed = removeNode(renamed, newSource);
    expect(
      graphNodes(removed, [dispatcher, base]).find((entry) => entry.path === target)?.node.inputs,
    ).toEqual({});
    expect(connected).toEqual(
      connectNodes(initial, [dispatcher, base], source, 'base_command', target, 'command'),
    );
  });
  it('preserves service bindings through edits and rewrites optional provider paths', () => {
    const serviceType: NodeTypeDefinition = {
      ...dispatcher,
      service_inputs: {
        eos: {
          owner: 'eos',
          service: 'dispatcher',
          version: 'v0.2',
          protocol: 'grpc',
          carrier: 'tcp',
          required: true,
        },
      },
    };
    const provider = nodePath(dispatcher, 'provider');
    const consumer = nodePath(serviceType, 'consumer');
    let graph = addNode(addNode(empty(), dispatcher, 'provider'), serviceType, 'consumer');
    graph = updateNode(graph, consumer, {
      service_bindings: {
        eos: { owner: 'eos', service: 'dispatcher', version: 'v0.2', node: provider },
      },
    });
    expect(
      graphNodes(graph, [serviceType]).find((entry) => entry.path === consumer)?.node
        .service_bindings?.eos.node,
    ).toBe(provider);
    graph = renameNode(graph, provider, 'renamed');
    expect(
      graphNodes(graph, [serviceType]).find((entry) => entry.path === consumer)?.node
        .service_bindings?.eos.node,
    ).toBe(nodePath(dispatcher, 'renamed'));
    graph = removeNode(graph, nodePath(dispatcher, 'renamed'));
    expect(
      graphNodes(graph, [serviceType]).find((entry) => entry.path === consumer)?.node
        .service_bindings,
    ).toEqual({});
  });
  it('supports multiple primitive bindings and rewires one target at a time', () => {
    const binding: NodeTypeDefinition = {
      ...dispatcher,
      id: 'isos.eos_dispatcher.primitive_base@v0.2',
      group: 'base',
      outputs: [
        {
          name: 'command',
          data_type: 'base_movement',
          transport: 'in_process',
          contract: movementContract,
          required: false,
        },
      ],
    };
    const multiBase: NodeTypeDefinition = {
      ...base,
      inputs: [
        {
          name: 'command',
          data_type: 'base_movement',
          transport: 'in_process',
          contract: movementContract,
          required: true,
          cardinality: 'many',
        },
      ],
    };
    let graph = addNode(
      addNode(addNode(addNode(empty(), binding, 'first'), binding, 'second'), multiBase, 'drive'),
      multiBase,
      'other',
    );
    const first = nodePath(binding, 'first'),
      second = nodePath(binding, 'second'),
      drive = nodePath(base, 'drive'),
      other = nodePath(base, 'other');
    graph = bindPrimitiveTarget(graph, [binding, multiBase], first, drive);
    graph = bindPrimitiveTarget(graph, [binding, multiBase], second, drive);
    expect(
      inputSources(
        graphNodes(graph, []).find((entry) => entry.path === drive)!.node.inputs!.command,
      ),
    ).toHaveLength(2);
    graph = bindPrimitiveTarget(graph, [binding, multiBase], first, other);
    expect(
      inputSources(
        graphNodes(graph, []).find((entry) => entry.path === drive)!.node.inputs!.command,
      ),
    ).toEqual([{ node: second, output: 'command' }]);
    expect(
      inputSources(
        graphNodes(graph, []).find((entry) => entry.path === other)!.node.inputs!.command,
      ),
    ).toEqual([{ node: first, output: 'command' }]);
  });
});
