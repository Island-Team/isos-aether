import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { JSDOM } from 'jsdom';

const commit = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
const packageVersion = JSON.parse(
  readFileSync(new URL('../package.json', import.meta.url), 'utf8'),
).version;
for (const target of ['local', 'hosted']) {
  const manifest = JSON.parse(
    readFileSync(new URL(`../dist/${target}/manifest.json`, import.meta.url), 'utf8'),
  );
  const bundle = new URL(`../dist/${target}/`, import.meta.url);
  const html = readFileSync(new URL('index.html', bundle), 'utf8');
  const base = target === 'hosted' ? '/isosui/' : '/';
  if (
    manifest.schema_version !== 1 ||
    manifest.version !== packageVersion ||
    manifest.api_schema_version !== '0.1.0' ||
    manifest.build_target !== target ||
    manifest.source_commit !== commit
  ) {
    throw new Error(`${target} manifest does not match this source and IsOS API v1`);
  }
  const { document } = new JSDOM(html).window;
  const scripts = Array.from(document.querySelectorAll('script[defer][src]'), (script) =>
    script.getAttribute('src'),
  );
  if (
    scripts.length < 2 ||
    scripts.some((src) => !src.startsWith(`${base}assets/`)) ||
    document.querySelector('link[rel="icon"]')?.getAttribute('href') !== `${base}IslandTeam.png`
  ) {
    throw new Error(`${target} HTML does not use ${base} assets`);
  }
  for (const file of [...scripts.map((src) => src.slice(base.length)), 'IslandTeam.png']) {
    readFileSync(new URL(file, bundle));
  }
}
console.log('Both IsosUI bundles and manifests are valid.');
