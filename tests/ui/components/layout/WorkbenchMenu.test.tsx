// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { WorkbenchMenu } from '@/components/layout/WorkbenchMenu';

it('replaces native context menus, isolates shortcuts and offers node actions only on nodes', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const navigate = vi.fn();
  const open = async (target: Element) => {
    const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 });
    await act(async () => {
      target.dispatchEvent(event);
    });
    expect(event.defaultPrevented).toBe(true);
    return document.querySelector<HTMLElement>('[role=menu]')!;
  };
  try {
    await act(async () =>
      root.render(
        <>
          <WorkbenchMenu lang="en" onNavigate={navigate} />
          <button className="react-flow__node" data-id="test" />
        </>,
      ),
    );
    const button = host.querySelector('button')!;
    button.focus();
    const menu = await open(button);
    expect(menu.textContent).toContain('Copy node path');
    await act(async () => {
      menu.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    });
    expect(menu.isConnected).toBe(false);
    expect(document.activeElement).toBe(button);
    const page = await open(document.body);
    expect(page.textContent).not.toContain('Copy node path');
    await act(async () => {
      page.querySelector('button')!.click();
    });
    expect(navigate).toHaveBeenCalledWith('graph');
    expect(page.isConnected).toBe(false);
  } finally {
    await act(async () => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  }
});
