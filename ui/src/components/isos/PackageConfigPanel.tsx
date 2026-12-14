import { ToggleButton } from '@/components/ui/ToggleButton';
import { ControlInput } from '@/components/ui/ControlInput';
import React, { useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  checkPackageConfig,
  getPackageCheckHistory,
  getPackageCheckStatus,
  getPackageConfig,
  putPackageConfig,
  validatePackageConfig,
  type PackageCheckHistoryEntry,
  type PackageConfigDocument,
  type PackageConfigField,
  type PackageConfigCheckStatus,
  type PackageConfigValidation,
  type PackageCheckSelection,
} from '@/services/isos/node-graph';
import type { Language } from '@/types';

type Values = Record<string, unknown>;

function sectionValues(values: Values, path: string): Values {
  let current: unknown = values;
  for (const part of path.split('.')) {
    if (!current || typeof current !== 'object' || Array.isArray(current)) return {};
    current = (current as Values)[part];
  }
  return current && typeof current === 'object' && !Array.isArray(current)
    ? (current as Values)
    : {};
}

function withField(values: Values, path: string, field: string, value: unknown): Values {
  const next = structuredClone(values);
  let section: Values = next;
  for (const part of path.split('.')) {
    const current = section[part];
    if (!current || typeof current !== 'object' || Array.isArray(current)) section[part] = {};
    section = section[part] as Values;
  }
  if (value === undefined) delete section[field];
  else section[field] = value;
  return next;
}

function fieldPath(section: string, field: string): string {
  return `/${section.split('.').join('/')}/${field}`;
}

function parsedFieldValue(field: PackageConfigField, raw: string): unknown {
  if (!raw && field.type !== 'boolean') return undefined;
  if (field.type === 'integer') return raw === '' ? undefined : Number(raw);
  if (field.type === 'boolean') return raw === '' ? undefined : raw === 'true';
  return raw;
}

const historyCopy = {
  cn: {
    label: '检查历史',
    loading: '正在读取检查历史…',
    unavailable: '无法读取检查历史。',
    empty: '暂无检查记录。',
    scope: { draft: '草稿', selection: '节点图选择' },
    state: { passed: '已通过', rejected: '未通过', failed: '检查失败', skipped: '已跳过' },
    notDeclared: '软件包未声明检查程序。',
    staticInvalid: '静态配置验证未通过。',
    correlation: '操作 ID',
  },
  en: {
    label: 'Check history',
    loading: 'Loading check history…',
    unavailable: 'Check history is unavailable.',
    empty: 'No checks recorded.',
    scope: { draft: 'Draft', selection: 'Graph selection' },
    state: { passed: 'Passed', rejected: 'Rejected', failed: 'Check failed', skipped: 'Skipped' },
    notDeclared: 'The package does not declare a checker.',
    staticInvalid: 'Static configuration validation failed.',
    correlation: 'Operation ID',
  },
} as const;

const checkFailureCopy = new Map<string, Record<Language, string>>([
  ['package_check_timeout', { en: 'The package checker timed out.', cn: '软件包检查程序超时。' }],
  [
    'package_check_invalid_reply',
    { en: 'The package checker returned an invalid result.', cn: '软件包检查程序返回了无效结果。' },
  ],
  [
    'package_check_process_failed',
    {
      en: 'The package checker or its sandbox exited with an error.',
      cn: '软件包检查程序或其沙箱异常退出。',
    },
  ],
  [
    'package_check_unavailable',
    {
      en: 'IsOS could not prepare or start the package checker.',
      cn: 'IsOS 无法准备或启动软件包检查程序。',
    },
  ],
]);

function checkFailureMessage(reason: string | undefined, lang: Language): string {
  const fallback = {
    en: 'Could not complete the package configuration check.',
    cn: '无法完成软件包配置检查。',
  };
  return (checkFailureCopy.get(reason ?? '') ?? fallback)[lang];
}

type HistoryState =
  | { phase: 'loading' | 'unavailable' }
  | { phase: 'loaded'; entries: PackageCheckHistoryEntry[] };

function CheckHistory({
  id,
  selector,
  version,
  refresh,
  lang,
}: {
  id: string;
  selector: string;
  version: string;
  refresh: number;
  lang: Language;
}): React.ReactElement {
  const copy = historyCopy[lang];
  const [history, setHistory] = useState<HistoryState>({ phase: 'loading' });
  useEffect(() => {
    const controller = new AbortController();
    setHistory({ phase: 'loading' });
    void getPackageCheckHistory(selector, version, controller.signal)
      .then(({ entries }) => {
        if (!controller.signal.aborted) setHistory({ phase: 'loaded', entries });
      })
      .catch(() => {
        if (!controller.signal.aborted) setHistory({ phase: 'unavailable' });
      });
    return () => controller.abort();
  }, [selector, version, refresh]);

  return (
    <div
      id={id}
      className="isos-package-config__history"
      role="region"
      aria-label={copy.label}
      tabIndex={0}
    >
      {history.phase !== 'loaded' ? (
        <p role="status">{copy[history.phase]}</p>
      ) : history.entries.length === 0 ? (
        <p>{copy.empty}</p>
      ) : (
        <ol>
          {history.entries.map((entry, index) => {
            const note =
              entry.state === 'failed'
                ? checkFailureMessage(entry.reason, lang)
                : (entry.message ??
                  (entry.reason === 'not_declared'
                    ? copy.notDeclared
                    : entry.reason === 'static_invalid'
                      ? copy.staticInvalid
                      : undefined));
            return (
              <li key={entry.correlation_id ?? `${entry.timestamp}-${index}`}>
                <time dateTime={entry.timestamp}>{entry.timestamp}</time> ·{' '}
                {copy.scope[entry.scope]} · {copy.state[entry.state]}
                {note && <p>{note}</p>}
                {entry.correlation_id && (
                  <small>
                    {copy.correlation} <code>{entry.correlation_id}</code>
                  </small>
                )}
              </li>
            );
          })}
        </ol>
      )}
    </div>
  );
}

interface Props {
  id: string;
  version: string;
  packageUuid?: string;
  lang: Language;
  selection?: PackageCheckSelection;
  onSaved?: () => void;
  onDirtyChange?: (dirty: boolean) => void;
}
export function PackageConfigPanel({
  id,
  version,
  packageUuid,
  lang,
  selection,
  onSaved,
  onDirtyChange,
}: Props): React.ReactElement {
  const selector = packageUuid ?? id;
  const [document, setDocument] = useState<PackageConfigDocument | null>(null);
  const [values, setValues] = useState<Values>({});
  const [toml, setToml] = useState('');
  const [mode, setMode] = useState<'form' | 'toml'>('form');
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState('');
  const [checking, setChecking] = useState(false);
  const [savedCheck, setSavedCheck] = useState<{
    selectionKey: string;
    status: PackageConfigCheckStatus;
  } | null>(null);
  const [statusRefresh, setStatusRefresh] = useState(0);
  const [historyRefresh, setHistoryRefresh] = useState(0);
  const [historyOpen, setHistoryOpen] = useState(false);
  const historyId = useId();
  const [checkedDraft, setCheckedDraft] = useState<object | null>(null);
  const [diagnostics, setDiagnostics] = useState<PackageConfigValidation['diagnostics']>([]);
  const fieldPrefix = useId();
  const checkedUpdate = useRef<object>();
  const selectionKey = selection ? `${selection.graph ?? ''}@${selection.revision}` : '';
  const checkContext = useRef(selectionKey);
  useEffect(() => {
    if (checkContext.current !== selectionKey) {
      checkContext.current = selectionKey;
      setCheckedDraft(null);
      setMessage('');
      setDiagnostics([]);
    }
  }, [selectionKey]);
  const [requestId, setRequestId] = useState(0);
  const copy =
    lang === 'cn'
      ? {
          title: '软件包配置',
          form: '表单',
          raw: 'TOML',
          check: '检查配置',
          checking: '正在检查…',
          checked: '已检查',
          unchecked: '未检查',
          uncheckedDraft: '草稿未检查',
          checkedDraft: '草稿已检查',
          invalid: '配置检查未通过。',
          save: '保存配置',
          reload: '重新加载',
          discard: '当前配置有未保存的修改。继续将丢弃这些修改。',
          loading: '正在读取配置…',
          missing: '此软件包没有可用的配置描述。',
          saved: '配置已保存。重新应用节点图后生效。',
          valid: '配置有效。',
          required: '必填',
          revision: '配置修订',
          path: '本机路径；IsOS 不会自动下载。',
        }
      : {
          title: 'Package configuration',
          form: 'Form',
          raw: 'TOML',
          check: 'Check',
          checking: 'Checking…',
          checked: 'Checked',
          unchecked: 'Unchecked',
          uncheckedDraft: 'Unchecked draft',
          checkedDraft: 'Checked draft',
          invalid: 'Configuration check did not pass.',
          save: 'Save configuration',
          reload: 'Reload',
          discard: 'You have unsaved configuration changes. Continuing will discard them.',
          loading: 'Loading configuration…',
          missing: 'No configuration descriptor is available for this package.',
          saved: 'Configuration saved. Apply the graph to use it.',
          valid: 'Configuration is valid.',
          required: 'required',
          revision: 'Configuration revision',
          path: 'Local path; IsOS does not download it.',
        };
  useEffect(() => {
    let active = true;
    setDocument(null);
    setMessage('');
    setDiagnostics([]);
    void getPackageConfig(selector, version)
      .then((next) => {
        if (!active) return;
        setDocument(next);
        setValues(next.values || {});
        setToml(next.toml);
        setMode('form');
      })
      .catch((error: unknown) => {
        if (active) setMessage(error instanceof Error ? error.message : copy.missing);
      });
    return () => {
      active = false;
    };
  }, [selector, version, requestId]);
  const savedConfigRevision = document?.revision;
  const selectionRevision = selection?.revision;
  const selectionGraph = selection?.graph;
  useEffect(() => {
    setSavedCheck(null);
    if (!selectionRevision || !document) return;
    let active = true;
    void getPackageCheckStatus(selector, version, {
      revision: selectionRevision,
      graph: selectionGraph,
    })
      .then((status) => {
        if (
          active &&
          status.graph_revision === selectionRevision &&
          status.config_revision === savedConfigRevision
        ) {
          setSavedCheck({ selectionKey, status });
        }
      })
      .catch(() => {
        if (active) setSavedCheck(null);
      });
    return () => {
      active = false;
    };
  }, [
    selector,
    version,
    document,
    savedConfigRevision,
    selectionRevision,
    selectionGraph,
    selectionKey,
    statusRefresh,
  ]);
  const update = useMemo(() => (mode === 'form' ? { values } : { toml }), [mode, values, toml]);
  const formDirty =
    document !== null && JSON.stringify(values) !== JSON.stringify(document.values || {});
  const tomlDirty = document !== null && toml !== document.toml;
  useEffect(() => {
    onDirtyChange?.(mode === 'form' ? formDirty : tomlDirty);
  }, [mode, formDirty, tomlDirty, onDirtyChange]);
  const dirty = mode === 'form' ? formDirty : tomlDirty;
  useEffect(() => {
    if (!document || pending || !dirty || checkedUpdate.current === update) return;
    let active = true;
    const timer = window.setTimeout(() => {
      void validatePackageConfig(selector, version, update)
        .then((result) => {
          if (active) setDiagnostics(result.diagnostics);
        })
        .catch((error: unknown) => {
          if (active) setMessage(error instanceof Error ? error.message : String(error));
        });
    }, 300);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [document, pending, dirty, selector, version, requestId, update]);
  const clearFeedback = (): void => {
    setMessage('');
    setDiagnostics([]);
  };
  const editField = (section: string, field: PackageConfigField, value: string): void => {
    clearFeedback();
    setValues((old) => withField(old, section, field.name, parsedFieldValue(field, value)));
  };
  const changeMode = (next: 'form' | 'toml'): void => {
    if (next === mode || !document) return;
    if ((mode === 'form' ? formDirty : tomlDirty) && !window.confirm(copy.discard)) return;
    setValues(document.values || {});
    setToml(document.toml);
    setMode(next);
    setDiagnostics([]);
    setMessage('');
  };
  const reload = (): void => {
    if ((formDirty || tomlDirty) && !window.confirm(copy.discard)) return;
    setRequestId((value) => value + 1);
  };
  const check = async (): Promise<void> => {
    setChecking(true);
    setCheckedDraft(null);
    setPending(true);
    setDiagnostics([]);
    setMessage('');
    try {
      const result = await (selection
        ? checkPackageConfig(selector, version, update, selection)
        : checkPackageConfig(selector, version, update));
      setHistoryRefresh((value) => value + 1);
      if (checkContext.current !== selectionKey) return;
      checkedUpdate.current = update;
      if (dirty && result.valid && result.package_check.state === 'passed') setCheckedDraft(update);
      if (selection && !dirty) setStatusRefresh((value) => value + 1);
      if (result.package_check.state === 'failed') {
        const code =
          result.package_check.reason ?? result.diagnostics[0]?.code ?? 'package_check_failed';
        const failure = { code, message: checkFailureMessage(code, lang) };
        const existing = result.diagnostics.find(
          (issue) => issue.code === code || issue.code === 'package_check_failed',
        );
        setDiagnostics(
          existing
            ? result.diagnostics.map((issue) =>
                issue === existing ? { ...issue, ...failure } : issue,
              )
            : [...result.diagnostics, failure],
        );
        return;
      }
      setDiagnostics(result.diagnostics);
      const checkMessage = result.package_check.message;
      if (checkMessage && !result.diagnostics.some((issue) => issue.message === checkMessage)) {
        setMessage(checkMessage);
      } else if (result.valid) {
        setMessage(copy.valid);
      } else if (!result.diagnostics.length) {
        setMessage(copy.invalid);
      }
    } catch (error) {
      if (checkContext.current === selectionKey)
        setMessage(error instanceof Error ? error.message : String(error));
    } finally {
      setChecking(false);
      setPending(false);
    }
  };
  const save = async (): Promise<void> => {
    setPending(true);
    setDiagnostics([]);
    setMessage('');
    try {
      const result = await validatePackageConfig(selector, version, update);
      checkedUpdate.current = update;
      if (!result.valid) {
        setDiagnostics(result.diagnostics);
        return;
      }
      await putPackageConfig(selector, version, document?.revision || '', update);
      setMessage(copy.saved);
      setRequestId((value) => value + 1);
      onSaved?.();
    } catch (error) {
      setMessage(error instanceof Error ? error.message : String(error));
    } finally {
      setPending(false);
    }
  };
  const checkState =
    savedCheck?.selectionKey === selectionKey &&
    savedCheck.status.config_revision === savedConfigRevision
      ? savedCheck.status.state
      : undefined;
  const checkLabel =
    dirty && checkedDraft === update
      ? copy.checkedDraft
      : checkState && checkState !== 'not_declared'
        ? dirty
          ? copy.uncheckedDraft
          : checkState === 'checked'
            ? copy.checked
            : copy.unchecked
        : undefined;
  const formPaths = new Set(
    document?.descriptor.sections.flatMap((section) =>
      section.fields.map((field) => fieldPath(section.id, field.name)),
    ),
  );
  const summary =
    mode === 'form'
      ? diagnostics.filter((issue) => !issue.path || !formPaths.has(issue.path))
      : diagnostics;
  return (
    <section className="isos-package-config workbench-article__group" aria-label={copy.title}>
      <header className="workbench-article__intro">
        <h3>
          {copy.title}{' '}
          <code>
            {id}@{version}
          </code>
        </h3>
      </header>
      {!document ? (
        <>
          <p role={message ? 'alert' : 'status'}>{message || copy.loading}</p>
          <div className="workbench-article__actions">
            <button type="button" onClick={reload} disabled={pending}>
              {copy.reload}
            </button>
          </div>
        </>
      ) : (
        <>
          <p>
            <small>
              {copy.revision}: <code>{document.revision || '—'}</code>
            </small>
          </p>
          {checkLabel && <p aria-live="polite">{checkLabel}</p>}
          <div className="workbench-article__actions" role="group" aria-label={copy.title}>
            <button type="button" onClick={reload} disabled={pending}>
              {copy.reload}
            </button>
            <button
              type="button"
              aria-pressed={mode === 'form'}
              onClick={() => changeMode('form')}
              disabled={pending}
            >
              {copy.form}
            </button>
            <button
              type="button"
              aria-pressed={mode === 'toml'}
              onClick={() => changeMode('toml')}
              disabled={pending}
            >
              {copy.raw}
            </button>
          </div>
          {mode === 'form' ? (
            document.descriptor.sections.map((section) => (
              <fieldset key={section.id} disabled={pending}>
                <legend>{section.label[lang]}</legend>
                <p>{section.description[lang]}</p>
                {section.fields.map((field) => {
                  const current = sectionValues(values, section.id)[field.name];
                  const fieldId = `${fieldPrefix}-pkg-config-${section.id.split('.').join('-')}-${field.name}`;
                  const path = fieldPath(section.id, field.name);
                  const issue = diagnostics.find((item) => item.path === path);
                  const accessibility = {
                    'aria-invalid': !!issue,
                    'aria-describedby': `${fieldId}-note${issue ? ` ${fieldId}-issue` : ''}`,
                  };
                  const defaultValue =
                    field.default === undefined ? undefined : String(field.default);
                  return (
                    <div key={field.name} className="isos-package-config__field">
                      {field.type === 'boolean' ? (
                        <ToggleButton
                          label={field.required ? field.name + ' *' : field.name}
                          id={fieldId}
                          {...accessibility}
                          checked={(current ?? field.default) === true}
                          onChange={(checked) => editField(section.id, field, String(checked))}
                        />
                      ) : (
                        <label htmlFor={fieldId}>
                          <span>
                            {field.name}
                            {field.required ? ' *' : ''}
                          </span>
                          {field.type === 'enum' ? (
                            <select
                              id={fieldId}
                              {...accessibility}
                              value={current === undefined ? '' : String(current)}
                              onChange={(event) => editField(section.id, field, event.target.value)}
                            >
                              <option value="">—</option>
                              {(field.options || []).map((option) => (
                                <option key={option.value} value={option.value}>
                                  {option.label[lang]}
                                </option>
                              ))}
                            </select>
                          ) : (
                            <ControlInput
                              id={fieldId}
                              {...accessibility}
                              type={field.type === 'integer' ? 'number' : 'text'}
                              step={field.type === 'integer' ? 1 : undefined}
                              min={field.min}
                              max={field.max}
                              value={current === undefined ? '' : String(current)}
                              placeholder={defaultValue}
                              onChange={(event) => editField(section.id, field, event.target.value)}
                              autoComplete="off"
                            />
                          )}
                        </label>
                      )}
                      {field.type === 'boolean' && !field.required && current !== undefined && (
                        <button type="button" onClick={() => editField(section.id, field, '')}>
                          {lang === 'cn' ? '取消设置' : 'Unset'}
                        </button>
                      )}
                      {issue && (
                        <small id={`${fieldId}-issue`} role="alert">
                          {issue.message}
                        </small>
                      )}
                      <small id={`${fieldId}-note`}>
                        {defaultValue !== undefined && (
                          <>
                            {lang === 'cn' ? '默认值' : 'Default'} {defaultValue} ·{' '}
                          </>
                        )}
                        {field.description[lang]}
                        {field.note ? ` · ${field.note[lang]}` : ''}
                        {field.type === 'directory' || field.type === 'file'
                          ? ` · ${copy.path}`
                          : ''}
                      </small>
                    </div>
                  );
                })}
              </fieldset>
            ))
          ) : (
            <label className="isos-package-config__raw">
              {copy.raw}
              <textarea
                rows={18}
                spellCheck={false}
                value={toml}
                disabled={pending}
                onChange={(event) => {
                  clearFeedback();
                  setToml(event.target.value);
                }}
              />
            </label>
          )}
          <div className="workbench-article__actions">
            <button type="button" onClick={() => void check()} disabled={pending}>
              {checking ? copy.checking : copy.check}
            </button>
            <button type="button" onClick={() => void save()} disabled={pending}>
              {copy.save}
            </button>
            <button
              type="button"
              aria-expanded={historyOpen}
              aria-controls={historyOpen ? historyId : undefined}
              onClick={() => setHistoryOpen((open) => !open)}
            >
              {historyCopy[lang].label}
            </button>
          </div>
          {message && <p role="status">{message}</p>}
          {summary.length > 0 && (
            <ul role="alert">
              {summary.map((issue, index) => (
                <li key={index}>
                  {issue.path ? `${issue.path}: ` : ''}
                  {issue.message}
                </li>
              ))}
            </ul>
          )}
          {historyOpen && (
            <CheckHistory
              key={`${selector}@${version}`}
              id={historyId}
              selector={selector}
              version={version}
              refresh={historyRefresh}
              lang={lang}
            />
          )}
        </>
      )}
    </section>
  );
}
