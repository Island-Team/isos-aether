// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CatalogBrowser } from '@/components/isos/packages/CatalogBrowser';
import {
  CatalogSelector,
  settingOptionGroup,
  unavailableSelections,
} from '@/components/isos/graph/CatalogSelector';
import {
  catalogErrorIsStable,
  catalogReloadGraph,
  catalogReloadIsCurrent,
  catalogSelectionBlocks,
  optionResponseIsCurrent,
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
  it('shows a blocking catalog note only after the current request settles', () => {
    expect(catalogErrorIsStable(true, 'draft-b', null, '')).toBe(false);
    expect(catalogErrorIsStable(true, 'draft-b', { draft: 'draft-a', options }, '')).toBe(false);
    expect(catalogErrorIsStable(true, 'draft-b', { draft: 'draft-b', options }, '')).toBe(true);
    expect(catalogErrorIsStable(true, 'draft-b', null, 'draft-b')).toBe(true);
    expect(catalogErrorIsStable(false, 'draft-b', { draft: 'draft-b', options }, '')).toBe(false);
  });
  it('uses exact node path and setting, and blocks an unavailable saved ID', () => {
    expect(settingOptionGroup(options, group.node_path, 'scene')).toBe(group);
    expect(settingOptionGroup(options, 'isos/eos_process/driver/other', 'scene')).toBeUndefined();
    expect(unavailableSelections(options)).toEqual([group]);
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

  it('discards a delayed response after a newer draft request', async () => {
    let resolveOld!: (value: NodeOptions) => void;
    const old = new Promise<NodeOptions>((resolve) => {
      resolveOld = resolve;
    });
    let latest = 1;
    const accepted = vi.fn();
    const pending = old.then((result) => {
      if (optionResponseIsCurrent(1, latest, 'old draft', 'new draft')) accepted(result);
    });
    latest = 2;
    resolveOld(options);
    await pending;
    expect(accepted).not.toHaveBeenCalled();
    expect(optionResponseIsCurrent(2, latest, 'new draft', 'new draft')).toBe(true);
    expect(optionResponseIsCurrent(1, 2, 'same draft', 'same draft')).toBe(false);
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
    const saved = { version: '0.2.2', robot: { id: 'robot', name: 'Before' }, cores: {} };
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

  it('blocks an absent required selector and an unavailable selected value for any registered type', () => {
    const type: NodeTypeDefinition = {
      id: 'isos.eos_process.worker@v0.2',
      core: 'isos',
      layer: 'eos_process',
      group: 'worker',
      kind: 'software',
      lifecycle: 'process',
      capabilities: [],
      settings: [
        {
          name: 'scene',
          data_type: 'string',
          required: true,
          selector: { provider: 'package', resource: 'scene', package_from: 'node.package' },
        },
      ],
      inputs: [],
      outputs: [],
    };
    const entry = {
      path: group.node_path,
      definition: type,
      node: {
        id: 'simulator',
        node_type: type.id,
        label: 'Simulator',
        description: '',
        settings: {} as Record<string, unknown>,
      },
    };
    expect(
      catalogSelectionBlocks('0.2.2', [entry], {
        ...options,
        setting_options: [{ ...group, selected: null }],
      }),
    ).toBe(true);
    entry.node.settings.scene = 'pick-place';
    expect(catalogSelectionBlocks('0.2.2', [entry], options)).toBe(true);
  });

  it('checks only owner-declared adapter choices', () => {
    const type: NodeTypeDefinition = {
      id: 'isos.eos_hardware.sensor@v0.2',
      core: 'isos',
      layer: 'eos_hardware',
      group: 'sensor',
      kind: 'software',
      lifecycle: 'adapter',
      capabilities: [],
      settings: [],
      inputs: [],
      outputs: [],
    };
    const entry = {
      path: 'isos/eos_hardware/sensor/front',
      definition: type,
      node: {
        id: 'front',
        node_type: type.id,
        label: 'Front',
        description: '',
        adapter: { type: 'vendor-socket', settings: {} },
      },
    };
    expect(catalogSelectionBlocks('0.2.2', [entry], null)).toBe(true);
    const selected = {
      ...entry,
      node: { ...entry.node, adapter: { type: 'vendor-socket', settings: { device_id: 'base' } } },
    };
    const ownerGroups = [
      {
        node_path: entry.path,
        setting: 'adapter.type',
        selected: 'vendor-socket',
        options: [
          {
            value: 'vendor-socket',
            label: 'Vendor socket',
            description: '',
            available: true,
            reason_code: null,
            reason: null,
          },
        ],
      },
      {
        node_path: entry.path,
        setting: 'adapter.settings.device_id',
        selected: 'base',
        options: [
          {
            value: 'base',
            label: 'Base',
            description: '',
            available: true,
            reason_code: null,
            reason: null,
          },
        ],
      },
    ];
    expect(
      catalogSelectionBlocks('0.2.2', [selected], {
        ...options,
        setting_options: ownerGroups.slice(0, 1),
      }),
    ).toBe(false);
    expect(
      catalogSelectionBlocks('0.2.2', [selected], { ...options, setting_options: ownerGroups }),
    ).toBe(false);
    expect(
      catalogSelectionBlocks('0.2.2', [selected], {
        ...options,
        setting_options: ownerGroups.map((group) =>
          group.setting === 'adapter.settings.device_id'
            ? {
                ...group,
                options: group.options.map((option) => ({ ...option, available: false })),
              }
            : group,
        ),
      }),
    ).toBe(true);
  });

  it('blocks a missing owner option group even for an optional selector', () => {
    const type: NodeTypeDefinition = {
      id: 'isos.ei_process.worker@v0.2',
      core: 'isos',
      layer: 'ei_process',
      group: 'worker',
      kind: 'software',
      lifecycle: 'process',
      capabilities: [],
      settings: [
        {
          name: 'mode',
          data_type: 'string',
          required: false,
          selector: { provider: 'owner', resource: 'modes' },
        },
      ],
      inputs: [],
      outputs: [],
    };
    const entry = {
      path: 'isos/ei_process/worker/one',
      definition: type,
      node: { id: 'one', node_type: type.id, label: 'One', description: '', settings: {} },
    };
    expect(catalogSelectionBlocks('0.2.2', [entry], null)).toBe(true);
    expect(catalogSelectionBlocks('0.2.2', [entry], options)).toBe(true);
    expect(
      catalogSelectionBlocks('0.2.2', [entry], {
        ...options,
        setting_options: [{ node_path: entry.path, setting: 'mode', selected: null, options: [] }],
      }),
    ).toBe(false);
  });

  it('blocks an unavailable effective default from an owner selector', () => {
    const type: NodeTypeDefinition = {
      id: 'isos.ei_process.planner@v0.2',
      core: 'isos',
      layer: 'ei_process',
      group: 'planner',
      kind: 'software',
      lifecycle: 'process',
      capabilities: [],
      settings: [
        {
          name: 'controller.model',
          data_type: 'string',
          required: false,
          default: 'control',
          selector: { provider: 'owner', resource: 'model' },
        },
      ],
      inputs: [],
      outputs: [],
    };
    const entry = {
      path: 'isos/ei_process/planner/main',
      definition: type,
      node: { id: 'main', node_type: type.id, label: 'Planner', description: '', settings: {} },
    };
    const ownerGroup: SettingOptionGroup = {
      node_path: entry.path,
      setting: 'controller.model',
      selected: null,
      options: [
        {
          value: 'control',
          label: 'Control',
          description: '',
          available: false,
          reason_code: 'unknown_model_binding',
          reason: 'Binding missing',
        },
      ],
    };
    expect(
      catalogSelectionBlocks('0.2.2', [entry], { ...options, setting_options: [ownerGroup] }),
    ).toBe(true);
    expect(
      catalogSelectionBlocks('0.2.2', [entry], {
        ...options,
        setting_options: [
          { ...ownerGroup, options: [{ ...ownerGroup.options[0], available: true }] },
        ],
      }),
    ).toBe(false);
  });

  it('blocks legacy browser key selectors from the health-only graph', () => {
    const type: NodeTypeDefinition = {
      id: 'isos.ui.key@v0.2',
      core: 'isos',
      layer: 'ui',
      group: 'keyboard',
      kind: 'software',
      lifecycle: 'internal',
      capabilities: [],
      settings: [
        {
          name: 'key',
          data_type: 'string',
          required: true,
          selector: { provider: 'ui', resource: 'keys' },
        },
      ],
      inputs: [],
      outputs: [],
    };
    const entry = {
      path: 'isos/ui/keyboard/drive',
      definition: type,
      node: {
        id: 'drive',
        node_type: type.id,
        label: 'Drive',
        description: '',
        settings: { key: 'KeyW' },
      },
    };
    expect(catalogSelectionBlocks('0.2.2', [entry], null)).toBe(true);
    expect(
      catalogSelectionBlocks(
        '0.2.2',
        [{ ...entry, node: { ...entry.node, settings: { key: 'Unidentified' } } }],
        null,
      ),
    ).toBe(true);
  });
});

describe('catalog hierarchy', () => {
  const base: NodeTypeDefinition = {
    id: 'isos.eos_hardware.base@v0.2',
    core: 'isos',
    layer: 'eos_hardware',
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
    expect(html).toContain('</svg>isos</summary>');
    expect(html).toContain('</svg>eos_hardware</summary>');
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
    expect(html).not.toContain('Show legacy package process nodes');
  });
});

afterEach(() => {
  document.body.innerHTML = '';
});
