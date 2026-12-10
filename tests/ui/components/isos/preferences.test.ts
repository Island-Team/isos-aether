import { describe, expect, it } from 'vitest';
import { applyAppearance, defaultPreferences, LEGACY_ACCENT_KEY, LEGACY_THEME_KEY, migrateLegacyPreferences, normalizePreferences, PREFERENCES_KEY, readPreferences, resolveLanguage, resolveStartPage, updatePreferences, writePreferences, type PreferenceStorage } from '@/components/isos/preferences';

function memoryStorage(initial: Record<string, string> = {}): PreferenceStorage & { data: Record<string, string> } {
  const data = { ...initial };
  return {
    data,
    getItem: (key: string): string | null => (Object.prototype.hasOwnProperty.call(data, key) ? data[key] : null),
    setItem: (key: string, value: string): void => { data[key] = value; },
    removeItem: (key: string): void => { delete data[key]; },
  };
}

describe('app preferences', () => {
  it('defaults a first launch to the 2D node graph with the system theme', () => {
    expect(defaultPreferences()).toEqual({ version: 1, theme: 'system', accent: 'teal', language: null, startPage: 'graph', rememberLastPage: true, lastPage: null, monitorLogs: false, monitorModel: true, monitorOpacity: 80 });
  });

  it('reads defaults when nothing is stored', () => {
    expect(readPreferences(memoryStorage())).toEqual(defaultPreferences());
  });

  it('adopts the legacy theme and accent keys on first read', () => {
    const storage = memoryStorage({ [LEGACY_THEME_KEY]: 'dark', [LEGACY_ACCENT_KEY]: 'pink' });
    const preferences = readPreferences(storage);
    expect(preferences.theme).toBe('dark');
    expect(preferences.accent).toBe('pink');
    expect(preferences.startPage).toBe('graph');
  });

  it('keeps the unified record authoritative over legacy keys', () => {
    const storage = memoryStorage({ [PREFERENCES_KEY]: JSON.stringify({ ...defaultPreferences(), theme: 'light' }), [LEGACY_THEME_KEY]: 'dark' });
    expect(readPreferences(storage).theme).toBe('light');
  });

  it('falls back to defaults for corrupt JSON and unknown values', () => {
    expect(readPreferences(memoryStorage({ [PREFERENCES_KEY]: '{not json' }))).toEqual(defaultPreferences());
    const odd = normalizePreferences({ theme: 'sepia', accent: 'chartreuse', monitorOpacity: 101, monitorLogs: 'yes', monitorModel: null, startPage: 'eos', rememberLastPage: 'yes', lastPage: 'settings', language: 'fr' });
    expect(odd).toEqual({ ...defaultPreferences(), version: 1 });
  });

  it('writes one record and retires the legacy duplicates', () => {
    const storage = memoryStorage({ [LEGACY_THEME_KEY]: 'dark', [LEGACY_ACCENT_KEY]: 'pink' });
    const written = writePreferences(updatePreferences(defaultPreferences(), { theme: 'dark', accent: 'pink', lastPage: 'monitor' }), storage);
    expect(JSON.parse(storage.data[PREFERENCES_KEY] ?? '{}')).toEqual(written);
    expect(storage.data).not.toHaveProperty(LEGACY_THEME_KEY);
    expect(storage.data).not.toHaveProperty(LEGACY_ACCENT_KEY);
    expect(readPreferences(storage)).toEqual(written);
  });

  it('drops invalid patches instead of storing them', () => {
    const patched = updatePreferences(defaultPreferences(), { startPage: 'nope' as never, rememberLastPage: false });
    expect(patched.startPage).toBe('graph');
    expect(patched.rememberLastPage).toBe(false);
  });

  it('opens the default page first, then the last page when remembering', () => {
    const first = defaultPreferences();
    expect(resolveStartPage(first)).toBe('graph');
    const remembered = updatePreferences(first, { lastPage: 'monitor' });
    expect(resolveStartPage(remembered)).toBe('monitor');
    expect(resolveStartPage(updatePreferences(remembered, { rememberLastPage: false }))).toBe('graph');
    expect(resolveStartPage(updatePreferences(first, { startPage: 'home' }))).toBe('home');
  });

  it('resolves the language from the URL, the preference, then the browser', () => {
    const preferences = defaultPreferences();
    expect(resolveLanguage(preferences, '/cn/isos', 'en-US')).toBe('cn');
    expect(resolveLanguage(preferences, '/en/isos', 'zh-CN')).toBe('en');
    expect(resolveLanguage(updatePreferences(preferences, { language: 'cn' }), '/isos', 'en-US')).toBe('cn');
    expect(resolveLanguage(preferences, '/isos', 'zh-CN')).toBe('cn');
    expect(resolveLanguage(preferences, '/isos', 'en-GB')).toBe('en');
  });

  it('paints the effective theme and accent', () => {
    const system = defaultPreferences();
    const lightTarget: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyAppearance(system, lightTarget, false);
    expect(lightTarget.dataset).toEqual({ theme: 'light', accent: 'teal' });
    const darkTarget: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyAppearance(system, darkTarget, true);
    expect(darkTarget.dataset.theme).toBe('dark');
    const explicit: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyAppearance(updatePreferences(system, { theme: 'light', accent: 'amber' }), explicit, true);
    expect(explicit.dataset).toEqual({ theme: 'light', accent: 'amber' });
  });

  it('keeps legacy migration idempotent', () => {
    const storage = memoryStorage({ [LEGACY_THEME_KEY]: 'light' });
    expect(migrateLegacyPreferences(storage).theme).toBe('light');
    expect(migrateLegacyPreferences(storage).theme).toBe('light');
  });
});
