import './packages.scss';
import { ToggleButton } from '@/components/ui/ToggleButton';
import React, { useCallback, useEffect, useId, useRef, useState } from 'react';
import {
  formatPackagePin,
  getCatalogIndexRelease,
  getCatalogRelease,
  getPackageCatalogSources,
  refreshAllPackageCatalogIndices,
  refreshPackageCatalogIndex,
  searchPackageCatalog,
  searchPackageCatalogIndex,
  type CatalogContribution,
  type CatalogFilters,
  type CatalogHostAvailability,
  type CatalogOwner,
  type CatalogPin,
  type CatalogReleaseDetails,
  type InstalledPackage,
  type PackageCatalogIndex,
  type PackageCatalogPage,
  type PackageIndexRefreshOutcome,
} from '@/services/isos/packages';
import type { Language } from '@/types';
import { PackageCenterSources } from './PackageCenterSources';

const OWNERS: CatalogOwner[] = ['isos', 'ei', 'eos'];
const CONTRIBUTIONS: CatalogContribution[] = ['node', 'type', 'service', 'adapter', 'graph'];

const COPY = {
  en: {
    title: 'Discover packages',
    query: 'Package name or ID',
    search: 'Search',
    busy: 'Loading…',
    empty: 'No packages found.',
    next: 'Next page',
    previous: 'Previous page',
    details: 'Release details',
    signedQuery: 'Package, publisher or type',
    filters: 'Filter signed releases',
    owner: 'Owner',
    contribution: 'Contribution',
    any: 'Any',
    compatible: 'Matching host only',
    contributions: {
      node: 'Node',
      type: 'Payload type',
      service: 'Service',
      adapter: 'Adapter',
      graph: 'Graph',
    },
    publisher: 'Publisher',
    installed: 'Installed',
    source: 'Package Center',
    live: 'Official live catalog',
    refresh: 'Refresh signed index',
    refreshAll: 'Refresh all signed indices',
    refreshResults: 'Signed index refresh results',
    refreshed: 'Refreshed',
    failed: 'Refresh failed',
    revision: 'Revision',
    retainedRevision: 'Retained revision',
    noVerifiedIndex: 'No verified index',
    lastSuccess: 'Last successful refresh',
    stale: 'Showing a cached index. Refresh to check for new releases.',
    expired:
      'The cached index has expired. You can browse it and must refresh before installation.',
    refreshFailed: 'The last index refresh failed.',
  },
  cn: {
    title: '发现软件包',
    query: '软件包名称或 ID',
    search: '搜索',
    busy: '正在加载…',
    empty: '未找到软件包。',
    next: '下一页',
    previous: '上一页',
    details: '发行版详情',
    signedQuery: '软件包、发布者或类型',
    filters: '筛选签名发行版',
    owner: '归属方',
    contribution: '贡献内容',
    any: '不限',
    compatible: '仅匹配当前主机',
    contributions: {
      node: '节点',
      type: '载荷类型',
      service: '服务',
      adapter: '适配器',
      graph: '图',
    },
    publisher: '发布者',
    installed: '已安装',
    source: '软件包中心',
    live: '官方在线目录',
    refresh: '刷新签名索引',
    refreshAll: '刷新所有签名索引',
    refreshResults: '签名索引刷新结果',
    refreshed: '已刷新',
    failed: '刷新失败',
    revision: '修订',
    retainedRevision: '保留修订',
    noVerifiedIndex: '无已验证索引',
    lastSuccess: '上次成功刷新',
    stale: '正在显示缓存索引。刷新后可查看新版本。',
    expired: '缓存索引已过期。仍可浏览，但安装前必须刷新。',
    refreshFailed: '上次索引刷新失败。',
  },
} as const;

function expired(index?: PackageCatalogIndex): boolean {
  return !!index && (index.expired || index.expires_at * 1000 <= Date.now());
}

type CatalogReceipt = InstalledPackage & { available?: boolean };

function installedVersions(
  receipts: readonly CatalogReceipt[],
  source: string,
  id: string,
): string[] {
  if (!source) return [];
  return [
    ...new Set(
      receipts
        .filter(
          (receipt) =>
            receipt.id === id && receipt.center?.source === source && receipt.available !== false,
        )
        .map((receipt) => receipt.version),
    ),
  ].sort();
}

export function PackageDiscovery({
  lang,
  installed = [],
  onSelect,
}: {
  lang: Language;
  installed?: readonly CatalogReceipt[];
  onSelect: (id: string, version: string, center?: string) => void;
}): React.ReactElement {
  const copy = COPY[lang];
  const [input, setInput] = useState('');
  const [sources, setSources] = useState<string[]>([]);
  const [source, setSource] = useState('');
  const [filters, setFilters] = useState<CatalogFilters>({});
  const [search, setSearch] = useState<{
    query: string;
    offset: number;
    page: PackageCatalogPage;
    filters?: CatalogFilters;
  }>();
  const [release, setRelease] = useState<CatalogReleaseDetails>();
  const [refreshResults, setRefreshResults] = useState<PackageIndexRefreshOutcome[]>([]);
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);
  const request = useRef<AbortController | null>(null);
  const initialSources = useRef<AbortController | null>(null);
  const showSources = useCallback((enabledSources: string[]) => {
    initialSources.current?.abort();
    setSources(enabledSources);
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    initialSources.current = controller;
    void getPackageCatalogSources(controller.signal)
      .then((result) => {
        if (!controller.signal.aborted) setSources(result.sources);
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted) setError(String(error));
      });
    return () => {
      controller.abort();
      request.current?.abort();
    };
  }, []);

  useEffect(() => {
    if (!source || sources.includes(source)) return;
    request.current?.abort();
    setSource('');
    setSearch(undefined);
    setRelease(undefined);
    setError('');
    setPending(false);
  }, [source, sources]);

  async function load<T>(
    fetcher: (signal: AbortSignal) => Promise<T>,
    onLoaded: (result: T) => void,
  ): Promise<void> {
    request.current?.abort();
    const controller = new AbortController();
    request.current = controller;
    setError('');
    setPending(true);
    try {
      const result = await fetcher(controller.signal);
      if (!controller.signal.aborted) onLoaded(result);
    } catch (failure) {
      if (!controller.signal.aborted)
        setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      if (!controller.signal.aborted) setPending(false);
    }
  }

  function find(query: string, offset: number, applied?: CatalogFilters): Promise<void> {
    setRelease(undefined);
    return load(
      (signal) =>
        source
          ? searchPackageCatalogIndex(source, query, offset, signal, true, applied)
          : searchPackageCatalog(query, offset, signal),
      (page) => setSearch({ query, offset, page, filters: applied }),
    );
  }

  function refresh(): Promise<void> {
    const query = search?.query ?? input.trim();
    const applied = search?.filters ?? filters;
    return load(
      async (signal) => {
        await refreshPackageCatalogIndex(source, signal);
        return searchPackageCatalogIndex(source, query, 0, signal, false, applied);
      },
      (page) => {
        setRefreshResults((previous) => previous.filter((result) => result.source !== source));
        setRelease(undefined);
        setSearch({ query, offset: 0, page, filters: applied });
      },
    );
  }

  function refreshAll(): Promise<void> {
    const query = search?.query ?? input.trim();
    const applied = search?.filters ?? filters;
    return load(
      async (signal) => {
        const result = await refreshAllPackageCatalogIndices(signal);
        if (signal.aborted) return;
        setRefreshResults(result.sources);
        if (!source) return;
        const selected = result.sources.find((entry) => entry.source === source);
        if (!selected?.index) {
          setRelease(undefined);
          setSearch(undefined);
          return;
        }
        const verified = selected.index;
        if (selected.status === 'refreshed' || (index && index.revision !== verified.revision)) {
          setRelease(undefined);
          setSearch(undefined);
          return searchPackageCatalogIndex(source, query, 0, signal, false, applied);
        }
        setSearch(
          (previous) => previous && { ...previous, page: { ...previous.page, index: verified } },
        );
        setRelease((previous) => previous && { ...previous, index: verified });
      },
      (page) => {
        if (!page) return;
        setRelease(undefined);
        setSearch({ query, offset: 0, page, filters: applied });
      },
    );
  }

  function inspect(pin: CatalogPin): void {
    void load<CatalogReleaseDetails>(
      async (signal) =>
        source
          ? getCatalogIndexRelease(source, pin.id, pin.version, signal)
          : { release: await getCatalogRelease(pin.id, pin.version, signal) },
      setRelease,
    );
  }

  const nextOffset = search?.page.next_offset ?? null;
  const index = release?.index ?? search?.page.index;
  const displayedAvailability = release?.discovery?.availability ?? release?.release.availability;
  const releaseUnavailable =
    displayedAvailability?.state === 'incompatible' ||
    displayedAvailability?.reason === 'unsupported_release_metadata';
  const isExpired = expired(index);
  const showRefreshFailure =
    index?.last_attempt_succeeded === false &&
    !refreshResults.some((entry) => entry.source === source && entry.status === 'failed');

  return (
    <section aria-label={copy.title}>
      <h3>{copy.title}</h3>
      <form
        className="isos-deployment__package-install"
        onSubmit={(event) => {
          event.preventDefault();
          void find(input.trim(), 0, source ? filters : undefined);
        }}
      >
        {sources.length > 0 && (
          <>
            <label htmlFor="isos-discover-center">{copy.source}</label>
            <select
              id="isos-discover-center"
              value={source}
              onChange={(event) => {
                request.current?.abort();
                setSource(event.target.value);
                setSearch(undefined);
                setRelease(undefined);
                setError('');
                setPending(false);
              }}
            >
              <option value="">{copy.live}</option>
              {sources.map((id) => (
                <option key={id} value={id}>
                  {id}
                </option>
              ))}
            </select>
          </>
        )}
        {source && (
          <fieldset className="isos-discovery__filters">
            <legend>{copy.filters}</legend>
            <label>
              {copy.owner}
              <select
                value={filters.owner ?? ''}
                onChange={(event) => {
                  const owner = OWNERS.find((value) => value === event.target.value);
                  setFilters((previous) => ({ ...previous, owner }));
                }}
              >
                <option value="">{copy.any}</option>
                {OWNERS.map((owner) => (
                  <option key={owner} value={owner}>
                    {owner.toUpperCase()}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {copy.contribution}
              <select
                value={filters.contribution ?? ''}
                onChange={(event) => {
                  const contribution = CONTRIBUTIONS.find((value) => value === event.target.value);
                  setFilters((previous) => ({ ...previous, contribution }));
                }}
              >
                <option value="">{copy.any}</option>
                {CONTRIBUTIONS.map((item) => (
                  <option key={item} value={item}>
                    {copy.contributions[item]}
                  </option>
                ))}
              </select>
            </label>
            <ToggleButton
              label={copy.compatible}
              checked={filters.compatible_only ?? false}
              onChange={(compatible_only) =>
                setFilters((previous) => ({ ...previous, compatible_only }))
              }
            />
          </fieldset>
        )}
        <label htmlFor="isos-discover-query">{source ? copy.signedQuery : copy.query}</label>
        <div>
          <input
            id="isos-discover-query"
            type="search"
            maxLength={100}
            value={input}
            onChange={(event) => setInput(event.target.value)}
          />
          <button type="submit" disabled={pending}>
            {copy.search}
          </button>
          {source && (
            <button type="button" disabled={pending} onClick={() => void refresh()}>
              {copy.refresh}
            </button>
          )}
          {sources.length > 0 && (
            <button type="button" disabled={pending} onClick={() => void refreshAll()}>
              {copy.refreshAll}
            </button>
          )}
        </div>
      </form>
      <PackageCenterSources lang={lang} onSources={showSources} />
      {pending && <p role="status">{copy.busy}</p>}
      {error && <p role="alert">{error}</p>}
      <div aria-live="polite">
        {refreshResults.length > 0 && (
          <ul aria-label={copy.refreshResults} className="isos-deployment__installed">
            {refreshResults.map(({ source: id, status, index: verified }) => {
              const failed = status === 'failed';
              const lastSuccess =
                failed && verified?.last_success_at != null
                  ? new Date(verified.last_success_at * 1000)
                  : undefined;
              return (
                <li key={id}>
                  <strong>{id}</strong>
                  <span>{failed ? copy.failed : copy.refreshed}</span>
                  <span>
                    {verified
                      ? `${failed ? copy.retainedRevision : copy.revision} ${verified.revision}`
                      : copy.noVerifiedIndex}
                  </span>
                  {lastSuccess && Number.isFinite(lastSuccess.valueOf()) && (
                    <span>
                      {copy.lastSuccess}{' '}
                      <time dateTime={lastSuccess.toISOString()}>
                        {lastSuccess.toLocaleString(lang === 'cn' ? 'zh-CN' : 'en')}
                      </time>
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>
      {index && (isExpired || index.stale || showRefreshFailure) && (
        <p role="status">
          {isExpired ? copy.expired : index.stale ? copy.stale : ''}
          {showRefreshFailure ? ` ${copy.refreshFailed}` : ''}
        </p>
      )}
      {search && (
        <>
          {search.page.items.length === 0 ? (
            <p>{copy.empty}</p>
          ) : (
            <ul className="isos-deployment__installed">
              {search.page.items.map((entry) => {
                const versions = installedVersions(installed, source, entry.id);
                const availability = packageAvailabilityLabel(lang, entry.availability);
                return (
                  <li key={formatPackagePin(entry)}>
                    <strong>{entry.id}</strong>
                    <code>{entry.version}</code>
                    {entry.publisher && (
                      <span>
                        {copy.publisher} · {entry.publisher} · {source}
                      </span>
                    )}
                    {entry.owners?.length ? (
                      <span>{entry.owners.map((owner) => owner.toUpperCase()).join(', ')}</span>
                    ) : null}
                    {entry.contributions?.length ? (
                      <span>
                        {entry.contributions.map((item) => copy.contributions[item]).join(', ')}
                      </span>
                    ) : null}
                    {versions.length > 0 && (
                      <span>
                        {copy.installed} · {versions.join(', ')}
                      </span>
                    )}
                    {availability && <span>{availability}</span>}
                    {entry.description && <span>{entry.description}</span>}
                    <button
                      type="button"
                      disabled={pending}
                      onClick={() => {
                        setRelease(undefined);
                        inspect(entry);
                      }}
                    >
                      {copy.details}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          {search.offset > 0 && (
            <button
              type="button"
              disabled={pending}
              onClick={() =>
                void find(search.query, Math.max(0, search.offset - 20), search.filters)
              }
            >
              {copy.previous}
            </button>
          )}
          {nextOffset !== null && (
            <button
              type="button"
              disabled={pending}
              onClick={() => void find(search.query, nextOffset, search.filters)}
            >
              {copy.next}
            </button>
          )}
        </>
      )}
      {release && (
        <PackageReleaseDetails
          details={release}
          lang={lang}
          center={source}
          pending={pending}
          installed={installedVersions(installed, source, release.release.id)}
          canUse={!isExpired && !releaseUnavailable}
          onInspect={inspect}
          onChoose={() => {
            if (expired(index)) {
              setError(copy.expired);
              return;
            }
            if (releaseUnavailable) return;
            const { id, version } = release.release;
            if (source) onSelect(id, version, source);
            else onSelect(id, version);
          }}
        />
      )}
    </section>
  );
}

const RELEASE_COPY = {
  en: {
    choose: 'Use this release',
    dependencies: 'Dependencies',
    platforms: 'Platforms',
    capabilities: 'Required owner capabilities',
    nodes: 'Nodes',
    types: 'Payload types',
    history: 'Release history',
    repository: 'GitHub repository',
    notes: 'Release notes',
    publisher: 'Publisher',
    installed: 'Installed',
    compatible: 'Host asset available',
    version: 'Requires a different IsOS version',
    noAsset: 'No matching host asset',
    pythonVersion: 'Requires a different Python version',
    systemProfile: 'Requires a different system profile',
    pythonVersions: 'Supported Python versions',
    testedPython: 'Tested Python versions',
    systemProfiles: 'Supported system profiles',
    unknown: 'Host availability unknown',
    unsupported: 'Release metadata is unsupported',
    incompatible: 'Host incompatible',
  },
  cn: {
    choose: '选择此发行版',
    dependencies: '依赖项',
    platforms: '平台',
    capabilities: '所需归属方能力',
    nodes: '节点',
    types: '载荷类型',
    history: '发行历史',
    repository: 'GitHub 仓库',
    notes: '发行说明',
    publisher: '发布者',
    installed: '已安装',
    compatible: '有适用的主机构件',
    version: '需要其他 IsOS 版本',
    noAsset: '没有适用的主机构件',
    pythonVersion: '需要其他 Python 版本',
    systemProfile: '需要其他系统配置',
    pythonVersions: '支持的 Python 版本',
    testedPython: '已测试的 Python 版本',
    systemProfiles: '支持的系统配置',
    unknown: '主机可用性未知',
    unsupported: '不支持此发行版的元数据',
    incompatible: '与主机不兼容',
  },
} as const;

function packageAvailabilityLabel(
  lang: Language,
  value?: CatalogHostAvailability,
): string | undefined {
  const copy = RELEASE_COPY[lang];
  switch (value?.state) {
    case 'compatible':
      return copy.compatible;
    case 'unknown':
      return value.reason === 'unsupported_release_metadata' ? copy.unsupported : copy.unknown;
    case 'incompatible':
      if (value.reason === 'incompatible_isos_version') return copy.version;
      if (value.reason === 'no_matching_asset') return copy.noAsset;
      if (value.reason === 'incompatible_python_version') return copy.pythonVersion;
      if (value.reason === 'incompatible_system_profile') return copy.systemProfile;
      return copy.incompatible;
    default:
      return undefined;
  }
}

function githubLink(value: unknown, notes: boolean): string | undefined {
  if (typeof value !== 'string') return undefined;
  try {
    const url = new URL(value);
    if (
      url.protocol !== 'https:' ||
      url.hostname !== 'github.com' ||
      url.port ||
      url.username ||
      url.password ||
      url.search ||
      url.hash
    )
      return undefined;
    const path = notes ? /^\/[^/]+\/[^/]+\/releases\/tag\/[^/]+\/?$/ : /^\/[^/]+\/[^/]+\/?$/;
    return path.test(url.pathname) ? url.href : undefined;
  } catch {
    return undefined;
  }
}

function labels<T>(
  items: readonly T[] | undefined,
  format: (item: T) => string | undefined,
): string[] {
  if (!Array.isArray(items)) return [];
  return [
    ...new Set(
      items
        .map(format)
        .filter((value): value is string => typeof value === 'string' && value.length > 0),
    ),
  ];
}

function PackageReleaseDetails({
  details,
  lang,
  center,
  installed,
  pending,
  canUse,
  onChoose,
  onInspect,
}: {
  details: CatalogReleaseDetails;
  lang: Language;
  center: string;
  installed: string[];
  pending: boolean;
  canUse: boolean;
  onChoose: () => void;
  onInspect: (pin: CatalogPin) => void;
}): React.ReactElement {
  const copy = RELEASE_COPY[lang];
  const historyId = useId();
  const { release, discovery, versions } = details;
  const availability = packageAvailabilityLabel(
    lang,
    discovery?.availability ?? release.availability,
  );
  const assets = labels(release.assets, (asset) => {
    if (typeof asset?.os !== 'string' || typeof asset.arch !== 'string') return undefined;
    return [`${asset.os}/${asset.arch}`, asset.libc, asset.gpu, asset.ros]
      .filter((value) => typeof value === 'string' && value)
      .join(' · ');
  });
  const dependencies = labels(release.dependencies, (dependency) => {
    if (typeof dependency?.id !== 'string' || typeof dependency.version !== 'string')
      return undefined;
    const pin = formatPackagePin(dependency);
    return typeof dependency.uuid === 'string' ? `${pin} (${dependency.uuid})` : pin;
  });
  const capabilities = labels(release.compatibility?.required_owner_capabilities, (capability) =>
    typeof capability?.owner === 'string' && typeof capability.capability === 'string'
      ? `${capability.owner} · ${capability.capability}`
      : undefined,
  );
  const nodes = labels(release.node_contributions?.node_types, (node) => node?.id);
  const types = labels(release.node_contributions?.data_types, (type) => {
    if (typeof type?.id !== 'string') return undefined;
    return typeof type.version === 'string' && type.version && !type.id.includes('@')
      ? `${type.id}@v${type.version}`
      : type.id;
  });
  const repository = center ? githubLink(release.source_url, false) : undefined;
  const notes = center ? githubLink(release.release_url, true) : undefined;
  const current = formatPackagePin(release);
  const history = new Map<string, CatalogPin>();
  if (Array.isArray(versions)) {
    for (const pin of versions) {
      if (typeof pin?.id === 'string' && typeof pin.version === 'string')
        history.set(formatPackagePin(pin), pin);
    }
  }
  history.set(current, release);

  const properties: [string, string[]][] = [
    [copy.platforms, assets],
    [copy.pythonVersions, labels(release.compatibility?.python_versions, (version) => version)],
    [
      copy.testedPython,
      labels(release.compatibility?.python_tested_versions, (version) => version),
    ],
    [copy.systemProfiles, labels(release.compatibility?.system_profiles, (profile) => profile)],
    [copy.dependencies, dependencies],
  ];
  if (center)
    properties.push([copy.capabilities, capabilities], [copy.nodes, nodes], [copy.types, types]);

  return (
    <div className="isos-deployment__link-preview">
      <strong>{current}</strong>
      {typeof release.description === 'string' && release.description && (
        <p>{release.description}</p>
      )}
      {discovery?.publisher && (
        <p>
          {copy.publisher} · {discovery.publisher} · {center}
        </p>
      )}
      {installed.length > 0 && (
        <p>
          {copy.installed} · {installed.join(', ')}
        </p>
      )}
      {availability && <p>{availability}</p>}
      {properties.map(([label, values]) =>
        values.length > 0 ? (
          <p key={label}>
            {label} · {values.join(', ')}
          </p>
        ) : null,
      )}
      {history.size > 1 && (
        <p className="isos-discovery__history">
          <label htmlFor={historyId}>{copy.history}</label>
          <select
            id={historyId}
            value={current}
            disabled={pending}
            onChange={(event) => {
              const selected = history.get(event.target.value);
              if (selected) onInspect(selected);
            }}
          >
            {Array.from(history.keys(), (option) => (
              <option key={option} value={option}>
                {option}
              </option>
            ))}
          </select>
        </p>
      )}
      {repository && (
        <p>
          <a href={repository} target="_blank" rel="noopener noreferrer">
            {copy.repository}
          </a>
        </p>
      )}
      {notes && (
        <p>
          <a href={notes} target="_blank" rel="noopener noreferrer">
            {copy.notes}
          </a>
        </p>
      )}
      <button type="button" disabled={pending || !canUse} onClick={onChoose}>
        {copy.choose}
      </button>
    </div>
  );
}
