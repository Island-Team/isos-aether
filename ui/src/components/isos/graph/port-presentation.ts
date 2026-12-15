import type { Language } from '@/types';
import type {
  NodeEndpointDefinition,
  NodeTypeDefinition,
  PortDefinition,
  PortType,
} from '@/services/isos/node-graph';

export type PortDirection = 'input' | 'output';
export type PortOrder = Partial<Record<PortDirection, string[]>>;

const labels = {
  en: {
    sub: 'Subscriber',
    pub: 'Publisher',
    request: 'Action request',
    result: 'Action result',
    feedback: 'Action feedback',
    call: 'Action call',
    serviceRequest: 'Service request',
    serviceReply: 'Service reply',
  },
  cn: {
    sub: '订阅',
    pub: '发布',
    request: '动作请求',
    result: '动作结果',
    feedback: '动作反馈',
    call: '动作调用',
    serviceRequest: '服务请求',
    serviceReply: '服务应答',
  },
};

export function isActionCaller(definition: NodeTypeDefinition | undefined, port: string): boolean {
  return definition?.capabilities?.includes(`action_result_binding_v1:${port}`) ?? false;
}

export function portTypes(
  definition: NodeTypeDefinition,
  direction: PortDirection,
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
  return roles.size
    ? (['action', 'service'] as const).filter((role) => roles.has(role))
    : [direction === 'input' ? 'sub' : 'pub'];
}

export function portLabel(
  definition: NodeTypeDefinition,
  direction: PortDirection,
  port: PortDefinition,
  lang: Language,
  scope?: NodeEndpointDefinition[],
): string {
  const text = labels[lang];
  if (direction === 'input' && isActionCaller(definition, port.name)) return text.call;
  const result = new Set<string>();
  for (const type of portTypes(definition, direction, port)) {
    if (type === 'sub' || type === 'pub') {
      result.add(text[type]);
      continue;
    }
    const owned = (scope ?? definition.endpoints ?? []).filter(
      (endpoint) => endpoint.role === type,
    );
    if (direction === 'input' && (!scope || owned.some((endpoint) => endpoint.input === port.name)))
      result.add(type === 'service' ? text.serviceRequest : text.request);
    if (direction === 'output') {
      if (owned.some((endpoint) => endpoint.feedback === port.name)) result.add(text.feedback);
      if (owned.some((endpoint) => endpoint.output === port.name) || (!scope && !owned.length))
        result.add(type === 'service' ? text.serviceReply : text.result);
    }
  }
  return [...result].join(' / ');
}

/** Draw the request direction while the saved binding still names the result. */
export function actionRequestPort(
  caller: NodeTypeDefinition | undefined,
  binding: string,
  provider: NodeTypeDefinition | undefined,
  result: string,
): PortDefinition | undefined {
  if (!isActionCaller(caller, binding)) return undefined;
  const endpoint = provider?.endpoints?.find(
    (item) => item.role === 'action' && item.output === result,
  );
  return provider?.inputs.find((port) => port.name === endpoint?.input);
}

/** Apply saved names and append ports introduced by a catalog update. */
export function orderedPorts<T extends { name: string }>(
  ports: readonly T[],
  order: readonly string[] = [],
): T[] {
  const byName = new Map(ports.map((port) => [port.name, port]));
  const result: T[] = [];
  for (const name of order) {
    const port = byName.get(name);
    if (port) result.push(port);
    byName.delete(name);
  }
  return [...result, ...byName.values()];
}

export function movePort(names: string[], source: string, target: string): string[] {
  const index = names.indexOf(target);
  if (index < 0 || !names.includes(source) || source === target) return names;
  const reordered = names.filter((name) => name !== source);
  reordered.splice(index, 0, source);
  return reordered;
}
