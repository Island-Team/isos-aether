// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { IsosApiError } from '@/services/isos/api-client';
import { DeploymentPanel } from '@/components/isos/deployment/DeploymentPanel';

const mock = vi.hoisted(() => ({ request: vi.fn(), publishUiMessage: vi.fn() }));
vi.mock('@/services/isos/api-client', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/api-client')>()),
  request: mock.request,
}));
vi.mock('@/services/isos/deployment', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/deployment')>()),
  subscribeRuntimeStatus: () => () => {},
}));
vi.mock('@/services/isos/ui-messages', () => ({ publishUiMessage: mock.publishUiMessage }));

afterEach(() => {
  vi.restoreAllMocks();
  vi.resetAllMocks();
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

it.each([
  { uuidStore: false, lang: 'en' },
  { uuidStore: true, lang: 'en' },
  { uuidStore: true, lang: 'cn' },
] as const)(
  'shows signed approval in $lang with UUID mode $uuidStore',
  async ({ uuidStore, lang }) => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    const pin = { id: 'vendor/camera', version: '1.2.3' };
    const labels =
      lang === 'cn'
        ? {
            search: '搜索',
            details: '发行版详情',
            choose: '选择此发行版',
            install: '从目录安装',
            center: '软件包中心',
            aliases: '依赖别名',
          }
        : {
            search: 'Search',
            details: 'Release details',
            choose: 'Use this release',
            install: 'Install from catalog',
            center: 'Package Center',
            aliases: 'Dependency aliases',
          };
    const signed = { ...pin, center: 'lab', ...(uuidStore ? { uuid_store: true } : {}) };
    const uuid = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
    const index = {
      source: 'lab',
      revision: 2,
      generated_at: 0,
      expires_at: Math.floor(Date.now() / 1000) + 3600,
      stale: false,
      expired: false,
    };
    const approval = 'signed-plan';
    let previewCenter = 'other';
    mock.request.mockImplementation(async (path: string) => {
      const [endpoint] = path.split('?');
      switch (endpoint) {
        case '/packages':
          return { installed: [] };
        case '/packages/index/sources':
          return { sources: ['lab'] };
        case '/packages/index':
          return { items: [pin], next_offset: null, index };
        case '/packages/index/release':
          return { release: pin, index };
        case '/packages/preview-download':
          return {
            preview: {
              ...pin,
              publisher: 'vendor',
              url: 'https://example.org/camera.gz',
              size_bytes: 13,
              sha256: 'a'.repeat(64),
              trust: 'signed',
              approval,
              ...(uuidStore ? { package_uuid: uuid } : {}),
              plan: {
                packages: [
                  { id: 'vendor/filter', version: '2.0.0', installed: false, source: null },
                  {
                    ...pin,
                    installed: false,
                    source: null,
                    ...(uuidStore
                      ? { dependency_aliases: { 'vendor/old-filter': 'vendor/filter' } }
                      : {}),
                  },
                ],
                center: { source: previewCenter },
                ...(uuidStore ? { uuid_store: true } : {}),
              },
            },
          };
        case '/packages/install':
          return {};
        case '/graph':
          return {
            graph: {
              version: '0.2.2',
              robot: { id: 'test', name: 'Test' },
              eos_instances: {},
              nodes: {},
            },
            revision: '',
          };
        case '/runtime/process-status':
          return { state: 'stopped', processes: [] };
        case '/system/health':
          return { owners: [] };
        case '/cores/readiness':
          return { cores: [] };
        default:
          return {};
      }
    });
    const confirm = vi
      .spyOn(window, 'confirm')
      .mockReturnValueOnce(false)
      .mockReturnValueOnce(true);
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    await act(async () =>
      root.render(<DeploymentPanel lang={lang} onOpenGraph={() => {}} graphDirty={false} />),
    );
    const click = async (title: string) => {
      const button = Array.from(container.querySelectorAll('button')).find(
        (entry) => entry.textContent === title,
      );
      expect(button).toBeDefined();
      await act(async () => button!.click());
    };
    const center = container.querySelector<HTMLSelectElement>('#isos-discover-center')!;
    await act(async () => {
      center.value = 'lab';
      center.dispatchEvent(new Event('change', { bubbles: true }));
    });
    await click(labels.search);
    await click(labels.details);
    await click(labels.choose);
    if (uuidStore)
      await act(async () =>
        container
          .querySelector<HTMLButtonElement>(
            '.isos-deployment__package-install .isos-deployment__link-preview button[role="switch"]',
          )!
          .click(),
      );
    await click(labels.install);
    expect(confirm).not.toHaveBeenCalled();
    expect(mock.request.mock.calls.some(([path]) => path === '/packages/install')).toBe(false);

    previewCenter = 'lab';
    await click(labels.install);
    expect(confirm).toHaveBeenCalledWith(expect.stringContaining(`${labels.center}: lab`));
    expect(confirm).toHaveBeenCalledWith(expect.stringContaining('vendor/filter@2.0.0'));
    if (uuidStore) {
      expect(confirm).toHaveBeenCalledWith(expect.stringContaining(`UUID: ${uuid}`));
      expect(confirm).toHaveBeenCalledWith(
        expect.stringContaining(
          `${labels.aliases}\nvendor/old-filter → vendor/filter (vendor/camera@1.2.3)`,
        ),
      );
    } else {
      expect(confirm).not.toHaveBeenCalledWith(expect.stringContaining(labels.aliases));
    }
    expect(mock.request.mock.calls.some(([path]) => path === '/packages/install')).toBe(false);

    await click(labels.install);
    expect(mock.request).toHaveBeenCalledWith('/packages/preview-download', 'POST', signed);
    expect(mock.request).toHaveBeenCalledWith('/packages/install', 'POST', { ...signed, approval });
    expect(
      mock.request.mock.calls.some(
        ([path]) =>
          path.startsWith('/packages/catalog?') || path.startsWith('/packages/catalog/release?'),
      ),
    ).toBe(false);
    await act(async () => root.unmount());
  },
);

it.each([false, true])(
  'reviews a signed update using its original storage mode (UUID = %s)',
  async (uuidStore) => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    const uuid = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
    const key = 'a'.repeat(64);
    const installed = { id: 'vendor/camera', version: '1.2.3' };
    const candidate = {
      id: uuidStore ? 'vendor/renamed-camera' : installed.id,
      version: '1.2.4',
      release_sha256: 'c'.repeat(64),
    };
    const selector = {
      id: uuidStore ? uuid : candidate.id,
      version: candidate.version,
      center: 'lab',
      ...(uuidStore ? { uuid_store: true } : {}),
    };
    const approval = 'exact-plan';
    let previewKey = 'b'.repeat(64);
    let previewDigest = candidate.release_sha256;
    mock.request.mockImplementation(async (path: string) => {
      switch (path.split('?')[0]) {
        case '/packages/updates/signed':
          return {
            rows: [
              {
                ...installed,
                source: 'lab',
                key_id: key,
                ...(uuidStore ? { package_uuid: uuid } : {}),
                uuid_store: uuidStore,
                candidate,
                status: 'available',
                profiles: ['calibration'],
              },
              {
                id: 'vendor/arm',
                version: '1.0.0',
                source: 'lab',
                key_id: key,
                uuid_store: false,
                status: 'index_unavailable',
                profiles: [],
              },
            ],
          };
        case '/packages':
          return { installed: [] };
        case '/packages/index/sources':
          return { sources: ['lab'] };
        case '/packages/preview-download':
          return {
            preview: {
              ...candidate,
              publisher: 'vendor',
              url: 'https://example.org/camera.gz',
              size_bytes: 13,
              sha256: 'a'.repeat(64),
              release_sha256: previewDigest,
              trust: 'signed',
              approval,
              ...(uuidStore ? { package_uuid: uuid } : {}),
              plan: {
                center: { source: 'lab', key_id: previewKey },
                ...(uuidStore ? { uuid_store: true } : {}),
                packages: [],
              },
            },
          };
        case '/packages/install':
          return {};
        case '/graph':
          return {
            graph: {
              version: '0.2.2',
              robot: { id: 'test', name: 'Test' },
              eos_instances: {},
              nodes: {},
            },
            revision: '',
          };
        case '/runtime/process-status':
          return { state: 'stopped', processes: [] };
        case '/system/health':
          return { owners: [] };
        case '/cores/readiness':
          return { cores: [] };
        default:
          return {};
      }
    });
    const confirm = vi
      .spyOn(window, 'confirm')
      .mockReturnValueOnce(false)
      .mockReturnValueOnce(true);
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    const requested = (path: string) => mock.request.mock.calls.some(([called]) => path === called);
    const click = async (label: string) => {
      const button = Array.from(container.querySelectorAll('button')).find(
        (entry) => entry.textContent === label,
      );
      expect(button).toBeDefined();
      await act(async () => button!.click());
    };
    try {
      await act(async () =>
        root.render(<DeploymentPanel lang="en" onOpenGraph={() => {}} graphDirty={false} />),
      );
      expect(requested('/packages/updates/signed')).toBe(false);
      await click('Updates');
      expect(requested('/packages/updates/signed')).toBe(true);
      expect(requested('/packages/preview-download')).toBe(false);
      expect(container.textContent).toContain(`${installed.id}@${installed.version}`);
      expect(container.textContent).toContain(`${candidate.id}@${candidate.version}`);
      expect(container.textContent).toContain('calibration');
      expect(container.textContent).toContain('Fresh signed index unavailable');

      await click('Review update');
      expect(mock.request).toHaveBeenCalledWith('/packages/preview-download', 'POST', selector);
      expect(confirm).not.toHaveBeenCalled();
      expect(requested('/packages/install')).toBe(false);

      previewKey = key;
      previewDigest = 'd'.repeat(64);
      await click('Review update');
      expect(confirm).not.toHaveBeenCalled();
      expect(requested('/packages/install')).toBe(false);

      previewDigest = candidate.release_sha256;
      await click('Review update');
      expect(confirm).toHaveBeenCalledWith(
        expect.stringContaining(`${candidate.id}@${candidate.version}`),
      );
      expect(confirm).toHaveBeenCalledWith(expect.stringContaining('calibration'));
      expect(requested('/packages/install')).toBe(false);

      await click('Review update');
      expect(mock.request).toHaveBeenCalledWith('/packages/install', 'POST', {
        ...selector,
        approval,
      });
      expect(
        mock.request.mock.calls.some(
          ([path, method]) =>
            (path.startsWith('/graph') || path.startsWith('/deployments')) &&
            method !== undefined &&
            method !== 'GET',
        ),
      ).toBe(false);
    } finally {
      await act(async () => root.unmount());
    }
  },
);

it.each([
  { schema: 2, lang: 'en' },
  { schema: 3, lang: 'en' },
  { schema: 4, lang: 'cn' },
] as const)(
  'uninstalls the exact schema $schema slot after confirmation in $lang',
  async ({ schema, lang }) => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    const pin = { id: 'vendor/camera', version: '1.2.3' };
    const packageUuid = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
    const named = { ...pin, schema_version: 2, package_uuid: packageUuid };
    const uuid = {
      ...pin,
      schema_version: schema === 4 ? 4 : 3,
      package_uuid: packageUuid,
      center: { source: 'lab' },
    };
    const selector = { ...pin, ...(schema === 2 ? {} : { package_uuid: packageUuid }) };
    const label = `${pin.id}@${pin.version}${schema === 2 ? '' : ` · lab · ${packageUuid}`}`;
    const action = lang === 'cn' ? '卸载' : 'Uninstall';
    let removed = false;
    mock.request.mockImplementation(async (path: string) => {
      switch (path.split('?')[0]) {
        case '/packages':
          return {
            installed: !removed || schema !== 2 ? [named] : [],
            uuid_installed: !removed || schema === 2 ? [uuid] : [],
          };
        case '/packages/uninstall-preview':
          return { ...selector, approval: 'exact-removal', receipt_sha256: 'b'.repeat(64) };
        case '/packages/uninstall':
          removed = true;
          return { removed: true };
        case '/packages/index/sources':
          return { sources: [] };
        case '/graph':
          return {
            graph: {
              version: '0.2.2',
              robot: { id: 'test', name: 'Test' },
              eos_instances: {},
              nodes: {},
            },
            revision: '',
          };
        case '/runtime/process-status':
          return { state: 'stopped', processes: [] };
        case '/system/health':
          return { owners: [] };
        case '/cores/readiness':
          return { cores: [] };
        default:
          return {};
      }
    });
    const confirm = vi
      .spyOn(window, 'confirm')
      .mockReturnValueOnce(false)
      .mockReturnValueOnce(true);
    const changed = vi.fn();
    window.addEventListener('isosui:packages-changed', changed);
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    const clickUninstall = () =>
      act(async () =>
        container
          .querySelector<HTMLButtonElement>(`button[aria-label="${action} ${label}"]`)!
          .click(),
      );
    try {
      await act(async () =>
        root.render(<DeploymentPanel lang={lang} onOpenGraph={() => {}} graphDirty={false} />),
      );
      await act(async () =>
        container
          .querySelectorAll<HTMLButtonElement>('.isos-deployment__package-views button')[1]
          .click(),
      );
      expect(container.querySelectorAll('.isos-deployment__installed button')).toHaveLength(2);

      await clickUninstall();
      expect(mock.request).toHaveBeenCalledWith('/packages/uninstall-preview', 'POST', selector);
      expect(confirm).toHaveBeenCalledWith(expect.stringContaining(label));
      expect(mock.request.mock.calls.some(([path]) => path === '/packages/uninstall')).toBe(false);
      expect(changed).not.toHaveBeenCalled();

      await clickUninstall();
      expect(mock.request).toHaveBeenCalledWith('/packages/uninstall', 'POST', {
        ...selector,
        approval: 'exact-removal',
      });
      expect(changed).toHaveBeenCalledTimes(1);
      expect(container.querySelectorAll('.isos-deployment__installed button')).toHaveLength(1);
      expect(container.querySelector(`button[aria-label="${action} ${label}"]`)).toBeNull();
    } finally {
      window.removeEventListener('isosui:packages-changed', changed);
      await act(async () => root.unmount());
    }
  },
);

it('reports uninstall conflicts and rejects a preview of a different slot', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const pin = { id: 'vendor/camera', version: '1.2.3' };
  const approved = { ...pin, approval: 'exact-removal', receipt_sha256: 'b'.repeat(64) };
  const guardMessage = 'The package is still referenced by an applied graph.';
  mock.request.mockImplementation(async (path: string) => {
    switch (path.split('?')[0]) {
      case '/packages':
        return { installed: [{ ...pin, schema_version: 2 }] };
      case '/packages/index/sources':
        return { sources: [] };
      case '/graph':
        return {
          graph: {
            version: '0.2.2',
            robot: { id: 'test', name: 'Test' },
            eos_instances: {},
            nodes: {},
          },
          revision: '',
        };
      case '/runtime/process-status':
        return { state: 'stopped', processes: [] };
      case '/system/health':
        return { owners: [] };
      case '/cores/readiness':
        return { cores: [] };
      case '/packages/uninstall-preview': {
        const count = mock.request.mock.calls.filter(([called]) => called === path).length;
        if (count === 1) throw new IsosApiError(guardMessage, 409);
        if (count === 2) return { ...approved, version: '1.2.4' };
        return approved;
      }
      case '/packages/uninstall':
        throw new IsosApiError(guardMessage, 409);
      default:
        return {};
    }
  });
  const confirm = vi.spyOn(window, 'confirm').mockReturnValue(true);
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  try {
    await act(async () =>
      root.render(<DeploymentPanel lang="en" onOpenGraph={() => {}} graphDirty={false} />),
    );
    await act(async () =>
      container
        .querySelectorAll<HTMLButtonElement>('.isos-deployment__package-views button')[1]
        .click(),
    );
    const button = container.querySelector<HTMLButtonElement>(
      '.isos-deployment__installed button',
    )!;
    await act(async () => button.click());
    expect(mock.publishUiMessage).toHaveBeenLastCalledWith(guardMessage, 'error');

    await act(async () => button.click());
    expect(mock.publishUiMessage).toHaveBeenLastCalledWith(
      expect.stringContaining('does not match'),
      'error',
    );
    expect(confirm).not.toHaveBeenCalled();
    expect(mock.request.mock.calls.some(([path]) => path === '/packages/uninstall')).toBe(false);

    await act(async () => button.click());
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(mock.publishUiMessage).toHaveBeenLastCalledWith(guardMessage, 'error');
    expect(container.querySelector('.isos-deployment__installed button')).toBe(button);
    expect(button.disabled).toBe(false);
  } finally {
    await act(async () => root.unmount());
  }
});
