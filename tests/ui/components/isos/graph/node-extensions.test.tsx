// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, expect, it, vi } from 'vitest';
import { SettingEditor, parseSetting, settingValue } from '@/components/isos/graph/SettingEditor';
import { nodeExtensionSupport } from '@/components/isos/graph/node-extensions';
import { type NodeTypeDefinition, type NodeExtension } from '@/services/isos/node-graph';
import type { GraphNode } from '@/components/isos/graph/node-graph-edits';

const extension = (
  id: string,
  config: Record<string, unknown>,
  kind: 'presentation' | 'validation' = 'presentation',
): NodeExtension => ({
  id,
  version: '1',
  kind,
  required: kind === 'validation',
  config,
});
const type = (extensions?: NodeExtension[]): NodeTypeDefinition => ({
  id: 'ei.cognition.test.text@v0.2',
  core: 'ei',
  layer: 'cognition',
  group: 'test',
  kind: 'software',
  lifecycle: 'internal',
  capabilities: [],
  settings: [{ name: 'prompt', data_type: 'string', required: false }],
  inputs: [],
  outputs: [],
  extensions,
});
let root: Root | undefined;
let host: HTMLDivElement | undefined;
afterEach(async () => {
  if (root) await act(async () => root!.unmount());
  host?.remove();
  root = undefined;
  host = undefined;
});
async function edit(control: HTMLInputElement | HTMLTextAreaElement, value: string): Promise<void> {
  await act(async () => {
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(control), 'value')!.set!.call(
      control,
      value,
    );
    control.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => control.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
}
async function mount(element: React.ReactElement): Promise<HTMLDivElement> {
  (
    globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }
  ).IS_REACT_ACT_ENVIRONMENT = true;
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root!.render(element));
  return host;
}

it('renders multiline strings and preserves exact whitespace and intentional empty text', async () => {
  const support = nodeExtensionSupport(
    type([
      extension('isos.node.presentation', {
        settings: {
          prompt: {
            widget: 'multiline',
            rows: 6,
            placeholder: 'Write instructions',
          },
        },
      }),
    ]),
  );
  expect(support.error).toBeUndefined();
  const change = vi.fn();
  const container = await mount(
    <SettingEditor
      field={{ name: 'prompt', data_type: 'string', required: false }}
      value="old"
      presentation={support.presentation.prompt}
      onChange={change}
    />,
  );
  const textarea = container.querySelector('textarea')!;
  expect(textarea.rows).toBe(6);
  expect(textarea.placeholder).toBe('Write instructions');
  await edit(textarea, '  Hello 😀\nWorld  ');
  expect(change).toHaveBeenLastCalledWith('  Hello 😀\nWorld  ');
  await edit(textarea, '');
  expect(change).toHaveBeenLastCalledWith('');
});

it('shows the Unicode limit while keeping an out-of-range value in the draft', async () => {
  const change = vi.fn();
  const container = await mount(
    <SettingEditor
      field={{ name: 'prompt', data_type: 'string', required: true }}
      value="😀a"
      constraints={{ max_length: 2 }}
      onChange={change}
    />,
  );
  const input = container.querySelector('input')!;
  await edit(input, '😀ab');
  expect(change).toHaveBeenCalledWith('😀ab');
  expect(container.textContent).toContain('Unicode code points');
  expect(input.getAttribute('aria-invalid')).toBe('false');
});

it('preserves unknown optional presentation through catalog serialization without executing it', () => {
  const descriptor = type([extension('example.custom', { arbitrary: ['keep', { nested: true }] })]);
  const catalog = { types: [descriptor], data_types: [] };
  const restored = JSON.parse(JSON.stringify(catalog)).types[0] as NodeTypeDefinition;
  expect(restored.extensions).toEqual(descriptor.extensions);
  expect(nodeExtensionSupport(restored)).toEqual({
    presentation: {},
    constraints: {},
  });
});

it('keeps selectors and fixed choices authoritative over presentation', () => {
  const descriptor = type([
    extension('isos.node.presentation', {
      settings: { prompt: { widget: 'multiline' } },
    }),
  ]);
  descriptor.settings[0].selector = { provider: 'owner', resource: 'prompts' };
  expect(nodeExtensionSupport(descriptor).error).toContain('presentation');
  delete descriptor.settings[0].selector;
  descriptor.settings[0].choices = ['one', 'two'];
  expect(nodeExtensionSupport(descriptor).error).toContain('presentation');
  const html = renderToStaticMarkup(
    <SettingEditor
      field={{
        name: 'prompt',
        data_type: 'string',
        required: true,
        choices: ['one', 'two'],
      }}
      value="one"
      presentation={{ widget: 'multiline' }}
      onChange={() => undefined}
    />,
  );
  expect(html).toContain('<select');
  expect(html).not.toContain('<textarea');
});

it('supports object array settings without accepting primitive elements', () => {
  const value = [{ name: 'one' }];
  expect(parseSetting(settingValue(value, 'object_array'), 'object_array')).toEqual(value);
  expect(() => parseSetting('[1]', 'object_array')).toThrow();
});

it('shows catalog item limits and keeps collection edits for Apply', async () => {
  const change = vi.fn();
  const container = await mount(
    <SettingEditor
      field={{
        name: 'skills',
        data_type: 'object_array',
        required: false,
        min_items: 1,
        max_items: 2,
        items_schema: { type: 'object', required: ['id'] },
      }}
      value={[{ id: 'initial' }]}
      onChange={change}
    />,
  );
  const button = (name: string) =>
    [...container.querySelectorAll('button')].find((item) => item.textContent === name)!;
  expect(container.textContent).toContain('1…2 items');
  expect(container.textContent).toContain('Item constraints');
  expect(container.querySelector('textarea')).toBeNull();
  expect(button('Remove item 1').disabled).toBe(false);
  await edit(container.querySelector<HTMLInputElement>('[aria-label="skills[1].id"]')!, 'one');
  expect(change).toHaveBeenCalledWith([{ id: 'one' }]);
});

it('uses shared step buttons to update a numeric setting', async () => {
  const change = vi.fn();
  const container = await mount(
    <SettingEditor
      field={{
        name: 'capacity',
        data_type: 'positive_integer',
        required: true,
      }}
      value={8}
      onChange={change}
    />,
  );
  const input = container.querySelector('input')!;
  await act(async () =>
    container.querySelector<HTMLButtonElement>('[aria-label="Increase"]')!.click(),
  );
  await act(async () => input.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
  expect(change).toHaveBeenCalledWith(9);
});

it('preserves an inherited default on blur and clears optional booleans without authoring false', async () => {
  const change = vi.fn();
  const container = await mount(
    <>
      <SettingEditor
        field={{
          name: 'capacity',
          data_type: 'positive_integer',
          required: false,
          default: 8,
        }}
        value={undefined}
        onChange={change}
      />
      <SettingEditor
        field={{ name: 'enabled', data_type: 'boolean', required: false }}
        value={true}
        onChange={change}
      />
    </>,
  );
  await act(async () =>
    container.querySelector('input')!.dispatchEvent(new FocusEvent('focusout', { bubbles: true })),
  );
  expect(change).not.toHaveBeenCalled();
  expect(container.querySelector('input')!.placeholder).toBe('8');
  expect(container.textContent).not.toContain('Default 8');
  expect(container.querySelector('[role="switch"]')?.getAttribute('aria-checked')).toBe('true');
  await act(async () => container.querySelector<HTMLButtonElement>('[role="switch"]')!.click());
  expect(change).toHaveBeenLastCalledWith(false);
  await act(async () =>
    container.querySelector<HTMLButtonElement>('[aria-label="Unset enabled"]')!.click(),
  );
  expect(change).toHaveBeenLastCalledWith(undefined);
});

it('rejects reserved version downgrades and bounded declaration violations', () => {
  const descriptor = type([
    extension('isos.node.presentation', {
      settings: { prompt: { widget: 'text' } },
    }),
  ]);
  descriptor.extensions![0].version = '2';
  expect(nodeExtensionSupport(descriptor).error).toBeDefined();
  descriptor.extensions![0].version = '1';
  descriptor.settings[0].choices = [];
  expect(nodeExtensionSupport(descriptor).error).toBeUndefined();
  descriptor.extensions![0] = extension(
    'isos.node.string_constraints',
    { settings: { prompt: { max_length: 1048577 } } },
    'validation',
  );
  expect(nodeExtensionSupport(descriptor).error).toBeDefined();
  descriptor.extensions![0] = extension('isos.node.presentation', {
    settings: Object.fromEntries(
      Array.from({ length: 65 }, (_, index) => [`p${index}`, { widget: 'text' }]),
    ),
  });
  expect(nodeExtensionSupport(descriptor).error).toBeDefined();
});

it('unsets an optional string without presentation or validation extensions', async () => {
  const change = vi.fn();
  const container = await mount(
    <SettingEditor
      field={{ name: 'prompt', data_type: 'string', required: false }}
      value="old"
      onChange={change}
    />,
  );
  await edit(container.querySelector('input')!, '');
  expect(change).toHaveBeenCalledWith(undefined);
});

it('resets an optional extended string to its declared default independently of empty text', async () => {
  const change = vi.fn();
  const container = await mount(
    <SettingEditor
      field={{
        name: 'prompt',
        data_type: 'string',
        required: false,
        default: 'declared',
      }}
      value="edited"
      presentation={{ widget: 'text' }}
      onChange={change}
    />,
  );
  const button = container.querySelector('button')!;
  expect(button.textContent).toBe('Reset');
  await act(async () => button.click());
  expect(change).toHaveBeenLastCalledWith(undefined);
  expect(container.querySelector('input')!.value).toBe('');
  expect(container.querySelector('input')!.placeholder).toBe('declared');
});
