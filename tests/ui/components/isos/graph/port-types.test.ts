import { describe, expect, it } from 'vitest';
import { portTypes } from '@/components/isos/graph/GraphPorts';
import type { NodeTypeDefinition } from '@/services/isos/node-graph';

const port = { name: 'move', data_type: 'motion', required: true };
const definition: NodeTypeDefinition = {
  id: 'ei.bridge.example.test@v0.2', core: 'ei', layer: 'bridge', group: 'example', lifecycle: 'internal',
  kind: 'software', settings: [], capabilities: [], inputs: [port], outputs: [port],
  endpoints: [
    { role: 'service', name: 'position', input: 'query', output: 'reply' },
    { role: 'action', name: 'travel', input: 'move', output: 'reply', feedback: 'progress' },
  ],
};

describe('port types', () => {
  it('reads each port independently of other ports and the legacy node badges', () => {
    const old = { ...definition, endpoints: undefined, interaction_roles: ['service' as const] };
    expect(portTypes(old, 'input', port)).toEqual(['sub']);
    expect(portTypes(old, 'output', port)).toEqual(['pub']);
    expect(portTypes(old, 'input', { ...port, port_type: 'action' })).toEqual(['action']);
    expect(portTypes(old, 'output', { ...port, port_type: 'action', port_types: ['action', 'service'] })).toEqual(['action', 'service']);
  });

  it('matches older endpoint bindings by direction and keeps all shared roles', () => {
    expect(portTypes(definition, 'input', port)).toEqual(['action']);
    expect(portTypes(definition, 'output', port)).toEqual(['pub']);
    expect(portTypes(definition, 'input', { ...port, name: 'query' })).toEqual(['service']);
    expect(portTypes(definition, 'output', { ...port, name: 'progress' })).toEqual(['action']);
    expect(portTypes(definition, 'output', { ...port, name: 'reply' })).toEqual(['action', 'service']);
  });
});
