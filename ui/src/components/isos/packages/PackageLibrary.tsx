import Package from 'lucide-react/icons/package';
import React, { useState } from 'react';
import type { Language } from '@/types';
import {
  installedPackageKey,
  installedPackageLabel,
  isUuidInstalledPackage,
  type GraphPackageSlot,
  type InstalledPackage,
  type NodeTypeDefinition,
} from '@/services/isos/node-graph';
import { packageAccent, packagePin, TypeTree } from './CatalogBrowser';

export function PackageLibrary({
  installed,
  types,
  graphSlots = [],
  selectedPin,
  selectedType,
  lang,
  onSelectPackage,
  onSelectType,
  onRefresh,
}: {
  installed: InstalledPackage[];
  types: NodeTypeDefinition[];
  graphSlots?: GraphPackageSlot[];
  selectedPin: string;
  selectedType: string;
  lang: Language;
  onSelectPackage: (pin: string) => boolean;
  onSelectType: (key: string) => void;
  onRefresh: () => void;
}): React.ReactElement {
  const [search, setSearch] = useState('');
  const copy =
    lang === 'cn'
      ? {
          search: '搜索软件包',
          refresh: '刷新软件包',
          empty: '没有已安装的软件包。',
          noMatch: '没有匹配的软件包。',
        }
      : {
          search: 'Search packages',
          refresh: 'Refresh packages',
          empty: 'No installed packages.',
          noMatch: 'No matching packages.',
        };
  const visible = [...installed]
    .sort((a, b) => installedPackageLabel(a).localeCompare(installedPackageLabel(b)))
    .filter((entry) =>
      installedPackageLabel(entry).toLowerCase().includes(search.trim().toLowerCase()),
    );
  return (
    <div className="node-package-library">
      <div className="node-package-library__header">
        <label>
          {copy.search}
          <input type="search" value={search} onChange={(event) => setSearch(event.target.value)} />
        </label>
        <button type="button" onClick={onRefresh} aria-label={copy.refresh} title={copy.refresh}>
          ↻
        </button>
      </div>
      {!visible.length && <p>{installed.length ? copy.noMatch : copy.empty}</p>}
      {visible.map((entry) => {
        const pin = installedPackageKey(entry);
        const label = installedPackageLabel(entry);
        // A combined catalog contains name/version keys. It cannot attribute a
        // type to a UUID receipt, or to a named lookalike of the bound slot.
        const uuidScoped =
          isUuidInstalledPackage(entry) ||
          graphSlots.some(
            (slot) => slot.binding && slot.id === entry.id && slot.version === entry.version,
          );
        const ownTypes = uuidScoped
          ? []
          : types.filter(
              (type) => packagePin(type) === pin && type.implementation?.kind !== 'managed_process',
            );
        return (
          <details
            key={pin}
            className="node-package-library__entry"
            open={search ? true : undefined}
            style={{ '--package-accent': packageAccent(pin) } as React.CSSProperties}
          >
            <summary
              aria-current={selectedPin === pin ? 'true' : undefined}
              onClick={() => onSelectPackage(pin)}
            >
              <Package className="explorer-folder-icon" aria-hidden="true" />
              {label}
            </summary>
            {uuidScoped ? (
              <p>
                {lang === 'cn'
                  ? '请在已绑定图的节点目录中查看其类型。'
                  : 'View types in the catalog for the bound graph.'}
              </p>
            ) : (
              <TypeTree
                types={ownTypes}
                value={selectedType}
                lang={lang}
                onChange={(key) => {
                  if (onSelectPackage(pin)) onSelectType(key);
                }}
                packageScoped
              />
            )}
          </details>
        );
      })}
    </div>
  );
}
