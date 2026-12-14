// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { InstalledPackage } from '@/services/isos/packages';
import { PackageDiscovery } from '@/components/isos/packages/PackageDiscovery';

const mocks = vi.hoisted(() => ({
  search: vi.fn(),
  release: vi.fn(),
  sources: vi.fn(),
  index: vi.fn(),
  indexRelease: vi.fn(),
  refresh: vi.fn(),
  refreshAll: vi.fn(),
  settings: vi.fn(),
  add: vi.fn(),
  remove: vi.fn(),
}));
vi.mock('@/services/isos/packages', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/packages')>()),
  searchPackageCatalog: mocks.search,
  getCatalogRelease: mocks.release,
  getPackageCatalogSources: mocks.sources,
  searchPackageCatalogIndex: mocks.index,
  getCatalogIndexRelease: mocks.indexRelease,
  refreshPackageCatalogIndex: mocks.refresh,
  refreshAllPackageCatalogIndices: mocks.refreshAll,
  getPackageCenterSourceSettings: mocks.settings,
  addPackageCenterSource: mocks.add,
  removePackageCenterSource: mocks.remove,
}));

afterEach(() => {
  vi.resetAllMocks();
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

it('searches through the local catalog, inspects the exact release and selects its pin', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.sources.mockResolvedValue({ sources: [] });
  const camera = { id: 'vendor/camera', version: '1.2.3', description: 'Camera input' };
  mocks.search.mockResolvedValueOnce({ items: [], next_offset: null });
  mocks.search.mockResolvedValueOnce({ items: [camera], next_offset: 20 });
  mocks.search.mockResolvedValueOnce({ items: [camera], next_offset: null });
  mocks.release.mockResolvedValue({ ...camera, assets: [{ os: 'linux', arch: 'x86_64' }] });
  const select = vi.fn();
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);

  await act(async () => root.render(<PackageDiscovery lang="en" onSelect={select} />));
  const click = async (text: string): Promise<void> => {
    const button = Array.from(container.querySelectorAll('button')).find(
      (entry) => entry.textContent === text,
    );
    expect(button).toBeDefined();
    await act(async () => button?.click());
  };

  await click('Search');
  expect(container.textContent).toContain('No packages found.');
  await click('Search');
  expect(container.textContent).toContain('Camera input');
  await click('Next page');
  expect(mocks.search).toHaveBeenLastCalledWith('', 20, expect.any(AbortSignal));
  await click('Release details');
  expect(mocks.release).toHaveBeenCalledWith('vendor/camera', '1.2.3', expect.any(AbortSignal));
  expect(container.textContent).toContain('linux/x86_64');
  await click('Use this release');
  expect(select).toHaveBeenCalledWith('vendor/camera', '1.2.3');
  await act(async () => root.unmount());
});

it('reports each batch outcome, keeps a failed Center browsable and reloads a refreshed selection from cache', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const now = Math.floor(Date.now() / 1000);
  const lab = {
    source: 'lab',
    revision: 4,
    generated_at: now - 600,
    expires_at: now + 3600,
    expired: false,
    stale: true,
    last_success_at: now - 540,
  };
  const mirror = { ...lab, source: 'mirror', revision: 8, stale: false };
  const camera = { id: 'vendor/camera', version: '1.2.3' };
  const range = { id: 'vendor/range', version: '2.1.0' };
  mocks.sources.mockResolvedValue({ sources: ['lab', 'mirror', 'new'] });
  mocks.index
    .mockResolvedValueOnce({ index: lab, items: [camera], next_offset: null })
    .mockResolvedValueOnce({ index: mirror, items: [range], next_offset: null });
  mocks.refreshAll.mockResolvedValue({
    sources: [
      {
        source: 'lab',
        status: 'failed',
        index: lab,
        error: { code: 'refresh_failed', message: 'Refresh failed' },
      },
      { source: 'mirror', status: 'refreshed', index: mirror },
      {
        source: 'new',
        status: 'failed',
        index: null,
        error: { code: 'refresh_failed', message: 'Refresh failed' },
      },
    ],
  });
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  try {
    await act(async () => root.render(<PackageDiscovery lang="en" onSelect={vi.fn()} />));
    const center = container.querySelector('select')!;
    const select = (value: string) =>
      act(async () => {
        center.value = value;
        center.dispatchEvent(new Event('change', { bubbles: true }));
      });
    const click = (label: string) =>
      act(async () => {
        const button = Array.from(container.querySelectorAll('button')).find(
          (element) => element.textContent === label,
        )!;
        button.click();
      });
    await select('lab');
    await click('Search');
    await click('Refresh all signed indices');
    const rows = container.querySelectorAll('[aria-label="Signed index refresh results"] li');
    expect(rows).toHaveLength(3);
    expect(rows[0].textContent).toContain('labRefresh failedRetained revision 4');
    expect(rows[0].querySelector('time')?.dateTime).toBe(
      new Date(lab.last_success_at * 1000).toISOString(),
    );
    expect(rows[1].textContent).toBe('mirrorRefreshedRevision 8');
    expect(rows[2].textContent).toBe('newRefresh failedNo verified index');
    expect(container.textContent).toContain(camera.id);
    expect(mocks.index).toHaveBeenCalledTimes(1);

    await select('mirror');
    await click('Refresh all signed indices');
    expect(mocks.refreshAll).toHaveBeenCalledTimes(2);
    expect(mocks.refresh).not.toHaveBeenCalled();
    expect(mocks.index).toHaveBeenLastCalledWith(
      'mirror',
      '',
      0,
      expect.any(AbortSignal),
      false,
      {},
    );
    expect(container.textContent).toContain(range.id);
    mocks.indexRelease.mockResolvedValueOnce({ index: mirror, release: range });
    await click('Release details');
    expect(container.textContent).toContain('Use this release');

    mocks.refreshAll.mockResolvedValueOnce({
      sources: [{ source: 'mirror', status: 'failed', index: null }],
    });
    await click('Refresh all signed indices');
    expect(container.textContent).toContain('No verified index');
    expect(container.textContent).not.toContain(range.id);
    expect(container.textContent).not.toContain('Use this release');
  } finally {
    await act(async () => root.unmount());
  }
});

it('uses signed filters across pages and shows exact release history and source-specific installations', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const now = Math.floor(Date.now() / 1000);
  const index = {
    source: 'lab',
    revision: 7,
    generated_at: now - 60,
    expires_at: now + 3600,
    expired: false,
    stale: false,
  };
  const camera = {
    id: 'vendor/camera',
    version: '1.2.3',
    publisher: 'vendor',
    owners: ['eos'],
    contributions: ['type'],
    availability: { state: 'compatible' },
  };
  const older = { id: 'vendor/legacy-camera', version: '1.0.0' };
  const versions = [camera, older];
  mocks.sources.mockResolvedValue({ sources: ['lab', 'other'] });
  mocks.index
    .mockResolvedValueOnce({ index, items: [camera], next_offset: 20 })
    .mockResolvedValueOnce({ index, items: [camera], next_offset: null })
    .mockResolvedValueOnce({ index, items: [camera], next_offset: null });
  mocks.refresh.mockResolvedValue({});
  mocks.indexRelease
    .mockResolvedValueOnce({
      index,
      discovery: camera,
      versions,
      release: {
        ...camera,
        source_url: 'https://github.com/vendor/camera',
        release_url: 'https://github.com/vendor/camera/releases/tag/v1.2.3',
        assets: [{ os: 'linux', arch: 'x86_64', libc: 'glibc>=2.39' }],
        dependencies: [{ id: 'vision/support', version: '2.0.1' }],
        node_contributions: {
          node_types: [{ id: 'vision.camera' }],
          data_types: [{ id: 'vision.frame', version: '1.2' }],
        },
        compatibility: { required_owner_capabilities: [{ owner: 'eos', capability: 'native.v1' }] },
      },
    })
    .mockResolvedValueOnce({
      index,
      versions,
      discovery: { ...older, availability: { state: 'incompatible', reason: 'no_matching_asset' } },
      release: {
        ...older,
        source_url: 'https://github.com@outside.example/vendor/camera',
        release_url: 'javascript:alert(1)',
      },
    });
  const receipt = (source: string, version: string): InstalledPackage => ({
    schema_version: 2,
    id: camera.id,
    version,
    source_commit: null,
    asset_sha256: null,
    local_link: null,
    center: {
      source,
      key_id: 'a'.repeat(64),
      revision: 1,
      snapshot_sha256: 'b'.repeat(64),
      expires_at: now + 3600,
    },
  });
  const installed = [
    receipt('lab', '1.1.0'),
    receipt('other', '9.9.9'),
    { ...receipt('lab', '8.8.8'), available: false },
  ];
  const choose = vi.fn();
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  try {
    await act(async () =>
      root.render(<PackageDiscovery lang="en" installed={installed} onSelect={choose} />),
    );
    const button = (name: string) =>
      [...container.querySelectorAll('button')].find((entry) => entry.textContent === name)!;
    const click = (name: string) => act(async () => button(name).click());
    const select = (input: HTMLSelectElement, value: string) =>
      act(async () => {
        input.value = value;
        input.dispatchEvent(new Event('change', { bubbles: true }));
      });
    await select(container.querySelector('#isos-discover-center')!, 'lab');
    const filterSelects = container.querySelectorAll<HTMLSelectElement>('fieldset select');
    await select(filterSelects[0], 'eos');
    await select(filterSelects[1], 'type');
    await act(async () =>
      container.querySelector<HTMLButtonElement>('fieldset [role="switch"]')!.click(),
    );
    const filters = { owner: 'eos', contribution: 'type', compatible_only: true };
    await click('Search');
    expect(mocks.index).toHaveBeenLastCalledWith(
      'lab',
      '',
      0,
      expect.any(AbortSignal),
      true,
      filters,
    );
    expect(container.textContent).toContain('Installed · 1.1.0');
    expect(container.textContent).toContain('Publisher · vendor · lab');
    expect(container.textContent).toContain('Payload type');
    expect(container.textContent).toContain('Host asset available');
    expect(container.textContent).not.toContain('9.9.9');
    expect(container.textContent).not.toContain('8.8.8');

    await select(filterSelects[0], 'ei');
    await click('Next page');
    expect(mocks.index).toHaveBeenLastCalledWith(
      'lab',
      '',
      20,
      expect.any(AbortSignal),
      true,
      filters,
    );
    await click('Refresh signed index');
    expect(mocks.index).toHaveBeenLastCalledWith(
      'lab',
      '',
      0,
      expect.any(AbortSignal),
      false,
      filters,
    );

    await click('Release details');
    expect(container.textContent).toContain('vision/support@2.0.1');
    expect(container.textContent).toContain('eos · native.v1');
    expect(container.textContent).toContain('vision.camera');
    expect(container.textContent).toContain('vision.frame@v1.2');
    expect(container.textContent).toContain('linux/x86_64 · glibc>=2.39');
    expect([...container.querySelectorAll('a')].map((link) => link.href)).toEqual([
      'https://github.com/vendor/camera',
      'https://github.com/vendor/camera/releases/tag/v1.2.3',
    ]);
    await click('Use this release');
    expect(choose).toHaveBeenCalledWith(camera.id, camera.version, 'lab');

    const history = container.querySelector<HTMLSelectElement>('.isos-discovery__history select')!;
    await select(history, `${older.id}@${older.version}`);
    expect(mocks.indexRelease).toHaveBeenLastCalledWith(
      'lab',
      older.id,
      older.version,
      expect.any(AbortSignal),
    );
    expect([...history.options].map((option) => option.value)).toEqual(
      [camera, older].map((pin) => `${pin.id}@${pin.version}`),
    );
    expect(container.textContent).toContain('No matching host asset');
    expect(container.querySelector('a')).toBeNull();
    expect(button('Use this release').disabled).toBe(true);
  } finally {
    await act(async () => root.unmount());
  }
});

it('preserves expired offline results, refreshes explicitly and selects the exact Center', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const camera = { id: 'vendor/camera', version: '1.2.3', description: 'Camera input' };
  const index = {
    source: 'lab',
    revision: 1,
    generated_at: 0,
    expires_at: 1,
    expired: true,
    stale: true,
  };
  const fresh = {
    ...index,
    revision: 2,
    expires_at: Math.floor(Date.now() / 1000) + 3600,
    expired: false,
    stale: false,
  };
  mocks.sources.mockResolvedValue({ sources: ['lab'] });
  mocks.index.mockResolvedValueOnce({ index, items: [camera], next_offset: null });
  mocks.index.mockResolvedValueOnce({ index: fresh, items: [camera], next_offset: null });
  mocks.indexRelease.mockResolvedValueOnce({ index, release: camera });
  mocks.indexRelease.mockResolvedValueOnce({ index: fresh, release: camera });
  mocks.refresh.mockRejectedValueOnce(new Error('Offline'));
  mocks.refresh.mockResolvedValueOnce({});
  const select = vi.fn();
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(<PackageDiscovery lang="en" onSelect={select} />));
  const button = (text: string) =>
    Array.from(container.querySelectorAll('button')).find((entry) => entry.textContent === text)!;
  const center = container.querySelector('select')!;
  await act(async () => {
    center.value = 'lab';
    center.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await act(async () => button('Search').click());
  expect(mocks.search).not.toHaveBeenCalled();
  expect(mocks.index).toHaveBeenCalledWith('lab', '', 0, expect.any(AbortSignal), true, {});
  await act(async () => button('Release details').click());
  expect(button('Use this release').disabled).toBe(true);
  expect(container.textContent).toContain(
    'You can browse it and must refresh before installation.',
  );
  await act(async () => button('Refresh signed index').click());
  expect(container.querySelector('[role="alert"]')?.textContent).toBe('Offline');
  expect(container.textContent).toContain('vendor/camera@1.2.3');
  await act(async () => button('Refresh signed index').click());
  expect(mocks.index).toHaveBeenLastCalledWith('lab', '', 0, expect.any(AbortSignal), false, {});
  await act(async () => button('Release details').click());
  expect(button('Use this release').disabled).toBe(false);
  await act(async () => button('Use this release').click());
  expect(select).toHaveBeenCalledWith('vendor/camera', '1.2.3', 'lab');
  await act(async () => root.unmount());
});

it('adds and removes a signed source while preserving selection when removal fails', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const key = '1'.repeat(64);
  const fields = {
    id: 'lab',
    url: 'https://center.example',
    public_key: key,
    namespaces: ['vendor', 'community'],
  };
  const lab = { ...fields, enabled: true, index_schema: 2, refresh_interval_seconds: 86400 };
  const disabled = { ...lab, id: 'old', enabled: false };
  mocks.sources.mockResolvedValue({ sources: [] });
  mocks.settings.mockResolvedValueOnce({ sources: [disabled] });
  mocks.settings.mockResolvedValueOnce({ sources: [disabled, lab] });
  mocks.settings.mockResolvedValueOnce({ sources: [disabled] });
  mocks.add.mockResolvedValueOnce(lab);
  mocks.remove.mockRejectedValueOnce(new Error('Source is used as a mirror'));
  mocks.remove.mockResolvedValueOnce(lab);
  mocks.index.mockResolvedValue({
    items: [{ id: 'vendor/camera', version: '1.2.3' }],
    next_offset: null,
  });

  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  await act(async () => root.render(<PackageDiscovery lang="en" onSelect={vi.fn()} />));
  const click = async (label: string) => {
    const button = Array.from(container.querySelectorAll('button')).find(
      (entry) => entry.textContent === label || entry.getAttribute('aria-label') === label,
    );
    expect(button).toBeDefined();
    await act(async () => button?.click());
  };

  await click('Manage Package Centers');
  expect(container.textContent).toContain('Disabled');
  for (const [name, value] of Object.entries({ ...fields, namespaces: 'vendor, community' })) {
    const field = container.querySelector<HTMLInputElement>(`input[name="${name}"]`)!;
    field.value = value;
  }
  await click('Add source');
  expect(mocks.add).toHaveBeenCalledWith({ ...fields, index_schema: 2 });
  expect(mocks.settings).toHaveBeenCalledTimes(2);
  const center = container.querySelector<HTMLSelectElement>('select')!;
  expect(Array.from(center.options, (option) => option.value)).toEqual(['', 'lab']);
  await act(async () => {
    center.value = 'lab';
    center.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await click('Search');
  expect(container.textContent).toContain('vendor/camera');
  await click('Remove source lab');
  expect(mocks.remove).not.toHaveBeenCalled();
  await click('Confirm removal');
  expect(mocks.remove).toHaveBeenCalledWith('lab');
  expect(center.value).toBe('lab');
  expect(container.textContent).toContain('vendor/camera');
  expect(container.querySelector('[role="alert"]')?.textContent).toBe('Source is used as a mirror');
  await click('Confirm removal');
  expect(mocks.settings).toHaveBeenCalledTimes(3);
  expect(container.querySelector('select')).toBeNull();
  expect(container.textContent).not.toContain('vendor/camera');
  await act(async () => root.unmount());
});
