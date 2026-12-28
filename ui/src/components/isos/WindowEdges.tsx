import React from 'react';
import './window-edges.scss';

const edges = ['n', 'e', 's', 'w', 'ne', 'se', 'sw', 'nw'] as const;
export type WindowEdge = (typeof edges)[number];

type DragPhase = 'move' | 'end' | 'cancel';

export function trackWindowDrag(
  event: React.PointerEvent<HTMLElement>,
  onChange: (dx: number, dy: number, phase: DragPhase) => void,
): () => void {
  event.preventDefault();
  event.stopPropagation();
  try {
    event.currentTarget.setPointerCapture?.(event.pointerId);
  } catch {
    // Native listeners also cover in-viewport motion without capture.
  }
  const start = event.nativeEvent;
  const route = (phase: DragPhase, pointer: PointerEvent): void => {
    if (pointer.pointerId !== start.pointerId) return;
    if (phase !== 'move') cleanup();
    onChange(pointer.clientX - start.clientX, pointer.clientY - start.clientY, phase);
  };
  const move = (pointer: PointerEvent): void => route('move', pointer);
  const end = (pointer: PointerEvent): void => route('end', pointer);
  const cancel = (pointer: PointerEvent): void => route('cancel', pointer);
  const blur = (): void => cancel(start);
  const cleanup = () => {
    window.removeEventListener('pointermove', move, true);
    window.removeEventListener('pointerup', end, true);
    window.removeEventListener('pointercancel', cancel, true);
    window.removeEventListener('blur', blur);
  };
  window.addEventListener('pointermove', move, true);
  window.addEventListener('pointerup', end, true);
  window.addEventListener('pointercancel', cancel, true);
  window.addEventListener('blur', blur);
  return cleanup;
}

export function WindowEdges({
  onPointerDown,
}: {
  onPointerDown: (edge: WindowEdge, event: React.PointerEvent<HTMLElement>) => void;
}): React.ReactElement {
  return (
    <>
      {edges.map((edge) => (
        <span
          key={edge}
          aria-hidden="true"
          className="window-frame__edge"
          data-edge={edge}
          onPointerDown={(event) => onPointerDown(edge, event)}
        />
      ))}
    </>
  );
}
