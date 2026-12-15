import { expect, it } from 'vitest';
import {
  adapterSettingDataType,
  parseSetting,
  settingValue,
} from '@/components/isos/graph/SettingEditor';

it('round trips selected EI numeric settings as JSON numbers', () => {
  expect(parseSetting(settingValue(8, 'positive_integer'), 'positive_integer')).toBe(8);
  expect(parseSetting(settingValue(0.25, 'positive_number'), 'positive_number')).toBe(0.25);
  expect(parseSetting('0', 'positive_number')).toBe(0);
  expect(() => parseSetting('Infinity', 'positive_number')).toThrow();
  expect(
    parseSetting(
      settingValue(30, adapterSettingDataType('frequency_hz')),
      adapterSettingDataType('frequency_hz'),
    ),
  ).toBe(30);
  expect(adapterSettingDataType('device_id')).toBe('string');
});

it('retains owner-managed endpoints as structured display values', () => {
  const endpoint = { host: '127.0.0.1', port: 16060 };
  expect(JSON.parse(settingValue(endpoint, 'endpoint'))).toEqual(endpoint);
});

it('round trips generic setting values without changing their JSON types', () => {
  for (const [type, value] of [
    ['boolean', true],
    ['integer', -2],
    ['number', 0.25],
    ['array', ['Shift', 'Alt']],
    ['object', { key: 'KeyW' }],
  ] as const) {
    expect(parseSetting(settingValue(value, type), type)).toEqual(value);
  }
  expect(() => parseSetting('{', 'object')).toThrow();
  expect(() => parseSetting('{}', 'array')).toThrow();
});
