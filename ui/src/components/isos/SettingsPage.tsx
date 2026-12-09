import React, { useState } from 'react';
import type { Language } from '@/types';
import { ACCENTS, THEMES, type AccentPreference, type AppPreferences, type StartPage, type ThemePreference } from './preferences';
import { resetMonitorLayout } from './MonitorPanel';
import './settings-page.scss';

const COPY = {
  en: {
    eyebrow: 'Preferences',
    title: 'Settings',
    subtitle: 'Every application preference lives on this page. Changes apply immediately and are stored in this browser.',
    appearance: 'Appearance',
    theme: 'Theme',
    themeSystem: 'Follow system',
    themeLight: 'Light',
    themeDark: 'Dark',
    accent: 'Accent',
    accents: { teal: 'Teal', pink: 'Pink', green: 'Green', blue: 'Blue', violet: 'Violet', amber: 'Amber' },
    interface: 'Interface',
    language: 'Language',
    languageHint: 'A URL prefix (/en/ or /cn/) still wins when present.',
    startPage: 'Default page',
    startPages: { graph: 'Node graph (2D)', monitor: 'Monitor', home: 'Home' },
    remember: 'Remember the last page',
    rememberHint: 'A first launch opens the default page; later launches restore the page you used last.',
    monitor: 'Monitor', logs: 'Logs', model: 'Model status', opacity: 'Panel opacity', reset: 'Reset panel layout',
    terminal: 'Terminal client',
    tuiTitle: 'TUI',
    tuiDescription: 'Start the terminal workbench from here.',
    tuiAction: 'Launch TUI',
    tuiPending: 'TUI is under development',
    tuiHint: 'Until this entry ships, the terminal client in this repository starts with isos tui.',
  },
  cn: {
    eyebrow: '偏好设置',
    title: '设置',
    subtitle: '所有应用偏好集中在本页管理。修改立即生效，并保存在当前浏览器。',
    appearance: '外观',
    theme: '主题',
    themeSystem: '跟随系统',
    themeLight: '浅色',
    themeDark: '深色',
    accent: '强调色',
    accents: { teal: '蓝绿', pink: '粉色', green: '绿色', blue: '蓝色', violet: '紫色', amber: '琥珀' },
    interface: '界面',
    language: '语言',
    languageHint: 'URL 前缀（/en/ 或 /cn/）存在时，仍以前缀为准。',
    startPage: '默认打开页面',
    startPages: { graph: '节点图（2D）', monitor: '监控', home: '首页' },
    remember: '记住上次打开的页面',
    rememberHint: '首次启动打开默认页面；之后启动恢复上次使用的页面。',
    monitor: '监控', logs: '日志', model: '模型状态', opacity: '面板不透明度', reset: '重置面板布局',
    terminal: '终端客户端',
    tuiTitle: 'TUI',
    tuiDescription: '从这里启动终端工作台。',
    tuiAction: '启动 TUI',
    tuiPending: 'TUI 正在开发中',
    tuiHint: '该入口上线前，本仓库的终端客户端仍通过 isos tui 启动。',
  },
} as const;

const THEME_LABELS: Record<ThemePreference, 'themeSystem' | 'themeLight' | 'themeDark'> = { system: 'themeSystem', light: 'themeLight', dark: 'themeDark' };
const START_PAGES: StartPage[] = ['graph', 'monitor', 'home'];

interface Props {
  lang: Language;
  robotId?: string;
  preferences: AppPreferences;
  onChange: (patch: Partial<Omit<AppPreferences, 'version'>>) => void;
  onLanguage: (lang: Language) => void;
}

/** The one page that owns every application preference. */
export function SettingsPage({ lang, robotId, preferences, onChange, onLanguage }: Props): React.ReactElement {
  const copy = COPY[lang];
  const [tuiPending, setTuiPending] = useState(false);
  return <section className="isos-settings" aria-labelledby="isos-settings-title">
    <header className="isos-settings__header">
      <p className="isos-eyebrow">IsOS / {copy.eyebrow}</p>
      <h1 id="isos-settings-title">{copy.title}</h1>
      <p>{copy.subtitle}</p>
    </header>
    <div className="isos-settings__sections">
      <section className="isos-settings__section" aria-labelledby="isos-settings-appearance">
        <h2 id="isos-settings-appearance">{copy.appearance}</h2>
        <div className="isos-settings__field">
          <span id="isos-settings-theme">{copy.theme}</span>
          <div className="isos-settings__choices" role="group" aria-labelledby="isos-settings-theme">
            {THEMES.map((value) => <button type="button" key={value} aria-pressed={preferences.theme === value} onClick={() => onChange({ theme: value })}>{copy[THEME_LABELS[value]]}</button>)}
          </div>
        </div>
        <div className="isos-settings__field">
          <span id="isos-settings-accent">{copy.accent}</span>
          <div className="isos-settings__choices" role="group" aria-labelledby="isos-settings-accent">
            {ACCENTS.map((value: AccentPreference) => <button type="button" key={value} className="isos-settings__accent" aria-pressed={preferences.accent === value} onClick={() => onChange({ accent: value })}><span className={`isos-settings__swatch isos-settings__swatch--${value}`} aria-hidden="true" />{copy.accents[value]}</button>)}
          </div>
        </div>
      </section>
      <section className="isos-settings__section" aria-labelledby="isos-settings-interface">
        <h2 id="isos-settings-interface">{copy.interface}</h2>
        <div className="isos-settings__field">
          <span id="isos-settings-language">{copy.language}</span>
          <div className="isos-settings__choices" role="group" aria-labelledby="isos-settings-language">
            <button type="button" aria-pressed={lang === 'en'} onClick={() => onLanguage('en')}>English</button>
            <button type="button" aria-pressed={lang === 'cn'} onClick={() => onLanguage('cn')}>中文</button>
          </div>
          <small className="isos-settings__hint">{copy.languageHint}</small>
        </div>
        <label className="isos-settings__field">
          <span>{copy.startPage}</span>
          <select className="isos-settings__select" value={preferences.startPage} onChange={(event) => onChange({ startPage: event.target.value as StartPage })}>
            {START_PAGES.map((value) => <option key={value} value={value}>{copy.startPages[value]}</option>)}
          </select>
        </label>
        <label className="isos-settings__check">
          <input type="checkbox" checked={preferences.rememberLastPage} onChange={(event) => onChange({ rememberLastPage: event.target.checked })} />
          <span>{copy.remember}<br /><small className="isos-settings__hint">{copy.rememberHint}</small></span>
        </label>
      </section>
      <section className="isos-settings__section" aria-labelledby="isos-settings-monitor">
        <h2 id="isos-settings-monitor">{copy.monitor}</h2>
        <label className="isos-settings__check">
          <input type="checkbox" checked={preferences.monitorLogs} onChange={(event) => onChange({ monitorLogs: event.target.checked })} />
          {copy.logs}
        </label>
        <label className="isos-settings__check">
          <input type="checkbox" checked={preferences.monitorModel} onChange={(event) => onChange({ monitorModel: event.target.checked })} />
          {copy.model}
        </label>
        <label className="isos-settings__field">
          <span>{copy.opacity} {preferences.monitorOpacity}%</span>
          <input type="range" min="20" max="100" value={preferences.monitorOpacity} onChange={(event) => onChange({ monitorOpacity: Number(event.target.value) })} />
        </label>
        <button type="button" className="isos-settings__action" onClick={() => resetMonitorLayout(robotId)}>{copy.reset}</button>
      </section>
      <section className="isos-settings__section" aria-labelledby="isos-settings-terminal">
        <h2 id="isos-settings-terminal">{copy.tuiTitle}</h2>
        <p>{copy.tuiDescription}</p>
        <button type="button" className="isos-settings__action" onClick={() => setTuiPending(true)}>{copy.tuiAction}</button>
        {tuiPending && <p className="isos-settings__notice" role="status" aria-live="polite">{copy.tuiPending}</p>}
        <small className="isos-settings__hint">{copy.tuiHint}</small>
      </section>
    </div>
  </section>;
}
