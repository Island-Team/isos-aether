import type { NodeTypeDefinition, PortDefinition, PortType } from '@/services/isos/node-graph';

export type { PortType } from '@/services/isos/node-graph';

/** The catalog owns port roles. When port metadata is omitted, endpoint declarations supply the roles. */
export function portTypes(
  definition: NodeTypeDefinition,
  direction: 'input' | 'output',
  port: PortDefinition,
): PortType[] {
  if (port.port_types?.length) return port.port_types;
  if (port.port_type) return [port.port_type];
  const roles = new Set(
    definition.endpoints
      ?.filter((endpoint) =>
        direction === 'input'
          ? endpoint.input === port.name
          : endpoint.output === port.name || endpoint.feedback === port.name,
      )
      .map((endpoint) => endpoint.role),
  );
  if (roles.size) return (['action', 'service'] as const).filter((role) => roles.has(role));
  return [direction === 'input' ? 'sub' : 'pub'];
}
