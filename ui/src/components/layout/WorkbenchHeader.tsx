import Monitor from 'lucide-react/icons/monitor';
import House from 'lucide-react/icons/house';
import Languages from 'lucide-react/icons/languages';
import Network from 'lucide-react/icons/network';
import Settings from 'lucide-react/icons/settings';
import Square from 'lucide-react/icons/square';
import { pageUrl, type Page } from '@/hooks/useNavigation';
import type { Language } from '@/types';

export function workbenchSections(lang: Language) {
  const cn = lang === 'cn';
  return [
    { id: 'home', label: cn ? '首页' : 'Home', Icon: House },
    { id: 'graph', label: cn ? '节点图' : 'Graph', Icon: Network },
    { id: 'settings', label: cn ? '设置' : 'Settings', Icon: Settings },
  ] as const;
}

interface HeaderProps {
  lang: Language;
  page: Page;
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
  const sections = workbenchSections(lang);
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
          title={stop}
          onClick={() => void onStop()}
        >
          <Square aria-hidden="true" />
        </button>
        {page !== 'home' && (
          <button
            type="button"
            className="icon-only"
            aria-label={cn ? '监控' : 'Monitor'}
            aria-pressed={monitorShown}
            aria-keyshortcuts="H"
            title={cn ? '监控 (H)' : 'Monitor (H)'}
            onClick={onMonitor}
          >
            <Monitor aria-hidden="true" />
          </button>
        )}
        <div className="isos-workbench__links">
          {sections.map(({ id, label, Icon }) => (
            <a
              key={id}
              href={pageUrl(lang, id)}
              title={label}
              aria-label={label}
              aria-current={page === id ? 'page' : undefined}
              onClick={(event) => {
                if (
                  event.button !== 0 ||
                  event.ctrlKey ||
                  event.metaKey ||
                  event.shiftKey ||
                  event.altKey
                )
                  return;
                event.preventDefault();
                onNavigate(id);
              }}
            >
              <Icon aria-hidden="true" />
              <span>{label}</span>
            </a>
          ))}
          <button
            type="button"
            className="icon-only"
            aria-label={cn ? '语言' : 'Language'}
            title={cn ? '切换为英文' : 'Switch to Chinese'}
            onClick={() => onLanguage(cn ? 'en' : 'cn')}
          >
            <Languages aria-hidden="true" />
          </button>
        </div>
      </nav>
    </>
  );
}
