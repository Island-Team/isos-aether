type Caret = { node: Node; offset: number };
type TextField = HTMLInputElement | HTMLTextAreaElement;

export type TextAnchor =
  | { kind: 'document'; caret: Caret; layer: HTMLElement }
  | { kind: 'field'; field: TextField; offset: number };

function caretAt(x: number, y: number): Caret | null {
  const position = document.caretPositionFromPoint?.(x, y);
  if (position) return { node: position.offsetNode, offset: position.offset };
  const range = document.caretRangeFromPoint?.(x, y);
  return range ? { node: range.startContainer, offset: range.startOffset } : null;
}

function fieldOffset(field: TextField, x: number, y: number): number | null {
  // Caret hit testing can expose the field as a single element. Mirror its text
  // temporarily so the browser can locate the character in the rendered layout.
  const bounds = field.getBoundingClientRect();
  if (!bounds.width || !bounds.height) return null;
  const style = getComputedStyle(field);
  const mirror = document.createElement('div');
  const multiline = field instanceof HTMLTextAreaElement;
  Object.assign(mirror.style, {
    position: 'fixed', left: `${bounds.left}px`, top: `${bounds.top}px`,
    width: `${bounds.width}px`, height: `${bounds.height}px`, boxSizing: 'border-box',
    padding: style.padding, border: style.border, font: style.font,
    letterSpacing: style.letterSpacing, lineHeight: style.lineHeight,
    direction: style.direction, textAlign: style.textAlign,
    whiteSpace: multiline ? 'pre-wrap' : 'pre', overflowWrap: multiline ? 'break-word' : 'normal',
    opacity: '0', overflow: 'hidden', zIndex: '2147483647',
  });
  mirror.textContent = field.value + '\u200b';
  mirror.style.setProperty('pointer-events', 'auto', 'important');
  (document.fullscreenElement ?? document.body).append(mirror);
  try {
    mirror.scrollLeft = field.scrollLeft;
    mirror.scrollTop = field.scrollTop;
    const horizontal = Math.max(bounds.left + 1, Math.min(x, bounds.right - 1));
    const vertical = multiline ? Math.max(bounds.top + 1, Math.min(y, bounds.bottom - 1)) : bounds.top + bounds.height / 2;
    const caret = caretAt(horizontal, vertical);
    if (!caret || !mirror.contains(caret.node)) return null;
    if (caret.node === mirror) return caret.offset ? field.value.length : 0;
    return Math.min(caret.offset, field.value.length);
  } finally {
    mirror.remove();
  }
}

export function textAnchor(target: Element, layer: HTMLElement, x: number, y: number): TextAnchor | null {
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) {
    if (target.disabled || target.selectionStart === null || target.type === 'password') return null;
    const offset = fieldOffset(target, x, y);
    return offset === null ? null : { kind: 'field', field: target, offset };
  }
  if (target.matches('.react-flow__pane') || target.closest('button, a, select, summary, [role="button"]')) return null;
  const caret = caretAt(x, y);
  if (caret?.node.nodeType !== Node.TEXT_NODE || !target.contains(caret.node) ||
    !caret.node.textContent?.trim() || getComputedStyle(target).userSelect === 'none') return null;
  return { kind: 'document', caret, layer };
}

export function extendTextSelection(anchor: TextAnchor, x: number, y: number): boolean {
  if (anchor.kind === 'field') {
    if (!anchor.field.isConnected) return false;
    const offset = fieldOffset(anchor.field, x, y);
    if (offset === null) return false;
    anchor.field.focus({ preventScroll: true });
    anchor.field.setSelectionRange(Math.min(anchor.offset, offset), Math.max(anchor.offset, offset), offset < anchor.offset ? 'backward' : 'forward');
    return true;
  }
  if (!anchor.layer.contains(anchor.caret.node)) return false;
  const focus = caretAt(x, y);
  if (!focus || !anchor.layer.contains(focus.node)) return false;
  const selection = document.getSelection();
  selection?.setBaseAndExtent(anchor.caret.node, anchor.caret.offset, focus.node, focus.offset);
  return Boolean(selection);
}
