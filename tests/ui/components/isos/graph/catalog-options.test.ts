import { expect, it } from 'vitest';
import type { NodeGraph, NodeTypeCatalog } from '@/services/isos/node-graph';
import { draftAdapterOptions } from '@/components/isos/graph/CatalogSelector';
import { graphNodes } from '@/components/isos/graph/node-graph-edits';

it('offers the exact verified package adapter while its new hardware node is incomplete', () => {
  const pin = { id: 'island/mujoco-sim', version: '0.2.2' };
  const graph = {
    version: '0.2.2',
    robot: { id: 'test', name: 'Test' },
    cores: {
      isos: { layers: {} },
      ei: { layers: {} },
      eos: {
        layers: {
          hardware: {
            groups: {
              camera: {
                nodes: {
                  front: {
                    id: 'front',
                    node_type: 'eos.hardware.camera.device@v0.2',
                    label: 'front',
                    description: '',
                    package: pin,
                  },
                },
              },
            },
          },
        },
      },
    },
  } as NodeGraph;
  const catalog = {
    types: [
      {
        id: 'eos.hardware.camera.device@v0.2',
        core: 'eos',
        layer: 'hardware',
        group: 'camera',
        kind: 'camera',
        lifecycle: 'adapter',
        package: pin,
        capabilities: [],
        settings: [],
        inputs: [],
        outputs: [],
        description: 'Camera',
      },
    ],
    adapter_families: [
      {
        id: 'mujoco-v2',
        device_kinds: ['camera'],
        package: pin,
        compiled: false,
        loadable: true,
        transport: 'unix_socket',
        description: 'MuJoCo',
        available: false,
      },
      {
        id: 'uuid-v2',
        device_kinds: ['camera'],
        package: pin,
        package_uuid: '38e13eba-66ef-4a70-99e1-f6af4dd165ca',
        compiled: false,
        loadable: true,
        transport: 'unix_socket',
        description: 'Other installation slot',
        available: false,
      },
      {
        id: 'old-v2',
        device_kinds: ['camera'],
        package: { ...pin, version: '0.2.1' },
        compiled: false,
        loadable: true,
        transport: 'unix_socket',
        description: 'Old',
        available: false,
      },
    ],
  } as NodeTypeCatalog;
  const groups = draftAdapterOptions(graph, catalog).setting_options!;
  expect(groups).toHaveLength(1);
  expect(groups[0].node_path).toBe('eos/hardware/camera/front');
  expect(groups[0].options).toEqual([
    {
      value: 'mujoco-v2',
      label: 'mujoco-v2',
      description: 'MuJoCo',
      available: true,
      reason_code: null,
      reason: null,
    },
  ]);
});
