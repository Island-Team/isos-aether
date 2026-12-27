import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { GraphShortcutHints } from '@/components/isos/graph/GraphShortcutHints';

it('keeps Tab and H when the Control layer is in front', () => {
  const hints = renderToStaticMarkup(<GraphShortcutHints lang="en" canvasActive={false} />);
  expect(hints).toContain('<kbd>Tab</kbd>');
  expect(hints).toContain('<kbd>H</kbd>');
  expect(hints).not.toContain('pan canvas');
});

it('shows panning on the canvas and only selection guidance on an unselected node', () => {
  const canvas = renderToStaticMarkup(<GraphShortcutHints lang="en" canvasActive />);
  const hovered = renderToStaticMarkup(
    <GraphShortcutHints
      lang="en"
      canvasActive
      node={{ selected: false, focused: false, canDelete: true }}
    />,
  );
  expect(canvas).toContain('pan canvas');
  expect(hovered).toContain('Click to select node');
  expect(hovered).not.toMatch(/pan canvas|<kbd>R<\/kbd>|Delete/);
});

it('shows keyboard selection on focus and gates moving and deleting by node state', () => {
  const renderNode = (selected: boolean, focused: boolean, canDelete: boolean) =>
    renderToStaticMarkup(
      <GraphShortcutHints lang="en" canvasActive node={{ selected, focused, canDelete }} />,
    );
  expect(renderNode(false, true, true)).toContain('<kbd>Enter</kbd>');
  expect(renderNode(true, false, true)).toContain('Delete selected nodes');
  expect(renderNode(true, false, true)).not.toContain('Move selected nodes');
  const readOnly = renderNode(true, true, false);
  expect(readOnly).toContain('Mirror selected nodes');
  expect(readOnly).toContain('Move selected nodes');
  expect(readOnly).not.toContain('Delete selected nodes');
});
