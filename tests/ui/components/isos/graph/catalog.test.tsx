// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CatalogBrowser } from '@/components/isos/packages/CatalogBrowser';
import { CatalogSelector, settingOptionGroup } from '@/components/isos/graph/CatalogSelector';
import {
  catalogReloadGraph,
  catalogReloadIsCurrent,
} from '@/components/isos/graph/CatalogSelector';
import {
  catalogTypeKey,
  type NodeOptions,
  type NodeTypeDefinition,
  type SettingOptionGroup,
} from '@/services/isos/node-graph';

const group: SettingOptionGroup = {
  node_path: 'isos/eos_process/driver/simulator',
  setting: 'scene',
  selected: 'pick-place',
  options: [
    {
      value: 'navigation',
      label: 'Navigation',
      description: 'Drive to a goal',
      available: true,
      reason_code: null,
      reason: null,
    },
    {
      value: 'pick-place',
      label: 'Pick and place',
      description: 'Saved scene',
      available: false,
      reason_code: 'package_changed',
      reason: 'Relink the exact release',
    },
  ],
};
const options: NodeOptions = {
  adapter_families: [],
  primitive_bindings: [],
  targets: [],
  setting_options: [group],
  graph_revision: null,
  read_only: false,
};

describe('P03 catalog options', () => {
  it('uses exact node path and setting', () => {
    expect(settingOptionGroup(options, group.node_path, 'scene')).toBe(group);
    expect(settingOptionGroup(options, 'isos/eos_process/driver/other', 'scene')).toBeUndefined();
    const html = renderToStaticMarkup(
      <CatalogSelector
        group={group}
        label="Scene"
        value="pick-place"
        lang="en"
        onChange={() => undefined}
      />,
    );
    expect(html).toContain('aria-invalid="true"');
    expect(html).toContain('package_changed Relink the exact release');
    expect(html).toContain('2 options');
    expect(html).toContain('value="pick-place"');
  });

  it('keeps stale choices visible but disables their controls', () => {
    const html = renderToStaticMarkup(
      <CatalogSelector
        group={group}
        label="Scene"
        value="navigation"
        lang="en"
        disabled
        onChange={() => undefined}
      />,
    );
    expect(html).toContain('Navigation');
    expect(html.match(/disabled=""/g)?.length).toBeGreaterThanOrEqual(2);
  });

  it('keeps a selected ID visible even if the server omitted its row', () => {
    const html = renderToStaticMarkup(
      <CatalogSelector
        group={{ ...group, options: [group.options[0]] }}
        label="场景"
        value="old-scene"
        lang="cn"
        onChange={() => undefined}
      />,
    );
    expect(html).toContain('old-scene');
    expect(html).toContain('不可用');
    expect(html).toContain('role="alert"');
  });

  it('moves from search into the native keyboard selector and clears search on Escape', async () => {
    (
      globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }
    ).IS_REACT_ACT_ENVIRONMENT = true;
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    await act(async () => {
      root.render(
        <CatalogSelector
          group={group}
          label="Scene"
          value="navigation"
          lang="en"
          onChange={() => undefined}
        />,
      );
    });
    const search = host.querySelector('input')!;
    const select = host.querySelector('select')!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(
        search,
        'nav',
      );
      search.dispatchEvent(new Event('input', { bubbles: true }));
    });
    expect(host.textContent).toContain('1 options');
    await act(async () => {
      search.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    });
    expect(host.textContent).toContain('2 options');
    await act(async () => {
      search.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    });
    expect(document.activeElement).toBe(select);
    await act(async () => {
      search.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    });
    expect(document.activeElement).toBe(select);
    await act(async () => {
      root.unmount();
    });
    host.remove();
  });

  it('discards an older package catalog reload that resolves last', async () => {
    let resolveOld!: (value: string) => void;
    const old = new Promise<string>((resolve) => {
      resolveOld = resolve;
    });
    let generation = 1;
    const published: string[] = [];
    const pending = old.then((catalog) => {
      if (catalogReloadIsCurrent(1, generation)) published.push(catalog);
    });
    generation = 2;
    if (catalogReloadIsCurrent(2, generation)) published.push('new catalog');
    resolveOld('old catalog');
    await pending;
    expect(published).toEqual(['new catalog']);
  });

  it('keeps the latest edited draft when a package reload resolves', async () => {
    const saved = {
      version: '0.2.2',
      robot: { id: 'robot', name: 'Before' },
      cores: {},
    };
    const edited = { ...saved, robot: { ...saved.robot, name: 'After edit' } };
    let resolveReload!: (value: typeof saved) => void;
    const reload = new Promise<typeof saved>((resolve) => {
      resolveReload = resolve;
    });
    const current = { graph: saved, revision: 'same-revision' };
    const pending = reload.then((response) =>
      catalogReloadGraph('same-revision', current.revision, current.graph, response),
    );
    current.graph = edited;
    resolveReload(saved);
    expect(await pending).toBe(edited);
  });
});

describe('catalog hierarchy', () => {
  const base: NodeTypeDefinition = {
    id: 'eos.hardware.base.normalized_axes@v0.2',
    core: 'eos',
    layer: 'hardware',
    group: 'base',
    kind: 'base',
    lifecycle: 'adapter',
    description: 'Drive a mobile base.',
    capabilities: [],
    settings: [],
    inputs: [],
    outputs: [],
  };
  it('keeps the exact core, layer, group and type tuple', () => {
    const other = { ...base, group: 'camera', description: 'Capture frames.' };
    expect(catalogTypeKey(base)).not.toBe(catalogTypeKey(other));
    const html = renderToStaticMarkup(
      <CatalogBrowser
        types={[base, other]}
        value={catalogTypeKey(base)}
        lang="en"
        onChange={() => undefined}
      />,
    );
    expect(html).toContain('</svg>eos</summary>');
    expect(html).toContain('</svg>hardware</summary>');
    expect(html).toContain('</svg>base</summary>');
    expect(html).toContain('Search definitions');
    expect(
      renderToStaticMarkup(
        <CatalogBrowser
          types={[base]}
          value={catalogTypeKey(base)}
          lang="cn"
          onChange={() => undefined}
        />,
      ),
    ).toContain('定义说明');
  });
  it('distinguishes equal node types from different exact packages', () => {
    const first = { ...base, package: { id: 'one/robot', version: '0.2.1' } };
    const second = { ...base, package: { id: 'two/robot', version: '0.2.1' } };
    expect(catalogTypeKey(first)).not.toBe(catalogTypeKey(second));
    const html = renderToStaticMarkup(
      <CatalogBrowser
        types={[first, second]}
        value={catalogTypeKey(first)}
        lang="en"
        onChange={() => undefined}
      />,
    );
    expect(html).toContain('one/robot@0.2.1');
    expect(html).toContain('two/robot@0.2.1');
  });
});

afterEach(() => {
  document.body.innerHTML = '';
});
