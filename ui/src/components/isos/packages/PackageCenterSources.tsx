import './packages.scss';
import { DescriptionFields } from '@/components/ui/StructuredValue';
import React, { useCallback, useEffect, useState } from 'react';
import {
  addPackageCenterSource,
  getPackageCenterSourceSettings,
  removePackageCenterSource,
  type PackageCenterSource,
} from '@/services/isos/packages';
import type { Language } from '@/types';

const COPY = {
  en: {
    title: 'Manage Package Centers',
    loading: 'Loading sources…',
    empty: 'No signed sources configured.',
    id: 'Source ID',
    url: 'Center HTTPS URL',
    key: 'Trusted Ed25519 public key (hex)',
    namespaces: 'Allowed namespaces (comma-separated)',
    disabled: 'Disabled',
    schema: 'Signed index version',
    policy: 'Trust policy',
    add: 'Add source',
    remove: 'Remove source',
    confirm: 'Confirm removal',
    cancel: 'Cancel',
    advanced: 'Advanced source options are available in package-centers.toml.',
  },
  cn: {
    title: '管理软件包中心',
    loading: '正在加载源…',
    empty: '尚未配置签名源。',
    id: '源 ID',
    url: '中心 HTTPS 地址',
    key: '受信任的 Ed25519 公钥（十六进制）',
    namespaces: '允许的命名空间（逗号分隔）',
    disabled: '已禁用',
    schema: '签名索引版本',
    policy: '信任策略',
    add: '添加源',
    remove: '移除源',
    confirm: '确认移除',
    cancel: '取消',
    advanced: '可在 package-centers.toml 中配置高级源选项。',
  },
} as const;

export function PackageCenterSources({
  lang,
  onSources,
}: {
  lang: Language;
  onSources: (enabledSources: string[]) => void;
}): React.ReactElement {
  const copy = COPY[lang];
  const [open, setOpen] = useState(false);
  const [entries, setEntries] = useState<PackageCenterSource[]>();
  const [removing, setRemoving] = useState<string>();
  const [pending, setPending] = useState(false);
  const [error, setError] = useState('');

  const showSources = useCallback(
    (sources: PackageCenterSource[]) => {
      setEntries(sources);
      onSources(sources.filter((entry) => entry.enabled).map((entry) => entry.id));
    },
    [onSources],
  );

  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    void getPackageCenterSourceSettings(controller.signal)
      .then(({ sources }) => {
        if (controller.signal.aborted) return;
        showSources(sources);
      })
      .catch((failure: unknown) => {
        if (!controller.signal.aborted)
          setError(failure instanceof Error ? failure.message : String(failure));
      });
    return () => controller.abort();
  }, [open, showSources]);

  async function update(change: () => Promise<void>): Promise<void> {
    setPending(true);
    setError('');
    try {
      await change();
      const { sources } = await getPackageCenterSourceSettings();
      showSources(sources);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setPending(false);
    }
  }

  return (
    <section aria-label={copy.title}>
      <button
        type="button"
        aria-expanded={open}
        disabled={pending}
        onClick={() => {
          setError('');
          setRemoving(undefined);
          setOpen(!open);
        }}
      >
        {copy.title}
      </button>
      {open && (
        <>
          {error && <p role="alert">{error}</p>}
          {!entries && !error && <p role="status">{copy.loading}</p>}
          {entries && (
            <>
              {entries.length === 0 ? (
                <p>{copy.empty}</p>
              ) : (
                <ul className="isos-deployment__installed">
                  {entries.map((entry) => (
                    <li key={entry.id}>
                      <strong>{entry.id}</strong>
                      <span>{entry.url}</span>
                      {!entry.enabled && <span>{copy.disabled}</span>}
                      <details>
                        <summary>{copy.policy}</summary>
                        <dl>
                          <DescriptionFields
                            fields={[
                              [copy.key, <code>{entry.public_key}</code>],
                              [copy.namespaces, entry.namespaces.join(', ')],
                              [copy.schema, entry.index_schema],
                            ]}
                          />
                        </dl>
                      </details>
                      {removing === entry.id ? (
                        <>
                          <button
                            type="button"
                            className="danger-action"
                            disabled={pending}
                            onClick={() =>
                              void update(async () => {
                                await removePackageCenterSource(entry.id);
                                showSources(entries.filter((source) => source.id !== entry.id));
                                setRemoving(undefined);
                              })
                            }
                          >
                            {copy.confirm}
                          </button>
                          <button
                            type="button"
                            disabled={pending}
                            onClick={() => setRemoving(undefined)}
                          >
                            {copy.cancel}
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          disabled={pending}
                          className="danger-action"
                          aria-label={`${copy.remove} ${entry.id}`}
                          onClick={() => setRemoving(entry.id)}
                        >
                          {copy.remove}
                        </button>
                      )}
                    </li>
                  ))}
                </ul>
              )}
              <form
                className="isos-deployment__package-install"
                onSubmit={(event) => {
                  event.preventDefault();
                  const form = event.currentTarget;
                  const data = new FormData(form);
                  void update(async () => {
                    const entry = await addPackageCenterSource({
                      id: String(data.get('id')).trim(),
                      url: String(data.get('url')).trim(),
                      public_key: String(data.get('public_key')).trim(),
                      namespaces: String(data.get('namespaces'))
                        .split(',')
                        .map((namespace) => namespace.trim())
                        .filter(Boolean),
                      index_schema: 2,
                    });
                    const updated = [...entries, entry].sort((left, right) =>
                      left.id.localeCompare(right.id),
                    );
                    showSources(updated);
                    form.reset();
                  });
                }}
              >
                <label htmlFor="isos-center-id">{copy.id}</label>
                <input
                  id="isos-center-id"
                  name="id"
                  required
                  maxLength={64}
                  pattern="[a-z0-9\-]+"
                />
                <label htmlFor="isos-center-url">{copy.url}</label>
                <input id="isos-center-url" name="url" type="url" required />
                <label htmlFor="isos-center-key">{copy.key}</label>
                <input
                  id="isos-center-key"
                  name="public_key"
                  required
                  maxLength={64}
                  pattern="[a-fA-F0-9]{64}"
                />
                <label htmlFor="isos-center-namespaces">{copy.namespaces}</label>
                <input id="isos-center-namespaces" name="namespaces" required />
                <button type="submit" disabled={pending}>
                  {copy.add}
                </button>
              </form>
              <p>{copy.advanced}</p>
            </>
          )}
        </>
      )}
    </section>
  );
}
