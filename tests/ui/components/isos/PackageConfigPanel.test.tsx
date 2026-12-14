// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  get: vi.fn(),
  status: vi.fn(),
  check: vi.fn(),
  history: vi.fn(),
  validate: vi.fn(),
  put: vi.fn(),
}));
vi.mock('@/services/isos/node-graph', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/services/isos/node-graph')>()),
  getPackageConfig: mocks.get,
  checkPackageConfig: mocks.check,
  getPackageCheckHistory: mocks.history,
  getPackageCheckStatus: mocks.status,
  validatePackageConfig: mocks.validate,
  putPackageConfig: mocks.put,
}));

afterEach(() => {
  vi.clearAllMocks();
  mocks.status.mockReset();
  mocks.history.mockReset();
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

it('renders package-described fields and saves values against the exact config revision', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.get.mockResolvedValue({
    id: 'vendor/robot',
    version: '0.2.1',
    deployment: 'default',
    revision: 'abc',
    toml: '[host]\nroot = "/opt/robot"\n',
    values: { host: { root: '/opt/robot' } },
    descriptor: {
      contract: 'isos.package-config@v1',
      schema_version: '0.1.0',
      sections: [
        {
          id: 'host',
          label: { en: 'Host', cn: '主机' },
          description: { en: 'Local requirements', cn: '本机要求' },
          fields: [
            {
              name: 'root',
              type: 'directory',
              required: true,
              default: '/opt/default',
              label: { en: 'Runtime root', cn: '运行时目录' },
              description: { en: 'Installed runtime', cn: '已安装运行时' },
            },
          ],
        },
      ],
    },
  });
  mocks.validate.mockResolvedValue({ valid: true, diagnostics: [] });
  mocks.put.mockResolvedValue({ revision: 'def', toml: '[host]\nroot = "/srv/robot"\n' });
  const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
  const onDirtyChange = vi.fn();
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(
      <PackageConfigPanel
        id="vendor/robot"
        version="0.2.1"
        lang="en"
        onDirtyChange={onDirtyChange}
      />,
    ),
  );
  const field = container.querySelector<HTMLInputElement>('input[id*="host-root"]')!;
  expect(field.value).toBe('/opt/robot');
  expect(field.placeholder).toBe('/opt/default');
  expect(field.labels?.[0].textContent).toContain('root');
  expect(field.closest('[data-expanded]')).toBeNull();
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
      field,
      '/srv/robot',
    );
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(onDirtyChange).toHaveBeenLastCalledWith(true);
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save configuration')!
      .click(),
  );
  expect(mocks.validate).toHaveBeenCalledWith('vendor/robot', '0.2.1', {
    values: { host: { root: '/srv/robot' } },
  });
  expect(mocks.put).toHaveBeenCalledWith('vendor/robot', '0.2.1', 'abc', {
    values: { host: { root: '/srv/robot' } },
  });
  await act(async () => root.unmount());
});

it('asks before discarding edits when switching between form and TOML', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.get.mockResolvedValue({
    id: 'vendor/robot',
    version: '0.2.1',
    deployment: 'default',
    revision: 'abc',
    toml: '[host]\nroot = "/opt/robot"\n',
    values: { host: { root: '/opt/robot' } },
    descriptor: {
      contract: 'isos.package-config@v1',
      schema_version: '0.1.0',
      sections: [
        {
          id: 'host',
          label: { en: 'Host', cn: '主机' },
          description: { en: 'Local', cn: '本机' },
          fields: [
            {
              name: 'root',
              type: 'directory',
              required: true,
              label: { en: 'Runtime root', cn: '运行目录' },
              description: { en: 'Runtime', cn: '运行时' },
            },
          ],
        },
      ],
    },
  });
  const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(<PackageConfigPanel id="vendor/robot" version="0.2.1" lang="en" />),
  );
  const field = container.querySelector<HTMLInputElement>('input[id*="host-root"]')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
      field,
      '/srv/robot',
    );
    field.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const tomlButton = [...container.querySelectorAll('button')].find(
    (button) => button.textContent === 'TOML',
  )!;
  const confirm = vi.fn().mockReturnValueOnce(false).mockReturnValueOnce(true);
  vi.stubGlobal('confirm', confirm);
  await act(async () => tomlButton.click());
  expect(container.querySelector('textarea')).toBeNull();
  expect(field.value).toBe('/srv/robot');
  await act(async () => tomlButton.click());
  expect(container.querySelector<HTMLTextAreaElement>('textarea')?.value).toBe(
    '[host]\nroot = "/opt/robot"\n',
  );
  expect(confirm).toHaveBeenCalledTimes(2);
  await act(async () => root.unmount());
});

it('renders verified enum options and saves the selected value', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  mocks.get.mockResolvedValue({
    id: 'vendor/robot',
    version: '0.2.1',
    deployment: 'default',
    revision: 'abc',
    toml: '[services.native]\nscene = "pick-place"\n',
    values: { services: { native: { scene: 'pick-place' } } },
    descriptor: {
      contract: 'isos.package-config@v1',
      schema_version: '0.1.0',
      sections: [
        {
          id: 'services.native',
          label: { en: 'Native', cn: '本地' },
          description: { en: 'Settings', cn: '设置' },
          fields: [
            {
              name: 'scene',
              type: 'enum',
              required: true,
              label: { en: 'Scene', cn: '场景' },
              description: { en: 'Verified scene', cn: '已验证场景' },
              options: [
                { value: 'pick-place', label: { en: 'Pick place', cn: '抓取放置' } },
                { value: 'navigation', label: { en: 'Navigation', cn: '导航' } },
              ],
            },
          ],
        },
      ],
    },
  });
  mocks.validate.mockResolvedValue({ valid: true, diagnostics: [] });
  mocks.put.mockResolvedValue({
    revision: 'def',
    toml: '[services.native]\nscene = "navigation"\n',
  });
  const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  await act(async () =>
    root.render(<PackageConfigPanel id="vendor/robot" version="0.2.1" lang="en" />),
  );
  const select = container.querySelector<HTMLSelectElement>('select[id*="services-native-scene"]')!;
  expect([...select.options].map((option) => option.value)).toEqual([
    '',
    'pick-place',
    'navigation',
  ]);
  await act(async () => {
    select.value = 'navigation';
    select.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await act(async () =>
    [...container.querySelectorAll('button')]
      .find((button) => button.textContent === 'Save configuration')!
      .click(),
  );
  expect(mocks.put).toHaveBeenCalledWith('vendor/robot', '0.2.1', 'abc', {
    values: { services: { native: { scene: 'navigation' } } },
  });
  await act(async () => root.unmount());
});

it('debounces static checks and displays only the latest draft diagnostic', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  const text = { en: 'Camera', cn: '相机' };
  mocks.get.mockResolvedValue({
    id: 'vendor/camera',
    version: '0.2.3',
    deployment: 'default',
    revision: 'abc',
    toml: '[services.camera]\nwidth = 1280\n',
    values: { services: { camera: { width: 1280 } } },
    descriptor: {
      sections: [
        {
          id: 'services.camera',
          label: text,
          description: text,
          fields: [
            { name: 'width', type: 'integer', min: 64, max: 2048, label: text, description: text },
          ],
        },
      ],
    },
  });
  const diagnostic = {
    code: 'package_config_invalid',
    path: '/services/camera/width',
    message: 'config integer out of bounds',
  };
  let resolveOld!: (result: unknown) => void;
  mocks.validate
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveOld = resolve;
        }),
    )
    .mockResolvedValueOnce({ valid: false, diagnostics: [diagnostic] });
  const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  try {
    await act(async () =>
      root.render(<PackageConfigPanel id="vendor/camera" version="0.2.3" lang="en" />),
    );
    const field = container.querySelector<HTMLInputElement>('input')!;
    const edit = async (value: string) =>
      act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
          field,
          value,
        );
        field.dispatchEvent(new Event('input', { bubbles: true }));
      });
    await edit('1024');
    await act(async () => vi.advanceTimersByTimeAsync(300));
    await edit('3000');
    await edit('4096');
    await act(async () => vi.advanceTimersByTimeAsync(300));
    expect(mocks.validate.mock.calls).toEqual([
      ['vendor/camera', '0.2.3', { values: { services: { camera: { width: 1024 } } } }],
      ['vendor/camera', '0.2.3', { values: { services: { camera: { width: 4096 } } } }],
    ]);
    await act(async () => resolveOld({ valid: true, diagnostics: [] }));
    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect(container.querySelector('[role="alert"]')?.textContent).toBe(diagnostic.message);
    expect(mocks.put).not.toHaveBeenCalled();
  } finally {
    await act(async () => root.unmount());
    vi.useRealTimers();
  }
});

it.each([
  ['draft', undefined, undefined],
  ['saved graph selection', { graph: 'camera-lab', revision: 'a'.repeat(64) }, undefined],
  [
    'UUID graph selection',
    { graph: 'camera-lab', revision: 'a'.repeat(64) },
    '16ecf74b-ff53-4eb3-a849-1f49b2ead970',
  ],
] as const)(
  'runs a %s checker only when Check is pressed and clears its message on edit',
  async (_scope, selection, packageUuid) => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    const text = { en: 'Camera', cn: '相机' };
    mocks.get.mockResolvedValue({
      id: 'vendor/camera',
      version: '0.2.3',
      deployment: 'default',
      revision: 'abc',
      toml: '[services.camera]\nwidth = 1280\n',
      values: { services: { camera: { width: 1280 } } },
      descriptor: {
        sections: [
          {
            id: 'services.camera',
            label: text,
            description: text,
            fields: [{ name: 'width', type: 'integer', label: text, description: text }],
          },
        ],
      },
    });
    mocks.check.mockResolvedValue({
      valid: true,
      diagnostics: [],
      package_check: { state: 'passed', message: 'Camera profile accepts this width.' },
    });
    mocks.status.mockResolvedValue({
      state: 'checked',
      graph_revision: selection?.revision,
      config_revision: 'abc',
    });
    const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
    const container = document.createElement('div');
    document.body.appendChild(container);
    const root = createRoot(container);
    try {
      await act(async () =>
        root.render(
          <PackageConfigPanel
            id="vendor/camera"
            version="0.2.3"
            packageUuid={packageUuid}
            lang="en"
            selection={selection}
          />,
        ),
      );
      const selector = packageUuid ?? 'vendor/camera';
      expect(mocks.get).toHaveBeenCalledWith(selector, '0.2.3');
      if (selection) expect(mocks.status).toHaveBeenCalledWith(selector, '0.2.3', selection);
      expect(container.querySelector('[aria-live="polite"]')?.textContent).toBe(
        selection ? 'Checked' : undefined,
      );
      expect(mocks.check).not.toHaveBeenCalled();
      await act(async () =>
        [...container.querySelectorAll('button')]
          .find((button) => button.textContent === 'Check')!
          .click(),
      );
      expect(mocks.check).toHaveBeenCalledWith(
        selector,
        '0.2.3',
        { values: { services: { camera: { width: 1280 } } } },
        ...(selection ? [selection] : []),
      );
      expect(container.querySelector('[role="status"]')?.textContent).toBe(
        'Camera profile accepts this width.',
      );
      const field = container.querySelector<HTMLInputElement>('input')!;
      await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
          field,
          '1024',
        );
        field.dispatchEvent(new Event('input', { bubbles: true }));
      });
      expect(container.querySelector('[aria-live="polite"]')?.textContent).toBe(
        selection ? 'Unchecked draft' : undefined,
      );
      expect(container.querySelector('[role="status"]')).toBeNull();
      expect(mocks.check).toHaveBeenCalledTimes(1);
      expect(mocks.put).not.toHaveBeenCalled();
    } finally {
      await act(async () => root.unmount());
    }
  },
);

it('loads history on demand for the exact UUID slot and updates it after Check', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const selector = '16ecf74b-ff53-4eb3-a849-1f49b2ead970';
  const selection = { graph: 'camera-lab', revision: 'a'.repeat(64) };
  mocks.get.mockResolvedValue({
    revision: 'abc',
    toml: '',
    values: {},
    descriptor: { sections: [] },
  });
  mocks.status.mockResolvedValue({
    state: 'unchecked',
    graph_revision: selection.revision,
    config_revision: 'abc',
  });
  const previous = {
    timestamp: '2026-12-07T02:00:00Z',
    scope: 'draft',
    state: 'passed',
    message: 'Previous draft passed.',
  };
  const latest = {
    timestamp: '2026-12-07T02:01:00Z',
    scope: 'selection',
    state: 'rejected',
    message: 'Selection rejected.',
    correlation_id: 'operation-1',
  };
  mocks.history
    .mockResolvedValueOnce({ entries: [previous] })
    .mockResolvedValueOnce({ entries: [latest, previous] });
  mocks.check.mockResolvedValue({
    valid: false,
    diagnostics: [],
    package_check: { state: 'rejected', message: 'Selection rejected.' },
  });
  const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const render = (packageUuid: string | undefined) =>
    root.render(
      <PackageConfigPanel
        id="vendor/camera"
        version="0.2.3"
        lang="en"
        packageUuid={packageUuid}
        selection={selection}
      />,
    );
  const history = () => container.querySelector('[role="region"][aria-label="Check history"]');
  try {
    await act(async () => render(selector));
    expect(mocks.history).not.toHaveBeenCalled();
    const toggle = [...container.querySelectorAll('button')].find(
      (button) => button.textContent === 'Check history',
    )!;
    await act(async () => toggle.click());
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    expect(mocks.history).toHaveBeenLastCalledWith(selector, '0.2.3', expect.any(AbortSignal));
    expect(history()?.textContent).toContain('Previous draft passed.');
    expect(container.querySelector('[aria-live="polite"]')?.textContent).toBe('Unchecked');

    const check = [...container.querySelectorAll('button')].find(
      (button) => button.textContent === 'Check',
    )!;
    await act(async () => check.click());
    expect(mocks.history).toHaveBeenCalledTimes(2);
    expect(history()?.querySelector('li')?.textContent).toContain('Graph selection · Rejected');
    expect(history()?.querySelector('li')?.textContent).toContain('operation-1');

    mocks.history.mockResolvedValue({ entries: [] });
    await act(async () => render(undefined));
    expect(mocks.history).toHaveBeenLastCalledWith(
      'vendor/camera',
      '0.2.3',
      expect.any(AbortSignal),
    );
    expect(history()?.textContent).toBe('No checks recorded.');
    await act(async () =>
      container.querySelector<HTMLButtonElement>('button[aria-expanded="true"]')!.click(),
    );
    expect(history()).toBeNull();
  } finally {
    await act(async () => root.unmount());
  }
});

it.each([
  [
    'en',
    'Check',
    'Check history',
    'package_check_timeout',
    'The package checker timed out.',
    'Could not complete the package configuration check.',
  ],
  [
    'cn',
    '检查配置',
    '检查历史',
    'package_check_invalid_reply',
    '软件包检查程序返回了无效结果。',
    '无法完成软件包配置检查。',
  ],
] as const)(
  'shows one localized failure for the current Check and its %s history entry',
  async (lang, checkLabel, historyLabel, reason, localized, fallback) => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    mocks.get.mockResolvedValue({
      revision: 'abc',
      toml: '',
      values: {},
      descriptor: { sections: [] },
    });
    const managerMessage = 'The checker did not complete the operation.';
    mocks.check.mockResolvedValue({
      valid: false,
      diagnostics: [{ code: reason, message: managerMessage }],
      package_check: { state: 'failed', reason, message: managerMessage },
    });
    mocks.history.mockResolvedValue({
      entries: [
        {
          timestamp: '2026-12-07T02:01:00Z',
          scope: 'draft',
          state: 'failed',
          reason,
          message: managerMessage,
        },
        { timestamp: '2026-12-07T02:00:00Z', scope: 'draft', state: 'failed' },
      ],
    });
    const { PackageConfigPanel } = await import('@/components/isos/packages/PackageConfigPanel');
    const container = document.createElement('div');
    document.body.appendChild(container);
    const root = createRoot(container);
    const button = (label: string) =>
      [...container.querySelectorAll('button')].find((entry) => entry.textContent === label)!;
    try {
      await act(async () =>
        root.render(<PackageConfigPanel id="vendor/camera" version="0.2.3" lang={lang} />),
      );
      await act(async () => button(checkLabel).click());
      expect(
        [...container.querySelectorAll('[role="alert"] li')].map((item) => item.textContent),
      ).toEqual([localized]);
      expect(container.querySelector('[role="status"]')).toBeNull();
      await act(async () => button(historyLabel).click());
      const history = container.querySelector('[role="region"]');
      expect([...history!.querySelectorAll('li p')].map((item) => item.textContent)).toEqual([
        localized,
        fallback,
      ]);
      expect(container.textContent).not.toContain(managerMessage);
    } finally {
      await act(async () => root.unmount());
    }
  },
);
