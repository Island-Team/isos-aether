import { describe, expect, it } from 'vitest';
import fixtures from '../../../../tests/fixtures/isos-interfaces/isos-http-envelope.json';
import { isEnvelope } from '@/services/isos/http-envelope';

describe('canonical HTTP envelope', () => {
  it('uses the same accepted and rejected fixtures as the Rust server', () => {
    for (const value of fixtures.valid) expect(isEnvelope(value)).toBe(true);
    for (const value of fixtures.invalid) expect(isEnvelope(value)).toBe(false);
  });
});
