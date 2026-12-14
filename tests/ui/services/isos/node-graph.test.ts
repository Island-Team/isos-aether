import { describe, expect, it, vi } from 'vitest';
import {
  applyNodeGraph,
  combineNodeTypeCatalogs,
  getGraphCatalogSnapshot,
  getNodeDebugCapabilities,
  getNewNodeGraph,
  getGraphLayout,
  putGraphLayout,
  getGraphPool,
  getGraphPoolEntry,
  putGraphPoolEntry,
  graphCatalogReadOnlyReason,
  graphPackagePins,
  getNodeOptions,
  getNodeSets,
  nodeGraphReadOnlyReason,
  previewNodeSet,
  validateNodeGraph,
  type NodeGraph,
  type NodeSetDefinition,
  type NodeTypeDefinition,
} from '@/services/isos/node-graph';
import { controlProcesses, stopProcesses, getCoreReadiness } from '@/services/isos/deployment';
import {
  getPackageConfig,
  putPackageConfig,
  validatePackageConfig,
  previewBackendLink,
  previewPackageDownload,
  getInstalledPackages,
  installedPackageMatches,
  installedPackageSelectionCandidate,
  installedPackageKey,
  installBackend,
  linkBackend,
} from '@/services/isos/packages';
import { getCurrentLogPage } from '@/services/isos/logs';
import { request } from '@/services/isos/api-client';
import demoGraph from '../../../../config/graph-pool/demo.nodes.json';

function wireFixture({ cores, ...graph }: NodeGraph) {
  const nodes: Record<string, unknown> = {};
  for (const [core, value] of Object.entries(cores))
    for (const [layer, l] of Object.entries(value.layers))
      for (const [group, g] of Object.entries(l.groups))
        for (const [node, entry] of Object.entries(g.nodes)) {
          const { id: _id, ...rest } = entry;
          nodes[`${core}/${layer}/${group}/${node}`] = rest;
        }
  return { ...graph, eos_instances: graph.eos_instances || {}, nodes };
}

function wireDraft(graph: NodeGraph) {
  return {
    ...wireFixture(graph),
    requirements: { isos_min_inclusive: '0.2.2', isos_max_exclusive: '0.2.3', packages: {} },
  };
}

vi.mock('@/services/isos/api-client', () => ({ request: vi.fn() }));

it('uses the manager debug API and rejects availability from another node, run or revision', async () => {
  const node = 'eos/primary/hardware/base/mobile-base';
  const signal = new AbortController().signal;
  const reply = {
    node,
    run_id: 'run',
    revision: 'rev',
    active_revision: 'rev',
    debug_capabilities: [
      {
        name: 'command',
        role: 'service',
        op: 'call',
        available: false,
        reason: 'owner_unavailable',
      },
    ],
  };
  vi.mocked(request).mockResolvedValueOnce(reply);
  await expect(getNodeDebugCapabilities(node, 'run', 'rev', signal)).resolves.toEqual(
    reply.debug_capabilities,
  );
  expect(request).toHaveBeenLastCalledWith(
    '/nodes/debug',
    'POST',
    { schema_version: 1, op: 'info', node },
    signal,
  );
  for (const change of [
    { node: 'other' },
    { run_id: 'old' },
    { revision: 'new' },
    { active_revision: 'old' },
  ]) {
    vi.mocked(request).mockResolvedValueOnce({ ...reply, ...change });
    await expect(getNodeDebugCapabilities(node, 'run', 'rev', signal)).rejects.toThrow(
      'unavailable',
    );
  }
});

describe('current graph reader', () => {
  it('rejects an obsolete saved graph', async () => {
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ graph: { version: '0.3.0', nodes: {} } });
    await expect(getGraphPoolEntry('demo')).rejects.toThrow('Unsupported saved graph format');
  });
  it('preserves five-part EOS references while inspecting instance-scoped nodes', async () => {
    const wire = {
      version: '0.2.2',
      robot: { id: 'arm_bot', name: 'Arm bot' },
      eos_instances: { arm: {} },
      nodes: {
        'eos/arm/dispatcher/parts/control': {
          node_type: 'eos.dispatcher.parts.control_event@v0.2',
          label: 'Dispatcher',
          settings: {
            parts: [
              { port: 'arm', hardware_node: 'eos/arm/hardware/mock/arm', hardware_input: 'delta' },
            ],
          },
        },
        'eos/arm/hardware/mock/arm': {
          node_type: 'eos.hardware.mock.arm@v0.2',
          label: 'Arm',
          inputs: { delta: { node: 'eos/arm/dispatcher/parts/control', output: 'arm' } },
        },
      },
    };
    const types: NodeTypeDefinition[] = [
      {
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
      },
      {
        id: 'eos.hardware.mock.arm@v0.2',
        core: 'eos',
        layer: 'hardware',
        group: 'mock',
        kind: 'manipulator',
        lifecycle: 'adapter',
        capabilities: [],
        settings: [],
        inputs: [],
        outputs: [],
      },
    ];
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ name: 'arm', revision: 'r1', graph: wire });
    const entry = await getGraphPoolEntry('arm');
    expect(entry.graph.cores['eos/arm'].layers.dispatcher.groups.parts.nodes.control.id).toBe(
      'control',
    );
    expect(entry.graph.cores['eos/arm'].layers.hardware.groups.mock.nodes.arm.inputs).toEqual(
      wire.nodes['eos/arm/hardware/mock/arm'].inputs,
    );
    expect(nodeGraphReadOnlyReason({ revision: 'r1', graph: entry.graph }, types)).toBeNull();
    expect(request).toHaveBeenCalledTimes(1);
  });
  it('preserves EOS pool declarations and resource access during editor round trips', async () => {
    const wire = {
      version: '0.2.2',
      requirements: demoGraph.requirements,
      robot: { id: 'robot', name: 'Robot' },
      eos_instances: {
        primary: {
          pool_budget_bytes: 67108864,
          pools: {
            front: {
              kind: 'vision',
              source_node: 'eos/primary/hardware/camera/front',
              source_port: 'frame',
              type_id: 'image_frame@v0.2',
              max_sample_bytes: 8388608,
              capacity_bytes: 33554432,
            },
          },
        },
      },
      nodes: {
        'eos/primary/pool/vision/export': {
          node_type: 'eos.pool.vision.export@v0.2',
          label: 'Vision',
          resources: {
            data: { pool: 'front', access: 'copy', selection: 'newer', timeout_ms: 50 },
          },
        },
      },
    };
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ name: 'pooled', revision: 'r1', graph: wire })
      .mockResolvedValueOnce({ name: 'pooled', revision: 'r2', graph: wire });
    const entry = await getGraphPoolEntry('pooled');
    const type: NodeTypeDefinition = {
      id: 'eos.pool.vision.export@v0.2',
      core: 'eos',
      layer: 'pool',
      group: 'vision',
      kind: 'software',
      lifecycle: 'internal',
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [],
    };
    expect(nodeGraphReadOnlyReason({ revision: 'r1', graph: entry.graph }, [type])).toBeNull();
    await putGraphPoolEntry('pooled', 'r1', entry.graph);
    expect(vi.mocked(request).mock.calls[1][2]).toEqual({
      schema_version: '0.1.0',
      revision: 'r1',
      graph: wire,
    });
    const invalid = structuredClone(entry.graph);
    invalid.eos_instances!.primary.pool_budget_bytes = 0;
    expect(nodeGraphReadOnlyReason({ revision: 'r1', graph: invalid }, [type])).not.toBeNull();
  });
  it('refreshes 0.2.1 requirements on saves and rejects mixed package versions', async () => {
    const wire = {
      version: '0.2.2',
      requirements: {
        isos_min_inclusive: '0.2.3',
        isos_max_exclusive: '1.0.0',
        packages: { obsolete: '1.0.0' },
      },
      robot: { id: 'r', name: 'Robot' },
      eos_instances: { arm: {} },
      nodes: {
        'eos/arm/hardware/custom/arm': {
          node_type: 'eos.hardware.custom.arm@v0.2',
          label: 'Arm',
          description: '',
          adapter: { type: 'custom', package: { id: 'vendor/arm', version: '2.0.0' } },
          debug_endpoints: ['command'],
        },
      },
    };
    vi.mocked(request)
      .mockClear()
      .mockResolvedValue({ name: 'custom', revision: 'r1', graph: wire });
    const entry = await getGraphPoolEntry('custom');
    await putGraphPoolEntry('custom', 'r1', entry.graph);
    expect(vi.mocked(request).mock.calls[1][2]).toMatchObject({
      graph: {
        version: '0.2.2',
        requirements: {
          isos_min_inclusive: '0.2.3',
          isos_max_exclusive: '1.0.0',
          packages: { 'vendor/arm': '2.0.0' },
        },
      },
    });
    expect(vi.mocked(request).mock.calls[1][2]).toMatchObject({
      graph: { nodes: { 'eos/arm/hardware/custom/arm': { debug_endpoints: ['command'] } } },
    });
    const node = entry.graph.cores['eos/arm'].layers.hardware.groups.custom.nodes.arm;
    node.package = { id: 'vendor/arm', version: '3.0.0' };
    await expect(putGraphPoolEntry('custom', 'r1', entry.graph)).rejects.toThrow(
      'conflicting versions',
    );
  });
  it('opens the shipped software demo and saves flat graph bytes with no EOS instance', async () => {
    const types = Object.entries(demoGraph.nodes).map(([path, node]): NodeTypeDefinition => {
      const [core, layer, group] = path.split('/');
      return {
        id: node.node_type,
        core,
        layer,
        group,
        kind: 'software',
        lifecycle: 'internal',
        capabilities: [],
        settings: [],
        inputs: [],
        outputs: [],
      };
    });
    const blank = { ...demoGraph, nodes: {} };
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ revision: 'old', graph: blank })
      .mockResolvedValueOnce({ graphs: [] })
      .mockResolvedValueOnce({ name: 'demo', revision: 'saved', graph: demoGraph })
      .mockResolvedValueOnce({ name: 'demo', revision: 'new', graph: demoGraph });
    const draft = await getNewNodeGraph();
    expect(nodeGraphReadOnlyReason(draft, [])).toBeNull();
    await getGraphPool();
    const entry = await getGraphPoolEntry('demo');
    expect(
      nodeGraphReadOnlyReason({ revision: entry.revision, graph: entry.graph }, types),
    ).toBeNull();
    await putGraphPoolEntry('demo', entry.revision, entry.graph);
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/graph/new'],
      ['/graph-pool'],
      ['/graph-pool/demo'],
      ['/graph-pool/demo', 'PUT', { schema_version: '0.1.0', revision: 'saved', graph: demoGraph }],
    ]);
    entry.graph.cores['eos/undeclared'] = { layers: {} };
    expect(
      nodeGraphReadOnlyReason({ revision: entry.revision, graph: entry.graph }, types),
    ).toContain('structure cannot be edited');
  });
  it('validates current IsOS nodes and rejects unsupported graphs', () => {
    const type: NodeTypeDefinition = {
      id: 'isos.eos_hardware.base@v0.2',
      core: 'isos',
      layer: 'eos_hardware',
      group: 'base',
      kind: 'base',
      lifecycle: 'adapter',
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [],
    };
    const current: NodeGraph = {
      version: '0.2.2',
      robot: { id: 'test', name: 'Test' },
      cores: {
        isos: {
          layers: {
            eos_hardware: {
              groups: {
                base: {
                  nodes: {
                    drive: { id: 'drive', node_type: type.id, label: 'Drive', description: '' },
                  },
                },
              },
            },
          },
        },
        ei: { layers: {} },
      },
    };
    expect(nodeGraphReadOnlyReason({ revision: 'r', graph: current }, [type])).toBeNull();
    expect(
      nodeGraphReadOnlyReason({ revision: 'r', graph: { ...current, version: '9.9.9' } }, [type]),
    ).toContain('Unsupported graph version');
    expect(
      nodeGraphReadOnlyReason(
        {
          revision: 'r',
          graph: { ...current, cores: { ...current.cores, other: { layers: {} } } },
        },
        [type],
      ),
    ).toContain('structure cannot be edited');
  });
  const knownType: NodeTypeDefinition = {
    id: 'isos.eos_dispatcher.control@v0.2',
    core: 'isos',
    layer: 'eos_dispatcher',
    group: 'control',
    kind: 'software',
    lifecycle: 'internal',
    capabilities: [],
    settings: [],
    inputs: [],
    outputs: [],
  };
  const graph: NodeGraph = {
    version: '0.2.2',
    robot: { id: 'test', name: 'Test' },
    cores: {
      isos: {
        layers: {
          eos_dispatcher: {
            groups: {
              control: {
                nodes: {
                  command: {
                    id: 'command',
                    node_type: knownType.id,
                    label: 'Command',
                    description: 'Admission',
                    future_metadata: { retained: true },
                  },
                },
              },
            },
          },
        },
      },
      ei: { layers: {} },
    },
    eos_instances: { primary: {} },
    future_graph_field: 'retained',
  };

  it('finds exact package pins on external hardware adapters', () => {
    const candidate = structuredClone(graph);
    (candidate.cores['eos/primary'] ??= { layers: {} }).layers.hardware = {
      groups: {
        camera: {
          nodes: {
            front: {
              id: 'front',
              node_type: 'eos.hardware.camera.device@v0.2',
              label: 'Front',
              description: '',
              adapter: {
                type: 'vendor',
                package: { id: 'vendor/robot', version: '0.2.1' },
                settings: { service_instance: 'native' },
              },
            },
          },
        },
      },
    };
    expect(graphPackagePins(candidate)).toEqual([{ id: 'vendor/robot', version: '0.2.1' }]);
  });

  it('uses the server read-only state and preserves additive fields', () => {
    const document = {
      revision: 'saved',
      graph,
      read_only: true,
      diagnostics: [
        { path: '/version', code: 'unsupported_graph', message: 'Graph is read-only.' },
      ],
    };
    expect(nodeGraphReadOnlyReason(document, [knownType])).toBe('Graph is read-only.');
    expect(
      JSON.parse(JSON.stringify(document.graph)).cores.isos.layers.eos_dispatcher.groups.control
        .nodes.command.future_metadata,
    ).toEqual({ retained: true });
  });
  it('accepts logical service bindings and keeps their catalog metadata', () => {
    const typed: NodeTypeDefinition = {
      ...knownType,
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
    const bound = structuredClone(graph);
    bound.cores.isos.layers.eos_dispatcher.groups.control.nodes.command.service_bindings = {
      eos: { owner: 'eos', service: 'dispatcher', version: 'v0.2' },
    };
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph: bound }, [typed])).toBeNull();
    expect(
      JSON.parse(JSON.stringify(bound)).cores.isos.layers.eos_dispatcher.groups.control.nodes
        .command.service_bindings,
    ).toEqual({ eos: { owner: 'eos', service: 'dispatcher', version: 'v0.2' } });
    expect(typed.service_inputs?.eos.carrier).toBe('tcp');
  });

  it('reports each missing type and its exact package when pinned', () => {
    const draft = structuredClone(graph);
    const nodes = draft.cores.isos.layers.eos_dispatcher.groups.control.nodes;
    nodes.command.node_type = 'isos.eos_dispatcher.control.missing@v0.2';
    nodes.external = {
      ...nodes.command,
      id: 'external',
      node_type: 'isos.eos_dispatcher.control.external@v0.2',
      package: { id: 'vendor/external', version: 'source' },
    };
    const notice = nodeGraphReadOnlyReason({ revision: 'saved', graph: draft }, [knownType]);
    expect(notice?.split('\n')).toEqual([
      'Unsupported definition isos.eos_dispatcher.control.missing@v0.2 at isos/eos_dispatcher/control/command.',
      'Definition isos.eos_dispatcher.control.external@v0.2 at isos/eos_dispatcher/control/external requires a catalog declaration from vendor/external@source in this profile.',
    ]);
  });

  it('blocks unknown versions, unknown types, and missing catalog without server guidance', () => {
    expect(
      nodeGraphReadOnlyReason({ revision: 'saved', graph: { ...graph, version: '2.0.0' } }, [
        knownType,
      ]),
    ).toContain('Unsupported graph version');
    expect(
      nodeGraphReadOnlyReason(
        {
          revision: 'saved',
          graph: {
            ...graph,
            cores: {
              ...graph.cores,
              isos: {
                layers: {
                  eos_dispatcher: {
                    groups: {
                      control: {
                        nodes: {
                          command: {
                            ...graph.cores.isos.layers.eos_dispatcher.groups.control.nodes.command,
                            node_type: 'isos.eos_dispatcher.control@v0.3',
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
        [knownType],
      ),
    ).toContain('Unsupported definition');
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph }, null)).toContain(
      'catalog is unavailable',
    );
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph }, [knownType])).toBeNull();
  });
  it('uses revision-bound selected owner stages while retaining global package types', async () => {
    const selected = structuredClone(graph);
    selected.version = '0.2.2';
    selected.cores.isos.layers.ei_cognition = {
      groups: {
        context: {
          nodes: {
            builder: {
              id: 'builder',
              node_type: 'isos.ei_cognition.builder@v0.2',
              label: '',
              description: '',
            },
          },
        },
      },
    };
    const stageType: NodeTypeDefinition = {
      ...knownType,
      id: 'isos.ei_cognition.builder@v0.2',
      core: 'isos',
      layer: 'ei_cognition',
      group: 'context',
    };
    const global = { types: [knownType] };
    vi.mocked(request).mockImplementation(async (path) => {
      if (path === '/graph') return { revision: 'saved', graph: wireFixture(selected) };
      if (path === '/catalog/node-types') return global;
      if (path === '/catalog/node-types/selected')
        return { graph_revision: 'saved', catalog: { types: [knownType, stageType] } };
      throw new Error(path);
    });
    const snapshot = await getGraphCatalogSnapshot();
    expect(snapshot.reason).toBeNull();
    expect(nodeGraphReadOnlyReason(snapshot.graph, snapshot.selected?.types || null)).toBeNull();
    expect(
      combineNodeTypeCatalogs(snapshot.selected, snapshot.global).types.map((type) => type.id),
    ).toContain(stageType.id);
  });

  it('normalizes omitted empty catalog arrays before the editor selects a node', () => {
    const sparse = {
      id: 'isos.ei_cognition.builder@v0.2',
      core: 'isos',
      layer: 'ei_cognition',
      group: 'context',
      kind: 'software',
      lifecycle: 'internal',
    } as NodeTypeDefinition;
    const catalog = combineNodeTypeCatalogs({ types: [sparse] }, null);
    expect(catalog.types).toEqual([
      { ...sparse, capabilities: [], settings: [], inputs: [], outputs: [] },
    ]);
    expect(sparse).not.toHaveProperty('capabilities');
  });

  it('retries a mismatched selected revision once then fails closed', async () => {
    let graphReads = 0;
    vi.mocked(request).mockImplementation(async (path) => {
      if (path === '/catalog/node-types') return { types: [knownType] };
      if (path === '/graph') {
        graphReads += 1;
        return { revision: graphReads === 1 ? 'old' : 'new', graph: wireFixture(graph) };
      }
      if (path === '/catalog/node-types/selected')
        return { graph_revision: 'stale', catalog: { types: [knownType] } };
      throw new Error(path);
    });
    const snapshot = await getGraphCatalogSnapshot();
    expect(graphReads).toBe(2);
    expect(snapshot.selected).toBeNull();
    expect(snapshot.reason).toContain('does not match');
  });

  it('preserves raw owner graph and fails closed when selected catalog is unavailable', async () => {
    vi.mocked(request).mockImplementation(async (path) => {
      if (path === '/catalog/node-types') return { types: [knownType] };
      if (path === '/graph')
        return {
          revision: 'saved',
          graph: wireFixture(graph),
          read_only: true,
          diagnostics: [{ path: '/catalog', message: 'Owner unavailable.' }],
        };
      if (path === '/catalog/node-types/selected') throw new Error('503');
      throw new Error(path);
    });
    const snapshot = await getGraphCatalogSnapshot();
    expect(snapshot.graph.read_only).toBe(true);
    expect(snapshot.selected).toBeNull();
    expect(snapshot.reason).toContain('unavailable');
    expect(graphCatalogReadOnlyReason(snapshot)).toBe('Owner unavailable.');
  });

  it('accepts the blank starter revision when selected catalog matches it', async () => {
    vi.mocked(request).mockImplementation(async (path) => {
      if (path === '/catalog/node-types') return { types: [knownType] };
      if (path === '/graph') return { revision: '', graph: wireFixture(graph) };
      if (path === '/catalog/node-types/selected')
        return { graph_revision: '', catalog: { types: [knownType] } };
      throw new Error(path);
    });
    const snapshot = await getGraphCatalogSnapshot();
    expect(snapshot.reason).toBeNull();
    expect(snapshot.selected?.types).toEqual([knownType]);
  });
  it('rejects a registered type ID at an unregistered placement', () => {
    const misplaced = structuredClone(graph);
    misplaced.cores.isos.layers.eos_dispatcher.groups.control.nodes.command.node_type =
      knownType.id;
    expect(
      nodeGraphReadOnlyReason({ revision: 'saved', graph: misplaced }, [
        { ...knownType, group: 'different' },
      ]),
    ).toContain('Unsupported definition');
  });

  it('keeps a future graph tree in raw inspection when its shape is unknown', () => {
    const future = {
      version: '0.2.2',
      robot: { id: 'test', name: 'Test' },
      domains: {},
    } as unknown as NodeGraph;
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph: future }, [knownType])).toContain(
      'structure cannot be edited',
    );
  });

  it('blocks malformed inputs on a known graph before the UI renders a wire', () => {
    const malformed = structuredClone(graph);
    malformed.cores.isos.layers.eos_dispatcher.groups.control.nodes.command.inputs = {
      command: null,
    } as unknown as NonNullable<
      typeof malformed.cores.isos.layers.eos_dispatcher.groups.control.nodes.command.inputs
    >;
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph: malformed }, [knownType])).toContain(
      'structure cannot be edited',
    );
  });

  it('blocks malformed hardware metadata before the inspector or controls use it', () => {
    const malformed = structuredClone(graph);
    const node = malformed.cores.isos.layers.eos_dispatcher.groups.control.nodes.command;
    node.movement = { modes: [], limits: null } as unknown as NonNullable<typeof node.movement>;
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph: malformed }, [knownType])).toContain(
      'structure cannot be edited',
    );
    delete node.movement;
    node.capabilities = {} as unknown as string[];
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph: malformed }, [knownType])).toContain(
      'structure cannot be edited',
    );
  });

  it('blocks object-valued labels before React renders node cards', () => {
    const malformed = structuredClone(graph);
    malformed.cores.isos.layers.eos_dispatcher.groups.control.nodes.command.label = {
      text: 'Command',
    } as unknown as string;
    expect(nodeGraphReadOnlyReason({ revision: 'saved', graph: malformed }, [knownType])).toContain(
      'structure cannot be edited',
    );
  });
});

describe('current log API', () => {
  it('requests scoped logs with a bounded limit', async () => {
    const page = {
      scope: { kind: 'deployment_run', run_id: 'r1', active_revision: null },
      anchor: { kind: 'first_ready_or_failure', state: 'pending', event: null },
      lines: [],
      diagnostics: [],
      next_cursor: 'lc1.next',
      rotated: false,
    };
    vi.mocked(request).mockClear().mockResolvedValue(page);
    await getCurrentLogPage({ source: 'eos/core', level: 'warn', cursor: 'lc1.page', limit: 500 });
    expect(vi.mocked(request).mock.calls[0][0]).toContain('view=current');
    expect(vi.mocked(request).mock.calls[0][0]).toContain('limit=200');
  });
});

describe('IsOS v1 graph and process API', () => {
  it('sends v1 request bodies for validate, apply, and run', async () => {
    const graph: NodeGraph = {
      version: demoGraph.version,
      requirements: demoGraph.requirements,
      eos_instances: {},
      robot: demoGraph.robot,
      cores: { isos: { layers: {} }, ei: { layers: {} } },
    };
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ valid: true, diagnostics: [] })
      .mockResolvedValueOnce({
        revision: 'saved-revision',
        graph: demoGraph,
        pool_name: 'demo',
        warnings: [],
      })
      .mockResolvedValueOnce({ started: ['ei'] });
    await validateNodeGraph(graph);
    const applied = await applyNodeGraph('demo', 'saved-revision');
    expect(applied.graph.cores.ei.layers.bridge.groups.input.nodes.trigger.id).toBe('trigger');
    await controlProcesses('run', 'saved-revision');
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/graph/validate', 'POST', { schema_version: '0.1.0', graph: { ...demoGraph, nodes: {} } }],
      ['/graph', 'PUT', { schema_version: '0.1.0', pool_name: 'demo', revision: 'saved-revision' }],
      [
        '/runtime/control',
        'POST',
        { schema_version: '0.1.0', operation: 'run', revision: 'saved-revision' },
      ],
    ]);
  });
  it('keeps Stop on its separate terminal reply route', async () => {
    const reply = {
      stopped: ['eos'],
      terminal: { run_id: 'r1', outcome: 'confirmed', reason_code: null, processes: [] },
    };
    vi.mocked(request).mockClear().mockResolvedValue(reply);
    expect(await stopProcesses()).toEqual(reply);
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/runtime/control', 'POST', { schema_version: '0.1.0', operation: 'stop' }],
    ]);
  });
});

describe('package node set API', () => {
  it('lists installed contributions and previews composition without applying a graph revision', async () => {
    vi.mocked(request).mockClear();
    const graph: NodeGraph = { version: '0.2.2', robot: { id: 'test', name: 'Test' }, cores: {} };
    const set: NodeSetDefinition = {
      package: { id: 'vendor/driver', version: '0.1.1' },
      id: 'hardware',
      parameters: { scene: { type: 'string', default: 'demo' } },
      nodes: [],
    };
    vi.mocked(request)
      .mockResolvedValueOnce({ sets: [set] })
      .mockResolvedValueOnce({ graph: wireFixture(graph), added_paths: [] });
    expect(await getNodeSets()).toEqual({ sets: [set] });
    expect(await previewNodeSet(set, graph, { scene: 'demo' })).toMatchObject({
      graph: { robot: graph.robot },
      added_paths: [],
    });
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/catalog/node-sets'],
      [
        '/catalog/node-sets/preview',
        'POST',
        {
          package: set.package,
          set_id: set.id,
          graph: wireDraft(graph),
          values: { scene: 'demo' },
        },
      ],
    ]);
  });
});

describe('generic package acquisition API', () => {
  it('uses exact pin and revision for generic package configuration', async () => {
    vi.mocked(request).mockClear().mockResolvedValue({});
    await getPackageConfig('vendor/driver', '0.2.1');
    await validatePackageConfig('vendor/driver', '0.2.1', { toml: '[package]\n' });
    await putPackageConfig('vendor/driver', '0.2.1', 'rev-1', {
      values: { package: { enabled: true } },
    });
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/packages/config?id=vendor%2Fdriver&version=0.2.1'],
      [
        '/packages/config/validate',
        'POST',
        { schema_version: '0.1.0', id: 'vendor/driver', version: '0.2.1', toml: '[package]\n' },
      ],
      [
        '/packages/config?id=vendor%2Fdriver&version=0.2.1',
        'PUT',
        {
          schema_version: '0.1.0',
          id: 'vendor/driver',
          version: '0.2.1',
          revision: 'rev-1',
          values: { package: { enabled: true } },
        },
      ],
    ]);
  });
  it('reads installed receipts for every package kind', async () => {
    vi.mocked(request).mockClear();
    const installed = [
      {
        schema_version: 1,
        id: 'vendor/driver',
        version: '0.1.1',
        source_commit: null,
        asset_sha256: null,
        local_link: '/opt/driver',
      },
    ];
    vi.mocked(request).mockResolvedValueOnce({ installed });
    expect(await getInstalledPackages()).toEqual({ installed });
    expect(vi.mocked(request).mock.calls).toEqual([['/packages']]);
  });
  it('reads UUID receipts without collapsing the named slots and fences download approval to UUID storage', async () => {
    vi.mocked(request).mockClear();
    const id = 'vendor/driver',
      version = '0.1.1',
      center = 'lab';
    const uuid = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
    const named = { id, version, schema_version: 2 };
    const tagged = { id, version, schema_version: 3, package_uuid: uuid };
    const preview = {
      id,
      version,
      approval: 'uuid-approval',
      package_uuid: uuid,
      plan: { center: { source: center }, uuid_store: true },
    };
    vi.mocked(request)
      .mockResolvedValueOnce({ installed: [named], uuid_installed: [tagged] })
      .mockResolvedValueOnce({ preview })
      .mockResolvedValueOnce({ preview })
      .mockResolvedValueOnce({});
    expect(await getInstalledPackages(true)).toEqual({ installed: [named, tagged] });
    await expect(previewPackageDownload(id, version, center, false)).rejects.toThrow(
      'does not match',
    );
    expect(await previewPackageDownload(id, version, center, true)).toEqual({ preview });
    await installBackend(id, version, 'uuid-approval', center, true);
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/packages?include_uuid_store=true&include_historical=true'],
      ['/packages/preview-download', 'POST', { id, version, center }],
      ['/packages/preview-download', 'POST', { id, version, center, uuid_store: true }],
      [
        '/packages/install',
        'POST',
        { id, version, center, approval: 'uuid-approval', uuid_store: true },
      ],
    ]);
  });
  it('matches a historical UUID receipt only to its exact bound graph slot', () => {
    const id = 'vendor/driver',
      version = '0.1.1';
    const uuid = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
    const center = {
      source: 'lab',
      key_id: '1'.repeat(64),
      revision: 2,
      snapshot_sha256: '2'.repeat(64),
      expires_at: 100,
    };
    const digests = {
      asset_sha256: 'a'.repeat(64),
      release_sha256: 'b'.repeat(64),
      payload_sha256: 'c'.repeat(64),
    };
    const historical = {
      id,
      version,
      schema_version: 4 as const,
      package_uuid: uuid,
      center,
      configurable: true,
      local_link: null,
      source_commit: null,
      historical_attestation_sha256: 'd'.repeat(64),
      ...digests,
    };
    const binding = { uuid, version, center, ...digests };
    expect(installedPackageKey(historical)).toBe(`${uuid}@${version}`);
    expect(installedPackageMatches(historical, { id, version })).toBe(false);
    expect(installedPackageMatches(historical, { id, version, binding })).toBe(true);
    const oldBinding = { ...binding, center: { ...center, source: 'previous-center' } };
    expect(installedPackageMatches(historical, { id, version, binding: oldBinding })).toBe(false);
    expect(
      installedPackageSelectionCandidate(historical, { id, version, binding: oldBinding }),
    ).toBe(true);
    expect(
      installedPackageMatches(historical, {
        id,
        version,
        binding: { ...binding, payload_sha256: 'e'.repeat(64) },
      }),
    ).toBe(false);
  });

  it('accepts explicit package identity and optional local manifest path', async () => {
    vi.mocked(request).mockClear();
    vi.mocked(request)
      .mockResolvedValue(undefined)
      .mockResolvedValueOnce({
        preview: {
          id: 'vendor/driver',
          version: '0.1.1',
          publisher: 'vendor',
          source_url: null,
          url: 'https://example.org/driver.tar.gz',
          size_bytes: 12,
          sha256: 'a'.repeat(64),
          trust: 'approved_catalog',
          approval: 'bound-approval',
        },
      });
    await previewPackageDownload('vendor/driver', '0.1.1');
    await installBackend('vendor/driver', '0.1.1', 'bound-approval');
    await linkBackend('vendor/driver', '0.1.1', '/opt/driver', '/opt/driver/release.json');
    await linkBackend('vendor/driver', '0.1.1', '/opt/driver');
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/packages/preview-download', 'POST', { id: 'vendor/driver', version: '0.1.1' }],
      [
        '/packages/install',
        'POST',
        { id: 'vendor/driver', version: '0.1.1', approval: 'bound-approval' },
      ],
      [
        '/packages/link',
        'POST',
        {
          id: 'vendor/driver',
          version: '0.1.1',
          path: '/opt/driver',
          manifest: '/opt/driver/release.json',
        },
      ],
      ['/packages/link', 'POST', { id: 'vendor/driver', version: '0.1.1', path: '/opt/driver' }],
    ]);
  });
});

describe('readiness and local bundle preview API', () => {
  it('reads configured core readiness and previews bundle identity before linking', async () => {
    const graph: NodeGraph = { version: '0.2.2', robot: { id: 'test', name: 'Test' }, cores: {} };
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ cores: [] })
      .mockResolvedValueOnce({ id: 'vendor/driver', version: '0.1.1', ready: true, issues: [] })
      .mockResolvedValueOnce({ adapter_families: [], primitive_bindings: [], targets: [] });
    await getCoreReadiness();
    await previewBackendLink('/opt/driver', '/opt/driver/release.json');
    await getNodeOptions(graph);
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/cores/readiness'],
      [
        '/packages/preview-link',
        'POST',
        { path: '/opt/driver', manifest: '/opt/driver/release.json' },
      ],
      ['/catalog/node-options', 'POST', { schema_version: '0.1.0', graph: wireDraft(graph) }],
    ]);
  });
  it('forwards a cancellation signal for a superseded option request', async () => {
    const graph: NodeGraph = { version: '0.2.2', robot: { id: 'test', name: 'Test' }, cores: {} };
    const controller = new AbortController();
    vi.mocked(request)
      .mockClear()
      .mockResolvedValueOnce({ adapter_families: [], primitive_bindings: [], targets: [] });
    await getNodeOptions(graph, controller.signal);
    expect(vi.mocked(request).mock.calls).toEqual([
      [
        '/catalog/node-options',
        'POST',
        { schema_version: '0.1.0', graph: wireDraft(graph) },
        controller.signal,
      ],
    ]);
  });
  it('retains P03 setting groups and draft revision metadata', async () => {
    const graph: NodeGraph = { version: '0.2.2', robot: { id: 'test', name: 'Test' }, cores: {} };
    const reply = {
      adapter_families: [],
      primitive_bindings: [],
      targets: [],
      graph_revision: null,
      read_only: false,
      setting_options: [
        {
          node_path: 'eos/process/driver/simulator',
          setting: 'scene',
          selected: 'pick-place',
          options: [
            {
              value: 'pick-place',
              label: 'Pick and place',
              description: 'Scene',
              available: false,
              reason_code: 'package_changed',
              reason: 'Relink release',
            },
          ],
        },
      ],
    };
    vi.mocked(request).mockClear().mockResolvedValueOnce(reply);
    expect(await getNodeOptions(graph)).toEqual(reply);
    expect(vi.mocked(request).mock.calls).toEqual([
      ['/catalog/node-options', 'POST', { schema_version: '0.1.0', graph: wireDraft(graph) }],
    ]);
  });
});

it('reads and saves layout with its own revision, outside the graph document', async () => {
  const layout = {
    schema_version: '0.1.0' as const,
    positions: { 'ei/cognition/context/environment': { x: 25, y: -50 } },
    mirrors: {},
  };
  vi.mocked(request).mockClear().mockResolvedValue({ revision: 'layout-r1', layout });
  await getGraphLayout('demo');
  await putGraphLayout('demo', 'layout-r1', layout);
  expect(vi.mocked(request).mock.calls).toEqual([
    ['/graph-pool/demo/layout'],
    ['/graph-pool/demo/layout', 'PUT', { schema_version: '0.1.0', revision: 'layout-r1', layout }],
  ]);
});

it('starts graph and selected-catalog reads without waiting for global discovery', async () => {
  let releaseGlobal!: (value: unknown) => void;
  const global = new Promise((resolve) => {
    releaseGlobal = resolve;
  });
  vi.mocked(request).mockImplementation(async (path) => {
    if (path === '/catalog/node-types') return global;
    if (path === '/graph') return { revision: 'saved', graph: { ...demoGraph, nodes: {} } };
    if (path === '/catalog/node-types/selected')
      return { graph_revision: 'saved', catalog: { types: [] } };
    throw new Error(path);
  });
  vi.mocked(request).mockClear();
  const pending = getGraphCatalogSnapshot();
  expect(vi.mocked(request).mock.calls.map(([path]) => path)).toEqual([
    '/catalog/node-types',
    '/graph',
    '/catalog/node-types/selected',
  ]);
  releaseGlobal({ types: [] });
  expect((await pending).reason).toBeNull();
});
