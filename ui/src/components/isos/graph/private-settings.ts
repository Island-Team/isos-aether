import type { NodeTypeDefinition, SettingDefinition } from '@/services/isos/node-graph';

type Settings = Record<string, unknown>;

export function privateSettingFields(definition?: NodeTypeDefinition): SettingDefinition[] {
  const fields = definition?.settings || [];
  return fields.some((field) => field.name === 'private_profile')
    ? fields.filter((field) => field.private && field.name !== 'private_profile')
    : [];
}

export function privateProfileName(settings?: Settings): string {
  const value = settings?.private_profile ?? settings?.connection_profile;
  return typeof value === 'string' ? value : '';
}

/** Retired model credential selectors are recognized only to migrate existing graphs. */
export function legacyPrivateSelectors(definition?: NodeTypeDefinition): string[] {
  const fields = definition?.settings || [];
  return privateSettingFields(definition).length
    ? ['connection_profile', 'api_key_ref', 'api_key_env'].filter((name) =>
        fields.some((field) => field.name === name),
      )
    : [];
}

/** An opaque legacy file reference also binds the connection until migrated or unlinked. */
export function privateProfileLinked(
  settings?: Settings,
  definition?: NodeTypeDefinition,
): boolean {
  return (
    !!privateProfileName(settings) ||
    (legacyPrivateSelectors(definition).includes('api_key_ref') &&
      typeof settings?.api_key_ref === 'string' &&
      !!settings.api_key_ref)
  );
}
