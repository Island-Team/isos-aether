import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { clampCanvasBox, VisionCanvas } from '@/components/isos/VisionCanvas';

it('keeps restored and dragged surfaces inside the normalized canvas', () => {
  expect(clampCanvasBox({ x: -1, y: 2, width: 2, height: 0 })).toEqual({ x: 0, y: 0.85, width: 1, height: 0.15 });
  expect(clampCanvasBox({ x: 0.9, y: 0.8, width: 0.3, height: 0.4 })).toEqual({ x: 0.7, y: 0.6, width: 0.3, height: 0.4 });
});

it('fills the canvas with one view before its first frame and retains deployment Stop', () => {
  const html = renderToStaticMarkup(<VisionCanvas lang="en" storageKey="test" views={[{ path: 'front', label: 'Front', content: <span>Waiting</span> }]} />);
  expect(html).toContain('width:100%;height:100%');
  expect(html).toContain('Stop deployment');
  expect(html).not.toContain('Resize Front');
});
