import { describe, expect, it } from 'vitest';
import type { NodeGraph, NodeTypeDefinition } from '@/services/isos/node-graph';
import {
  addNode,
  addableTypes,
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
} from '@/components/isos/graph/node-graph-edits';

it('keeps legacy types for graph resolution but hides them from new additions', () => {
  const legacy = {
    ...camera,
    id: 'eos.hardware.camera.legacy_device@v0.2',
    deprecated: true,
  };
  const catalog = [legacy, camera];
  expect(addableTypes(catalog)).toEqual([camera]);
  expect(graphNodes(addNode(empty(), legacy, 'front'), catalog)[0].definition).toBe(legacy);
});

describe('robot-bound dispatcher editing', () => {
  const contract = {
    owner: 'isos',
    id: 'joint_position_command@v0.2',
    version: '1.0',
  };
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
      {
        port: 'left_arm',
        hardware_node: hardwarePath,
        hardware_input: 'command',
      },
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

  it('retains static remote ports and the Mission step edge when editing hardware bindings', () => {
    const request = {
      name: 'request',
      data_type: 'robot_command@v0.2',
      transport: 'unix_socket',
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
    const step = {
      ...request,
      name: 'step',
      data_type: 'robot_step@v0.1',
      contract: { owner: 'eos', id: 'robot_step@v0.1', version: '0.1' },
    };
    const stepReceipt = {
      ...receipt,
      name: 'step_receipt',
      data_type: 'robot_step_receipt@v0.1',
      contract: { owner: 'eos', id: 'robot_step_receipt@v0.1', version: '0.1' },
    };
    const control = {
      ...partDispatcher,
      id: 'eos.dispatcher.parts.control_remote@v0.2',
      inputs: [request, step],
      outputs: [receipt, stepReceipt],
    };
    const execute = {
      ...producer,
      id: 'ei.mission.command.execute@v0.2',
      core: 'ei',
      layer: 'mission',
      group: 'command',
      outputs: [step],
    };
    const types = [control, execute, hardware];
    const dispatcherPath = nodePath(control, 'control', 'a');
    const hardwarePath = nodePath(hardware, 'arm', 'a');
    const executePath = nodePath(execute, 'command', 'a');
    let draft = addNode(
      addNode(addNode(graph(), control, 'control', 'a'), hardware, 'arm', 'a'),
      execute,
      'command',
      'a',
    );
    draft = setDispatcherParts(
      draft,
      dispatcherPath,
      [
        {
          port: 'left_arm',
          hardware_node: hardwarePath,
          hardware_input: 'command',
        },
      ],
      types,
    );
    const definition = graphNodes(draft, types).find(
      (entry) => entry.path === dispatcherPath,
    )!.definition!;
    expect(definition.inputs.map((port) => port.name)).toEqual(['request', 'step', 'left_arm']);
    expect(definition.outputs.map((port) => port.name)).toEqual([
      'receipt',
      'step_receipt',
      'left_arm',
    ]);
    draft = connectNodes(draft, types, executePath, 'step', dispatcherPath, 'step');
    const renamed = setDispatcherParts(
      draft,
      dispatcherPath,
      [{ port: 'arm', hardware_node: hardwarePath, hardware_input: 'command' }],
      types,
    );
    expect(
      graphNodes(renamed, types).find((entry) => entry.path === dispatcherPath)?.node.inputs?.step,
    ).toEqual({ node: executePath, output: 'step' });
    for (const port of ['request', 'receipt', 'step', 'step_receipt'])
      expect(() =>
        setDispatcherParts(
          draft,
          dispatcherPath,
          [{ port, hardware_node: hardwarePath, hardware_input: 'command' }],
          types,
        ),
      ).toThrow('reserved');
    const wrong = {
      ...execute,
      outputs: [{ ...step, data_type: 'text_message@v0.1' }],
    };
    const rewired = connectNodes(
      disconnectInput(draft, dispatcherPath, 'step'),
      [control, wrong, hardware],
      executePath,
      'step',
      dispatcherPath,
      'step',
    );
    expect(
      graphNodes(rewired, []).find((entry) => entry.path === dispatcherPath)?.node.inputs?.step,
    ).toEqual({ node: executePath, output: 'step' });
  });
});

const movementContract = { owner: 'isos', id: 'normalized_axes_command@v0.2', version: '1.0' };
const dispatcher: NodeTypeDefinition = {
  id: 'eos.dispatcher.parts.control_event@v0.2',
  core: 'eos',
  layer: 'dispatcher',
  group: 'parts',
  kind: 'software',
  lifecycle: 'internal',
  capabilities: ['admission'],
  settings: [],
  inputs: [],
  outputs: [
    {
      name: 'base_command',
      data_type: 'normalized_axes_command@v0.2',
      transport: 'in_process',
      contract: movementContract,
      required: false,
    },
  ],
};
const base: NodeTypeDefinition = {
  id: 'eos.hardware.base.normalized_axes@v0.2',
  core: 'eos',
  layer: 'hardware',
  group: 'base',
  kind: 'base',
  lifecycle: 'adapter',
  capabilities: ['body_velocity'],
  settings: [],
  inputs: [
    {
      name: 'command',
      data_type: 'normalized_axes_command@v0.2',
      transport: 'in_process',
      contract: movementContract,
      required: true,
    },
  ],
  outputs: [{ name: 'status', data_type: 'status', required: false }],
};
const camera: NodeTypeDefinition = {
  id: 'eos.hardware.camera.device@v0.2',
  core: 'eos',
  layer: 'hardware',
  group: 'camera',
  kind: 'camera',
  lifecycle: 'adapter',
  capabilities: ['rgb8', 'aligned_depth_u16'],
  settings: [],
  inputs: [],
  outputs: [{ name: 'frame', data_type: 'image_frame@v0.2', required: false }],
};
const empty = (): NodeGraph => ({
  version: '0.2.2',
  robot: { id: 'robot', name: 'Robot' },
  eos_instances: { primary: {} },
  cores: {},
});

it('automatically provisions an EOS instance on the first EOS node and preserves an existing instance name', () => {
  const softwareGraph = { ...empty(), eos_instances: {} };
  const first = addNode(softwareGraph, camera, 'front');
  expect(first.eos_instances).toEqual({ primary: {} });
  expect(Object.keys(first.cores)).toEqual(['eos/primary']);
  const existing = addNode(
    { ...softwareGraph, eos_instances: { simulator: {} } },
    camera,
    'front',
  );
  expect(existing.eos_instances).toEqual({ simulator: {} });
  expect(Object.keys(existing.cores)).toEqual(['eos/simulator']);
});

describe('current node graph edits', () => {
  it('starts an empty current-format package graph with an EOS instance', () => {
    const draft = packageGraphDraft();
    expect(draft.version).toBe('0.2.2');
    expect(draft.robot).toEqual({ id: 'default', name: 'Robot' });
    expect(draft.eos_instances).toEqual({ primary: {} });
    expect(draft.requirements?.packages).toEqual({});
    expect(graphNodes(draft, [])).toEqual([]);
  });
  it('detects a package preview that removes an existing node', () => {
    const graph = addNode(empty(), camera, 'front');
    expect(removedNodePaths(graph, addNode(graph, camera, 'rear'))).toEqual([]);
    expect(removedNodePaths(graph, empty())).toEqual(['eos/primary/hardware/camera/front']);
  });
  it('uses the final node type and next free index as the default ID', () => {
    const first = nextNodeId(empty(), dispatcher);
    expect(first).toBe('control-event_1');
    const graph = addNode(empty(), dispatcher, first);
    expect(nextNodeId(graph, dispatcher)).toBe('control-event_2');
    expect(graphNodes(addNode(graph, dispatcher, 'control-event_2'), [dispatcher])).toHaveLength(2);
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
    expect(
      nextNodeId(graph, {
        ...arm,
        package: { id: 'vendor/second', version: '1.0.0' },
      }),
    ).toBe('arm-1');
    expect(graphNodes(graph, [arm])[0].node.adapter).toBeUndefined();
  });
  it('places an instance under its registered core, layer and group', () => {
    const graph = addNode(empty(), camera, 'front');
    const entry = graphNodes(graph, [camera])[0];
    expect(entry.path).toBe('eos/primary/hardware/camera/front');
    expect(entry.node.node_type).toBe('eos.hardware.camera.device@v0.2');
    expect(entry.node.capabilities).toBeUndefined();
    expect(entry.node.movement).toBeUndefined();
  });
  it('resolves duplicate type IDs by the complete catalog placement', () => {
    const other = {
      ...camera,
      group: 'inspection',
      description: 'Other placement',
    };
    const graph = addNode(addNode(empty(), camera, 'front'), other, 'second');
    const entries = graphNodes(graph, [other, camera]);
    expect(
      entries.find((entry) => entry.path === 'eos/primary/hardware/camera/front')?.definition,
    ).toBe(camera);
    expect(
      entries.find((entry) => entry.path === 'eos/primary/hardware/inspection/second')?.definition,
    ).toBe(other);
    expect(graphNodes(graph, [camera])[1].definition).toBeUndefined();
  });
  it('preserves the exact package pin when equal type IDs share a placement', () => {
    const first = { ...camera, package: { id: 'one/robot', version: '0.2.1' } };
    const second = {
      ...camera,
      package: { id: 'two/robot', version: '0.2.1' },
    };
    const graph = addNode(empty(), second, 'front');
    const entry = graphNodes(graph, [first, second])[0];
    expect(entry.node.package).toEqual(second.package);
    expect(entry.definition).toBe(second);
  });
  it('resolves the UUID installation before indexing matching package names and versions', () => {
    const named = { ...base, package: { id: 'vendor/robot', version: '1.0.0' } };
    const uuid = '38e13eba-66ef-4a70-99e1-f6af4dd165ca';
    const bound = { ...named, package_uuid: uuid };
    const foreign = { ...named, package_uuid: 'baa7337f-d875-4f75-bbc9-ec97f72856ea' };
    const draft = addNode(empty(), named, 'arm');
    expect(graphNodes(draft, [named, bound, foreign])[0].definition).toBe(named);
    draft.requirements = {
      isos_min_inclusive: '0.2.2',
      isos_max_exclusive: '0.2.3',
      packages: { 'vendor/robot': '1.0.0' },
      package_lineage: {
        schema_version: '0.1.2',
        packages: {
          'vendor/robot': {
            uuid,
            version: '1.0.0',
            release_sha256: 'b'.repeat(64),
            payload_sha256: 'c'.repeat(64),
            asset_sha256: 'd'.repeat(64),
            center: { source: 'center', key_id: 'key' },
          },
        },
      },
    };
    expect(graphNodes(draft, [named, bound, foreign])[0].definition).toBe(bound);
    expect(graphNodes(draft, [named, foreign])[0].definition).toBeUndefined();
  });

  it('does not invent hardware values for a new target type', () => {
    const node = graphNodes(addNode(empty(), base, 'new-base'), [base])[0].node;
    expect(node.adapter).toBeUndefined();
    expect(node.movement).toBeUndefined();
    expect(node.observation).toBeUndefined();
    expect(node.settings).toBeUndefined();
    expect(node.capabilities).toBeUndefined();
  });

  it('keeps extra sources on single-provider inputs until Apply', () => {
    const graph = addNode(addNode(empty(), dispatcher, 'control'), base, 'drive');
    const source = nodePath(dispatcher, 'control', 'primary');
    const target = nodePath(base, 'drive', 'primary');
    expect(() =>
      connectNodes(graph, [dispatcher, base], source, 'missing', target, 'command'),
    ).toThrow('declared input');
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
    const repeated = connectNodes(
      connected,
      [dispatcher, base],
      source,
      'base_command',
      target,
      'command',
    );
    const binding = graphNodes(repeated, []).find((entry) => entry.path === target)!.node.inputs!
      .command;
    expect(inputSources(binding)).toEqual([
      { node: source, output: 'base_command' },
      { node: source, output: 'base_command' },
    ]);
    const deleted = disconnectInput(repeated, target, 'command', source, 'base_command', 1);
    expect(
      inputSources(
        graphNodes(deleted, []).find((entry) => entry.path === target)!.node.inputs!.command,
      ),
    ).toEqual([{ node: source, output: 'base_command' }]);
    expect(
      graphNodes(disconnectInput(connected, target, 'command'), [dispatcher, base]).find(
        (entry) => entry.path === target,
      )?.node.inputs,
    ).toEqual({});
  });

  it('keeps mismatched datatypes and carriers in the draft', () => {
    const producer = {
      ...dispatcher,
      outputs: [{ name: 'out', data_type: 'image', required: false, transport: 'http' }],
    };
    const consumer = {
      ...base,
      inputs: [
        {
          name: 'in',
          data_type: 'status',
          required: true,
          transport: 'unix_socket',
        },
      ],
    };
    const original = addNode(addNode(empty(), producer, 'source'), consumer, 'target');
    const source = nodePath(producer, 'source', 'primary');
    const target = nodePath(consumer, 'target', 'primary');
    const draft = connectNodes(original, [producer, consumer], source, 'out', target, 'in');
    expect(graphNodes(draft, []).find((node) => node.path === target)?.node.inputs?.in).toEqual({
      node: source,
      output: 'out',
    });
    expect(
      graphNodes(original, []).find((node) => node.path === target)?.node.inputs,
    ).toBeUndefined();
    expect(() => connectNodes(original, [producer, consumer], target, 'in', source, 'out')).toThrow(
      'declared input',
    );
    const compatible = {
      ...consumer,
      inputs: [{ ...consumer.inputs[0], data_type: 'image' }],
    };
    expect(connectNodes(original, [producer, compatible], source, 'out', target, 'in')).toEqual(
      draft,
    );
  });

  it('rewrites canonical references on rename and removes inbound connections on delete', () => {
    const initial = addNode(addNode(empty(), dispatcher, 'control'), base, 'drive');
    const source = nodePath(dispatcher, 'control', 'primary');
    const target = nodePath(base, 'drive', 'primary');
    const connected = connectNodes(
      initial,
      [dispatcher, base],
      source,
      'base_command',
      target,
      'command',
    );
    const renamed = renameNode(connected, source, 'admission');
    const newSource = nodePath(dispatcher, 'admission', 'primary');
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
    const provider = nodePath(dispatcher, 'provider', 'primary');
    const consumer = nodePath(serviceType, 'consumer', 'primary');
    let graph = addNode(addNode(empty(), dispatcher, 'provider'), serviceType, 'consumer');
    graph = updateNode(graph, consumer, {
      service_bindings: {
        eos: {
          owner: 'eos',
          service: 'dispatcher',
          version: 'v0.2',
          node: provider,
        },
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
    ).toBe(nodePath(dispatcher, 'renamed', 'primary'));
    graph = removeNode(graph, nodePath(dispatcher, 'renamed', 'primary'));
    expect(
      graphNodes(graph, [serviceType]).find((entry) => entry.path === consumer)?.node
        .service_bindings,
    ).toEqual({});
  });
});
