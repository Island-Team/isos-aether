import React, { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

export const hoverDelay = 550;
let dismissCurrent: (() => void) | undefined;

/** Only one transient preview can own the pointer or keyboard interaction at a time. */
export function claimHoverDetail(dismiss: () => void): void {
  if (dismissCurrent !== dismiss) dismissCurrent?.();
  dismissCurrent = dismiss;
}
export function releaseHoverDetail(dismiss: () => void): void {
  if (dismissCurrent === dismiss) dismissCurrent = undefined;
}

export interface HoverPosition {
  left: number;
  top: number;
}

/** Keep the preview inside the viewport, including at high browser zoom. */
export function clampInfoCard(
  x: number,
  y: number,
  width: number,
  height: number,
  viewportWidth: number,
  viewportHeight: number,
): HoverPosition {
  const margin = 8;
  return {
    left: Math.max(margin, Math.min(x, viewportWidth - width - margin)),
    top: Math.max(margin, Math.min(y, viewportHeight - height - margin)),
  };
}

export function HoverDetail({
  id,
  position,
  text,
  compact = false,
}: {
  id: string;
  position: HoverPosition;
  text: string;
  compact?: boolean;
}): React.ReactElement {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const card = ref.current;
    if (!card) return;
    const clamp = () => {
      const { left, top } = clampInfoCard(
        position.left,
        position.top,
        card.offsetWidth,
        card.offsetHeight,
        window.innerWidth,
        window.innerHeight,
      );
      card.style.left = left + 'px';
      card.style.top = top + 'px';
    };
    clamp();
    window.addEventListener('resize', clamp);
    return () => window.removeEventListener('resize', clamp);
  }, [position, text]);
  return createPortal(
    <div
      role="tooltip"
      id={id}
      className="hover-detail"
      data-compact={compact || undefined}
      ref={ref}
    >
      {text}
    </div>,
    document.body,
  );
}

const findTrigger = (target: EventTarget | null) =>
  target instanceof Element ? target.closest<HTMLElement>('[data-tooltip]') : null;

export function WorkbenchHoverDetails(): React.ReactElement | null {
  const id = useId();
  const [active, setActive] = useState<{ trigger: HTMLElement; position: HoverPosition } | null>(
    null,
  );
  const [text, setText] = useState('');
  useEffect(() => {
    let trigger: HTMLElement | null = null;
    let timer: number | undefined;
    let pointerDown = false;
    const hide = () => {
      releaseHoverDetail(hide);
      window.clearTimeout(timer);
      trigger = null;
      setActive(null);
    };
    const show = (target: HTMLElement, position: HoverPosition) => {
      if (!target.isConnected || !target.dataset.tooltip) return;
      setText(target.dataset.tooltip);
      setActive({ trigger: target, position });
    };
    const over = (event: PointerEvent) => {
      if (event.pointerType === 'touch') return;
      const next = findTrigger(event.target);
      if (event.buttons || next === trigger) return;
      hide();
      if (!next || next.classList.contains('icon-toggle')) return;
      claimHoverDetail(hide);
      trigger = next;
      const position = { left: event.clientX + 16, top: event.clientY + 16 };
      timer = window.setTimeout(() => show(next, position), hoverDelay);
    };
    const out = (event: MouseEvent) => {
      if (trigger && findTrigger(event.relatedTarget) !== trigger) hide();
    };
    const focus = (event: FocusEvent) => {
      if (pointerDown) return;
      const next = findTrigger(event.target);
      hide();
      if (!next) return;
      claimHoverDetail(hide);
      trigger = next;
      const bounds = next.getBoundingClientRect();
      show(next, { left: bounds.left, top: bounds.bottom + 8 });
    };
    const down = () => {
      pointerDown = true;
      hide();
    };
    const up = () => {
      pointerDown = false;
    };
    const key = (event: KeyboardEvent) => {
      pointerDown = false;
      if (event.key === 'Escape') dismissCurrent?.();
    };
    // Capture also reaches controls inside React Flow that stop event propagation.
    const controller = new AbortController();
    const options = { capture: true, signal: controller.signal };
    document.addEventListener('pointerover', over, options);
    document.addEventListener('pointerout', out, options);
    document.addEventListener('focusin', focus, options);
    document.addEventListener('focusout', hide, options);
    document.addEventListener('pointerdown', down, options);
    document.addEventListener('pointerup', up, options);
    document.addEventListener('pointercancel', up, options);
    document.addEventListener('keydown', key, options);
    document.addEventListener('scroll', hide, options);
    window.addEventListener('blur', hide, options);
    return () => {
      releaseHoverDetail(hide);
      controller.abort();
      window.clearTimeout(timer);
    };
  }, []);
  useLayoutEffect(() => {
    if (!active) return;
    const { trigger } = active;
    const prior = trigger.getAttribute('aria-describedby');
    trigger.setAttribute('aria-describedby', [prior, id].filter(Boolean).join(' '));
    const update = () => {
      if (!trigger.isConnected || !trigger.dataset.tooltip) setActive(null);
      else setText(trigger.dataset.tooltip);
    };
    const observer = new MutationObserver(update);
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['data-tooltip'],
    });
    return () => {
      observer.disconnect();
      const remaining = trigger
        .getAttribute('aria-describedby')
        ?.split(/\s+/)
        .filter((value) => value !== id)
        .join(' ');
      if (remaining) trigger.setAttribute('aria-describedby', remaining);
      else trigger.removeAttribute('aria-describedby');
    };
  }, [active, id]);
  return active ? <HoverDetail id={id} position={active.position} text={text} /> : null;
}
