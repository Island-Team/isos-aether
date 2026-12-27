import React, { useEffect, useLayoutEffect, useRef } from 'react';

export type WorkspaceModule = 'canvas' | 'details';

interface CanvasDrag {
  move: (x: number, y: number) => void;
  finish: (x: number, y: number) => void;
  cancel: () => void;
}

interface Props {
  front: WorkspaceModule;
  modules: Partial<Record<WorkspaceModule, React.ReactNode>>;
  onSwap: () => void;
  enabled?: boolean;
  shortcutHints?: React.ReactNode;
  onMiddlePanStart?: () => ((dx: number, dy: number) => void) | undefined;
  onCanvasDragStart?: (target: Element, x: number, y: number) => CanvasDrag | undefined;
}

export function WorkspaceLayers({
  front,
  modules,
  onSwap,
  enabled = true,
  shortcutHints,
  onMiddlePanStart,
  onCanvasDragStart,
}: Props): React.ReactElement {
  const stage = useRef<HTMLDivElement>(null);
  const previousFront = useRef(front);
  const paneGesture = useRef<{ id: number; drag: CanvasDrag } | null>(null);
  const middleGesture = useRef<{
    id: number;
    x: number;
    y: number;
    target: Element;
    pan?: (dx: number, dy: number) => void;
    dragged: boolean;
  } | null>(null);
  const cancelGestures = (): void => {
    paneGesture.current?.drag.cancel();
    paneGesture.current = null;
    middleGesture.current = null;
  };
  useLayoutEffect(() => {
    cancelGestures();
    stage.current?.querySelectorAll<HTMLElement>('.workspace-layer').forEach((layer) => {
      layer.inert = layer.dataset.module !== front;
    });
    if (previousFront.current !== front) {
      stage.current?.querySelector<HTMLElement>('[data-layer="front"]')?.focus();
      previousFront.current = front;
    }
  }, [front, enabled]);

  useEffect(() => {
    if (!enabled) return;
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== 'Tab' || document.activeElement?.closest('[role=menu]')) return;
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

  const startPointer = (event: React.PointerEvent<HTMLDivElement>): void => {
    if (!(event.target instanceof Element)) return;
    if (event.button === 1 && front === 'canvas') {
      const gesture = {
        id: event.pointerId,
        x: event.clientX,
        y: event.clientY,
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
    if (event.button !== 0) return;
    cancelGestures();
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

  return (
    <div
      ref={stage}
      className="node-graph-body workspace-layers"
      onAuxClickCapture={(event) => {
        if (event.button === 1 && front === 'canvas') event.preventDefault();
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
      }}
      onLostPointerCapture={(event) => {
        if (
          paneGesture.current?.id === event.pointerId ||
          middleGesture.current?.id === event.pointerId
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
          else if (middle.target.isConnected) emitClick(event, middle.target);
          middleGesture.current = null;
          return;
        }
      }}
      onPointerCancelCapture={cancelGestures}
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
        if (event.key === 'Escape' && paneGesture.current) {
          cancelGestures();
          event.preventDefault();
        }
      }}
    >
      {shortcutHints}
      {(Object.keys(modules) as WorkspaceModule[]).map((module) => (
        <div
          key={module}
          onClick={(event) => {
            if (front === 'details' && event.target === event.currentTarget) onSwap();
          }}
          className="workspace-layer"
          data-module={module}
          data-layer={module === front ? 'front' : 'back'}
          aria-hidden={module !== front}
          tabIndex={module === front ? 0 : -1}
        >
          {modules[module]}
        </div>
      ))}
    </div>
  );
}
