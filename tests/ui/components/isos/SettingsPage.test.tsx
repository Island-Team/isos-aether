// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { SettingsPage } from '@/components/isos/SettingsPage';
import { defaultPreferences, updatePreferences, type AppPreferences } from '@/components/isos/preferences';

const mounted: Array<{ root: Root; container: HTMLDivElement }> = [];

async function mount(lang: 'en' | 'cn', preferences: AppPreferences = defaultPreferences()) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  mounted.push({ root, container });
  const onChange = vi.fn(); const onLanguage = vi.fn();
  await act(async () => { root.render(<SettingsPage lang={lang} preferences={preferences} onChange={onChange} onLanguage={onLanguage} />); });
  return { container, onChange, onLanguage };
}

function button(container: HTMLElement, label: string): HTMLButtonElement {
  const found = [...container.querySelectorAll('button')].find((item) => (item.textContent || '').includes(label));
  if (!found) throw new Error(`button not found: ${label}`);
  return found;
}

async function click(element: HTMLElement): Promise<void> {
  await act(async () => { element.click(); });
}

afterEach(async () => {
  for (const entry of mounted.splice(0)) { await act(async () => entry.root.unmount()); entry.container.remove(); }
});

it('renders every preference section in both languages', async () => {
  const { container } = await mount('cn');
  expect(container.querySelector('h1')?.textContent).toBe('设置');
  for (const heading of ['外观', '界面', '监控', '日志', '模型状态', '面板不透明度', '终端客户端', '主题', '强调色', '语言', '默认打开页面', '记住上次打开的页面']) {
    expect(container.textContent).toContain(heading);
  }
  expect(container.querySelectorAll('.isos-settings__section')).toHaveLength(4);
});

it('shows 「TUI 正在开发中」 from the terminal entry', async () => {
  const { container } = await mount('cn');
  expect(container.textContent).not.toContain('TUI 正在开发中');
  await click(button(container, '启动 TUI'));
  const notice = container.querySelector('[role="status"]');
  expect(notice?.textContent).toBe('TUI 正在开发中');
  expect(container.textContent).toContain('isos tui');
});

it('reports theme and accent changes', async () => {
  const { container, onChange } = await mount('en');
  await click(button(container, 'Dark'));
  expect(onChange).toHaveBeenCalledWith({ theme: 'dark' });
  await click(button(container, 'Pink'));
  expect(onChange).toHaveBeenCalledWith({ accent: 'pink' });
  expect(button(container, 'Follow system').getAttribute('aria-pressed')).toBe('true');
});

it('opens on the 2D node graph by default and offers another start page', async () => {
  const { container, onChange } = await mount('cn');
  const select = container.querySelector('select') as HTMLSelectElement;
  expect(select.value).toBe('graph');
  expect(select.selectedOptions[0]?.textContent).toBe('节点图（2D）');
  await act(async () => { select.value = 'monitor'; select.dispatchEvent(new Event('change', { bubbles: true })); });
  expect(onChange).toHaveBeenCalledWith({ startPage: 'monitor' });
});

it('toggles remembering the last page', async () => {
  const { container, onChange } = await mount('en', updatePreferences(defaultPreferences(), { rememberLastPage: true }));
  const checkbox = container.querySelector('input[type="checkbox"]') as HTMLInputElement;
  expect(checkbox.checked).toBe(true);
  await click(checkbox);
  expect(onChange).toHaveBeenCalledWith({ rememberLastPage: false });
});

it('switches the interface language through the settings page', async () => {
  const { container, onLanguage } = await mount('en');
  await click(button(container, '中文'));
  expect(onLanguage).toHaveBeenCalledWith('cn');
});

it('updates monitor panel preferences and resets only the current robot panel layout', async () => {
  const { container, onChange } = await mount('en');
  const monitor = container.querySelector('[aria-labelledby="isos-settings-monitor"]')!;
  const [logs, model] = monitor.querySelectorAll<HTMLInputElement>('[type="checkbox"]');
  await click(logs);
  await click(model);
  expect(onChange).toHaveBeenCalledWith({ monitorLogs: true });
  expect(onChange).toHaveBeenCalledWith({ monitorModel: false });
  localStorage.setItem('isos-monitor-v1:unknown:panel:logs', '{}');
  localStorage.setItem('isos-monitor-v1:other:panel:logs', '{}');
  await click(button(container, 'Reset panel layout'));
  expect(localStorage.getItem('isos-monitor-v1:unknown:panel:logs')).toBeNull();
  expect(localStorage.getItem('isos-monitor-v1:other:panel:logs')).toBe('{}');
  localStorage.clear();
});
