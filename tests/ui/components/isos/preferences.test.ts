import { describe, expect, it, vi } from 'vitest';
import {
  applyAppearance,
  defaultPreferences,
  normalizePreferences,
  PREFERENCES_KEY,
  readPreferences,
  resolveLanguage,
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
      accent: 'slate',
      language: null,
      textSize: 100,
      monitorModel: true,
      showShortcutHints: true,
      opacity: 80,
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
      opacity: 101,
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

  it('migrates the panel slider to a single global surface opacity', () => {
    const storage = memoryStorage({ [PREFERENCES_KEY]: '{"version":1,"monitorOpacity":55}' });
    const preferences = readPreferences(storage);
    expect(preferences.opacity).toBe(55);
    expect(normalizePreferences({ ...preferences, monitorOpacity: 70 }).opacity).toBe(55);
    const values = new Map<string, string | null>();
    applyAppearance(
      preferences,
      {
        dataset: {},
        style: {
          setProperty: (key, value) => {
            values.set(key, value);
          },
        },
      },
      false,
    );
    expect(values.get('--surface-opacity')).toBe('55%');
    writePreferences(preferences, storage);
    expect(JSON.parse(storage.data[PREFERENCES_KEY]!)).not.toHaveProperty('monitorOpacity');
    for (const opacity of [19, 100.5, 101, '60', NaN]) {
      expect(normalizePreferences({ opacity }).opacity).toBe(defaultPreferences().opacity);
    }
  });

  it('writes the current preference record', () => {
    const storage = memoryStorage();
    const written = writePreferences(
      updatePreferences(defaultPreferences(), {
        theme: 'dark',
        accent: 'pink',
        textSize: 127,
        showShortcutHints: false,
      }),
      storage,
    );
    expect(JSON.parse(storage.data[PREFERENCES_KEY] ?? '{}')).toEqual(written);
    expect(written.textSize).toBe(127);
    expect(readPreferences(storage)).toEqual(written);
  });

  it('defaults to 100% when an existing record has no text size', () => {
    const storage = memoryStorage({ [PREFERENCES_KEY]: '{"version":1,"theme":"dark"}' });
    expect(readPreferences(storage)).toMatchObject({ theme: 'dark', textSize: 100 });
  });

  it.each([
    ['small', 90],
    ['normal', 100],
    ['large', 115],
  ] as const)('keeps the previous %s scale when reading a saved preset', (preset, percent) => {
    const storage = memoryStorage({
      [PREFERENCES_KEY]: JSON.stringify({ version: 1, textSize: preset, theme: 'dark' }),
    });
    expect(readPreferences(storage)).toMatchObject({ textSize: percent, theme: 'dark' });
  });

  it('accepts each whole UI percentage and rejects invalid sizes', () => {
    for (let textSize = 75; textSize <= 150; textSize++) {
      expect(normalizePreferences({ textSize }).textSize).toBe(textSize);
    }
    for (const textSize of [74, 151, 99.5, NaN, Infinity, '123', null]) {
      expect(normalizePreferences({ textSize }).textSize).toBe(100);
    }
  });

  it('ignores legacy page choices and keeps appearance preferences', () => {
    expect(
      normalizePreferences({
        startPage: 'home',
        lastPage: 'home',
        rememberLastPage: true,
        theme: 'dark',
      }),
    ).toEqual({ ...defaultPreferences(), theme: 'dark' });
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
    const target = { dataset: {}, style: { setProperty: vi.fn() } };
    applyAppearance(system, target, false);
    expect(target.dataset).toEqual({ theme: 'light', accent: 'slate' });
    expect(target.style.setProperty).toHaveBeenCalledWith('font-size', '100%');
    applyAppearance(system, target, true);
    expect(target.dataset).toMatchObject({ theme: 'dark' });
    applyAppearance(
      updatePreferences(system, { theme: 'light', accent: 'amber', textSize: 123, opacity: 60 }),
      target,
      true,
    );
    expect(target.dataset).toEqual({ theme: 'light', accent: 'amber' });
    expect(target.style.setProperty).toHaveBeenCalledWith('font-size', '123%');
    expect(target.style.setProperty).toHaveBeenCalledWith('--surface-opacity', '60%');
  });
});
