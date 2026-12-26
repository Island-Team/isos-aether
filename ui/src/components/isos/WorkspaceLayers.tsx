import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Language } from '@/types';

type Caret = { node: Node; offset: number };
type TextField = HTMLInputElement | HTMLTextAreaElement;

type TextAnchor =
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
    position: 'fixed',
    left: `${bounds.left}px`,
    top: `${bounds.top}px`,
    width: `${bounds.width}px`,
    height: `${bounds.height}px`,
    boxSizing: 'border-box',
    padding: style.padding,
    border: style.border,
    font: style.font,
    letterSpacing: style.letterSpacing,
    lineHeight: style.lineHeight,
    direction: style.direction,
    textAlign: style.textAlign,
    whiteSpace: multiline ? 'pre-wrap' : 'pre',
    overflowWrap: multiline ? 'break-word' : 'normal',
    opacity: '0',
    overflow: 'hidden',
    zIndex: '2147483647',
  });
  mirror.textContent = field.value + '\u200b';
  mirror.style.setProperty('pointer-events', 'auto', 'important');
  (document.fullscreenElement ?? document.body).append(mirror);
  try {
    mirror.scrollLeft = field.scrollLeft;
    mirror.scrollTop = field.scrollTop;
    const horizontal = Math.max(bounds.left + 1, Math.min(x, bounds.right - 1));
    const vertical = multiline
      ? Math.max(bounds.top + 1, Math.min(y, bounds.bottom - 1))
      : bounds.top + bounds.height / 2;
    const caret = caretAt(horizontal, vertical);
    if (!caret || !mirror.contains(caret.node)) return null;
    if (caret.node === mirror) return caret.offset ? field.value.length : 0;
    return Math.min(caret.offset, field.value.length);
  } finally {
    mirror.remove();
  }
}

function textAnchor(target: Element, layer: HTMLElement, x: number, y: number): TextAnchor | null {
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) {
    if (target.disabled || target.selectionStart === null || target.type === 'password')
      return null;
    const offset = fieldOffset(target, x, y);
    return offset === null ? null : { kind: 'field', field: target, offset };
  }
  if (
    target.matches('.react-flow__pane') ||
    target.closest('button, a, select, summary, [role="button"]')
  )
    return null;
  const caret = caretAt(x, y);
  if (
    caret?.node.nodeType !== Node.TEXT_NODE ||
    !target.contains(caret.node) ||
    !caret.node.textContent?.trim() ||
    getComputedStyle(target).userSelect === 'none'
  )
    return null;
  return { kind: 'document', caret, layer };
}

function extendTextSelection(anchor: TextAnchor, x: number, y: number): boolean {
  if (anchor.kind === 'field') {
    if (!anchor.field.isConnected) return false;
    const offset = fieldOffset(anchor.field, x, y);
    if (offset === null) return false;
    anchor.field.focus({ preventScroll: true });
    anchor.field.setSelectionRange(
      Math.min(anchor.offset, offset),
      Math.max(anchor.offset, offset),
      offset < anchor.offset ? 'backward' : 'forward',
    );
    return true;
  }
  if (!anchor.layer.contains(anchor.caret.node)) return false;
  const focus = caretAt(x, y);
  if (!focus || !anchor.layer.contains(focus.node)) return false;
  const selection = document.getSelection();
  selection?.setBaseAndExtent(anchor.caret.node, anchor.caret.offset, focus.node, focus.offset);
  return Boolean(selection);
}

export type WorkspaceModule = 'canvas' | 'details';

interface CanvasDrag {
  move: (x: number, y: number) => void;
  finish: (x: number, y: number) => void;
  cancel: () => void;
}

interface Props {
  lang: Language;
  front: WorkspaceModule;
  back: WorkspaceModule;
  modules: Partial<Record<WorkspaceModule, React.ReactNode>>;
  onSwap: () => void;
  enabled?: boolean;
  showShortcutHints?: boolean;
  onMiddlePanStart?: () => ((dx: number, dy: number) => void) | undefined;
  onCanvasDragStart?: (target: Element, x: number, y: number) => CanvasDrag | undefined;
}

const editable =
  'input:not(:disabled), textarea:not(:disabled), select:not(:disabled), [contenteditable="true"]';

function scrollWithin(layer: HTMLElement, target: Element | null, event: WheelEvent): boolean {
  const mode = event.deltaMode;
  for (let element = target; element && layer.contains(element); element = element.parentElement) {
    if (!(element instanceof HTMLElement)) continue;
    const style = getComputedStyle(element);
    const scrollable = /^(auto|scroll)$/;
    const dx = scrollable.test(style.overflowX || style.overflow) ? event.deltaX : 0;
    const dy = scrollable.test(style.overflowY || style.overflow) ? event.deltaY : 0;
    if (
      !(
        (dx < 0 && element.scrollLeft > 0) ||
        (dx > 0 && element.scrollLeft < element.scrollWidth - element.clientWidth) ||
        (dy < 0 && element.scrollTop > 0) ||
        (dy > 0 && element.scrollTop < element.scrollHeight - element.clientHeight)
      )
    )
      continue;
    const line = parseFloat(style.lineHeight) || 16;
    const scaleX = mode === 2 ? element.clientWidth : mode === 1 ? line : 1;
    const scaleY = mode === 2 ? element.clientHeight : mode === 1 ? line : 1;
    element.scrollLeft += dx * scaleX;
    element.scrollTop += dy * scaleY;
    return true;
  }
  return false;
}

export function WorkspaceLayers({
  lang,
  front,
  back,
  modules,
  onSwap,
  enabled = true,
  showShortcutHints = true,
  onMiddlePanStart,
  onCanvasDragStart,
}: Props): React.ReactElement {
  const stage = useRef<HTMLDivElement>(null);
  const previousFront = useRef(front);
  const options = useRef<HTMLDivElement>(null);
  const paneGesture = useRef<{ id: number; drag: CanvasDrag } | null>(null);
  const rightGesture = useRef<{
    id: number;
    x: number;
    y: number;
    anchor: TextAnchor | null;
    grip: Element | null;
    drag: CanvasDrag | undefined;
    dragged: boolean;
    released: boolean;
    menuSeen: boolean;
  } | null>(null);
  const textLayer = useRef<HTMLElement | null>(null);

  const monitorDrag = (
    grip: Element,
    phase: 'start' | 'move' | 'end' | 'cancel',
    pointerId: number,
    x: number,
    y: number,
  ): void => {
    grip.dispatchEvent(
      new CustomEvent('isosui:monitor-drag', { detail: { phase, pointerId, x, y } }),
    );
  };

  const cancelGestures = (): void => {
    paneGesture.current?.drag.cancel();
    paneGesture.current = null;
    const gesture = rightGesture.current;
    if (gesture?.grip && gesture.dragged && !gesture.released)
      monitorDrag(gesture.grip, 'cancel', gesture.id, gesture.x, gesture.y);
    if (!gesture?.released) gesture?.drag?.cancel();
    rightGesture.current = null;
  };

  const releaseTextSelection = (): void => {
    const layer = textLayer.current;
    textLayer.current = null;
    if (!layer) return;
    const selection = document.getSelection();
    if (layer.contains(selection?.anchorNode ?? null)) selection?.removeAllRanges();
    layer.inert = !layer.contains(document.activeElement);
  };
  const [picker, setPicker] = useState<{
    field: HTMLSelectElement;
    left: number;
    top: number;
    width: number;
  } | null>(null);
  useLayoutEffect(() => {
    if (picker)
      (
        options.current?.querySelector<HTMLButtonElement>(
          '[aria-selected="true"]:not(:disabled)',
        ) ?? options.current?.querySelector<HTMLButtonElement>('button:not(:disabled)')
      )?.focus();
  }, [picker]);

  useLayoutEffect(() => {
    releaseTextSelection();
    cancelGestures();
    setPicker(null);
    const layers = stage.current?.querySelectorAll<HTMLElement>('.workspace-layer');
    layers?.forEach((layer) => {
      layer.inert = layer.dataset.module !== front;
    });
    if (previousFront.current !== front) {
      stage.current?.querySelector<HTMLElement>('[data-layer="front"]')?.focus();
      previousFront.current = front;
    }
  }, [front, back, enabled]);

  useEffect(() => {
    if (!enabled) return;
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== 'Tab' && event.key !== 'F6') return;
      if (
        event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        event.isComposing ||
        !stage.current?.isConnected ||
        stage.current.closest('[hidden]')
      )
        return;
      event.preventDefault();
      event.stopPropagation();
      if (!event.repeat) onSwap();
    };
    document.addEventListener('keydown', onKey, true);
    return () => document.removeEventListener('keydown', onKey, true);
  }, [enabled, onSwap]);

  const withBackground = useCallback((handle: (background: HTMLElement) => void): void => {
    const root = stage.current;
    const background = root?.querySelector<HTMLElement>('[data-layer="back"]');
    if (!root || !background) return;

    // Probe the background at the pointer without changing which layer is drawn on top.
    root.classList.add('workspace-layers--hit-test');
    background.inert = false;
    try {
      handle(background);
    } finally {
      background.inert =
        textLayer.current !== background && !background.contains(document.activeElement);
      root.classList.remove('workspace-layers--hit-test');
    }
  }, []);

  useEffect(() => {
    const root = stage.current;
    if (!root || !enabled) return;
    let forwarded: WheelEvent | undefined;
    const routeWheel = (event: WheelEvent): void => {
      if (event === forwarded || event.defaultPrevented || !(event.target instanceof Element))
        return;
      const focus = document.activeElement?.closest<HTMLElement>(
        '.workspace-layer, [data-keyboard-module]',
      );
      const module =
        (focus && root.contains(focus) && (focus.dataset.module || focus.dataset.keyboardModule)) ||
        front;
      const layer = root.querySelector<HTMLElement>(`.workspace-layer[data-module="${module}"]`);
      if (
        !layer ||
        (event.target !== layer && layer.contains(event.target)) ||
        (focus?.matches('[data-keyboard-module]') && focus.contains(event.target))
      )
        return;

      event.preventDefault();
      event.stopPropagation();
      const route = (): void => {
        const target = document.elementFromPoint?.(event.clientX, event.clientY) ?? null;
        if (scrollWithin(layer, target, event)) return;
        if (module === 'details') {
          if (!scrollWithin(layer, document.activeElement, event)) {
            const pane = layer.querySelector('.node-graph-control-content > :not([hidden])');
            scrollWithin(layer, pane, event);
          }
          return;
        }
        const canvas = layer.querySelector('.react-flow__renderer');
        if (!canvas) return;
        forwarded = new WheelEvent('wheel', event);
        try {
          canvas.dispatchEvent(forwarded);
        } finally {
          forwarded = undefined;
        }
      };
      if (layer.dataset.layer === 'back') withBackground(route);
      else route();
    };
    root.addEventListener('wheel', routeWheel, { capture: true, passive: false });
    return () => root.removeEventListener('wheel', routeWheel, true);
  }, [front, enabled, withBackground]);

  const withBackgroundTarget = (
    event: React.MouseEvent,
    handle: (target: Element, layer: HTMLElement) => void,
  ): void => {
    if (typeof document.elementFromPoint !== 'function') return;
    withBackground((background) => {
      const target = document.elementFromPoint(event.clientX, event.clientY);
      if (target && background.contains(target)) handle(target, background);
    });
  };

  const closePicker = (): void => {
    if (picker?.field.isConnected) {
      withBackground((background) => {
        if (background.contains(picker.field)) picker.field.focus({ preventScroll: true });
      });
    }
    setPicker(null);
  };

  const middleGesture = useRef<{
    id: number;
    x: number;
    y: number;
    back: boolean;
    target: Element;
    pan?: (dx: number, dy: number) => void;
    dragged: boolean;
  } | null>(null);
  const emitClick = (event: React.MouseEvent, target: Element): void => {
    target.dispatchEvent(
      new MouseEvent('click', {
        bubbles: true,
        cancelable: true,
        button: 0,
        detail: 1,
        clientX: event.clientX,
        clientY: event.clientY,
        ctrlKey: event.ctrlKey,
        shiftKey: event.shiftKey,
        altKey: event.altKey,
        metaKey: event.metaKey,
      }),
    );
  };

  const clickBackground = (event: React.MouseEvent): void => {
    setPicker(null);
    // The reveal click must never operate a control the user could not see.
    const backLayer = stage.current?.querySelector<HTMLElement>('[data-layer="back"]');
    if (!backLayer?.contains(document.activeElement)) {
      withBackground((layer) => layer.focus({ preventScroll: true }));
      return;
    }
    withBackgroundTarget(event, (target, background) => {
      const label = target.closest('label');
      const field =
        target.closest<HTMLElement>(editable) ??
        (label?.control?.matches(editable) ? label.control : null);
      if (
        field instanceof HTMLSelectElement &&
        !field.multiple &&
        field.size <= 1 &&
        stage.current
      ) {
        const bounds = stage.current.getBoundingClientRect();
        const anchor = field.getBoundingClientRect();
        const width = Math.min(Math.max(anchor.width, 160), Math.max(160, bounds.width - 16));
        const left = Math.max(8, Math.min(anchor.left - bounds.left, bounds.width - width - 8));
        const top = Math.max(8, Math.min(anchor.bottom - bounds.top + 4, bounds.height - 220));
        setPicker({ field, left, top, width });
        return;
      }
      (field ?? background).focus({ preventScroll: true });
      emitClick(event, target);
    });
  };

  const startPointer = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (!(event.target instanceof Element)) return;
    const inPicker = Boolean(event.target.closest('.workspace-select-options'));
    if (event.button === 1) {
      const back =
        !inPicker &&
        Boolean(document.activeElement?.closest('[data-layer="back"], [data-keyboard-module]'));
      const gesture = {
        id: event.pointerId,
        x: event.clientX,
        y: event.clientY,
        back,
        target: event.target,
        pan: onMiddlePanStart?.(),
        dragged: false,
      };
      middleGesture.current = gesture;
      event.currentTarget.setPointerCapture?.(event.pointerId);
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (inPicker) return;
    if (event.button === 2) {
      releaseTextSelection();
      setPicker(null);
      const gesture = {
        id: event.pointerId,
        x: event.clientX,
        y: event.clientY,
        anchor: null as TextAnchor | null,
        grip: null as Element | null,
        drag: undefined as CanvasDrag | undefined,
        dragged: false,
        released: false,
        menuSeen: false,
      };
      if (document.activeElement?.closest('[data-layer="back"]'))
        withBackgroundTarget(event, (target, layer) => {
          gesture.grip = target.closest('.monitor-panel__drag, .monitor-panel__resize');
          if (!gesture.grip) {
            gesture.drag = onCanvasDragStart?.(target, gesture.x, gesture.y);
            if (!gesture.drag) gesture.anchor = textAnchor(target, layer, gesture.x, gesture.y);
          }
        });
      rightGesture.current = gesture;
      event.currentTarget.setPointerCapture?.(event.pointerId);
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (event.button !== 0) return;
    middleGesture.current = null;
    cancelGestures();
    setPicker(null);
    releaseTextSelection();
    if (event.target instanceof HTMLElement && event.target.dataset.layer === 'front')
      event.target.focus({ preventScroll: true });
    if (
      document.activeElement instanceof HTMLElement &&
      document.activeElement.closest('[data-layer="back"]')
    )
      document.activeElement.blur();
    if (front === 'canvas' && event.target.matches('.react-flow__pane')) {
      const drag = onCanvasDragStart?.(event.target, event.clientX, event.clientY);
      if (!drag) return;
      paneGesture.current = { id: event.pointerId, drag };
      event.currentTarget
        .querySelector<HTMLElement>('[data-layer="front"]')
        ?.focus({ preventScroll: true });
      event.currentTarget.setPointerCapture?.(event.pointerId);
      event.preventDefault();
      event.stopPropagation();
    }
  };

  const movePointer = (event: React.PointerEvent, released = false): void => {
    const gesture = rightGesture.current;
    if (
      !gesture ||
      gesture.id !== event.pointerId ||
      gesture.released ||
      (!released && !(event.buttons & 2))
    )
      return;
    if (!gesture.dragged && Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) < 4)
      return;
    const started = !gesture.dragged;
    gesture.dragged = true;
    if (gesture.drag) {
      if (started) withBackground((background) => background.focus({ preventScroll: true }));
      if (!released) gesture.drag.move(event.clientX, event.clientY);
      return;
    }
    if (gesture.grip) {
      if (started) {
        withBackground((background) => background.focus({ preventScroll: true }));
        monitorDrag(gesture.grip, 'start', gesture.id, gesture.x, gesture.y);
      }
      monitorDrag(gesture.grip, 'move', gesture.id, event.clientX, event.clientY);
      return;
    }
    const anchor = gesture.anchor;
    if (!anchor) return;
    withBackground((background) => {
      if (anchor.kind === 'document' && document.activeElement !== background)
        background.focus({ preventScroll: true });
      if (extendTextSelection(anchor, event.clientX, event.clientY) && anchor.kind === 'document')
        textLayer.current = background;
    });
  };

  return (
    <div
      ref={stage}
      className="node-graph-body workspace-layers"
      onContextMenuCapture={(event) => {
        if (event.target instanceof Element && event.target.closest('.workspace-select-options'))
          return;
        event.preventDefault();
        event.stopPropagation();
        // Pointer gestures dispatch on release, including platforms that open menus on press.
        const gesture = rightGesture.current;
        if (!gesture || event.button !== 2) clickBackground(event);
        else if (gesture.released) rightGesture.current = null;
        else gesture.menuSeen = true;
      }}
      onAuxClickCapture={(event) => {
        if (event.button !== 1 || !(event.target instanceof Element)) return;
        event.preventDefault();
        event.stopPropagation();
        // Physical middle clicks are handled on pointer release. Leave an
        // auxiliary-click path for controls invoked without a pointer sequence.
        if (middleGesture.current) {
          middleGesture.current = null;
          return;
        }
        if (
          !event.target.closest('.workspace-select-options') &&
          document.activeElement?.closest('[data-layer="back"], [data-keyboard-module]')
        )
          clickBackground(event);
        else emitClick(event, event.target);
      }}
      onPointerMoveCapture={(event) => {
        const middle = middleGesture.current;
        if (middle && middle.id === event.pointerId && event.buttons & 4) {
          const dx = event.clientX - middle.x;
          const dy = event.clientY - middle.y;
          middle.dragged ||= Math.hypot(dx, dy) >= 4;
          if (middle.dragged) middle.pan?.(dx, dy);
        }
        const pane = paneGesture.current;
        if (pane?.id === event.pointerId && event.buttons & 1) {
          pane.drag.move(event.clientX, event.clientY);
        }
        movePointer(event);
      }}
      onLostPointerCapture={(event) => {
        if (
          paneGesture.current?.id === event.pointerId ||
          (rightGesture.current?.id === event.pointerId && !rightGesture.current.released)
        )
          cancelGestures();
      }}
      onPointerUpCapture={(event) => {
        const pane = paneGesture.current;
        if (event.button === 0 && pane?.id === event.pointerId) {
          paneGesture.current = null;
          pane.drag.finish(event.clientX, event.clientY);
          return;
        }
        const middle = middleGesture.current;
        if (event.button === 1 && middle?.id === event.pointerId) {
          event.preventDefault();
          event.stopPropagation();
          const dx = event.clientX - middle.x;
          const dy = event.clientY - middle.y;
          if (middle.dragged || Math.hypot(dx, dy) >= 4) middle.pan?.(dx, dy);
          else if (middle.back) clickBackground(event);
          else if (middle.target.isConnected) emitClick(event, middle.target);
          return;
        }
        const gesture = rightGesture.current;
        if (!gesture || gesture.id !== event.pointerId || gesture.released || event.button !== 2)
          return;
        event.preventDefault();
        event.stopPropagation();
        movePointer(event, true);
        gesture.released = true;
        if (!gesture.dragged) clickBackground(event);
        else if (gesture.drag) gesture.drag.finish(event.clientX, event.clientY);
        else if (gesture.grip)
          monitorDrag(gesture.grip, 'end', gesture.id, event.clientX, event.clientY);
        if (gesture.menuSeen) rightGesture.current = null;
      }}
      onPointerCancelCapture={() => {
        middleGesture.current = null;
        cancelGestures();
        releaseTextSelection();
      }}
      onBlurCapture={(event) => {
        const background = (event.target as HTMLElement).closest<HTMLElement>(
          '[data-layer="back"]',
        );
        if (background)
          queueMicrotask(() => {
            if (background.dataset.layer === 'back')
              background.inert =
                textLayer.current !== background && !background.contains(document.activeElement);
          });
      }}
      onPointerDownCapture={startPointer}
      onClick={(event) => {
        if (!(event.target instanceof HTMLElement)) return;
        const layer = event.target.closest<HTMLElement>('[data-layer="front"]');
        if (
          layer &&
          !layer.contains(document.activeElement) &&
          document.getSelection()?.isCollapsed !== false
        ) {
          layer.focus({ preventScroll: true });
        }
      }}
      onKeyDown={(event) => {
        const layer = (event.target as HTMLElement).closest<HTMLElement>('.workspace-layer');
        if (!layer || event.defaultPrevented) return;
        if (event.key === 'Escape' && (paneGesture.current || rightGesture.current?.dragged)) {
          cancelGestures();
          event.preventDefault();
        }
        if (event.key === 'Escape' && layer.dataset.layer === 'back') {
          event.preventDefault();
          stage.current?.querySelector<HTMLElement>('[data-layer="front"]')?.focus();
        }
      }}
    >
      {showShortcutHints && (
        <span className="canvas-hint canvas-hint--shortcuts">
          <span>
            <kbd>Tab</kbd> / <kbd>F6</kbd> {lang === 'cn' ? '切换图层' : 'Switch layers'}
          </span>
          <span>
            <kbd>H</kbd> {lang === 'cn' ? '显示或隐藏监控' : 'Toggle Monitor'}
          </span>
          <span>
            <kbd>R</kbd> {lang === 'cn' ? '水平镜像选中节点' : 'Mirror selected nodes'}
          </span>
          <span>
            {lang === 'cn'
              ? '空格 + 拖动 / 中键拖动：平移画布'
              : 'Space + drag / Middle-drag: pan canvas'}
          </span>
        </span>
      )}
      <div className="node-graph-layer-veil" aria-hidden="true" />
      {picker && (
        <div
          ref={options}
          className="workspace-select-options"
          role="listbox"
          data-keyboard-module={back}
          aria-label={
            picker.field.getAttribute('aria-label') ||
            picker.field.labels?.[0]?.textContent?.trim() ||
            (lang === 'cn' ? '选项' : 'Options')
          }
          style={{ left: picker.left, top: picker.top, width: picker.width }}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              event.preventDefault();
              closePicker();
              return;
            }
            if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
            event.preventDefault();
            const choices = Array.from(
              event.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'),
            );
            const index = choices.indexOf(document.activeElement as HTMLButtonElement);
            const next =
              event.key === 'Home'
                ? 0
                : event.key === 'End'
                  ? choices.length - 1
                  : Math.max(
                      0,
                      Math.min(choices.length - 1, index + (event.key === 'ArrowDown' ? 1 : -1)),
                    );
            choices[next]?.focus();
          }}
        >
          {Array.from(picker.field.options).map((option, index) => {
            const disabled =
              option.disabled ||
              (option.parentElement instanceof HTMLOptGroupElement &&
                option.parentElement.disabled);
            const choose = (): void => {
              if (disabled || !picker.field.isConnected) return;
              if (index !== picker.field.selectedIndex) {
                picker.field.selectedIndex = index;
                picker.field.dispatchEvent(new Event('input', { bubbles: true }));
                picker.field.dispatchEvent(new Event('change', { bubbles: true }));
              }
              closePicker();
            };
            return (
              <button
                key={index}
                type="button"
                role="option"
                aria-selected={index === picker.field.selectedIndex}
                disabled={disabled}
                onClick={choose}
                onContextMenu={(event) => {
                  event.preventDefault();
                  choose();
                }}
              >
                {option.label}
              </button>
            );
          })}
        </div>
      )}
      {(Object.keys(modules) as WorkspaceModule[]).map((module) => (
        <div
          key={module}
          className="workspace-layer"
          data-module={module}
          data-layer={module === front ? 'front' : module === back ? 'back' : undefined}
          hidden={module !== front && module !== back}
          tabIndex={module === front ? 0 : -1}
        >
          {modules[module]}
        </div>
      ))}
    </div>
  );
}
