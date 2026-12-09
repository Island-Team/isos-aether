import type { Language } from '@/types';

/** Theme choices; `system` follows the operating system preference. */
export type ThemePreference = 'system' | 'light' | 'dark';
/** Accent palettes rendered by the theme layer. */
export type AccentPreference = 'teal' | 'pink' | 'green' | 'blue' | 'violet' | 'amber';
/** Workbench pages a launch can open. */
export type StartPage = 'graph' | 'monitor' | 'home';

export const THEMES: ThemePreference[] = ['system', 'light', 'dark'];
export const ACCENTS: AccentPreference[] = ['teal', 'pink', 'green', 'blue', 'violet', 'amber'];
export const START_PAGES: StartPage[] = ['graph', 'monitor', 'home'];

export const PREFERENCES_VERSION = 1;
/** The one record every Web preference is stored in. */
export const PREFERENCES_KEY = `isosui:preferences:v${PREFERENCES_VERSION}`;
/** Keys older builds wrote before preferences were unified; read once, then removed. */
export const LEGACY_THEME_KEY = 'island-theme';
export const LEGACY_ACCENT_KEY = 'island-accent';

/** Every application preference the Web client owns. */
export interface AppPreferences {
  version: typeof PREFERENCES_VERSION;
  theme: ThemePreference;
  accent: AccentPreference;
  /** `null` keeps the URL prefix, then the browser language, in charge. */
  language: Language | null;
  /** The page a first launch opens; the node graph (2D) unless changed. */
  startPage: StartPage;
  /** Restore the last workbench page instead of `startPage` after a first launch. */
  rememberLastPage: boolean;
  lastPage: StartPage | null;
  monitorLogs: boolean;
  monitorModel: boolean;
  monitorOpacity: number;
}

/** The storage surface preferences need, so tests can stand in for `localStorage`. */
export type PreferenceStorage = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;

export function defaultPreferences(): AppPreferences {
  return { version: PREFERENCES_VERSION, theme: 'system', accent: 'teal', language: null, startPage: 'graph', rememberLastPage: true, lastPage: null, monitorLogs: false, monitorModel: true, monitorOpacity: 80 };
}

function oneOf<T extends string>(allowed: readonly T[], value: unknown): value is T {
  return typeof value === 'string' && (allowed as readonly string[]).includes(value);
}

/** Coerce a stored or patched record into a complete, valid preference set. */
export function normalizePreferences(raw: unknown): AppPreferences {
  const defaults = defaultPreferences();
  if (!raw || typeof raw !== 'object') return defaults;
  const data = raw as Record<string, unknown>;
  return {
    version: PREFERENCES_VERSION,
    theme: oneOf(THEMES, data.theme) ? data.theme : defaults.theme,
    accent: oneOf(ACCENTS, data.accent) ? data.accent : defaults.accent,
    language: data.language === 'en' || data.language === 'cn' ? data.language : null,
    startPage: oneOf(START_PAGES, data.startPage) ? data.startPage : defaults.startPage,
    rememberLastPage: typeof data.rememberLastPage === 'boolean' ? data.rememberLastPage : defaults.rememberLastPage,
    monitorLogs: typeof data.monitorLogs === 'boolean' ? data.monitorLogs : defaults.monitorLogs,
    monitorModel: typeof data.monitorModel === 'boolean' ? data.monitorModel : defaults.monitorModel,
    monitorOpacity: typeof data.monitorOpacity === 'number' && Number.isInteger(data.monitorOpacity) && data.monitorOpacity >= 20 && data.monitorOpacity <= 100 ? data.monitorOpacity : defaults.monitorOpacity,
    lastPage: oneOf(START_PAGES, data.lastPage) ? data.lastPage : null,
  };
}

/** Apply a partial change, keeping the record valid. */
export function updatePreferences(current: AppPreferences, patch: Partial<Omit<AppPreferences, 'version'>>): AppPreferences {
  return normalizePreferences({ ...current, ...patch });
}

/** Legacy keys that predate the unified record, adopted once on first read. */
export function migrateLegacyPreferences(storage: PreferenceStorage = localStorage): AppPreferences {
  const preferences = defaultPreferences();
  try {
    const theme = storage.getItem(LEGACY_THEME_KEY);
    if (theme === 'light' || theme === 'dark') preferences.theme = theme;
    const accent = storage.getItem(LEGACY_ACCENT_KEY);
    if (oneOf(ACCENTS, accent)) preferences.accent = accent;
  } catch { /* Storage can be unavailable; defaults stay valid. */ }
  return preferences;
}

/** Read the one preference record, adopting legacy theme/accent keys on first run. */
export function readPreferences(storage: PreferenceStorage = localStorage): AppPreferences {
  try {
    const raw = storage.getItem(PREFERENCES_KEY);
    if (raw !== null) return normalizePreferences(JSON.parse(raw) as unknown);
  } catch { /* A corrupt record falls back to the legacy keys below. */ }
  return migrateLegacyPreferences(storage);
}

/** Persist the complete record and retire the legacy duplicates it replaced. */
export function writePreferences(preferences: AppPreferences, storage: PreferenceStorage = localStorage): AppPreferences {
  const normalized = normalizePreferences(preferences);
  try {
    storage.setItem(PREFERENCES_KEY, JSON.stringify(normalized));
    storage.removeItem(LEGACY_THEME_KEY);
    storage.removeItem(LEGACY_ACCENT_KEY);
  } catch { /* A read-only browser keeps the in-memory preferences. */ }
  return normalized;
}

/** The page a launch opens when the URL names no page. */
export function resolveStartPage(preferences: AppPreferences): StartPage {
  if (preferences.rememberLastPage && preferences.lastPage) return preferences.lastPage;
  return preferences.startPage;
}

/** The interface language: an explicit URL prefix wins, then the preference, then the browser. */
export function resolveLanguage(preferences: AppPreferences, pathname: string, browserLanguage: string): Language {
  if (pathname.startsWith('/cn/')) return 'cn';
  if (pathname.startsWith('/en/')) return 'en';
  if (preferences.language) return preferences.language;
  return browserLanguage.toLowerCase().startsWith('zh') ? 'cn' : 'en';
}

/** Resolve `system` against the operating system preference. */
export function effectiveTheme(preferences: AppPreferences, prefersDark: boolean): 'light' | 'dark' {
  if (preferences.theme === 'system') return prefersDark ? 'dark' : 'light';
  return preferences.theme;
}

/** The document element fields appearance writes; tests pass a plain object. */
export interface AppearanceTarget { dataset: Record<string, string | undefined> }

/** Paint the theme and accent tokens the stylesheet keys off. */
export function applyAppearance(preferences: AppPreferences, target: AppearanceTarget = document.documentElement, prefersDark: boolean = window.matchMedia('(prefers-color-scheme: dark)').matches): void {
  target.dataset.theme = effectiveTheme(preferences, prefersDark);
  target.dataset.accent = preferences.accent;
}
