import type { NodeTypeDefinition } from '@/services/isos/node-graph';

export const passageProfiles: NodeTypeDefinition[] = (['input', 'output'] as const).map(
  (direction) => ({
    id: `isos.system.transfer.pin_${direction === 'input' ? 'in' : 'out'}@v0.2`,
    core: 'isos',
    layer: 'system',
    group: 'transfer',
    kind: 'software',
    lifecycle: 'internal',
    capabilities: [],
    inputs: [],
    outputs: [],
    settings: [],
    implementation: { kind: 'built_in', interface: 'isos.ui.projection.v1', version: '1' },
    extensions: [
      {
        id: 'isos.ui.component',
        version: '1',
        kind: 'presentation',
        required: false,
        config: { component: 'passage', direction },
      },
    ],
  }),
);
