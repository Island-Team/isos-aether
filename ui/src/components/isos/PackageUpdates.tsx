import React, { useEffect, useState } from 'react';
import { getSignedPackageUpdates, type CatalogPin, type SignedPackageUpdate, type SignedPackageUpdateCandidate } from '@/services/isos/node-graph';
import type { Language } from '@/types';

const COPY = {
  en: {
    title: 'Signed package updates', refresh: 'Refresh update list', review: 'Review update',
    loading: 'Checking local signed indices…', empty: 'No signed packages to check.',
    error: 'Could not check signed package updates.', installed: 'Installed', candidate: 'Update',
    profiles: 'Profiles selecting the installed pin',
    status: {
      available: 'Update available', current: 'No eligible update',
      index_unavailable: 'Fresh signed index unavailable', authority_changed: 'Center authority changed',
      unsupported: 'Package update metadata unavailable',
    },
  },
  cn: {
    title: '签名软件包更新', refresh: '刷新更新列表', review: '查看更新',
    loading: '正在检查本地签名索引…', empty: '没有需要检查的签名软件包。',
    error: '无法检查签名软件包更新。', installed: '已安装', candidate: '更新',
    profiles: '选择了当前已安装版本的配置方案',
    status: {
      available: '有可用更新', current: '没有符合条件的更新',
      index_unavailable: '没有未过期的签名索引', authority_changed: '软件包中心授权已变更',
      unsupported: '软件包更新元数据不可用',
    },
  },
} as const;

const pinLabel = ({ id, version }: CatalogPin): string => `${id}@${version}`;

export function PackageUpdates({ lang, busy, onReview }: {
  lang: Language;
  busy: boolean;
  onReview: (row: SignedPackageUpdate, candidate: SignedPackageUpdateCandidate) => void;
}): React.ReactElement {
  const copy = COPY[lang];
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
    void getSignedPackageUpdates(controller.signal).then(({ rows: current }) => {
      if (!controller.signal.aborted) setRows(current);
    }).catch(() => {
      if (!controller.signal.aborted) setError(true);
    });
    return () => controller.abort();
  }, [refresh]);

  return <section aria-label={copy.title}>
    <h3>{copy.title}</h3>
    {!rows && !error && <p role="status">{copy.loading}</p>}
    {error && <p role="alert">{copy.error}</p>}
    {rows?.length === 0 && <p>{copy.empty}</p>}
    {rows && rows.length > 0 && <ul className="isos-home__installed">
      {rows.map((row) => {
        const { candidate } = row;
        return <li key={JSON.stringify([row.source, row.key_id, row.uuid_store, row.package_uuid, row.id, row.version])}>
          <strong>{row.id}</strong><code>{row.source}</code>
          {row.uuid_store && row.package_uuid && <code>{row.package_uuid}</code>}
          <span>{copy.installed} · {pinLabel(row)}</span>
          <span>{copy.status[row.status]}</span>
          {candidate && <span>{copy.candidate} · {pinLabel(candidate)}</span>}
          {row.profiles.length > 0 && <span>{copy.profiles} · {row.profiles.join(', ')}</span>}
          {candidate && row.status === 'available' && (!row.uuid_store || row.package_uuid) &&
            <button type="button" disabled={busy} onClick={() => onReview(row, candidate)}>{copy.review}</button>}
        </li>;
      })}
    </ul>}
    <button type="button" disabled={busy || (!rows && !error)} onClick={() => setRefresh((value) => value + 1)}>{copy.refresh}</button>
  </section>;
}
