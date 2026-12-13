import { afterEach, describe, expect, it, vi } from 'vitest';
import { createIsosClient, isLoopbackOrigin, isosSocketUrl } from '@/services/isos/transport';

afterEach(() => { vi.unstubAllGlobals(); });

describe('shared IsOS transport', () => {
  it('resolves HTTP and WebSocket paths from an origin with a trailing slash', async () => {
    const origin = 'http://127.0.0.1:17000/';
    const fetchMock = vi.fn().mockResolvedValue({ ok: true, json: async () => ({ schema_version: '0.1.0', ok: true, data: {}, error: null }) });
    vi.stubGlobal('fetch', fetchMock);
    await createIsosClient(origin)('/graph');
    expect(fetchMock.mock.calls[0][0]).toBe('http://127.0.0.1:17000/api/isos/v1/graph');
    expect(isosSocketUrl(origin, '/runtime/status/ws').href).toBe('ws://127.0.0.1:17000/api/isos/v1/runtime/status/ws');
  });

  it('accepts only a loopback origin', () => {
    expect(isLoopbackOrigin('http://127.0.0.1:17000')).toBe(true);
    expect(isLoopbackOrigin('https://127.0.0.1:17000')).toBe(false);
    expect(isLoopbackOrigin('http://example.com:17000')).toBe(false);
    expect(() => createIsosClient('http://example.com:17000')).toThrow('127.0.0.1');
  });
  it('uses only the IsOS API namespace and preserves typed failures', async () => {
    const fetchMock = vi.fn().mockResolvedValue({ ok: false, status: 503, json: async () => ({ schema_version: '0.1.0', ok: false, data: null, error: { code: 'owner_unavailable', message: 'EOS unavailable', details: null, correlation_id: 'req-1' } }) });
    vi.stubGlobal('fetch', fetchMock);
    const client = createIsosClient('http://127.0.0.1:17000');
    await expect(client('/cores/readiness')).rejects.toMatchObject({ status: 503, code: 'owner_unavailable' });
    expect(fetchMock.mock.calls[0][0]).toBe('http://127.0.0.1:17000/api/isos/v1/cores/readiness');
    await expect(client('//example.com')).rejects.toThrow('path must be absolute');
  });
  it('shows the first public validation diagnostic and request reference', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: false, status: 422, json: async () => ({ schema_version: '0.1.0', ok: false, data: null, error: { code: 'admission_rejected', message: 'request failed validation', details: { diagnostics: [{ path: '/cores/eos/layers/hardware', code: 'source_invalid', message: 'camera frequency must be within range' }] }, correlation_id: 'req-42' } }) }));
    const client = createIsosClient('http://127.0.0.1:17000');
    await expect(client('/graph', 'PUT')).rejects.toMatchObject({
      status: 422, code: 'source_invalid', correlationId: 'req-42',
      message: 'request failed validation: /cores/eos/layers/hardware: camera frequency must be within range (request req-42)',
    });
  });
  it('preserves server-specific conflicts and their request reference', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: false, status: 409, json: async () => ({ schema_version: '0.1.0', ok: false, data: null, error: { code: 'run_conflict', message: 'EOS still holds an old run', details: { diagnostics: [{ path: '/owners/eos', code: 'run_conflict', message: 'Confirm Stop before starting another run' }] }, correlation_id: 'req-43' } }) }));
    const client = createIsosClient('http://127.0.0.1:17000');
    await expect(client('/deployment/run', 'POST')).rejects.toMatchObject({ status: 409, code: 'run_conflict', message: 'EOS still holds an old run: /owners/eos: Confirm Stop before starting another run (request req-43)' });
  });
});
