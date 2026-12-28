// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { DocumentationReader } from '@/pages/DocumentationReader';

let root: Root;
async function mount(lang: 'en' | 'cn') {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  root = createRoot(container);
  await act(async () => root.render(<DocumentationReader lang={lang} />));
  return { container };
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
  await act(async () => root.unmount());
});

vi.mock('@/docs.generated.js', () => ({
  docs: [
    {
      path: 'docs/start.mdx',
      title: 'First use',
      headings: ['Launch'],
      load: async () => ({
        default: ({
          components: { a: Link, pre: Pre },
        }: {
          components: Record<string, React.ElementType>;
        }) => (
          <>
            <h1>First use</h1>
            <Pre>
              <code className="language-json">{'{"port":"samples"}'}</code>
            </Pre>
            <Pre>
              <code className="language-bash">isos version</code>
            </Pre>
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

it('opens the localized docs index', async () => {
  const { container } = await mount('cn');
  expect(container.querySelector('header strong')?.textContent).toBe('文档');
  expect(container.querySelector('article h1')?.textContent).toBe('首次使用');
  expect(container.querySelector('nav')?.textContent).not.toContain('First use');
});

it('searches headings and follows page and fragment links inside the reader', async () => {
  const { container } = await mount('en');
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
  await click(button(container, 'Example'));
  expect(container.querySelector('[role="alert"]')?.textContent).toContain('Unable to load');
  await click(button(container, 'Retry'));
  expect(container.querySelector('article')?.textContent).toBe('Example content');
});

it('shows JSON example fields and copies their original source', async () => {
  const { container } = await mount('en');
  const article = container.querySelector('article')!;
  expect(article.querySelector('dt')?.textContent).toBe('port');
  expect(article.querySelector('dd')?.textContent).toBe('samples');
  expect(article.querySelector('pre')?.textContent).toBe('isos version');
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal('navigator', { clipboard: { writeText } });
  try {
    await click(button(article, 'Copy JSON'));
    expect(writeText).toHaveBeenCalledWith('{"port":"samples"}');
    expect(article.querySelector('[role=status]')?.textContent).toBe('Copied');
  } finally {
    vi.unstubAllGlobals();
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  }
});
