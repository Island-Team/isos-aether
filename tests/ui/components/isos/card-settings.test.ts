import { describe, expect, it } from 'vitest';
import { pickCardFields } from '@/components/isos/card-settings';
import type { SettingDefinition } from '../../../../contract/isos/client/isos.v0.1.6';

const field = (name: string, dataType: SettingDefinition['data_type'] = 'string', selector?: SettingDefinition['selector']): SettingDefinition => ({ name, data_type: dataType, required: false, selector });

describe('pickCardFields', () => {
  it('puts selector settings in the primary slot in declaration order', () => {
    const fields = pickCardFields([
      field('device_id', 'string', { provider: 'package', resource: 'camera' }),
      field('service_instance', 'string', { provider: 'package', resource: 'service' }),
    ]);
    expect(fields.map((item) => [item.slot, item.field.name])).toEqual([
      ['primary', 'device_id'],
      ['primary', 'service_instance'],
    ]);
  });

  it('puts allowlisted string and endpoint settings in the environment slot', () => {
    const fields = pickCardFields([
      field('service_url', 'endpoint'),
      field('model_alias', 'string'),
    ]);
    expect(fields.map((item) => [item.slot, item.field.name])).toEqual([
      ['environment', 'service_url'],
      ['environment', 'model_alias'],
    ]);
  });

  it('keeps the two slots disjoint and in declaration order', () => {
    const fields = pickCardFields([
      field('description'),
      field('device_id', 'string', { provider: 'package', resource: 'camera' }),
      field('service_url', 'endpoint'),
      field('model', 'string'),
    ]);
    expect(fields.map((item) => `${item.slot}:${item.field.name}`)).toEqual([
      'primary:device_id',
      'environment:service_url',
      'environment:model',
    ]);
  });

  it('caps each slot at three fields', () => {
    const fields = pickCardFields([
      field('a', 'string', { provider: 'package', resource: 'a' }),
      field('b', 'string', { provider: 'package', resource: 'b' }),
      field('c', 'string', { provider: 'package', resource: 'c' }),
      field('d', 'string', { provider: 'package', resource: 'd' }),
      field('service_url', 'endpoint'),
      field('endpoint', 'endpoint'),
      field('address', 'endpoint'),
      field('host', 'string'),
    ]);
    expect(fields.filter((item) => item.slot === 'primary')).toHaveLength(3);
    expect(fields.filter((item) => item.slot === 'environment')).toHaveLength(3);
  });

  it('ignores allowlisted names with a non-renderable data type', () => {
    expect(pickCardFields([field('service_url', 'object')])).toEqual([]);
    expect(pickCardFields([field('model_alias', 'string_array')])).toEqual([]);
  });

  it('ignores names that are not on the allowlist', () => {
    expect(pickCardFields([field('server', 'string'), field('model_path', 'string')])).toEqual([]);
  });

  it('never puts a selector setting in the environment slot', () => {
    const fields = pickCardFields([field('service_url', 'endpoint', { provider: 'package', resource: 'url' })]);
    expect(fields).toHaveLength(1);
    expect(fields[0].slot).toBe('primary');
  });

  it('returns nothing when the type declares no matching field', () => {
    expect(pickCardFields([])).toEqual([]);
    expect(pickCardFields([field('label'), field('count', 'integer')])).toEqual([]);
  });

  it('follows the declaration order when it changes', () => {
    const first = pickCardFields([field('service_url', 'endpoint'), field('model_alias', 'string')]);
    const second = pickCardFields([field('model_alias', 'string'), field('service_url', 'endpoint')]);
    expect(first.map((item) => item.field.name)).toEqual(['service_url', 'model_alias']);
    expect(second.map((item) => item.field.name)).toEqual(['model_alias', 'service_url']);
  });

  it('matches allowlisted names case-insensitively', () => {
    expect(pickCardFields([field('Service_URL', 'endpoint')]).map((item) => item.field.name)).toEqual(['Service_URL']);
  });
});
