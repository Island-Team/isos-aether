import { describe, expect, it } from 'vitest';
import { portTypes } from '@/components/isos/graph/GraphPorts';
import type { NodeTypeDefinition } from '@/services/isos/node-graph';

const port = { name: 'move', data_type: 'motion', required: true };
const definition: NodeTypeDefinition = {
  id: 'ei.cognition.example.test@v0.2',
  core: 'ei',
  layer: 'bridge',
  group: 'example',
  lifecycle: 'internal',
  kind: 'software',
  settings: [],
  capabilities: [],
  inputs: [port],
  outputs: [port],
  endpoints: [
    { role: 'service', name: 'position', input: 'query', output: 'reply' },
    { role: 'action', name: 'travel', input: 'move', output: 'reply', feedback: 'progress' },
  ],
};

describe('port types', () => {
  it('uses explicit port types and defaults unbound ports by direction', () => {
    const withoutEndpoints = { ...definition, endpoints: undefined };
    expect(portTypes(withoutEndpoints, 'input', port)).toEqual(['sub']);
    expect(portTypes(withoutEndpoints, 'output', port)).toEqual(['pub']);
    expect(portTypes(withoutEndpoints, 'input', { ...port, port_type: 'action' })).toEqual([
      'action',
    ]);
    expect(
      portTypes(withoutEndpoints, 'output', {
        ...port,
        port_type: 'action',
        port_types: ['action', 'service'],
      }),
    ).toEqual(['action', 'service']);
  });

  it('derives all roles of a port shared by multiple endpoints', () => {
    expect(portTypes(definition, 'input', port)).toEqual(['action']);
    expect(portTypes(definition, 'output', port)).toEqual(['pub']);
    expect(portTypes(definition, 'input', { ...port, name: 'query' })).toEqual(['service']);
    expect(portTypes(definition, 'output', { ...port, name: 'progress' })).toEqual(['action']);
    expect(portTypes(definition, 'output', { ...port, name: 'reply' })).toEqual([
      'action',
      'service',
    ]);
  });
});
