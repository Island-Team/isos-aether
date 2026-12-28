// Compile trusted repository MDX into one lazy module per article.
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import rehypeSlug from 'rehype-slug';
import rehypeKatex from 'rehype-katex';
import { compile } from '@mdx-js/mdx';
import remarkGfm from 'remark-gfm';
import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const output = resolve(root, 'ui/src/docs.generated');
const pages = [];
const articles = new Map();
for (const tree of ['docs', 'docs_cn']) {
  const files = await readdir(resolve(root, tree), { recursive: true });
  const start = tree === 'docs' ? 'start.mdx' : 'start_cn.mdx';
  const paths = files.filter((name) => name.endsWith('.mdx')).sort();
  if (!paths.includes(start)) throw new Error('Missing documentation entry in ' + tree);
  for (const file of [start, ...paths.filter((path) => path !== start)]) {
    const path = tree + '/' + file;
    const value = await readFile(resolve(root, path), 'utf8');
    const headings = [];
    function indexHeadings() {
      function text(node) {
        return node.value ?? node.children?.map(text).join('') ?? '';
      }
      return (tree) => {
        for (const node of tree.children) {
          if (node.type === 'heading') headings.push(text(node));
        }
      };
    }
    try {
      const code = await compile(
        { path, value },
        {
          remarkPlugins: [remarkGfm, indexHeadings],
          rehypePlugins: [rehypeSlug, [rehypeKatex, { output: 'mathml' }]],
        },
      );
      const dest = resolve(output, path + '.mjs');
      await mkdir(dirname(dest), { recursive: true });
      await writeFile(dest, String(code));
      const article = await import(pathToFileURL(dest));
      articles.set('/' + path, renderToStaticMarkup(createElement(article.default)));
      const metadata = JSON.stringify({ path, title: headings.shift() || file, headings });
      pages.push(
        `{...${metadata},load:()=>import(${JSON.stringify('./docs.generated/' + path + '.mjs')})}`,
      );
    } catch (error) {
      console.error(path, error.line, error.column, error.message);
      process.exitCode = 1;
    }
  }
}
// The source checker also accepts implicit heading anchors. Check their rendered IDs.
for (const [path, html] of articles) {
  for (const [, href] of html.matchAll(/href="([^"]+)"/g)) {
    const url = new URL(href, 'https://docs.invalid' + path);
    const target = articles.get(url.pathname);
    if (url.origin !== 'https://docs.invalid' || !url.hash || !target) continue;
    const anchor = decodeURIComponent(url.hash.slice(1));
    if (!target.includes('id="' + anchor + '"')) {
      console.error(path, 'Missing rendered anchor', href);
      process.exitCode = 1;
    }
  }
}
if (!process.exitCode) {
  await writeFile(output + '.js', 'export const docs = [\n' + pages.join(',\n') + '\n];\n');
  console.log('Compiled', pages.length, 'MDX pages');
}
