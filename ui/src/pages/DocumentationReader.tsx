import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  readJsonContainer,
  StructuredCode,
  StructuredValue,
} from '@/components/ui/StructuredValue';
import { docs } from '@/docs.generated.js';
import type { Language } from '@/types';
import './documentation-reader.scss';

const source = 'https://github.com/Island-Team/isos-aether/blob/master/';
type Page = (typeof docs)[number];
type Destination = { page: Page; anchor: string };

function JsonExample({ text, cn }: { text: string; cn: boolean }) {
  const [status, setStatus] = useState('');
  const value = useMemo(() => JSON.parse(text), [text]);
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setStatus(cn ? '已复制' : 'Copied');
    } catch {
      setStatus(cn ? '无法复制' : 'Unable to copy');
    }
  }
  return (
    <div className="docs-json-example">
      <StructuredValue value={value} />
      <button type="button" onClick={copy}>
        {cn ? '复制 JSON' : 'Copy JSON'}
      </button>
      <span role="status">{status}</span>
    </div>
  );
}

function linkTarget(path: string, href: string) {
  try {
    const url = new URL(href, source + path);
    if (!['https:', 'http:', 'mailto:'].includes(url.protocol)) return;
    const relative = url.href.startsWith(source)
      ? decodeURIComponent(url.href.slice(source.length).split(/[?#]/)[0])
      : '';
    const page = docs.find((item) => item.path === relative.replace(/\.md$/, '.mdx'));
    return page ? { page, anchor: decodeURIComponent(url.hash.slice(1)) } : url.href;
  } catch {
    return;
  }
}

export function DocumentationReader({ lang }: { lang: Language }) {
  const cn = lang === 'cn';
  const prefix = cn ? 'docs_cn/' : 'docs/';
  const start =
    docs.find(({ path }) => path === (cn ? 'docs_cn/start_cn.mdx' : 'docs/start.mdx')) ??
    docs.find(({ path }) => path.startsWith(prefix));
  const [history, setHistory] = useState<Destination[]>([]);
  const [query, setQuery] = useState('');
  const [loaded, setLoaded] = useState<{
    page: Page;
    module?: Awaited<ReturnType<Page['load']>>;
  }>();
  const [retry, setRetry] = useState(0);
  const article = useRef<HTMLElement>(null);
  const { page, anchor } = history[history.length - 1] ?? { page: start, anchor: '' };
  const needle = query.trim().toLowerCase();
  const directory = page?.path.startsWith('docs_cn/') ? 'docs_cn/' : 'docs/';
  const results = docs.filter(
    ({ title, path, headings }) =>
      path.startsWith(directory) &&
      [title, path, ...headings].some((text) => text.toLowerCase().includes(needle)),
  );

  useEffect(() => {
    if (!page) return;
    let active = true;
    setLoaded(undefined);

    page.load().then(
      (module) => {
        if (active) setLoaded({ page, module });
      },
      () => {
        if (active) setLoaded({ page });
      },
    );
    return () => {
      active = false;
    };
  }, [page, retry]);

  const current = loaded?.page === page ? loaded : undefined;
  const Content = current?.module?.default;
  useEffect(() => {
    const content = article.current;
    if (!content || !Content) return;
    content.scrollTop = 0;
    const target =
      anchor && [...content.querySelectorAll('[id]')].find((element) => element.id === anchor);
    if (target) target.scrollIntoView({ block: 'start' });
  }, [history, Content, anchor]);

  function open(destination: Destination) {
    setHistory((items) => [...items, destination]);
  }

  const components = useMemo(
    () => ({
      code: StructuredCode,
      pre: function CodeBlock({ children, ...props }: React.ComponentProps<'pre'>) {
        if (
          React.isValidElement<{ className?: string; children?: string }>(children) &&
          typeof children.props.children === 'string' &&
          (children.props.className === 'language-json' ||
            (!children.props.className && readJsonContainer(children.props.children)))
        ) {
          return <JsonExample text={children.props.children} cn={cn} />;
        }
        return <pre {...props}>{children}</pre>;
      },
      a: function Link({ href, ...props }: React.ComponentProps<'a'>) {
        if (!href) return <a {...props} />;
        const target = linkTarget(page.path, href);
        if (!target) return <span>{props.children}</span>;
        if (typeof target === 'string')
          return <a {...props} href={target} target="_blank" rel="noopener noreferrer" />;
        return (
          <a
            {...props}
            href={new URL(href, source + page.path).href}
            onClick={(event) => {
              if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
              event.preventDefault();
              open(target);
            }}
          />
        );
      },
    }),
    [page, cn],
  );

  const body = useMemo(() => Content && <Content components={components} />, [Content, components]);
  const title = cn ? '文档' : 'Docs';
  const search = cn ? '搜索页面和标题' : 'Search pages and headings';

  return (
    <section className="isos-docs" aria-label={title}>
      <header>
        <strong>{title}</strong>
        <button
          type="button"
          disabled={!history.length}
          onClick={() => setHistory((items) => items.slice(0, -1))}
        >
          {cn ? '上一页' : 'Back'}
        </button>
      </header>
      <nav aria-label={title}>
        <input
          type="search"
          aria-label={search}
          placeholder={cn ? '搜索文档' : 'Search docs'}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <div className="isos-docs__pages">
          {!results.length && <p role="status">{cn ? '没有找到页面' : 'No matching pages'}</p>}
          {results.map((item) => (
            <button
              type="button"
              key={item.path}
              data-tooltip={item.path}
              aria-current={item === page ? 'page' : undefined}
              onClick={() => open({ page: item, anchor: '' })}
            >
              {item.title}
            </button>
          ))}
        </div>
      </nav>
      <article className="workbench-article" ref={article} aria-label={page?.title} tabIndex={0}>
        {!page || (current && !Content) ? (
          <div role="alert">
            {cn ? '无法加载文档。' : 'Unable to load documentation.'}
            {page && (
              <button type="button" onClick={() => setRetry((value) => value + 1)}>
                {cn ? '重试' : 'Retry'}
              </button>
            )}
          </div>
        ) : body ? (
          body
        ) : (
          <p role="status">{cn ? '正在加载…' : 'Loading…'}</p>
        )}
      </article>
    </section>
  );
}
