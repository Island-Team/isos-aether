import Copy from 'lucide-react/icons/copy';
import Network from 'lucide-react/icons/network';
import Settings from 'lucide-react/icons/settings';
import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { Page } from '@/hooks/useNavigation';
import { publishUiMessage } from '@/services/isos/ui-messages';
import type { Language } from '@/types';

function selectedText(target: Element): string {
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) {
    if (target.type === 'password' || target.selectionStart === null) return '';
    return target.value.slice(target.selectionStart, target.selectionEnd ?? target.selectionStart);
  }
  return document.getSelection()?.toString() ?? '';
}

interface Props {
  lang: Language;
  onNavigate: (page: Page) => void;
}

export function WorkbenchMenu({ lang, onNavigate }: Props): React.ReactElement | null {
  const [menu, setMenu] = useState<{
    x: number;
    y: number;
    text: string;
    node?: string;
    previous: Element | null;
  } | null>(null);
  const popup = useRef<HTMLDivElement>(null);
  const cn = lang === 'cn';
  useEffect(() => {
    const open = (event: MouseEvent): void => {
      event.preventDefault();
      if (!(event.target instanceof Element)) return;
      const target = event.target;
      const bounds = target.getBoundingClientRect();
      const keyboard = !event.clientX && !event.clientY;
      setMenu({
        x: keyboard ? bounds.left : event.clientX,
        y: keyboard ? bounds.bottom : event.clientY,
        text: selectedText(target),
        node: target.closest<HTMLElement>('.react-flow__node')?.dataset.id,
        previous: document.activeElement,
      });
    };
    document.addEventListener('contextmenu', open, true);
    return () => document.removeEventListener('contextmenu', open, true);
  }, []);
  useLayoutEffect(() => {
    const panel = popup.current;
    if (!panel || !menu) return;
    panel.style.left =
      Math.max(4, Math.min(menu.x, window.innerWidth - panel.offsetWidth - 4)) + 'px';
    panel.style.top =
      Math.max(4, Math.min(menu.y, window.innerHeight - panel.offsetHeight - 4)) + 'px';
    panel.querySelector('button')?.focus({ preventScroll: true });
    const close = (): void => setMenu(null);
    const outside = (event: Event): void => {
      if (!panel.contains(event.target as Node)) close();
    };
    document.addEventListener('pointerdown', outside, true);
    document.addEventListener('scroll', outside, true);
    window.addEventListener('resize', close);
    window.addEventListener('blur', close);
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      document.removeEventListener('scroll', outside, true);
      window.removeEventListener('resize', close);
      window.removeEventListener('blur', close);
    };
  }, [menu]);
  if (!menu) return null;
  const dismiss = (): void => {
    setMenu(null);
    if (menu.previous instanceof HTMLElement) menu.previous.focus({ preventScroll: true });
  };
  const copy = async (value: string): Promise<void> => {
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      publishUiMessage(cn ? '无法复制到剪贴板' : 'Could not copy to clipboard', 'error');
    }
  };
  const actions: [string, typeof Copy, () => void][] = [];
  const { text, node } = menu;
  if (text) actions.push([cn ? '复制所选文本' : 'Copy selection', Copy, () => void copy(text)]);
  if (node) actions.push([cn ? '复制节点路径' : 'Copy node path', Copy, () => void copy(node)]);
  actions.push(
    [cn ? '节点图' : 'Graph', Network, () => onNavigate('graph')],
    [cn ? '设置' : 'Settings', Settings, () => onNavigate('settings')],
  );
  return createPortal(
    <div
      className="workbench-menu"
      role="menu"
      aria-label={cn ? '快捷操作' : 'Quick actions'}
      ref={popup}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === 'Escape' || event.key === 'Tab') {
          event.preventDefault();
          dismiss();
          return;
        }
        const items = Array.from(event.currentTarget.querySelectorAll('button'));
        const i = items.indexOf(document.activeElement as HTMLButtonElement);
        const next: Record<string, number> = {
          ArrowDown: (i + 1) % items.length,
          ArrowUp: (i + items.length - 1) % items.length,
          Home: 0,
          End: items.length - 1,
        };
        if (typeof next[event.key] === 'number') {
          event.preventDefault();
          items[next[event.key]]?.focus();
        }
      }}
    >
      {actions.map(([label, Icon, run]) => (
        <button
          key={label}
          type="button"
          role="menuitem"
          tabIndex={-1}
          onClick={() => {
            dismiss();
            run();
          }}
        >
          {label}
        </button>
      ))}
    </div>,
    document.fullscreenElement ?? document.body,
  );
}
