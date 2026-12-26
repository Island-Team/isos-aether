import { useCallback, useEffect, useState } from 'react';
import type { Language } from '@/types';
import {
  applyAppearance,
  readPreferences,
  resolveLanguage,
  resolveStartPage,
  updatePreferences,
  writePreferences,
  type AppPreferences,
} from '@/components/isos/preferences';

export type Page = 'home' | 'graph' | 'settings';

export function pageUrl(lang: Language, page: Page): string {
  return `/${lang}/isos?page=${page}`;
}

/** A page named by the URL, or `null` when the launch should follow the preferences. */
function pageFromQuery(): Page | null {
  const query = new URLSearchParams(window.location.search);
  const segment = query.get('page');
  if (segment === 'home' || segment === 'graph' || segment === 'settings') return segment;
  return null;
}

function applyDocumentLanguage(lang: Language): void {
  document.documentElement.lang = lang === 'cn' ? 'zh-CN' : 'en';
  document.title = lang === 'cn' ? 'IsOS 配置' : 'IsOS Configuration';
}

export function initializePreferences() {
  const preferences = readPreferences();
  const lang = resolveLanguage(preferences, window.location.pathname, navigator.language);
  applyAppearance(preferences);
  applyDocumentLanguage(lang);
  return { preferences, lang };
}
export function useNavigation(initial: ReturnType<typeof initializePreferences>) {
  const [lang, setLang] = useState<Language>(initial.lang);
  const [preferences, setPreferences] = useState<AppPreferences>(initial.preferences);
  const updatePreferenceState = useCallback(
    (patch: Partial<Omit<AppPreferences, 'version'>>): void => {
      setPreferences((current) => writePreferences(updatePreferences(current, patch)));
    },
    [],
  );
  useEffect(() => {
    applyAppearance(preferences);
    if (preferences.theme !== 'system') return;
    const systemTheme = window.matchMedia('(prefers-color-scheme: dark)');
    const onChange = (): void => applyAppearance(preferences);
    systemTheme.addEventListener('change', onChange);
    return () => systemTheme.removeEventListener('change', onChange);
  }, [preferences]);

  const [page, setPage] = useState<Page>(
    () => pageFromQuery() ?? resolveStartPage(initial.preferences),
  );
  useEffect(() => {
    // A bare launch URL can mean either page. Preserve its resolved choice for Back.
    window.history.replaceState({ ...window.history.state, page }, '');
    const onPop = (event: PopStateEvent): void => {
      const stored = readPreferences();
      const language = resolveLanguage(stored, window.location.pathname, navigator.language);
      applyDocumentLanguage(language);
      setLang(language);
      setPage(pageFromQuery() ?? event.state?.page ?? resolveStartPage(stored));
    };
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);
  const openPage = (next: Page): void => {
    if (next === page) return;
    window.history.pushState({ page: next }, '', pageUrl(lang, next));
    setPage(next);
    if (next !== 'settings') updatePreferenceState({ lastPage: next });
  };
  const changeLanguage = (value: Language): void => {
    window.history.replaceState(window.history.state, '', pageUrl(value, page));
    applyDocumentLanguage(value);
    setLang(value);
    updatePreferenceState({ language: value });
  };
  return { lang, page, preferences, updatePreferenceState, openPage, changeLanguage };
}
