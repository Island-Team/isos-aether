import { expect, it } from 'vitest';
import { privateProfileLinked, privateProfileName } from '@/components/isos/graph/private-settings';

it('links private settings only through a named private profile', () => {
  const fields = { connection_profile: 'other', api_key_ref: 'old' };
  expect(privateProfileLinked(fields)).toBe(false);
  expect(privateProfileName({ ...fields, private_profile: 'model' })).toBe('model');
  expect(privateProfileLinked({ private_profile: 'model' })).toBe(true);
  expect(privateProfileLinked({ private_profile: '' })).toBe(false);
});
