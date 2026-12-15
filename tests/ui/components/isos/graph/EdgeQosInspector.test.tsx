// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { EdgeQosInspector } from '@/components/isos/graph/EdgeInspector';

let host: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
afterEach(async () => {
  if (root) await act(async () => root.unmount());
  host?.remove();
  vi.unstubAllGlobals();
});

async function render(readOnly = false) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
  const change = vi.fn<(change: { priority?: number }) => void>();
  const invalid = vi.fn<(invalid: boolean) => void>();
  await act(async () =>
    root.render(
      <EdgeQosInspector
        source={{ node: 'a', output: 'frame' }}
        readOnly={readOnly}
        lang="en"
        onChange={change}
        onInvalidChange={invalid}
      />,
    ),
  );
  return { change, invalid };
}

async function edit(value: string) {
  const input = host.querySelector('input')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () => input.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
}

it('authors edge priority without an admission request and leaves range checks to Apply', async () => {
  const { change, invalid } = await render();
  expect(host.textContent).toContain('Apply checks whether the edge supports priority.');
  await edit('-21');
  expect(change).toHaveBeenCalledWith({ priority: -21 });
  expect(invalid).toHaveBeenLastCalledWith(false);
});

it('keeps malformed number syntax out of the graph', async () => {
  const { change, invalid } = await render();
  await edit('1.5');
  expect(change).not.toHaveBeenCalled();
  expect(invalid).toHaveBeenLastCalledWith(true);
  expect(host.querySelector('[role="alert"]')?.textContent).toContain('Enter an integer');
});

it('disables changes in a read-only graph', async () => {
  await render(true);
  expect(host.querySelector('fieldset')?.disabled).toBe(true);
});
