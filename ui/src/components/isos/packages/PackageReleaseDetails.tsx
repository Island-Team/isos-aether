import React, { useId } from 'react';
import type { CatalogHostAvailability, CatalogPin, CatalogReleaseDetails } from '@/services/isos/node-graph';
import type { Language } from '@/types';

const COPY = {
  en: {
    choose: 'Use this release', dependencies: 'Dependencies', platforms: 'Platforms',
    capabilities: 'Required owner capabilities', nodes: 'Nodes', types: 'Payload types',
    history: 'Release history', repository: 'GitHub repository', notes: 'Release notes',
    publisher: 'Publisher', installed: 'Installed', compatible: 'Host asset available',
    version: 'Requires a different IsOS version', noAsset: 'No matching host asset',
    unknown: 'Host availability unknown', unsupported: 'Release metadata is unsupported', incompatible: 'Host incompatible',
  },
  cn: {
    choose: '选择此发行版', dependencies: '依赖项', platforms: '平台',
    capabilities: '所需归属方能力', nodes: '节点', types: '载荷类型',
    history: '发行历史', repository: 'GitHub 仓库', notes: '发行说明',
    publisher: '发布者', installed: '已安装', compatible: '有适用的主机构件',
    version: '需要其他 IsOS 版本', noAsset: '没有适用的主机构件',
    unknown: '主机可用性未知', unsupported: '不支持此发行版的元数据', incompatible: '与主机不兼容',
  },
} as const;

export function packageAvailabilityLabel(lang: Language, value?: CatalogHostAvailability): string | undefined {
  const copy = COPY[lang];
  switch (value?.state) {
    case 'compatible': return copy.compatible;
    case 'unknown': return value.reason === 'unsupported_release_metadata' ? copy.unsupported : copy.unknown;
    case 'incompatible':
      if (value.reason === 'incompatible_isos_version') return copy.version;
      if (value.reason === 'no_matching_asset') return copy.noAsset;
      return copy.incompatible;
    default: return undefined;
  }
}

function githubLink(value: unknown, notes: boolean): string | undefined {
  if (typeof value !== 'string') return undefined;
  try {
    const url = new URL(value);
    if (url.protocol !== 'https:' || url.hostname !== 'github.com'
        || url.port || url.username || url.password || url.search || url.hash) return undefined;
    const path = notes ? /^\/[^/]+\/[^/]+\/releases\/tag\/[^/]+\/?$/ : /^\/[^/]+\/[^/]+\/?$/;
    return path.test(url.pathname) ? url.href : undefined;
  } catch {
    return undefined;
  }
}

function labels<T>(items: readonly T[] | undefined, format: (item: T) => string | undefined): string[] {
  if (!Array.isArray(items)) return [];
  return [...new Set(items.map(format).filter((value): value is string => typeof value === 'string' && value.length > 0))];
}

function pinLabel(pin: CatalogPin): string { return `${pin.id}@${pin.version}`; }

export function PackageReleaseDetails({ details, lang, center, installed, pending, canUse, onChoose, onInspect }: {
  details: CatalogReleaseDetails;
  lang: Language;
  center: string;
  installed: string[];
  pending: boolean;
  canUse: boolean;
  onChoose: () => void;
  onInspect: (pin: CatalogPin) => void;
}): React.ReactElement {
  const copy = COPY[lang];
  const historyId = useId();
  const { release, discovery, versions } = details;
  const availability = packageAvailabilityLabel(lang, discovery?.availability ?? release.availability);
  const assets = labels(release.assets, (asset) => {
    if (typeof asset?.os !== 'string' || typeof asset.arch !== 'string') return undefined;
    return [`${asset.os}/${asset.arch}`, asset.libc, asset.gpu, asset.ros]
      .filter((value) => typeof value === 'string' && value).join(' · ');
  });
  const dependencies = labels(release.dependencies, (dependency) => {
    if (typeof dependency?.id !== 'string' || typeof dependency.version !== 'string') return undefined;
    const pin = pinLabel(dependency);
    return typeof dependency.uuid === 'string' ? `${pin} (${dependency.uuid})` : pin;
  });
  const capabilities = labels(release.compatibility?.required_owner_capabilities, (capability) => (
    typeof capability?.owner === 'string' && typeof capability.capability === 'string'
      ? `${capability.owner} · ${capability.capability}` : undefined
  ));
  const nodes = labels(release.node_contributions?.node_types, (node) => node?.id);
  const types = labels(release.node_contributions?.data_types, (type) => {
    if (typeof type?.id !== 'string') return undefined;
    return typeof type.version === 'string' && type.version && !type.id.includes('@')
      ? `${type.id}@v${type.version}` : type.id;
  });
  const repository = center ? githubLink(release.source_url, false) : undefined;
  const notes = center ? githubLink(release.release_url, true) : undefined;
  const current = pinLabel(release);
  const history = new Map<string, CatalogPin>();
  if (Array.isArray(versions)) {
    for (const pin of versions) {
      if (typeof pin?.id === 'string' && typeof pin.version === 'string') history.set(pinLabel(pin), pin);
    }
  }
  history.set(current, release);

  return <div className="isos-home__link-preview">
    <strong>{current}</strong>
    {typeof release.description === 'string' && release.description && <p>{release.description}</p>}
    {discovery?.publisher && <p>{copy.publisher} · {discovery.publisher} · {center}</p>}
    {installed.length > 0 && <p>{copy.installed} · {installed.join(', ')}</p>}
    {availability && <p>{availability}</p>}
    {assets.length > 0 && <p>{copy.platforms} · {assets.join(', ')}</p>}
    {dependencies.length > 0 && <p>{copy.dependencies} · {dependencies.join(', ')}</p>}
    {center && capabilities.length > 0 && <p>{copy.capabilities} · {capabilities.join(', ')}</p>}
    {center && nodes.length > 0 && <p>{copy.nodes} · {nodes.join(', ')}</p>}
    {center && types.length > 0 && <p>{copy.types} · {types.join(', ')}</p>}
    {history.size > 1 && <p className="isos-discovery__history">
      <label htmlFor={historyId}>{copy.history}</label>
      <select id={historyId} value={current} disabled={pending} onChange={(event) => {
        const selected = history.get(event.target.value);
        if (selected) onInspect(selected);
      }}>
        {Array.from(history.keys(), (option) => <option key={option} value={option}>{option}</option>)}
      </select>
    </p>}
    {repository && <p><a href={repository} target="_blank" rel="noopener noreferrer">{copy.repository}</a></p>}
    {notes && <p><a href={notes} target="_blank" rel="noopener noreferrer">{copy.notes}</a></p>}
    <button type="button" disabled={pending || !canUse} onClick={onChoose}>{copy.choose}</button>
  </div>;
}
