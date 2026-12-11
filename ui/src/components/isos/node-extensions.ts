import type { NodeTypeDefinition } from '@/services/isos/node-graph';

export interface StringPresentation { widget: 'text' | 'multiline'; placeholder?: string; rows?: number }
export interface StringConstraints { min_length?: number; max_length?: number }
interface ExtensionSupport {
  error?: string;
  presentation: Record<string, StringPresentation>;
  constraints: Record<string, StringConstraints>;
}
const object = (value: unknown): value is Record<string, unknown> => !!value && typeof value === 'object' && !Array.isArray(value);
const keys = (value: Record<string, unknown>, allowed: string[]): boolean => Object.keys(value).every((key) => allowed.includes(key));

/** Catalog metadata never grants executable behavior; unknown required features block editing. */
export function nodeExtensionSupport(type: NodeTypeDefinition): ExtensionSupport {
  const result: ExtensionSupport = { presentation: Object.create(null) as Record<string, StringPresentation>, constraints: Object.create(null) as Record<string, StringConstraints> };
  const reject = (reason: string): ExtensionSupport => ({ presentation: Object.create(null) as Record<string, StringPresentation>, constraints: Object.create(null) as Record<string, StringConstraints>, error: reason });
  if (type.extensions === undefined) return result;
  if (!Array.isArray(type.extensions) || type.extensions.length > 32) return reject('Invalid node extensions.');
  const seen = new Set<string>();
  for (const extension of type.extensions) {
    if (!object(extension) || !keys(extension, ['id', 'version', 'kind', 'required', 'config']) || typeof extension.id !== 'string' || !/^([a-z][a-z0-9_]*\.)+[a-z][a-z0-9_]*$/.test(extension.id) || extension.id.length > 128 || typeof extension.version !== 'string' || !extension.version.trim() || [...extension.version].length > 32 || !['presentation', 'validation'].includes(extension.kind) || typeof extension.required !== 'boolean' || !object(extension.config) || new TextEncoder().encode(JSON.stringify(extension.config)).length > 65536 || seen.has(extension.id)) return reject('Invalid node extension descriptor.');
    seen.add(extension.id);
    const presentation = extension.id === 'isos.node.presentation';
    const constraints = extension.id === 'isos.node.string_constraints';
    if (!presentation && !constraints) {
      if (extension.kind !== 'presentation' || extension.required) return reject(`Unsupported node extension: ${extension.id}@${extension.version}.`);
      continue;
    }
    if (extension.version !== '1' || extension.kind !== (presentation ? 'presentation' : 'validation') || extension.required !== !presentation || !keys(extension.config, ['settings']) || !object(extension.config.settings) || (!Object.keys(extension.config.settings).length || Object.keys(extension.config.settings).length > 64)) return reject(`Invalid node extension: ${extension.id}.`);
    for (const [name, config] of Object.entries(extension.config.settings)) {
      const field = type.settings.find((setting) => setting.name === name);
      if (!field || field.data_type !== 'string' || !object(config)) return reject(`Invalid extension setting: ${name}.`);
      if (presentation) {
        if (field.selector || !!field.choices?.length || !keys(config, ['widget', 'placeholder', 'rows']) || typeof config.widget !== 'string' || !['text', 'multiline'].includes(config.widget) || config.placeholder !== undefined && (typeof config.placeholder !== 'string' || [...config.placeholder].length > 256) || config.rows !== undefined && (config.widget !== 'multiline' || !Number.isInteger(config.rows) || Number(config.rows) < 2 || Number(config.rows) > 20)) return reject(`Invalid presentation setting: ${name}.`);
        result.presentation[name] = config as unknown as StringPresentation;
      } else {
        if (!keys(config, ['min_length', 'max_length']) || !Object.keys(config).length || Object.values(config).some((bound) => !Number.isSafeInteger(bound) || Number(bound) < 0 || Number(bound) > 1048576) || config.min_length !== undefined && config.max_length !== undefined && Number(config.min_length) > Number(config.max_length)) return reject(`Invalid string constraints: ${name}.`);
        result.constraints[name] = config as StringConstraints;
        if (field.default !== undefined && stringConstraintError(field.default, result.constraints[name])) return reject(`Invalid default for constrained setting: ${name}.`);
      }
    }
  }
  return result;
}

/** Length means Unicode code points, matching the owner validators rather than UTF-16 units. */
export function stringConstraintError(value: unknown, constraints?: StringConstraints): string | undefined {
  if (value === undefined || !constraints) return undefined;
  if (typeof value !== 'string') return 'Expected a string.';
  const length = [...value].length;
  if (constraints.min_length !== undefined && length < constraints.min_length || constraints.max_length !== undefined && length > constraints.max_length) return `Expected ${constraints.min_length ?? 0}…${constraints.max_length ?? '∞'} Unicode characters.`;
  return undefined;
}

export function nodeExtensionError(type: NodeTypeDefinition, settings?: Record<string, unknown>): string | undefined {
  const support = nodeExtensionSupport(type);
  return support.error || type.settings.map((field) => {
    const value = settings && Object.prototype.hasOwnProperty.call(settings, field.name) ? settings[field.name] : field.default;
    const error = stringConstraintError(value, support.constraints[field.name]);
    return error ? `${field.name}: ${error}` : undefined;
  }).find(Boolean);
}


/** Choose a renderer only for the exact server-owned Workbench declaration. */
export function workbenchComponent(type?: NodeTypeDefinition): 'button' | 'text_input' | undefined {
  if (type?.core !== 'isos' || type.layer !== 'ui' || type.package
      || type.implementation?.kind !== 'built_in' || type.implementation.interface !== 'isos.ui.node.v1'
      || type.implementation.version !== '1') return;
  const candidates = type.extensions?.filter((ext) => ext.id === 'isos.ui.component');
  if (candidates?.length !== 1) return;
  const extension = candidates[0];
  if (extension.version !== '1' || extension.kind !== 'presentation' || extension.required
      || !object(extension.config) || !keys(extension.config, ['component', 'event'])) return;
  const { component, event } = extension.config;
  if (component === 'button' && event === 'activate') return component;
  if (component === 'text_input' && event === 'submit') return component;
}
