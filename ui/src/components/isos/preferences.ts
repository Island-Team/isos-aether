import type { Language } from '@/types';

/** Theme choices; `system` follows the operating system preference. */
export type ThemePreference = 'system' | 'light' | 'dark';
/** Accent palettes rendered by the theme layer. */
export type AccentPreference = 'teal' | 'pink' | 'green' | 'blue' | 'violet' | 'amber';
export const UI_SIZE_MIN = 75;
export const UI_SIZE_MAX = 150;

export const THEMES: ThemePreference[] = ['system', 'light', 'dark'];
export const ACCENTS: AccentPreference[] = ['teal', 'pink', 'green', 'blue', 'violet', 'amber'];

export const PREFERENCES_VERSION = 1;
/** The one record every Web preference is stored in. */
export const PREFERENCES_KEY = `isosui:preferences:v${PREFERENCES_VERSION}`;
/** Every application preference the Web client owns. */
export interface AppPreferences {
  version: typeof PREFERENCES_VERSION;
  theme: ThemePreference;
  accent: AccentPreference;
  /** `null` keeps the URL prefix, then the browser language, in charge. */
  language: Language | null;
  /** Root font size as a percentage of the browser default. */
  textSize: number;
  monitorModel: boolean;
  showShortcutHints: boolean;
  opacity: number;
}

/** The storage surface preferences need, so tests can stand in for `localStorage`. */
export type PreferenceStorage = Pick<Storage, 'getItem' | 'setItem'>;

export function defaultPreferences(): AppPreferences {
  return {
    version: PREFERENCES_VERSION,
    theme: 'system',
    accent: 'teal',
    language: null,
    textSize: 100,
    monitorModel: true,
    showShortcutHints: true,
    opacity: 80,
  };
}

function oneOf<T extends string>(allowed: readonly T[], value: unknown): value is T {
  return typeof value === 'string' && (allowed as readonly string[]).includes(value);
}

function normalizeTextSize(value: unknown, fallback: number): number {
  // Older v1 records stored named presets at these exact scales.
  if (value === 'small') return 90;
  if (value === 'normal') return 100;
  if (value === 'large') return 115;
  return typeof value === 'number' &&
    Number.isInteger(value) &&
    value >= UI_SIZE_MIN &&
    value <= UI_SIZE_MAX
    ? value
    : fallback;
}

/** Coerce a stored or patched record into a complete, valid preference set. */
export function normalizePreferences(raw: unknown): AppPreferences {
  const defaults = defaultPreferences();
  if (!raw || typeof raw !== 'object') return defaults;
  const data = raw as Record<string, unknown>;
  // Carry the existing browser slider forward without persisting two values.
  const opacity = data.opacity ?? data.monitorOpacity;
  return {
    version: PREFERENCES_VERSION,
    theme: oneOf(THEMES, data.theme) ? data.theme : defaults.theme,
    accent: oneOf(ACCENTS, data.accent) ? data.accent : defaults.accent,
    language: data.language === 'en' || data.language === 'cn' ? data.language : null,
    textSize: normalizeTextSize(data.textSize, defaults.textSize),
    monitorModel:
      typeof data.monitorModel === 'boolean' ? data.monitorModel : defaults.monitorModel,
    showShortcutHints:
      typeof data.showShortcutHints === 'boolean'
        ? data.showShortcutHints
        : defaults.showShortcutHints,
    opacity:
      typeof opacity === 'number' && Number.isInteger(opacity) && opacity >= 20 && opacity <= 100
        ? opacity
        : defaults.opacity,
  };
}

/** Apply a partial change, keeping the record valid. */
export function updatePreferences(
  current: AppPreferences,
  patch: Partial<Omit<AppPreferences, 'version'>>,
): AppPreferences {
  return normalizePreferences({ ...current, ...patch });
}

/** Read the current preference record. */
export function readPreferences(storage: PreferenceStorage = localStorage): AppPreferences {
  try {
    const raw = storage.getItem(PREFERENCES_KEY);
    if (raw !== null) return normalizePreferences(JSON.parse(raw) as unknown);
  } catch {
    /* A corrupt record falls back to defaults. */
  }
  return defaultPreferences();
}

/** Persist the complete preference record. */
export function writePreferences(
  preferences: AppPreferences,
  storage: PreferenceStorage = localStorage,
): AppPreferences {
  const normalized = normalizePreferences(preferences);
  try {
    storage.setItem(PREFERENCES_KEY, JSON.stringify(normalized));
  } catch {
    /* A read-only browser keeps the in-memory preferences. */
  }
  return normalized;
}

/** The interface language: an explicit URL prefix wins, then the preference, then the browser. */
export function resolveLanguage(
  preferences: AppPreferences,
  pathname: string,
  browserLanguage: string,
): Language {
  if (pathname.startsWith('/cn/')) return 'cn';
  if (pathname.startsWith('/en/')) return 'en';
  if (preferences.language) return preferences.language;
  return browserLanguage.toLowerCase().startsWith('zh') ? 'cn' : 'en';
}

/** Resolve `system` against the operating system preference. */
export function effectiveTheme(
  preferences: AppPreferences,
  prefersDark: boolean,
): 'light' | 'dark' {
  if (preferences.theme === 'system') return prefersDark ? 'dark' : 'light';
  return preferences.theme;
}

/** The document element fields appearance writes; tests pass a plain object. */
export interface AppearanceTarget {
  dataset: Record<string, string | undefined>;
  style: Pick<CSSStyleDeclaration, 'setProperty'>;
}

/** Apply the appearance preferences used by the stylesheet. */
export function applyAppearance(
  preferences: AppPreferences,
  target: AppearanceTarget = document.documentElement,
  prefersDark: boolean = window.matchMedia('(prefers-color-scheme: dark)').matches,
): void {
  target.dataset.theme = effectiveTheme(preferences, prefersDark);
  target.dataset.accent = preferences.accent;
  target.style.setProperty('font-size', `${preferences.textSize}%`);
  target.style.setProperty('--surface-opacity', `${preferences.opacity}%`);
}
