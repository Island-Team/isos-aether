// @vitest-environment jsdom
import React, { act, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { WorkbenchHeader } from '@/components/layout/WorkbenchHeader';
import { VisionCanvas } from '@/components/isos/monitor/VisionCanvas';
import { initializePreferences, useNavigation } from '@/hooks/useNavigation';

function Shell() {
  const { lang, page, openPage, changeLanguage, updatePreferenceState } = useNavigation(
    React.useMemo(initializePreferences, []),
  );
  const visibility = useState(false);
  return (
    <>
      <WorkbenchHeader
        lang={lang}
        page={page}
        toolbarRef={null}
        isosVersion="0.2.2"
        onStop={async () => {}}
        onNavigate={openPage}
        onLanguage={changeLanguage}
        onTheme={(theme) => updatePreferenceState({ theme })}
        monitorShown={visibility[0]}
        onMonitor={() => visibility[1]((shown) => !shown)}
      />
      <VisionCanvas lang={lang} monitorVisibility={visibility} />
    </>
  );
}

it('shares Monitor visibility with H and restores the launch page and language on Back', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  }));
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const click = async (label: string) =>
    act(async () => host.querySelector<HTMLElement>(`[aria-label="${label}"]`)!.click());
  try {
    history.replaceState(null, '', '/en/isos');
    await act(async () => root.render(<Shell />));
    const launch = history.state;
    const monitor = host.querySelector<HTMLElement>('.monitor-overlays')!;
    expect(monitor.hidden).toBe(true);
    await click('Monitor');
    expect(monitor.hidden).toBe(false);
    await act(async () => {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'h' }));
    });
    expect(host.querySelector('button[aria-label="Monitor"]')?.getAttribute('aria-pressed')).toBe(
      'false',
    );
    expect(host.querySelectorAll('.isos-workbench__links button')).toHaveLength(4);
    expect(host.querySelectorAll('nav a')).toHaveLength(1);
    expect(host.querySelector('nav a')?.getAttribute('href')).toBe('https://www.os-island.com');
    await click('Toggle light and dark theme');
    expect(document.documentElement.dataset.theme).toBe('dark');
    await click('Monitor');
    await act(async () => monitor.click());
    expect(monitor.hidden).toBe(true);
    await click('Settings');
    expect(location.search).toBe('?page=settings');
    await click('Language');
    expect(document.documentElement.lang).toBe('zh-CN');
    expect(location.pathname).toBe('/cn/isos');
    history.replaceState(launch, '', '/en/isos');
    await act(async () => {
      window.dispatchEvent(new PopStateEvent('popstate', { state: launch }));
    });
    expect(host.querySelector('button[aria-label="Settings"]')?.getAttribute('aria-pressed')).toBe(
      'false',
    );
    expect(document.documentElement.lang).toBe('en');
  } finally {
    await act(async () => root.unmount());
    host.remove();
    localStorage.clear();
    vi.unstubAllGlobals();
  }
});
