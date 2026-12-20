import { request } from '@/services/isos/api-client';
import { ControlInput } from '@/components/ui/ControlInput';
import type { NodeTypeDefinition, SettingDefinition } from '@/services/isos/node-graph';
import type { Language } from '@/types';
import React, { useEffect, useRef, useState } from 'react';
import { parseSetting, settingValue } from './SettingEditor';
import {
  privateSettingFields,
  privateProfileName,
  privateProfileLinked,
  legacyPrivateSelectors,
} from './private-settings';

type PrivateValue = string | number | boolean | null;
type Settings = Record<string, unknown>;
type Draft = Record<string, string | null>;

const profilePattern = /^[a-z][a-z0-9_-]{0,47}$/;

function draftValues(fields: SettingDefinition[], settings: Settings, linked: boolean): Draft {
  return Object.fromEntries(
    fields.map((field) => {
      // Never read back stored private values, even if a graph has an invalid authored secret.
      const value =
        field.secret || linked
          ? undefined
          : Object.prototype.hasOwnProperty.call(settings, field.name)
            ? settings[field.name]
            : field.default;
      return [field.name, value === null ? null : settingValue(value, field.data_type)];
    }),
  );
}

function profileValues(
  fields: SettingDefinition[],
  draft: Draft,
): Record<string, PrivateValue> | null {
  try {
    const values: Record<string, PrivateValue> = {};
    for (const field of fields) {
      const input = draft[field.name];
      const value = input === null ? null : parseSetting(input, field.data_type);
      if (
        value !== null &&
        typeof value !== 'string' &&
        typeof value !== 'boolean' &&
        typeof value !== 'number'
      )
        return null;
      if (
        typeof value === 'number' &&
        (!Number.isFinite(value) ||
          ((field.data_type === 'positive_number' || field.data_type === 'positive_integer') &&
            value <= 0) ||
          (field.data_type === 'nonnegative_integer' && value < 0) ||
          (field.min !== undefined && value < field.min) ||
          (field.max !== undefined && value > field.max))
      )
        return null;
      if (field.choices && typeof value === 'string' && !field.choices.includes(value)) return null;
      if (!field.nullable && value === null) return null;
      values[field.name] = value;
    }
    return values;
  } catch {
    return null;
  }
}

export function PrivateSettingsEditor({
  definition,
  settings,
  lang,
  onChange,
}: {
  definition: NodeTypeDefinition;
  settings: Settings;
  lang: Language;
  onChange: (settings: Settings) => void;
}): React.ReactElement {
  const cn = lang === 'cn';
  const fields = privateSettingFields(definition);
  const profile = privateProfileName(settings);
  const linked = privateProfileLinked(settings, definition);
  const [name, setName] = useState(profile);
  const [draft, setDraft] = useState(() => draftValues(fields, settings, linked));
  const [pending, setPending] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState(false);
  const active = useRef<AbortController>();
  const current = useRef({ settings, definition, onChange });
  current.current = { settings, definition, onChange };
  useEffect(() => () => active.current?.abort(), []);
  const values = profileValues(fields, draft);

  const bind = (next?: string): void => {
    const latest = current.current;
    if (next && latest.settings.private_profile === next) return;
    const updated = { ...latest.settings };
    for (const field of privateSettingFields(latest.definition)) {
      if (next || field.secret) delete updated[field.name];
    }
    const selectors = legacyPrivateSelectors(latest.definition);
    for (const selector of selectors) delete updated[selector];
    if (next) updated.private_profile = next;
    else delete updated.private_profile;
    latest.onChange(updated);
  };

  const save = async (): Promise<void> => {
    if (!values || !profilePattern.test(name) || pending) return;
    const controller = new AbortController();
    active.current = controller;
    setPending(true);
    setSaved(false);
    setError(false);
    try {
      const result = await request<{ profile: string }>(
        '/private-settings',
        'POST',
        { profile: name, values },
        controller.signal,
      );
      if (!controller.signal.aborted) {
        if (result.profile !== name) throw new Error('Profile response mismatch');
        setDraft(draftValues(fields, {}, true));
        setSaved(true);
        bind(result.profile);
      }
    } catch {
      if (!controller.signal.aborted) setError(true);
    } finally {
      if (!controller.signal.aborted) setPending(false);
    }
  };

  const edit = (field: string, value: string | null): void => {
    setDraft((previous) => ({ ...previous, [field]: value }));
    setSaved(false);
  };

  return (
    <section className="node-graph-setting" aria-label={cn ? '私有设置' : 'Private settings'}>
      <label>
        {cn ? '私有配置名称' : 'Private profile'}
        <ControlInput
          value={name}
          autoComplete="off"
          disabled={pending}
          placeholder={cn ? '例如 local-model' : 'e.g. local-model'}
          onChange={(event) => {
            setName(event.target.value);
            setSaved(false);
          }}
        />
      </label>
      <p>
        {cn
          ? '保存将替换此配置中的全部私有值。已保存的值不会显示。'
          : 'Saving replaces all private values for this profile. Stored values are never displayed.'}
      </p>
      {fields.map((field) => (
        <div key={field.name} className="node-graph-setting">
          <label>
            {field.name}
            {field.data_type === 'boolean' && !field.secret ? (
              <select
                value={draft[field.name] ?? ''}
                disabled={pending || draft[field.name] === null}
                onChange={(event) => edit(field.name, event.target.value)}
              >
                <option value="">—</option>
                <option value="true">true</option>
                <option value="false">false</option>
              </select>
            ) : (
              <ControlInput
                value={draft[field.name] ?? ''}
                disabled={pending || draft[field.name] === null}
                type={field.secret ? 'password' : 'text'}
                autoComplete={field.secret ? 'new-password' : 'off'}
                onChange={(event) => edit(field.name, event.target.value)}
              />
            )}
          </label>
          {field.nullable && (
            <label>
              <input
                type="checkbox"
                checked={draft[field.name] === null}
                disabled={pending}
                onChange={(event) => edit(field.name, event.target.checked ? null : '')}
              />
              {cn ? '使用 null' : 'Use null'} ({field.name})
            </label>
          )}
          {field.description && <small>{field.description}</small>}
        </div>
      ))}
      <button
        type="button"
        disabled={!profilePattern.test(name) || !values || pending}
        onClick={() => void save()}
      >
        {cn ? '保存私有设置' : 'Save private settings'}
      </button>
      {settings.private_profile !== name && profilePattern.test(name) && (
        <button
          type="button"
          disabled={pending}
          onClick={() => {
            setDraft(draftValues(fields, {}, true));
            setSaved(false);
            bind(name);
          }}
        >
          {cn ? '绑定已有私有配置' : 'Bind existing private profile'}
        </button>
      )}
      {linked && (
        <button type="button" disabled={pending} onClick={() => bind()}>
          {cn ? '解除私有配置绑定' : 'Unlink private profile'}
        </button>
      )}
      {saved && <p role="status">{cn ? '已保存私有设置。' : 'Private settings saved.'}</p>}
      {error && (
        <p role="alert">{cn ? '无法保存私有设置。' : 'Could not save private settings.'}</p>
      )}
    </section>
  );
}
