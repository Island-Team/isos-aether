import React, { useMemo, useRef, useState } from 'react';
import { type Language } from '@/types';
import {
  type NodeOptions,
  type SettingOptionGroup,
  type NodeGraph,
  type NodeTypeCatalog,
} from '@/services/isos/node-graph';
import { graphNodes } from './node-graph-edits';

export function settingOptionGroup(
  options: NodeOptions | null,
  nodePath: string,
  setting: string,
): SettingOptionGroup | undefined {
  return options?.setting_options?.find(
    (group) => group.node_path === nodePath && group.setting === setting,
  );
}

/** The native list keeps keyboard and screen-reader selection behavior while search narrows its rows. */
export function CatalogSelector({
  group,
  label,
  value,
  lang,
  pin,
  help,
  onChange,
  disabled = false,
}: {
  group: SettingOptionGroup;
  label: string;
  value: string;
  lang: Language;
  pin?: { id: string; version: string };
  help?: string;
  onChange: (value: string) => void;
  disabled?: boolean;
}): React.ReactElement {
  const [query, setQuery] = useState('');
  const selectRef = useRef<HTMLSelectElement>(null);
  const selected = group.options.find((option) => option.value === value);
  const rows = useMemo(
    () =>
      group.options.filter(
        (option) =>
          option.value === value ||
          `${option.value} ${option.label} ${option.description}`
            .toLowerCase()
            .includes(query.toLowerCase()),
      ),
    [group.options, query, value],
  );
  const missing = value && !selected;
  const unavailable = missing || (selected && !selected.available);
  const description = selected?.description || '';
  const reason =
    selected?.reason ||
    (missing
      ? lang === 'cn'
        ? '保存的选项不在当前目录中。请重新选择。'
        : 'Saved option is absent from the current catalog. Choose another.'
      : '');
  return (
    <div className="node-graph-catalog-selector">
      {pin && (
        <small>
          {lang === 'cn' ? '软件包' : 'Package'}:{' '}
          <code>
            {pin.id}@{pin.version}
          </code>
        </small>
      )}
      {help && <small>{help}</small>}
      <label>
        {label} · {lang === 'cn' ? '搜索选项' : 'Search options'}
        <input
          type="search"
          disabled={disabled}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'ArrowDown' || event.key === 'Enter') {
              event.preventDefault();
              selectRef.current?.focus();
            } else if (event.key === 'Escape') setQuery('');
          }}
        />
      </label>
      <label>
        {label}
        <select
          ref={selectRef}
          disabled={disabled}
          value={value}
          onChange={(event) => onChange(event.target.value)}
          aria-invalid={Boolean(unavailable)}
          aria-describedby={`${group.node_path}-${group.setting}-help`}
        >
          <option value="">—</option>
          {missing && (
            <option value={value} disabled>
              {value} · {lang === 'cn' ? '不可用' : 'Unavailable'}
            </option>
          )}
          {rows.map((option) => (
            <option key={option.value} value={option.value} disabled={!option.available}>
              {option.label} ({option.value})
              {option.available ? '' : ` · ${lang === 'cn' ? '不可用' : 'Unavailable'}`}
            </option>
          ))}
        </select>
      </label>
      <small
        id={`${group.node_path}-${group.setting}-help`}
        role={unavailable ? 'alert' : 'status'}
      >
        {unavailable ? `${selected?.reason_code || ''} ${reason}` : description}
      </small>
      <small role="status" aria-live="polite">
        {rows.length} {lang === 'cn' ? '个选项' : 'options'}
      </small>
    </div>
  );
}

/** Let an incomplete draft select a verified family while owner setup waits for required fields. */
export function draftAdapterOptions(graph: NodeGraph, catalog: NodeTypeCatalog): NodeOptions {
  const groups = graphNodes(graph, catalog.types)
    .filter((entry) => entry.definition?.lifecycle === 'adapter')
    .map((entry) => ({
      node_path: entry.path,
      setting: 'adapter.type',
      selected: entry.node.adapter?.type || null,
      options: (catalog.adapter_families || [])
        .filter(
          (family) =>
            family.device_kinds.includes(entry.definition!.kind) &&
            family.package_uuid === entry.definition!.package_uuid &&
            (family.package?.id || '') === (entry.node.package?.id || '') &&
            (family.package?.version || '') === (entry.node.package?.version || ''),
        )
        .map((family) => ({
          value: family.id,
          label: family.id,
          description: family.description,
          available: family.compiled || Boolean(family.loadable),
          reason_code: family.compiled || family.loadable ? null : 'adapter_unavailable',
          reason:
            family.compiled || family.loadable
              ? null
              : family.reason || 'EOS adapter implementation is unavailable',
        })),
    }));
  return { adapter_families: [], primitive_bindings: [], targets: [], setting_options: groups };
}

export function catalogReloadIsCurrent(requestId: number, latestRequestId: number): boolean {
  return requestId === latestRequestId;
}

export function catalogReloadGraph(
  savedRevision: string,
  currentRevision: string,
  currentGraph: NodeGraph | null,
  savedGraph: NodeGraph,
): NodeGraph | null {
  return savedRevision === currentRevision ? currentGraph || savedGraph : null;
}
