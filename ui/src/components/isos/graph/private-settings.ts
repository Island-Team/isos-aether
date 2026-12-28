import type { NodeTypeDefinition, SettingDefinition } from '@/services/isos/node-graph';

type Settings = Record<string, unknown>;

export function privateSettingFields(definition?: NodeTypeDefinition): SettingDefinition[] {
  const fields = definition?.settings || [];
  return fields.some((field) => field.name === 'private_profile')
    ? fields.filter((field) => field.private && field.name !== 'private_profile')
    : [];
}

export function privateProfileName(settings?: Settings): string {
  const value = settings?.private_profile;
  return typeof value === 'string' ? value : '';
}

export function privateProfileLinked(settings?: Settings): boolean {
  return !!privateProfileName(settings);
}
