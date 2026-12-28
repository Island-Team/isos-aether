// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import { SettingsPage } from '@/pages/SettingsPage';
import { defaultPreferences, type AppPreferences } from '@/components/isos/preferences';

const mounted: Array<{ root: Root; container: HTMLDivElement }> = [];

async function mount(lang: 'en' | 'cn', preferences: AppPreferences = defaultPreferences()) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const container = document.createElement('div');
  document.body.appendChild(container);
  const root = createRoot(container);
  mounted.push({ root, container });
  const onChange = vi.fn();
  const onLanguage = vi.fn();
  await act(async () => {
    root.render(
      <SettingsPage
        lang={lang}
        preferences={preferences}
        onChange={onChange}
        onLanguage={onLanguage}
      />,
    );
  });
  return { container, onChange, onLanguage };
}

function button(container: HTMLElement, label: string): HTMLButtonElement {
  const found = [...container.querySelectorAll('button')].find((item) =>
    (item.textContent || '').includes(label),
  );
  if (!found) throw new Error(`button not found: ${label}`);
  return found;
}

async function click(element: HTMLElement): Promise<void> {
  await act(async () => {
    element.click();
  });
}

afterEach(async () => {
  for (const entry of mounted.splice(0)) {
    await act(async () => entry.root.unmount());
    entry.container.remove();
  }
});

it('renders every preference section in both languages', async () => {
  const { container } = await mount('cn');
  expect(container.querySelector('h1')?.textContent).toBe('设置');
  for (const heading of [
    '外观',
    '界面',
    '监控',
    '模型',
    '全局不透明度',
    '终端客户端',
    '主题',
    '强调色',
    '语言',
  ]) {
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

it('omits the obsolete start page controls', async () => {
  const { container } = await mount('en');
  expect(container.textContent).not.toContain('Remember the last page');
  expect(container.textContent).not.toContain('Default page');
});

it('switches the interface language through the settings page', async () => {
  const { container, onLanguage } = await mount('en');
  await click(button(container, '中文'));
  expect(onLanguage).toHaveBeenCalledWith('cn');
});

it.each([
  ['en', 'UI size'],
  ['cn', '界面大小'],
] as const)(
  'offers a UI size slider and preview next to the language in %s',
  async (lang, label) => {
    const { container, onChange } = await mount(lang, {
      ...defaultPreferences(),
      textSize: 93,
    });
    const language = container.querySelector(
      '[role="group"][aria-labelledby="isos-settings-language"]',
    );
    const slider = container.querySelector<HTMLInputElement>(
      '.isos-settings__interface-row input[type="range"]',
    )!;
    expect(language?.parentElement?.nextElementSibling).toBe(slider.labels?.[0]);
    expect(slider.labels?.[0]?.firstElementChild?.textContent).toBe(label);
    expect(slider.labels?.[0]?.textContent).toContain('93%');
    expect(slider).toMatchObject({ min: '75', max: '150', step: '1', value: '93' });
    expect(slider.getAttribute('aria-valuetext')).toBe('93%');
    expect(slider.nextElementSibling?.textContent).toBe('A');
    for (const textSize of [75, 106, 107, 150]) {
      await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(
          slider,
          String(textSize),
        );
        slider.dispatchEvent(new Event('input', { bubbles: true }));
      });
      expect(onChange).toHaveBeenLastCalledWith({ textSize });
    }
  },
);

it('holds the UI size track in place during a drag and reveals the resized field on release', async () => {
  const { container } = await mount('en');
  const slot = container.querySelector<HTMLElement>('.isos-settings__size-slot')!;
  const track = slot.querySelector<HTMLElement>('.isos-settings__size-control')!;
  const slider = track.querySelector('input')!;
  const label = slider.labels![0];
  vi.spyOn(slot, 'getBoundingClientRect').mockReturnValue(new DOMRect(40, 80, 260, 44));
  slider.setPointerCapture = vi.fn();
  label.scrollIntoView = vi.fn();
  const pointer = { pointerId: 3, isPrimary: true, bubbles: true, button: 0 };
  await act(async () => {
    slider.dispatchEvent(new PointerEvent('pointerdown', pointer));
  });
  expect(slider.setPointerCapture).toHaveBeenCalledWith(3);
  expect(track.style.left).toBe('40px');
  expect(track.style.top).toBe('80px');
  expect(track.style.width).toBe('260px');
  await act(async () => {
    slider.dispatchEvent(new PointerEvent('lostpointercapture', pointer));
  });
  expect(track.style.width).toBe('');
  expect(label.scrollIntoView).toHaveBeenCalledWith({ block: 'nearest', inline: 'nearest' });
});

it('updates the single opacity slider under Appearance', async () => {
  const { container, onChange } = await mount('en');
  expect(container.querySelectorAll('input[aria-label="Global opacity"]')).toHaveLength(1);
  const range = container.querySelector<HTMLInputElement>(
    '[aria-labelledby=isos-settings-appearance] input[aria-label="Global opacity"]',
  )!;
  expect(range.value).toBe('80');
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(range, '67');
    range.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(onChange).toHaveBeenCalledWith({ opacity: 67 });
});

it('updates monitor panel preferences and resets only the current robot panel layout', async () => {
  const { container, onChange } = await mount('en');
  const monitor = container.querySelector('[aria-labelledby="isos-settings-monitor"]')!;
  const model = monitor.querySelector<HTMLButtonElement>('[role="switch"]')!;
  await click(model);
  expect(onChange).toHaveBeenCalledWith({ monitorModel: false });
  localStorage.setItem('isos-monitor-v1:unknown:panel:logs', '{}');
  localStorage.setItem('isos-monitor-v1:other:panel:logs', '{}');
  await click(button(container, 'Reset panel layout'));
  expect(localStorage.getItem('isos-monitor-v1:unknown:panel:logs')).toBeNull();
  expect(localStorage.getItem('isos-monitor-v1:other:panel:logs')).toBe('{}');
  localStorage.clear();
});
