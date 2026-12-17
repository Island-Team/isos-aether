// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { OpenAIConnectionEditor } from '@/components/isos/graph/GraphInspector';
import { IsosApiError, request } from '@/services/isos/api-client';

vi.mock('@/services/isos/api-client', async (original) => ({
  ...(await original<typeof import('@/services/isos/api-client')>()),
  request: vi.fn(),
}));

const base = 'https://provider.example/api/v1';
const host = document.createElement('div');
let root: ReturnType<typeof createRoot>;
afterEach(async () => {
  await act(async () => root.unmount());
  vi.unstubAllGlobals();
  vi.resetAllMocks();
});

async function render(url = base, stored = false) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  root = createRoot(host);
  const change = vi.fn();
  await act(async () =>
    root.render(
      <OpenAIConnectionEditor baseUrl={url} stored={stored} lang="cn" onChange={change} />,
    ),
  );
  const [address, key] = host.querySelectorAll('input');
  const save = () => act(async () => host.querySelector('button')!.click());
  return { address, key, save, change };
}

async function enter(input: HTMLInputElement, value: string) {
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, value);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
}

it.each(['  fixture-token  ', '  BEARER  fixture-token  ', 'fixture-token'])(
  'normalizes pasted keys without putting the secret in graph settings',
  async (value) => {
    const { key, save, change } = await render('  ' + base + ' ');
    await enter(key, value);
    vi.mocked(request).mockResolvedValueOnce({ api_key_ref: 'ref' });
    await save();
    expect(request).toHaveBeenCalledWith(
      '/model-credentials',
      'POST',
      { base_url: base, api_key: 'fixture-token' },
      expect.any(AbortSignal),
    );
    expect(change).toHaveBeenCalledWith('ref');
    expect(key.value).toBe('');
  },
);

it.each([
  ['not-a-url', 'fixture-token', '基础 URL'],
  [base + '?bad', 'fixture-token', '基础 URL'],
  ['http://remote.example', 'fixture-token', 'HTTPS'],
  [base, 'fixture token', 'API 密钥'],
  [base, 'Bearer ', 'API 密钥'],
  [base, '密钥', 'API 密钥'],
  [base, 'https://example.org', '网址'],
])('rejects malformed fields locally', async (url, value, expected) => {
  const { key, save, change } = await render(url);
  await enter(key, value);
  await save();
  expect(request).not.toHaveBeenCalled();
  expect(change).not.toHaveBeenCalled();
  expect(host.querySelector('[role=alert]')?.textContent).toContain(expected);
  expect(host.textContent).not.toContain('fixture');
  await enter(key, 'corrected');
  expect(host.querySelector('[role=alert]')).toBeNull();
});

it.each([
  [400, '格式'],
  [503, '凭据存储'],
  [403, '管理器'],
] as const)('explains failure %i without exposing response text', async (status, message) => {
  const { key, save, change } = await render();
  await enter(key, 'fixture-token');
  vi.mocked(request).mockRejectedValueOnce(new IsosApiError('fixture-token', status));
  await save();
  expect(host.querySelector('[role=alert]')?.textContent).toContain(message);
  expect(host.textContent).not.toContain('fixture-token');
  expect(change).not.toHaveBeenCalled();
});

it('shows the saved binding without silently using the schema default for replacement', async () => {
  const { address, save, change } = await render('http://127.0.0.1:8080/v1', true);
  expect(address.value).toBe('');
  expect(host.querySelector('[role=status]')?.textContent).toContain('连接已保存');
  await save();
  expect(request).not.toHaveBeenCalled();
  await enter(address, 'http://localhost:8080/v1');
  vi.mocked(request).mockResolvedValueOnce({ api_key_ref: 'replacement' });
  await save();
  expect(change).toHaveBeenCalledWith('replacement');
});
