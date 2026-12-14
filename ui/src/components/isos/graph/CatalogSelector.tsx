import React, { useMemo, useRef, useState } from 'react';
import { type Language } from '@/types';
import {
  type NodeOptions,
  type SettingOptionGroup,
  type NodeGraph,
  type NodeTypeCatalog,
} from '@/services/isos/node-graph';
import { graphNodes, type GraphNode } from './node-graph-edits';
import { nodeExtensionError } from './node-extensions';

export function settingOptionGroup(
  options: NodeOptions | null,
  nodePath: string,
  setting: string,
): SettingOptionGroup | undefined {
  return options?.setting_options?.find(
    (group) => group.node_path === nodePath && group.setting === setting,
  );
}

export function unavailableSelections(options: NodeOptions | null): SettingOptionGroup[] {
  return (options?.setting_options || []).filter(
    (group) =>
      group.selected !== null &&
      !group.options.some((option) => option.value === group.selected && option.available),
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

export interface OptionSnapshot {
  draft: string;
  options: NodeOptions;
}

/** Preserve prior owner rows for context; current catalog families replace stale family rows. */
export function displayNodeOptions(
  current: NodeOptions | null,
  previous: NodeOptions | null,
  preview: NodeOptions | null,
): NodeOptions | null {
  if (current) return current;
  if (!preview) return previous;
  return {
    ...(previous || preview),
    setting_options: [
      ...(previous?.setting_options || []).filter((group) => group.setting !== 'adapter.type'),
      ...(preview.setting_options || []),
    ],
  };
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

export function catalogErrorIsStable(
  blocked: boolean,
  draft: string,
  snapshot: OptionSnapshot | null,
  failedDraft: string,
): boolean {
  return blocked && (snapshot?.draft === draft || failedDraft === draft);
}

export function optionResponseIsCurrent(
  requestId: number,
  latestRequestId: number,
  requestedDraft: string,
  currentDraft: string,
): boolean {
  return requestId === latestRequestId && requestedDraft === currentDraft;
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

export function catalogSelectionBlocks(
  graphVersion: string | undefined,
  entries: GraphNode[],
  options: NodeOptions | null,
): boolean {
  if (graphVersion !== '0.2.2') return false;
  if (
    entries.some((entry) => {
      if (!entry.definition) return false;
      return !!nodeExtensionError(entry.definition, entry.node.settings);
    })
  )
    return true;
  const selectors = entries.flatMap((entry) =>
    (entry.definition?.settings || [])
      .filter((field) => field.selector)
      .map((field) => ({ entry, field })),
  );
  if (selectors.some(({ field }) => field.selector?.provider === 'ui')) return true;
  const remote = selectors.filter(({ field }) => field.selector?.provider !== 'ui');
  const adapters = entries.filter((entry) => entry.definition?.lifecycle === 'adapter');
  if (!remote.length && !adapters.length) return !!unavailableSelections(options).length;
  if (!options || unavailableSelections(options).length) return true;
  return (
    remote.some(({ entry, field }) => {
      const group = settingOptionGroup(options, entry.path, field.name);
      const effective = entry.node.settings?.[field.name] ?? field.default;
      if (!group) return true;
      if (field.required && !String(effective ?? '').trim()) return true;
      return (
        field.selector?.provider === 'owner' &&
        effective !== undefined &&
        (typeof effective !== 'string' ||
          !group.options.some((option) => option.value === effective && option.available))
      );
    }) ||
    adapters.some((entry) => {
      const settings = entry.node.adapter?.settings || {};
      const selected: Record<string, unknown> = {
        'adapter.type': entry.node.adapter?.type,
      };
      const registeredDevice =
        typeof entry.node.hardware_id === 'string' && !settings.device_id
          ? settingOptionGroup(options, entry.path, 'adapter.settings.device_id')?.selected
          : undefined;
      for (const group of options.setting_options || []) {
        if (group.node_path === entry.path && group.setting.startsWith('adapter.settings.')) {
          selected[group.setting] =
            group.setting === 'adapter.settings.device_id'
              ? (registeredDevice ?? settings.device_id)
              : settings[group.setting.slice('adapter.settings.'.length)];
        }
      }
      if (
        entry.definition?.kind === 'camera' &&
        entry.node.package &&
        !(registeredDevice ?? settings.device_id)
      )
        return true;
      return Object.entries(selected).some(([name, value]) => {
        const group = settingOptionGroup(options, entry.path, name);
        return (
          !group ||
          typeof value !== 'string' ||
          !value.trim() ||
          !group.options.some((option) => option.value === value && option.available)
        );
      });
    })
  );
}
