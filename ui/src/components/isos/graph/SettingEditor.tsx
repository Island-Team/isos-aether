import { ToggleButton } from '@/components/ui/ToggleButton';
import { ControlInput } from '@/components/ui/ControlInput';
import React, { useEffect, useState } from 'react';
import type { Language } from '@/types';
import type { SettingDefinition, SettingOptionGroup } from '@/services/isos/node-graph';
import { CatalogSelector } from './CatalogSelector';
import {
  stringConstraintError,
  type StringPresentation,
  type StringConstraints,
} from './node-extensions';
import { ConfigValues, defaultSchema, ValueEditor } from './NodeLimitsInspector';

export function settingValue(value: unknown, dataType: string): string {
  if (dataType === 'endpoint') return JSON.stringify(value ?? null, null, 2);
  if (dataType === 'string_array') return Array.isArray(value) ? value.join('\n') : '';
  if (
    dataType === 'string_table' ||
    dataType === 'array' ||
    dataType === 'object_array' ||
    dataType === 'object'
  )
    return JSON.stringify(
      value ?? (['array', 'object_array'].includes(dataType) ? [] : {}),
      null,
      2,
    );
  return value === undefined || value === null ? '' : String(value);
}
export function parseSetting(raw: string, dataType: string): unknown {
  if (dataType === 'boolean') {
    if (raw !== 'true' && raw !== 'false') throw new Error('Expected true or false.');
    return raw === 'true';
  }
  if (dataType === 'array' || dataType === 'object_array' || dataType === 'object') {
    const parsed: unknown = JSON.parse(raw);
    if (
      ['array', 'object_array'].includes(dataType)
        ? !Array.isArray(parsed) ||
          (dataType === 'object_array' &&
            parsed.some(
              (item: unknown) => !item || Array.isArray(item) || typeof item !== 'object',
            ))
        : !parsed || Array.isArray(parsed) || typeof parsed !== 'object'
    )
      throw new Error(`Expected a JSON ${dataType}.`);
    return parsed;
  }
  if (dataType === 'string_array')
    return raw
      .split('\n')
      .map((part) => part.trim())
      .filter(Boolean);
  if (dataType === 'string_table') {
    const parsed: unknown = JSON.parse(raw);
    if (
      !parsed ||
      Array.isArray(parsed) ||
      typeof parsed !== 'object' ||
      Object.values(parsed).some((value) => typeof value !== 'string')
    )
      throw new Error('Expected an object of strings.');
    return parsed;
  }
  if (dataType === 'positive_integer' || dataType === 'nonnegative_integer') {
    const number = Number(raw);
    if (
      !raw.trim() ||
      !Number.isSafeInteger(number) ||
      (dataType === 'positive_integer' ? number < 1 : number < 0)
    )
      throw new Error('Expected a valid integer.');
    return number;
  }
  if (dataType === 'positive_number') {
    const number = Number(raw);
    if (!raw.trim() || !Number.isFinite(number) || number <= 0)
      throw new Error('Expected a positive number.');
    return number;
  }
  if (dataType === 'number' || dataType === 'integer') {
    const number = Number(raw);
    if (
      !raw.trim() ||
      !Number.isFinite(number) ||
      (dataType === 'integer' && !Number.isSafeInteger(number))
    )
      throw new Error(`Expected a valid ${dataType}.`);
    return number;
  }
  return raw;
}

export function adapterSettingDataType(name: string): 'positive_number' | 'string' {
  return name === 'frequency_hz' ? 'positive_number' : 'string';
}

interface SettingEditorProps {
  field: SettingDefinition;
  value: unknown;
  onChange: (value: unknown) => void;
  presentation?: StringPresentation;
  constraints?: StringConstraints;
  optionGroup?: SettingOptionGroup;
  optionsCurrent?: boolean;
  pin?: { id: string; version: string };
  lang?: Language;
}

export function SettingEditor({
  field,
  value: authored,
  onChange,
  presentation,
  constraints,
  optionGroup,
  optionsCurrent,
  pin,
  lang = 'en',
}: SettingEditorProps): React.ReactElement {
  const {
    name,
    data_type: dataType,
    required,
    description,
    unit,
    min,
    max,
    min_items: minItems,
    max_items: maxItems,
    items_schema: itemsSchema,
    choices,
    default: defaultValue,
    selector,
  } = field;
  const cn = lang === 'cn';
  const collection = ['string_table', 'array', 'object_array', 'object'].includes(dataType);
  const structured = collection || dataType === 'endpoint';
  const effective = authored === undefined ? defaultValue : authored;
  const value = structured && dataType !== 'object' ? effective : authored;
  const helpId = React.useId();
  const baseline = settingValue(value, dataType);
  const [draft, setDraft] = useState(baseline);
  const [error, setError] = useState('');
  useEffect(() => {
    setDraft(baseline);
    setError('');
  }, [value, baseline, dataType]);

  const reset = (): void => {
    onChange(undefined);
    setDraft('');
    setError('');
  };
  const commit = (): void => {
    if (draft === baseline) {
      setError('');
      return;
    }
    if (!draft.trim() && !required && !(dataType === 'string' && (presentation || constraints))) {
      reset();
      return;
    }
    try {
      const parsed = parseSetting(draft, dataType);
      const constraintError = stringConstraintError(parsed, constraints);
      if (constraintError) throw new Error(constraintError);
      if (
        typeof parsed === 'number' &&
        ((min !== undefined && parsed < min) || (max !== undefined && parsed > max))
      ) {
        throw new Error(`Expected ${min ?? '−∞'}…${max ?? '+∞'}.`);
      }
      if (
        Array.isArray(parsed) &&
        ((minItems !== undefined && parsed.length < minItems) ||
          (maxItems !== undefined && parsed.length > maxItems))
      ) {
        throw new Error(
          lang === 'cn'
            ? `条目数应为 ${minItems ?? 0}…${maxItems ?? '+∞'}。`
            : `Expected ${minItems ?? 0}…${maxItems ?? '+∞'} items.`,
        );
      }
      onChange(parsed);
      setError('');
    } catch (issue) {
      setError(issue instanceof Error ? issue.message : String(issue));
    }
  };

  const invalid = error || stringConstraintError(value, constraints);
  const multiline =
    dataType === 'string_array' || (dataType === 'string' && presentation?.widget === 'multiline');
  const decimal = dataType === 'positive_number' || dataType === 'number';
  const defaultRecord =
    defaultValue !== null && typeof defaultValue === 'object' && dataType !== 'string_array';
  const defaultText =
    defaultValue === null ? 'null' : defaultRecord ? '' : settingValue(defaultValue, dataType);
  const input = {
    'aria-describedby': helpId,
    'aria-invalid': !!invalid,
    placeholder: defaultValue === undefined ? presentation?.placeholder : defaultText,
    value: draft,
    onChange: (event: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
      setDraft(event.target.value),
    onBlur: commit,
  };
  const resetLabel =
    defaultValue !== undefined ? (cn ? '重置' : 'Reset') : cn ? '取消设置' : 'Unset';
  const canReset =
    dataType !== 'endpoint' &&
    !required &&
    (defaultValue !== undefined ||
      dataType === 'boolean' ||
      (dataType === 'string' && (presentation || constraints)));
  const browserInput = selector?.provider === 'ui';
  if ((optionGroup && !browserInput) || selector) {
    const defaultNote =
      defaultValue === undefined || structured
        ? undefined
        : `${cn ? '默认值' : 'Default'} ${settingValue(defaultValue, dataType)}`;
    if (optionGroup && !browserInput)
      return (
        <CatalogSelector
          disabled={!optionsCurrent}
          group={optionGroup}
          pin={pin}
          help={[defaultNote, description].filter(Boolean).join(' · ')}
          label={name}
          value={String(effective ?? '')}
          lang={lang}
          onChange={(next) => {
            if (next || !required) onChange(next || undefined);
          }}
        />
      );
    return (
      <div className="node-graph-catalog-selector">
        {effective !== null && typeof effective === 'object' ? (
          <>
            <strong>{name}</strong>
            <ConfigValues value={effective} />
          </>
        ) : (
          <label>
            {name}
            <input disabled value={String(effective ?? '')} />
          </label>
        )}
        {defaultNote && <small>{defaultNote}</small>}
        {description && <small>{description}</small>}
        <p role={browserInput ? 'alert' : 'status'} className="node-graph-error">
          {browserInput
            ? cn
              ? '当前图不支持浏览器输入选择器。'
              : 'Browser input selectors are unsupported by the current graph.'
            : cn
              ? '此节点的可用选项尚未就绪。请检查拥有方服务，然后刷新选项。'
              : 'Options for this node are unavailable. Check the owner service, then refresh options.'}
        </p>
      </div>
    );
  }
  if (collection) {
    const schema =
      dataType === 'string_table'
        ? { type: 'object', additionalProperties: { type: 'string' } }
        : dataType === 'object'
          ? { ...defaultSchema(defaultValue), type: 'object' }
          : {
              type: 'array',
              minItems,
              maxItems,
              items: itemsSchema ?? (dataType === 'object_array' ? { type: 'object' } : undefined),
            };
    return (
      <ValueEditor name={name} value={value} schema={schema} lang={lang} onChange={onChange} />
    );
  }
  return (
    <div className="node-graph-setting">
      {dataType === 'boolean' ? (
        <ToggleButton
          label={required ? name + ' *' : name}
          checked={(draft || settingValue(defaultValue, dataType)) === 'true'}
          aria-describedby={helpId}
          onChange={(checked) => {
            setDraft(String(checked));
            onChange(checked);
          }}
        />
      ) : (
        <label>
          <span>
            {name}
            {required ? ' *' : ''}
          </span>
          {dataType === 'endpoint' ? (
            <>
              <div aria-describedby={helpId}>
                <ConfigValues value={value} />
              </div>
              <small>
                {cn
                  ? '端点由归属方管理；请在归属方配置中修改。'
                  : 'Owner-managed endpoint; edit the owning configuration.'}
              </small>
            </>
          ) : choices?.length ? (
            <select
              aria-describedby={helpId}
              value={draft}
              onChange={(event) => {
                const selected = event.target.value;
                if (selected === '') {
                  if (!required) reset();
                  return;
                }
                setDraft(selected);
                onChange(selected);
              }}
            >
              <option value="" disabled={required}>
                —
              </option>
              {!choices.includes(draft) && draft && <option value={draft}>{draft}</option>}
              {choices.map((choice) => (
                <option key={choice} value={choice}>
                  {choice}
                </option>
              ))}
            </select>
          ) : multiline ? (
            <textarea {...input} rows={presentation?.rows ?? 3} />
          ) : (
            <ControlInput
              {...input}
              type={dataType?.includes('integer') || decimal ? 'number' : 'text'}
              step={decimal ? 'any' : undefined}
              min={min}
              max={max}
              onKeyDown={(event) => {
                if (event.key === 'Enter') event.currentTarget.blur();
              }}
            />
          )}
        </label>
      )}
      {canReset && (
        <button type="button" aria-label={`${resetLabel} ${name}`} onClick={reset}>
          {resetLabel}
        </button>
      )}
      <small id={helpId} className="node-graph-setting__metadata">
        {defaultValue !== undefined && !defaultRecord && (
          <>
            {cn ? '默认值' : 'Default'} {defaultText} ·{' '}
          </>
        )}
        {dataType}
        {unit ? ` · ${unit}` : ''}
        {description ? ` · ${description}` : ''}
        {min !== undefined || max !== undefined ? ` · ${min ?? '−∞'}…${max ?? '+∞'}` : ''}
        {minItems !== undefined || maxItems !== undefined
          ? ` · ${minItems ?? 0}…${maxItems ?? '+∞'} ${cn ? '个条目' : 'items'}`
          : ''}
        {constraints?.min_length !== undefined || constraints?.max_length !== undefined
          ? ` · ${constraints.min_length ?? 0}…${constraints.max_length ?? '+∞'} ${cn ? '个 Unicode 码点' : 'Unicode code points'}`
          : ''}
      </small>
      {defaultRecord && (
        <div>
          <small>{cn ? '默认值' : 'Default'}</small>
          <ConfigValues value={defaultValue} />
        </div>
      )}
      {itemsSchema && (
        <details>
          <summary>{cn ? '条目约束' : 'Item constraints'}</summary>
          <ConfigValues value={itemsSchema} />
        </details>
      )}
      {invalid && (
        <small role="alert" className="node-graph-error">
          {invalid}
        </small>
      )}
    </div>
  );
}
