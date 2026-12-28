import Monitor from 'lucide-react/icons/monitor';
import Moon from 'lucide-react/icons/moon';
import Sun from 'lucide-react/icons/sun';
import Languages from 'lucide-react/icons/languages';
import Settings from 'lucide-react/icons/settings';
import Square from 'lucide-react/icons/square';
import type { Page } from '@/hooks/useNavigation';
import type { Language } from '@/types';

interface HeaderProps {
  lang: Language;
  page: Page;
  onTheme: (theme: 'light' | 'dark') => void;
  graphVersion?: string;
  isosVersion: string;
  monitorShown: boolean;
  onMonitor: () => void;
  toolbarRef: React.Ref<HTMLDivElement>;
  onStop: () => Promise<void>;
  onLanguage: (lang: Language) => void;
  onNavigate: (next: Page) => void;
}

export function WorkbenchHeader({
  lang,
  page,
  onTheme,
  graphVersion,
  isosVersion,
  monitorShown,
  onMonitor,
  toolbarRef,
  onStop,
  onLanguage,
  onNavigate,
}: HeaderProps) {
  const cn = lang === 'cn';
  const stop = cn ? '停止部署' : 'Stop deployment';
  const toggleTheme = (): void =>
    onTheme(document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark');
  const theme = cn ? '切换明暗主题' : 'Toggle light and dark theme';
  const settings = cn ? '设置' : 'Settings';
  return (
    <>
      <main className="isos-workbench__rotate-screen" aria-labelledby="isos-rotate-title">
        <h1 id="isos-rotate-title">{lang === 'cn' ? '请旋转设备' : 'Rotate your device'}</h1>
        <p>
          {lang === 'cn'
            ? '请切换到横屏，或在屏幕更大的设备上打开工作台。'
            : 'Switch to landscape or open Workbench on a device with a larger screen.'}
        </p>
        <button type="button" className="isos-workbench__stop" onClick={() => void onStop()}>
          <Square aria-hidden="true" />
          {stop}
        </button>
      </main>
      <nav className="isos-workbench__nav" aria-label="IsOS">
        <a
          className="isos-workbench__brand"
          href="https://www.os-island.com"
          aria-label={cn ? 'Island 官网' : 'Island website'}
        />
        <span className="isos-workbench__versions" aria-label={cn ? '版本' : 'Versions'}>
          <span>IsOS {isosVersion || '—'}</span>
          <span>
            {cn ? '图' : 'Graph'} {graphVersion || '—'}
          </span>
        </span>
        <div className="isos-workbench__toolbar-slot" ref={toolbarRef} />
        <button
          type="button"
          className="isos-workbench__top-stop isos-workbench__stop icon-only"
          aria-label={stop}
          data-tooltip={stop}
          onClick={() => void onStop()}
        >
          <Square aria-hidden="true" />
        </button>
        <div className="isos-workbench__links">
          <button
            type="button"
            className="icon-only icon-toggle"
            aria-label={theme}
            data-tooltip={theme}
            onClick={toggleTheme}
          >
            <Moon className="theme-moon" aria-hidden="true" />
            <Sun className="theme-sun" aria-hidden="true" />
          </button>
          <button
            type="button"
            className="icon-only icon-toggle"
            aria-label={cn ? '语言' : 'Language'}
            data-tooltip={cn ? '切换为英文' : 'Switch to Chinese'}
            onClick={() => onLanguage(cn ? 'en' : 'cn')}
          >
            <Languages aria-hidden="true" />
          </button>
          <button
            type="button"
            className="icon-only icon-toggle"
            aria-label={settings}
            data-tooltip={settings}
            aria-pressed={page === 'settings'}
            onClick={() => onNavigate(page === 'settings' ? 'graph' : 'settings')}
          >
            <Settings aria-hidden="true" />
          </button>
          <button
            type="button"
            className="icon-only icon-toggle"
            aria-label={cn ? '监控' : 'Monitor'}
            aria-pressed={monitorShown}
            aria-keyshortcuts="H"
            data-tooltip={cn ? '监控 (H)' : 'Monitor (H)'}
            onClick={onMonitor}
          >
            <Monitor aria-hidden="true" />
          </button>
        </div>
      </nav>
    </>
  );
}
