import { ToggleButton } from '@/components/ui/ToggleButton';
import React, { useState } from 'react';
import type { Language } from '@/types';
import {
  ACCENTS,
  THEMES,
  UI_SIZE_MIN,
  UI_SIZE_MAX,
  defaultPreferences,
  type AppPreferences,
  type ThemePreference,
} from '@/components/isos/preferences';
import { resetMonitorLayout } from '@/components/isos/monitor/MonitorPanel';
import './settings.scss';

const defaults = defaultPreferences();

const COPY = {
  en: {
    title: 'Settings',
    subtitle: 'Changes take effect immediately and stay in this browser.',
    defaultValue: 'Default',
    appearance: 'Appearance',
    theme: 'Theme',
    themeSystem: 'Follow system',
    themeLight: 'Light',
    themeDark: 'Dark',
    accent: 'Accent',
    accents: {
      slate: 'Slate',
      teal: 'Teal',
      pink: 'Pink',
      green: 'Green',
      blue: 'Blue',
      violet: 'Violet',
      amber: 'Amber',
    },
    interface: 'Interface',
    uiSize: 'UI size',
    language: 'Language',
    languageHint: 'A URL prefix (/en/ or /cn/) still wins when present.',
    monitor: 'Monitor',
    model: 'Model',
    opacity: 'Global opacity',
    reset: 'Reset panel layout',
    tuiTitle: 'TUI',
    tuiDescription: 'Start the terminal workbench from here.',
    tuiAction: 'Launch TUI',
    tuiPending: 'TUI is under development',
    tuiHint: 'Until this entry ships, the terminal client in this repository starts with isos tui.',
  },
  cn: {
    title: '设置',
    subtitle: '修改立即生效，并保存在当前浏览器。',
    defaultValue: '默认值',
    appearance: '外观',
    theme: '主题',
    themeSystem: '跟随系统',
    themeLight: '浅色',
    themeDark: '深色',
    accent: '强调色',
    accents: {
      slate: '岩灰',
      teal: '蓝绿',
      pink: '粉色',
      green: '绿色',
      blue: '蓝色',
      violet: '紫色',
      amber: '琥珀',
    },
    interface: '界面',
    uiSize: '界面大小',
    language: '语言',
    languageHint: 'URL 前缀（/en/ 或 /cn/）存在时，仍以前缀为准。',
    monitor: '监控',
    model: '模型',
    opacity: '全局不透明度',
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

interface ChoiceFieldProps<T extends string> {
  id?: string;
  label: string;
  options: readonly T[];
  selected: T;
  renderOption: (value: T) => React.ReactNode;
  onSelect: (value: T) => void;
  hint?: string;
}

function ChoiceField<T extends string>({
  id: fieldId,
  label,
  options,
  selected,
  renderOption,
  onSelect,
  hint,
}: ChoiceFieldProps<T>): React.ReactElement {
  const uniqueId = React.useId();
  const id = fieldId ?? uniqueId;
  return (
    <div className="isos-settings__field">
      <span id={id}>{label}</span>
      <div
        className="isos-settings__choices"
        role="group"
        aria-labelledby={id}
        aria-describedby={hint ? id + '-hint' : undefined}
      >
        {options.map((value) => (
          <button
            type="button"
            key={value}
            aria-pressed={selected === value}
            onClick={() => onSelect(value)}
          >
            {renderOption(value)}
          </button>
        ))}
      </div>
      {hint && (
        <small id={id + '-hint'} className="isos-settings__hint">
          {hint}
        </small>
      )}
    </div>
  );
}

function UiSizeField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number;
  onChange: (percent: number) => void;
}): React.ReactElement {
  const [dragStyle, setDragStyle] = useState<React.CSSProperties>();

  // Resizing the page moves the field. Pin the native track until the drag ends.
  function startDrag(event: React.PointerEvent<HTMLSpanElement>) {
    if (!event.isPrimary || event.button !== 0 || !(event.target instanceof HTMLInputElement))
      return;
    event.target.setPointerCapture(event.pointerId);
    const { left, top, width } = event.currentTarget.getBoundingClientRect();
    setDragStyle({ left, top, width });
  }

  return (
    <label
      className="isos-settings__field"
      onLostPointerCapture={(event) => {
        setDragStyle(undefined);
        event.currentTarget.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      }}
    >
      <span>{label}</span>
      <span className="isos-settings__size-slot" onPointerDown={startDrag}>
        <span
          className="isos-settings__size-control"
          data-dragging={dragStyle ? true : undefined}
          style={dragStyle}
        >
          <input
            type="range"
            min={UI_SIZE_MIN}
            max={UI_SIZE_MAX}
            step={1}
            value={value}
            aria-valuetext={`${value}%`}
            onChange={(event) => onChange(event.currentTarget.valueAsNumber)}
          />
          <span className="isos-settings__size-preview" aria-hidden="true">
            A
          </span>
          <span aria-hidden="true">{value}%</span>
        </span>
      </span>
    </label>
  );
}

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
        <h1>{copy.title}</h1>
        <p>{copy.subtitle}</p>
      </header>
      <section
        className="isos-settings__section workbench-article__section"
        aria-labelledby="isos-settings-appearance"
      >
        <h2 id="isos-settings-appearance">{copy.appearance}</h2>
        <ChoiceField
          label={copy.theme}
          options={THEMES}
          selected={preferences.theme}
          renderOption={(theme) => copy[THEME_LABELS[theme]]}
          onSelect={(theme) => onChange({ theme })}
        />
        <ChoiceField
          label={copy.accent}
          options={ACCENTS}
          selected={preferences.accent}
          renderOption={(accent) => (
            <>
              <span
                className={`isos-settings__swatch isos-settings__swatch--${accent}`}
                aria-hidden="true"
              />
              {copy.accents[accent]}
            </>
          )}
          onSelect={(accent) => onChange({ accent })}
        />
        <label className="isos-settings__field">
          <span>
            {copy.opacity} {preferences.opacity}%
          </span>
          <input
            type="range"
            aria-label={copy.opacity}
            aria-valuetext={`${preferences.opacity}%`}
            min="20"
            max="100"
            value={preferences.opacity}
            onChange={(event) => onChange({ opacity: Number(event.target.value) })}
          />
        </label>
      </section>
      <section
        className="isos-settings__section workbench-article__section"
        aria-labelledby="isos-settings-interface"
      >
        <h2 id="isos-settings-interface">{copy.interface}</h2>
        <div className="isos-settings__interface-row">
          <ChoiceField
            id="isos-settings-language"
            label={copy.language}
            options={['en', 'cn'] as const}
            selected={lang}
            renderOption={(language) => (language === 'en' ? 'English' : '中文')}
            onSelect={onLanguage}
            hint={copy.languageHint}
          />
          <UiSizeField
            label={copy.uiSize}
            value={preferences.textSize}
            onChange={(textSize) => onChange({ textSize })}
          />
        </div>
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
