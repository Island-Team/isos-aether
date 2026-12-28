import './packages.scss';
import Package from 'lucide-react/icons/package';
import React, { useEffect, useState } from 'react';
import type { Language } from '@/types';
import {
  formatPackagePin,
  getSignedPackageUpdates,
  installedPackageKey,
  installedPackageLabel,
  isUuidInstalledPackage,
  type InstalledPackage,
  type SignedPackageUpdate,
  type SignedPackageUpdateCandidate,
} from '@/services/isos/packages';
import { type GraphPackageSlot, type NodeTypeDefinition } from '@/services/isos/node-graph';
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
        <button
          type="button"
          onClick={onRefresh}
          aria-label={copy.refresh}
          data-tooltip={copy.refresh}
        >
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

const UPDATES_COPY = {
  en: {
    title: 'Signed package updates',
    refresh: 'Refresh update list',
    review: 'Review update',
    loading: 'Checking local signed indices…',
    empty: 'No signed packages to check.',
    error: 'Could not check signed package updates.',
    installed: 'Installed',
    candidate: 'Update',
    profiles: 'Profiles selecting the installed pin',
    status: {
      available: 'Update available',
      current: 'No eligible update',
      index_unavailable: 'Fresh signed index unavailable',
      authority_changed: 'Center authority changed',
      unsupported: 'Package update metadata unavailable',
    },
  },
  cn: {
    title: '签名软件包更新',
    refresh: '刷新更新列表',
    review: '查看更新',
    loading: '正在检查本地签名索引…',
    empty: '没有需要检查的签名软件包。',
    error: '无法检查签名软件包更新。',
    installed: '已安装',
    candidate: '更新',
    profiles: '选择了当前已安装版本的配置方案',
    status: {
      available: '有可用更新',
      current: '没有符合条件的更新',
      index_unavailable: '没有未过期的签名索引',
      authority_changed: '软件包中心授权已变更',
      unsupported: '软件包更新元数据不可用',
    },
  },
} as const;

export function PackageUpdates({
  lang,
  busy,
  onReview,
}: {
  lang: Language;
  busy: boolean;
  onReview: (row: SignedPackageUpdate, candidate: SignedPackageUpdateCandidate) => void;
}): React.ReactElement {
  const copy = UPDATES_COPY[lang];
  const [rows, setRows] = useState<SignedPackageUpdate[]>();
  const [error, setError] = useState(false);
  const [refresh, setRefresh] = useState(0);

  useEffect(() => {
    const reload = () => setRefresh((value) => value + 1);
    window.addEventListener('isosui:packages-changed', reload);
    return () => window.removeEventListener('isosui:packages-changed', reload);
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    setRows(undefined);
    setError(false);
    void getSignedPackageUpdates(controller.signal)
      .then(({ rows: current }) => {
        if (!controller.signal.aborted) setRows(current);
      })
      .catch(() => {
        if (!controller.signal.aborted) setError(true);
      });
    return () => controller.abort();
  }, [refresh]);

  return (
    <section aria-label={copy.title}>
      <h3>{copy.title}</h3>
      {!rows && !error && <p role="status">{copy.loading}</p>}
      {error && <p role="alert">{copy.error}</p>}
      {rows?.length === 0 && <p>{copy.empty}</p>}
      {rows && rows.length > 0 && (
        <ul className="isos-deployment__installed">
          {rows.map((row) => {
            const { candidate } = row;
            return (
              <li
                key={JSON.stringify([
                  row.source,
                  row.key_id,
                  row.uuid_store,
                  row.package_uuid,
                  row.id,
                  row.version,
                ])}
              >
                <strong>{row.id}</strong>
                <code>{row.source}</code>
                {row.uuid_store && row.package_uuid && <code>{row.package_uuid}</code>}
                <span>
                  {copy.installed} · {formatPackagePin(row)}
                </span>
                <span>{copy.status[row.status]}</span>
                {candidate && (
                  <span>
                    {copy.candidate} · {formatPackagePin(candidate)}
                  </span>
                )}
                {row.profiles.length > 0 && (
                  <span>
                    {copy.profiles} · {row.profiles.join(', ')}
                  </span>
                )}
                {candidate &&
                  row.status === 'available' &&
                  (!row.uuid_store || row.package_uuid) && (
                    <button type="button" disabled={busy} onClick={() => onReview(row, candidate)}>
                      {copy.review}
                    </button>
                  )}
              </li>
            );
          })}
        </ul>
      )}
      <button
        type="button"
        disabled={busy || (!rows && !error)}
        onClick={() => setRefresh((value) => value + 1)}
      >
        {copy.refresh}
      </button>
    </section>
  );
}
