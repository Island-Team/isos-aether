import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { StructuredText } from '@/components/ui/StructuredValue';

it('renders deeply nested JSON in text as fields and lists', () => {
  const text = 'Result\n```json\n{"path":{"filters":[{"constraint":{"rate":{"max":10}}}]}}\n```';
  const html = renderToStaticMarkup(<StructuredText text={text} />);
  expect(html).toContain('Result');
  expect(html).toContain('<dt>max</dt><dd><span>10</span></dd>');
  expect(html).toContain('<ol');
  expect(html).not.toContain('&quot;');
  expect(html).not.toContain('```');
});

it('renders standalone JSON while preserving ordinary text', () => {
  expect(renderToStaticMarkup(<StructuredText text='[{"state":"ready"}]' />)).toContain('<dt>state</dt>');
  expect(renderToStaticMarkup(<StructuredText text="[info] Worker ready" />)).toBe('[info] Worker ready');
});
