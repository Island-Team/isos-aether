// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { StructuredText, StructuredValue } from '@/components/ui/StructuredValue';

it('renders fenced and standalone JSON briefly and preserves ordinary text', () => {
  const json = '{"filters":[{"max":10}]}';
  const preview = renderToStaticMarkup(<StructuredValue value={JSON.parse(json)} />);
  expect(preview).toContain('<code');
  expect(renderToStaticMarkup(<StructuredText text={json} />)).toBe(preview);
  expect(renderToStaticMarkup(<StructuredText text={'Result\n```json\n' + json + '\n```'} />)).toBe(
    'Result\n' + preview,
  );
  expect(renderToStaticMarkup(<StructuredText text="[info] Worker ready" />)).toBe(
    '[info] Worker ready',
  );
});

it('expands a bounded preview into the complete payload', async () => {
  const value = { fields: Array.from({ length: 45 }, (_, index) => index) };
  const container = document.createElement('div');
  const root = createRoot(container);
  try {
    await act(async () => root.render(<StructuredValue value={value} />));
    expect(container.textContent?.length).toBeLessThan(100);
    expect(container.querySelector('pre')).toBeNull();
    const details = container.querySelector('details')!;
    await act(async () => {
      details.open = true;
      details.dispatchEvent(new Event('toggle'));
    });
    expect(JSON.parse(container.querySelector('pre')!.textContent!)).toEqual(value);
  } finally {
    await act(async () => root.unmount());
  }
});
