import { afterEach, expect, it, vi } from 'vitest';
import fixture from '../../../rust/isos-foundation/fixtures/identity.json';
import { newEventId } from '@/services/isos/event-identity';

afterEach(() => { vi.unstubAllGlobals(); });

it('encodes 128 random bits as the shared Foundation root', () => {
  const getRandomValues = vi.fn((bytes: Uint8Array) => {
    expect(bytes.length).toBe(16);
    for (let index = 0; index < bytes.length; index += 1) {
      bytes[index] = index % 8 * 0x22 + 1;
    }
    return bytes;
  });
  vi.stubGlobal('crypto', { getRandomValues });
  expect(newEventId()).toBe(fixture.valid[0].id);
  expect(getRandomValues).toHaveBeenCalledOnce();
});
