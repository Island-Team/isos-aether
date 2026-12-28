// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { SettingsPage } from '@/pages/SettingsPage';
import { defaultPreferences, type AppPreferences } from '@/components/isos/preferences';

const mounted: Array<{ root: Root; container: HTMLDivElement }> = [];

async function mount(lang: 'en' | 'cn', preferences: AppPreferences = defaultPreferences()) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  mounted.push({ root, container });
  const onChange = vi.fn();
  const onLanguage = vi.fn();
  await act(async () => {
    root.render(
      <SettingsPage
        lang={lang}
        preferences={preferences}
        onChange={onChange}
        onLanguage={onLanguage}
      />,
    );
  });
  return { container, onChange, onLanguage };
}

function button(container: HTMLElement, label: string): HTMLButtonElement {
  const found = [...container.querySelectorAll('button')].find((item) =>
    (item.textContent || '').includes(label),
  );
  if (!found) throw new Error(`button not found: ${label}`);
  return found;
}

async function click(element: HTMLElement): Promise<void> {
  await act(async () => {
    element.click();
  });
}

afterEach(async () => {
  for (const entry of mounted.splice(0)) {
    await act(async () => entry.root.unmount());
    entry.container.remove();
  }
});

it('renders every preference section in both languages', async () => {
  const { container } = await mount('cn');
  expect(container.querySelector('h1')?.textContent).toBe('设置');
  for (const heading of [
    '外观',
    '界面',
    '监控',
    '模型状态',
    '全局不透明度',
    '终端客户端',
    '主题',
    '强调色',
    '语言',
  ]) {
    expect(container.textContent).toContain(heading);
  }
  expect(container.querySelectorAll('.isos-settings__section')).toHaveLength(4);
});

it('shows 「TUI 正在开发中」 from the terminal entry', async () => {
  const { container } = await mount('cn');
  expect(container.textContent).not.toContain('TUI 正在开发中');
  await click(button(container, '启动 TUI'));
  const notice = container.querySelector('[role="status"]');
  expect(notice?.textContent).toBe('TUI 正在开发中');
  expect(container.textContent).toContain('isos tui');
});

it('reports theme and accent changes', async () => {
  const { container, onChange } = await mount('en');
  await click(button(container, 'Dark'));
  expect(onChange).toHaveBeenCalledWith({ theme: 'dark' });
  await click(button(container, 'Pink'));
  expect(onChange).toHaveBeenCalledWith({ accent: 'pink' });
  expect(button(container, 'Follow system').getAttribute('aria-pressed')).toBe('true');
});

it('omits the obsolete start page controls', async () => {
  const { container } = await mount('en');
  expect(container.textContent).not.toContain('Remember the last page');
  expect(container.textContent).not.toContain('Default page');
});

it('switches the interface language through the settings page', async () => {
  const { container, onLanguage } = await mount('en');
  await click(button(container, '中文'));
  expect(onLanguage).toHaveBeenCalledWith('cn');
});

it.each([
  ['en', 'Text size', 'Default', 'Large'],
  ['cn', '字号', '默认', '大'],
] as const)('offers text size next to the language in %s', async (lang, label, normal, large) => {
  const { container, onChange } = await mount(lang);
  const language = container.querySelector(
    '[role="group"][aria-labelledby="isos-settings-language"]',
  );
  const sizes = container.querySelector<HTMLElement>(
    '[role="group"][aria-labelledby="isos-settings-text-size"]',
  )!;
  expect(language?.parentElement?.nextElementSibling).toBe(sizes.parentElement);
  expect(container.querySelector('#isos-settings-text-size')?.textContent).toBe(label);
  expect(button(sizes, normal).getAttribute('aria-pressed')).toBe('true');
  await click(button(sizes, large));
  expect(onChange).toHaveBeenCalledWith({ textSize: 'large' });
});

it('updates the single opacity slider under Appearance', async () => {
  const { container, onChange } = await mount('en');
  expect(container.querySelectorAll('input[type=range]')).toHaveLength(1);
  const range = container.querySelector<HTMLInputElement>(
    '[aria-labelledby=isos-settings-appearance] input[aria-label="Global opacity"]',
  )!;
  expect(range.value).toBe('80');
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(range, '67');
    range.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(onChange).toHaveBeenCalledWith({ opacity: 67 });
});

it('updates monitor panel preferences and resets only the current robot panel layout', async () => {
  const { container, onChange } = await mount('en');
  const monitor = container.querySelector('[aria-labelledby="isos-settings-monitor"]')!;
  const model = monitor.querySelector<HTMLButtonElement>('[role="switch"]')!;
  await click(model);
  expect(onChange).toHaveBeenCalledWith({ monitorModel: false });
  localStorage.setItem('isos-monitor-v1:unknown:panel:logs', '{}');
  localStorage.setItem('isos-monitor-v1:other:panel:logs', '{}');
  await click(button(container, 'Reset panel layout'));
  expect(localStorage.getItem('isos-monitor-v1:unknown:panel:logs')).toBeNull();
  expect(localStorage.getItem('isos-monitor-v1:other:panel:logs')).toBe('{}');
  localStorage.clear();
});

vi.mock('@/docs.generated.js', () => ({
  docs: [
    {
      path: 'docs/start.mdx',
      title: 'First use',
      headings: ['Launch'],
      load: async () => ({
        default: ({
          components: { a: Link },
        }: {
          components: Record<string, React.ElementType>;
        }) => (
          <>
            <h1>First use</h1>
            <Link href="#launch">Jump</Link>
            <h2 id="launch">Launch</h2>
            <Link href="./api/node.mdx#sdk">Read SDK</Link>
            <Link href="../Cargo.toml">Source</Link>
            <Link href="https://example.org">External</Link>
          </>
        ),
      }),
    },
    {
      path: 'docs/api/node.mdx',
      title: 'Nodes',
      headings: ['SDK'],
      load: async () => ({ default: () => <h1 id="sdk">Node SDK</h1> }),
    },
    {
      path: 'docs/example.mdx',
      title: 'Example',
      headings: [],
      load: vi
        .fn()
        .mockRejectedValueOnce(new Error('Missing chunk'))
        .mockResolvedValue({ default: () => <h1>Example content</h1> }),
    },
    {
      path: 'docs_cn/start_cn.mdx',
      title: '首次使用',
      headings: [],
      load: async () => ({ default: () => <h1>首次使用</h1> }),
    },
  ],
}));

it('opens localized documentation from Settings and returns to preferences', async () => {
  const { container } = await mount('cn');
  await click(button(container, '文档'));
  expect(container.querySelector('article h1')?.textContent).toBe('首次使用');
  expect(container.querySelector('nav')?.textContent).not.toContain('First use');
  await click(button(container, '返回设置'));
  expect(container.querySelector('h1')?.textContent).toBe('设置');
});

it('searches headings and follows page and fragment links inside the reader', async () => {
  const { container } = await mount('en');
  await click(button(container, 'Documentation'));
  const article = container.querySelector('article')!;
  const search = container.querySelector<HTMLInputElement>('input[type=search]')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(search, 'sdk');
    search.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(container.querySelector('nav')?.textContent).toBe('Nodes');
  const links = article.querySelectorAll('a');
  expect(links[2].href).toBe('https://github.com/Island-Team/isos-aether/blob/master/Cargo.toml');
  expect(links[3].href).toBe('https://example.org/');
  expect(links[3].target).toBe('_blank');
  const scroll = vi.fn();
  const original = Element.prototype.scrollIntoView;
  Element.prototype.scrollIntoView = scroll;
  try {
    await click(links[0]);
    expect(scroll.mock.instances.at(-1)).toBe(article.querySelector('#launch'));
    await click(links[1]);
    expect(article.textContent).toContain('Node SDK');
    expect(scroll.mock.instances.at(-1)).toBe(article.querySelector('#sdk'));
    await click(button(container, 'Back'));
    expect(article.textContent).toContain('First use');
    await click(button(container, 'Nodes'));
    expect(article.textContent).toContain('Node SDK');
  } finally {
    Element.prototype.scrollIntoView = original;
  }
});

it('recovers from a failed page load without leaving the reader', async () => {
  const { container } = await mount('en');
  await click(button(container, 'Documentation'));
  await click(button(container, 'Example'));
  expect(container.querySelector('[role="alert"]')?.textContent).toContain('Unable to load');
  await click(button(container, 'Retry'));
  expect(container.querySelector('article')?.textContent).toBe('Example content');
});
