import { ToggleButton } from '@/components/ui/ToggleButton';
import React, { useState } from 'react';
import type { Language } from '@/types';
import {
  ACCENTS,
  START_PAGES,
  TEXT_SIZES,
  THEMES,
  defaultPreferences,
  type AccentPreference,
  type AppPreferences,
  type StartPage,
  type ThemePreference,
} from './preferences';
import { resetMonitorLayout } from './monitor/MonitorPanel';
import './workbench.scss';

const defaults = defaultPreferences();

const COPY = {
  en: {
    title: 'Settings',
    subtitle:
      'Every application preference lives on this page. Changes apply immediately and are stored in this browser.',
    defaultValue: 'Default',
    appearance: 'Appearance',
    theme: 'Theme',
    themeSystem: 'Follow system',
    themeLight: 'Light',
    themeDark: 'Dark',
    accent: 'Accent',
    accents: {
      teal: 'Teal',
      pink: 'Pink',
      green: 'Green',
      blue: 'Blue',
      violet: 'Violet',
      amber: 'Amber',
    },
    interface: 'Interface',
    language: 'Language',
    languageHint: 'A URL prefix (/en/ or /cn/) still wins when present.',
    textSize: 'Text size',
    textSizes: { small: 'Small', normal: 'Default', large: 'Large' },
    startPage: 'Default page',
    startPages: { graph: 'Node graph (2D)', home: 'Home' },
    remember: 'Remember the last page',
    rememberHint:
      'A first launch opens the default page; later launches restore the page you used last.',
    monitor: 'Monitor',
    model: 'Model status',
    opacity: 'Panel opacity',
    reset: 'Reset panel layout',
    tuiTitle: 'TUI',
    tuiDescription: 'Start the terminal workbench from here.',
    tuiAction: 'Launch TUI',
    tuiPending: 'TUI is under development',
    tuiHint: 'Until this entry ships, the terminal client in this repository starts with isos tui.',
  },
  cn: {
    title: '设置',
    subtitle: '所有应用偏好集中在本页管理。修改立即生效，并保存在当前浏览器。',
    defaultValue: '默认值',
    appearance: '外观',
    theme: '主题',
    themeSystem: '跟随系统',
    themeLight: '浅色',
    themeDark: '深色',
    accent: '强调色',
    accents: {
      teal: '蓝绿',
      pink: '粉色',
      green: '绿色',
      blue: '蓝色',
      violet: '紫色',
      amber: '琥珀',
    },
    interface: '界面',
    language: '语言',
    languageHint: 'URL 前缀（/en/ 或 /cn/）存在时，仍以前缀为准。',
    textSize: '字号',
    textSizes: { small: '小', normal: '默认', large: '大' },
    startPage: '默认打开页面',
    startPages: { graph: '节点图（2D）', home: '首页' },
    remember: '记住上次打开的页面',
    rememberHint: '首次启动打开默认页面；之后启动恢复上次使用的页面。',
    monitor: '监控',
    model: '模型状态',
    opacity: '面板不透明度',
    reset: '重置面板布局',
    tuiTitle: 'TUI',
    tuiDescription: '从这里启动终端工作台。',
    tuiAction: '启动 TUI',
    tuiPending: 'TUI 正在开发中',
    tuiHint: '该入口上线前，本仓库的终端客户端仍通过 isos tui 启动。',
  },
} as const;

const THEME_LABELS: Record<ThemePreference, 'themeSystem' | 'themeLight' | 'themeDark'> = {
  system: 'themeSystem',
  light: 'themeLight',
  dark: 'themeDark',
};

interface Props {
  lang: Language;
  robotId?: string;
  preferences: AppPreferences;
  onChange: (patch: Partial<Omit<AppPreferences, 'version'>>) => void;
  onLanguage: (lang: Language) => void;
}

/** The one page that owns every application preference. */
export function SettingsPage({
  lang,
  robotId,
  preferences,
  onChange,
  onLanguage,
}: Props): React.ReactElement {
  const copy = COPY[lang];
  const [tuiPending, setTuiPending] = useState(false);
  return (
    <section
      className="isos-settings workbench-article workbench-article--page"
      aria-labelledby="isos-settings-title"
    >
      <header className="workbench-article__intro">
        <h1 id="isos-settings-title">{copy.title}</h1>
        <p>{copy.subtitle}</p>
      </header>
      <section
        className="isos-settings__section workbench-article__section"
        aria-labelledby="isos-settings-appearance"
      >
        <h2 id="isos-settings-appearance">{copy.appearance}</h2>
        <div className="isos-settings__field">
          <span id="isos-settings-theme">{copy.theme}</span>
          <div
            className="isos-settings__choices"
            role="group"
            aria-labelledby="isos-settings-theme"
          >
            {THEMES.map((value) => (
              <button
                type="button"
                key={value}
                aria-pressed={preferences.theme === value}
                onClick={() => onChange({ theme: value })}
              >
                {copy[THEME_LABELS[value]]}
              </button>
            ))}
          </div>
        </div>
        <div className="isos-settings__field">
          <span id="isos-settings-accent">{copy.accent}</span>
          <div
            className="isos-settings__choices"
            role="group"
            aria-labelledby="isos-settings-accent"
          >
            {ACCENTS.map((value: AccentPreference) => (
              <button
                type="button"
                key={value}
                className="isos-settings__accent"
                aria-pressed={preferences.accent === value}
                onClick={() => onChange({ accent: value })}
              >
                <span
                  className={`isos-settings__swatch isos-settings__swatch--${value}`}
                  aria-hidden="true"
                />
                {copy.accents[value]}
              </button>
            ))}
          </div>
        </div>
      </section>
      <section
        className="isos-settings__section workbench-article__section"
        aria-labelledby="isos-settings-interface"
      >
        <h2 id="isos-settings-interface">{copy.interface}</h2>
        <div className="isos-settings__interface-row">
          <div className="isos-settings__field">
            <span id="isos-settings-language">{copy.language}</span>
            <div
              className="isos-settings__choices"
              role="group"
              aria-labelledby="isos-settings-language"
            >
              <button type="button" aria-pressed={lang === 'en'} onClick={() => onLanguage('en')}>
                English
              </button>
              <button type="button" aria-pressed={lang === 'cn'} onClick={() => onLanguage('cn')}>
                中文
              </button>
            </div>
            <small className="isos-settings__hint">{copy.languageHint}</small>
          </div>
          <div className="isos-settings__field">
            <span id="isos-settings-text-size">{copy.textSize}</span>
            <div
              className="isos-settings__choices"
              role="group"
              aria-labelledby="isos-settings-text-size"
            >
              {TEXT_SIZES.map((value) => (
                <button
                  type="button"
                  key={value}
                  aria-pressed={preferences.textSize === value}
                  onClick={() => onChange({ textSize: value })}
                >
                  {copy.textSizes[value]}
                </button>
              ))}
            </div>
          </div>
        </div>
        <label className="isos-settings__field">
          <span>{copy.startPage}</span>
          <select
            value={preferences.startPage}
            onChange={(event) => onChange({ startPage: event.target.value as StartPage })}
          >
            {START_PAGES.map((value) => (
              <option key={value} value={value}>
                {copy.startPages[value]}
              </option>
            ))}
          </select>
        </label>
        <ToggleButton
          label={copy.remember}
          checked={preferences.rememberLastPage}
          aria-describedby="isos-settings-remember-note"
          onChange={(rememberLastPage) => onChange({ rememberLastPage })}
        />
        <small id="isos-settings-remember-note" className="isos-settings__hint">
          {copy.defaultValue} {String(defaults.rememberLastPage)} · {copy.rememberHint}
        </small>
      </section>
      <section
        className="isos-settings__section workbench-article__section"
        aria-labelledby="isos-settings-monitor"
      >
        <h2 id="isos-settings-monitor">{copy.monitor}</h2>
        <ToggleButton
          label={copy.model}
          checked={preferences.monitorModel}
          aria-describedby="isos-settings-model-note"
          onChange={(monitorModel) => onChange({ monitorModel })}
        />
        <small id="isos-settings-model-note" className="isos-settings__hint">
          {copy.defaultValue} {String(defaults.monitorModel)}
        </small>
        <label className="isos-settings__field">
          <span>
            {copy.opacity} {preferences.monitorOpacity}%
          </span>
          <input
            type="range"
            min="20"
            max="100"
            value={preferences.monitorOpacity}
            onChange={(event) => onChange({ monitorOpacity: Number(event.target.value) })}
          />
        </label>
        <button type="button" onClick={() => resetMonitorLayout(robotId)}>
          {copy.reset}
        </button>
      </section>
      <section
        className="isos-settings__section workbench-article__section"
        aria-labelledby="isos-settings-terminal"
      >
        <h2 id="isos-settings-terminal">{copy.tuiTitle}</h2>
        <p>{copy.tuiDescription}</p>
        <button type="button" onClick={() => setTuiPending(true)}>
          {copy.tuiAction}
        </button>
        {tuiPending && (
          <p className="isos-settings__notice" role="status" aria-live="polite">
            {copy.tuiPending}
          </p>
        )}
        <small className="isos-settings__hint">{copy.tuiHint}</small>
      </section>
    </section>
  );
}
