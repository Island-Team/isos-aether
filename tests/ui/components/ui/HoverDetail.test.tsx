// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { WorkbenchHoverDetails } from '@/components/ui/HoverDetail';

it('delays pointer details, opens keyboard details immediately, and preserves existing descriptions', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.useFakeTimers();
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  const tooltip = () => document.querySelector('[role="tooltip"]');
  try {
    await act(async () =>
      root.render(
        <>
          <WorkbenchHoverDetails />
          <button data-tooltip="Fit graph" aria-describedby="hint">
            <span>Fit</span>
          </button>
          <span id="hint">Graph tools</span>
        </>,
      ),
    );
    const button = container.querySelector('button')!;
    await act(async () => button.dispatchEvent(new MouseEvent('pointerover', { bubbles: true })));
    expect(tooltip()).toBeNull();
    await act(async () => vi.advanceTimersByTime(400));
    await act(async () =>
      button.firstChild!.dispatchEvent(new MouseEvent('pointerover', { bubbles: true })),
    );
    await act(async () => vi.advanceTimersByTime(150));
    expect(tooltip()?.textContent).toBe('Fit graph');
    expect(button.getAttribute('aria-describedby')).toBe(`hint ${tooltip()?.id}`);
    await act(async () => button.dispatchEvent(new MouseEvent('pointerout', { bubbles: true })));
    expect(tooltip()).toBeNull();
    expect(button.getAttribute('aria-describedby')).toBe('hint');
    button.disabled = true;
    await act(async () => button.dispatchEvent(new MouseEvent('pointerover', { bubbles: true })));
    await act(async () => vi.advanceTimersByTime(550));
    expect(tooltip()?.textContent).toBe('Fit graph');
    await act(async () => button.dispatchEvent(new MouseEvent('pointerout', { bubbles: true })));
    button.disabled = false;
    button.classList.add('icon-toggle');
    await act(async () => button.dispatchEvent(new MouseEvent('pointerover', { bubbles: true })));
    await act(async () => vi.advanceTimersByTime(550));
    expect(tooltip()).toBeNull();
    await act(async () => button.focus());
    expect(tooltip()?.textContent).toBe('Fit graph');
    await act(async () => button.setAttribute('data-tooltip', '显示全图'));
    expect(tooltip()?.textContent).toBe('显示全图');
    await act(async () =>
      button.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })),
    );
    expect(tooltip()).toBeNull();
  } finally {
    await act(async () => root.unmount());
    container.remove();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});
