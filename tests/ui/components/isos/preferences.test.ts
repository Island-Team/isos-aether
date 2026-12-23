import { describe, expect, it } from 'vitest';
import {
  applyAppearance,
  defaultPreferences,
  normalizePreferences,
  PREFERENCES_KEY,
  readPreferences,
  resolveLanguage,
  resolveStartPage,
  updatePreferences,
  writePreferences,
  type PreferenceStorage,
} from '@/components/isos/preferences';

function memoryStorage(
  initial: Record<string, string> = {},
): PreferenceStorage & { data: Record<string, string> } {
  const data = { ...initial };
  return {
    data,
    getItem: (key: string): string | null =>
      Object.prototype.hasOwnProperty.call(data, key) ? data[key] : null,
    setItem: (key: string, value: string): void => {
      data[key] = value;
    },
  };
}

describe('app preferences', () => {
  it('defaults a first launch to the 2D node graph with the system theme', () => {
    expect(defaultPreferences()).toEqual({
      version: 1,
      theme: 'system',
      accent: 'teal',
      language: null,
      textSize: 'normal',
      startPage: 'graph',
      rememberLastPage: true,
      lastPage: null,
      monitorModel: true,
      showShortcutHints: true,
      monitorOpacity: 80,
    });
  });

  it('reads defaults when nothing is stored', () => {
    expect(readPreferences(memoryStorage())).toEqual(defaultPreferences());
  });

  it('uses defaults for records from before unified preferences', () => {
    const storage = memoryStorage({ 'island-theme': 'dark', 'island-accent': 'pink' });
    expect(readPreferences(storage)).toEqual(defaultPreferences());
  });

  it('falls back to defaults for corrupt JSON and unknown values', () => {
    expect(readPreferences(memoryStorage({ [PREFERENCES_KEY]: '{not json' }))).toEqual(
      defaultPreferences(),
    );
    const odd = normalizePreferences({
      theme: 'sepia',
      accent: 'chartreuse',
      monitorOpacity: 101,
      monitorLogs: 'yes',
      monitorModel: null,
      startPage: 'eos',
      rememberLastPage: 'yes',
      lastPage: 'settings',
      language: 'fr',
      textSize: 'huge',
    });
    expect(odd).toEqual({ ...defaultPreferences(), version: 1 });
  });

  it('writes the current preference record', () => {
    const storage = memoryStorage();
    const written = writePreferences(
      updatePreferences(defaultPreferences(), {
        theme: 'dark',
        accent: 'pink',
        lastPage: 'home',
        textSize: 'large',
        showShortcutHints: false,
      }),
      storage,
    );
    expect(JSON.parse(storage.data[PREFERENCES_KEY] ?? '{}')).toEqual(written);
    expect(readPreferences(storage)).toEqual(written);
  });

  it('defaults to normal text size when an existing record has no text size', () => {
    const storage = memoryStorage({ [PREFERENCES_KEY]: '{"version":1,"theme":"dark"}' });
    expect(readPreferences(storage)).toMatchObject({ theme: 'dark', textSize: 'normal' });
  });

  it('drops invalid patches instead of storing them', () => {
    const patched = updatePreferences(defaultPreferences(), {
      startPage: 'nope' as never,
      rememberLastPage: false,
    });
    expect(patched.startPage).toBe('graph');
    expect(patched.rememberLastPage).toBe(false);
  });

  it('opens the default page first, then the last page when remembering', () => {
    const first = defaultPreferences();
    expect(resolveStartPage(first)).toBe('graph');
    const remembered = updatePreferences(first, { lastPage: 'home' });
    expect(resolveStartPage(remembered)).toBe('home');
    expect(resolveStartPage(updatePreferences(remembered, { rememberLastPage: false }))).toBe(
      'graph',
    );
    expect(resolveStartPage(updatePreferences(first, { startPage: 'home' }))).toBe('home');
  });

  it('resolves the language from the URL, the preference, then the browser', () => {
    const preferences = defaultPreferences();
    expect(resolveLanguage(preferences, '/cn/isos', 'en-US')).toBe('cn');
    expect(resolveLanguage(preferences, '/en/isos', 'zh-CN')).toBe('en');
    expect(
      resolveLanguage(updatePreferences(preferences, { language: 'cn' }), '/isos', 'en-US'),
    ).toBe('cn');
    expect(resolveLanguage(preferences, '/isos', 'zh-CN')).toBe('cn');
    expect(resolveLanguage(preferences, '/isos', 'en-GB')).toBe('en');
  });

  it('applies the effective theme, accent and text size', () => {
    const system = defaultPreferences();
    const lightTarget: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyAppearance(system, lightTarget, false);
    expect(lightTarget.dataset).toEqual({ theme: 'light', accent: 'teal', textSize: 'normal' });
    const darkTarget: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyAppearance(system, darkTarget, true);
    expect(darkTarget.dataset.theme).toBe('dark');
    const explicit: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyAppearance(
      updatePreferences(system, { theme: 'light', accent: 'amber', textSize: 'large' }),
      explicit,
      true,
    );
    expect(explicit.dataset).toEqual({ theme: 'light', accent: 'amber', textSize: 'large' });
  });
});
