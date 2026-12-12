import React, { useEffect, useState } from 'react';
import type { DataTypeDefinition, EosPoolDefinition, NodeGraph, NodeInstance, NodeTypeDefinition } from '@/services/isos/node-graph';
import type { Language } from '@/types';
import nodeSchema from '../../../../contract/foundation/schemas/graph/node-instance.v3.schema.json';
import poolsSchema from '../../../../contract/foundation/schemas/graph/pools.schema.json';
import type { GraphNode } from './node-graph-edits';

type JsonObject = Record<string, unknown>;
interface FieldSchema { type?: string; enum?: unknown[]; default?: unknown; minimum?: number; maximum?: number; exclusiveMinimum?: number; description?: string; properties?: Record<string, FieldSchema>; required?: string[] }
const resourceSchema = nodeSchema.properties.resources.additionalProperties as FieldSchema;
const poolSchema = poolsSchema.additionalProperties as FieldSchema;
const object = (value: unknown): JsonObject => value && typeof value === 'object' && !Array.isArray(value) ? value as JsonObject : {};
const show = (value: unknown): string => value === undefined ? '—' : JSON.stringify(value);
const owns = (value: object, key: string): boolean => Object.prototype.hasOwnProperty.call(value, key);

/** Authored values and declared defaults only; this is not an owner-resolved plan. */
export function settingProvenance(node: NodeInstance, definition?: NodeTypeDefinition): { name: string; value: unknown; source: 'authored' | 'catalog default' | 'owner default unavailable' | 'authored; not declared' }[] {
  const settings = node.settings || {};
  const fields = definition?.settings || [];
  return [...new Set([...fields.map((field) => field.name), ...Object.keys(settings)])].map((name) => {
    const field = fields.find((candidate) => candidate.name === name);
    return { name, value: owns(settings, name) ? settings[name] : field?.default,
      source: owns(settings, name) ? field ? 'authored' : 'authored; not declared' : field && owns(field, 'default') ? 'catalog default' : 'owner default unavailable' };
  });
}


/** Shape/type hints from an owner-published default; never invent a nested bound. */
function defaultSchema(value: unknown): FieldSchema {
  if (value && typeof value === 'object' && !Array.isArray(value)) return { type: 'object', default: value, properties: Object.fromEntries(Object.entries(value).map(([key, item]) => [key, defaultSchema(item)])) };
  return { ...(value === null ? {} : { type: Array.isArray(value) ? 'array' : typeof value }), default: value };
}
const hardwareSchemas: Record<string, FieldSchema> = {
  observation: { properties: { max_rate_hz: { type: 'number' }, max_payload_bytes: { type: 'integer' } } },
  health_timing: { properties: { poll_interval_ms: { type: 'integer' }, stale_after_ms: { type: 'integer' } } },
  movement: { properties: { modes: { type: 'array' }, limits: { type: 'object' } } },
};

function ValueEditor({ name, value, schema = {}, lang, onChange }: { name: string; value: unknown; schema?: FieldSchema; lang: Language; onChange: (value: unknown) => void }): React.ReactElement {
  const [draft, setDraft] = useState('');
  const [error, setError] = useState('');
  const structured = schema.default === null || schema.type === 'object' || schema.type === 'array' || value === null || typeof value === 'object' && value !== undefined;
  const format = (item: unknown): string => item === undefined ? '' : typeof item === 'string' && !structured ? item : JSON.stringify(item, null, 2);
  const baseline = format(value);
  useEffect(() => { setDraft(baseline); setError(''); }, [value, baseline, structured]);
  const commit = (): void => {
    if (draft === baseline) { setError(''); return; }
    try {
      if (!draft.trim()) { onChange(undefined); setError(''); return; }
      let parsed: unknown = draft;
      if (structured || schema.type === 'boolean' || typeof value === 'boolean') parsed = JSON.parse(draft);
      else if (schema.type === 'integer' || schema.type === 'number' || typeof value === 'number') {
        parsed = Number(draft);
        if (!Number.isFinite(parsed) || schema.type === 'integer' && !Number.isSafeInteger(parsed)) throw Error('Expected a finite number of the declared type.');
      }
      if (schema.type === 'object' && (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) || schema.type === 'array' && !Array.isArray(parsed) || schema.type === 'boolean' && typeof parsed !== 'boolean') throw Error('Expected the declared JSON type.');
      if (typeof parsed === 'number' && (schema.minimum !== undefined && parsed < schema.minimum || schema.maximum !== undefined && parsed > schema.maximum || schema.exclusiveMinimum !== undefined && parsed <= schema.exclusiveMinimum)) throw Error('Outside the contract bounds.');
      if (schema.enum && !schema.enum.includes(parsed)) throw Error('Choose a declared value.');
      onChange(parsed); setError('');
    } catch (issue) { setError(String(issue)); }
  };
  const input = { 'aria-label': name, 'aria-invalid': !!error, value: draft, onChange: (event: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>) => setDraft(event.target.value), onBlur: commit };
  return <label className="node-graph-setting"><span>{name}</span>{schema.enum || schema.type === 'boolean' ? <select {...input}><option value="">—</option>{(schema.enum || [true, false]).map((choice) => <option key={String(choice)} value={String(choice)}>{String(choice)}</option>)}</select> : structured ? <textarea {...input} rows={4} /> : <input {...input} type={schema.type === 'integer' || schema.type === 'number' || typeof value === 'number' ? 'number' : 'text'} step={schema.type === 'integer' ? '1' : 'any'} min={schema.minimum} max={schema.maximum} />}
    <small>{value === undefined ? owns(schema, 'default') ? `${lang === 'cn' ? '契约默认值' : 'Contract default'}: ${show(schema.default)}` : (lang === 'cn' ? '未填写；owner 默认值未公开' : 'Not authored; owner default unavailable') : (lang === 'cn' ? '图中显式值' : 'Authored value')}{schema.minimum !== undefined ? ` · min ${schema.minimum}` : ''}{schema.exclusiveMinimum !== undefined ? ` · > ${schema.exclusiveMinimum}` : ''}{schema.maximum !== undefined ? ` · max ${schema.maximum}` : ''}{schema.description ? ` · ${schema.description}` : ''}</small>{error && <small role="alert">{error}</small>}
  </label>;
}

/** Merge every edit into the original object, including unrecognized fields. */
function ObjectFields({ name, value, schema = {}, lang, onChange }: { name: string; value: JsonObject; schema?: FieldSchema; lang: Language; onChange: (value: JsonObject) => void }): React.ReactElement {
  return <fieldset><legend>{name}</legend>{[...new Set([...Object.keys(schema.properties || {}), ...Object.keys(value)])].map((key) => {
    const field = schema.properties?.[key] || {};
    const update = (next: unknown): void => { const changed = { ...value }; if (next === undefined) delete changed[key]; else changed[key] = next; onChange(changed); };
    return field.type === 'object' && Object.keys(field.properties || {}).length > 0 || value[key] && typeof value[key] === 'object' && !Array.isArray(value[key]) ? <ObjectFields key={key} name={`${name}.${key}`} value={object(value[key])} schema={field} lang={lang} onChange={update} /> : <ValueEditor key={key} name={`${name}.${key}`} value={value[key]} schema={field} lang={lang} onChange={update} />;
  })}</fieldset>;
}

export function eosConfig(graph: NodeGraph, path: string): JsonObject | undefined {
  const segments = path.split('/');
  if (segments[0] !== 'eos') return undefined;
  return (graph.version === '0.3.1' || Boolean(graph.robots)) ? graph.eos_instances?.[segments[1]] as unknown as JsonObject : graph.cores.eos as unknown as JsonObject;
}
export function updateEosConfig(graph: NodeGraph, path: string, update: JsonObject): NodeGraph {
  const segments = path.split('/');
  if (segments[0] !== 'eos' || !eosConfig(graph, path)) return graph;
  if ((graph.version === '0.3.1' || Boolean(graph.robots))) return { ...graph, eos_instances: { ...graph.eos_instances, [segments[1]]: { ...graph.eos_instances![segments[1]], ...update } } };
  return { ...graph, cores: { ...graph.cores, eos: { ...graph.cores.eos, ...update } } };
}

function CompleteNodeJson({ node, lang, onChange }: { node: NodeInstance; lang: Language; onChange: (value: Partial<NodeInstance>) => void }): React.ReactElement {
  const [draft, setDraft] = useState(JSON.stringify(node, null, 2));
  const [error, setError] = useState('');
  useEffect(() => { setDraft(JSON.stringify(node, null, 2)); setError(''); }, [node]);
  return <details><summary>{lang === 'cn' ? '完整节点配置（JSON，可编辑）' : 'Complete node configuration (editable JSON)'}</summary><textarea aria-label="Complete node configuration JSON" rows={14} value={draft} onChange={(event) => setDraft(event.target.value)} /><button type="button" onClick={() => {
    try {
      const parsed: unknown = JSON.parse(draft);
      if (!parsed || Array.isArray(parsed) || typeof parsed !== 'object') throw Error('Expected a JSON object.');
      const next = parsed as NodeInstance;
      if (next.id !== node.id || next.node_type !== node.node_type) throw Error('Use the identity controls to change node identity.');
      const removed = Object.fromEntries(Object.keys(node).filter((key) => !(key in next)).map((key) => [key, undefined]));
      onChange({ ...removed, ...next }); setError('');
    } catch (issue) { setError(String(issue)); }
  }}>{lang === 'cn' ? '应用完整节点 JSON' : 'Apply complete node JSON'}</button>{error && <p role="alert">{error}</p>}</details>;
}

export function NodeLimitsInspector({ entry, graph, dataTypes, lang, onChange, onGraphChange }: { entry: GraphNode; graph: NodeGraph; dataTypes: DataTypeDefinition[]; lang: Language; onChange: (value: Partial<NodeInstance>) => void; onGraphChange: (edit: (graph: NodeGraph) => NodeGraph) => void }): React.ReactElement {
  const cn = lang === 'cn';
  const config = eosConfig(graph, entry.path);
  const pools = object(config?.pools) as Record<string, EosPoolDefinition>;
  const resources = entry.node.resources || {};
  const referenced = new Set(Object.values(resources).map((binding) => binding.pool));
  const related = Object.entries(pools).filter(([id, pool]) => referenced.has(id) || pool.source_node === entry.path || pool.source_node === entry.path.replace(/^eos\/[^/]+\//, 'eos/'));
  const capture = settingProvenance(entry.node, entry.definition).find((item) => item.name === 'capture_frequency_hz');
  const legacy = entry.node.adapter?.settings?.frequency_hz;
  const declaresCapture = entry.definition?.settings.some((field) => field.name === 'capture_frequency_hz');
  const sourceNames = { authored: cn ? '图中显式值' : 'Authored', 'catalog default': cn ? '类型目录默认值' : 'Catalog default', 'owner default unavailable': cn ? '未填写；owner 默认值未公开' : 'Not authored; owner default unavailable', 'authored; not declared': cn ? '图中显式值；目录未声明' : 'Authored; not declared in catalog' };
  return <section className="node-limits-inspector"><h3>{cn ? '所有设置、限制与来源' : 'All settings, limits and provenance'}</h3>
    <p>{cn ? '以下是当前草稿及契约声明，不是运行时解析计划。未公开的 owner 默认值不作推测。修改后请检查并 Apply；运行中的配置不会立即改变。' : 'Current draft and declared contracts, not an owner-resolved runtime plan. Unpublished owner defaults are not guessed. Check and Apply edits; live configuration does not change immediately.'}</p>
    <table><caption>{cn ? '设置值来源（在下方设置编辑器修改）' : 'Setting provenance (edit in the settings controls below)'}</caption><thead><tr><th>{cn ? '设置' : 'Setting'}</th><th>{cn ? '值' : 'Value'}</th><th>{cn ? '来源' : 'Source'}</th></tr></thead><tbody>{settingProvenance(entry.node, entry.definition).map((item) => <tr key={item.name}><td>{item.name}</td><td><code>{show(item.value)}</code></td><td>{sourceNames[item.source]}</td></tr>)}</tbody></table>
    {(capture || legacy !== undefined) && <p role="status">{cn ? '有效采集频率来源' : 'Effective capture cadence source'}: <code>{show(declaresCapture ? capture?.value : legacy)}</code> · {declaresCapture ? capture?.value !== undefined ? sourceNames[capture!.source] : (cn ? '类型已声明但未提供值或默认值；owner 无可用频率' : 'Declared setting has no authored value or default; owner cadence unavailable') : (cn ? '旧版适配器后备值' : 'Legacy adapter fallback')}. {cn ? '保留的旧版 adapter.settings.frequency_hz' : 'Retained legacy adapter.settings.frequency_hz'}: <code>{show(legacy)}</code>{declaresCapture && (cn ? '（类型已声明采集设置；旧值不生效）' : ' (inactive: type declares capture cadence)')}</p>}
    {(entry.definition?.settings || []).filter((field) => field.data_type === 'object').map((field) => <ObjectFields key={field.name} name={`settings.${field.name}`} value={object(entry.node.settings?.[field.name])} schema={defaultSchema(field.default)} lang={lang} onChange={(value) => onChange({ settings: { ...entry.node.settings, [field.name]: value } })} />)}
    <ObjectFields name="adapter.settings (authored)" value={Object.fromEntries(Object.entries(object(entry.node.adapter?.settings)).filter(([key]) => key !== 'frequency_hz' || !entry.definition?.settings.some((field) => field.name === 'capture_frequency_hz')))} lang={lang} onChange={(settings) => onChange({ adapter: { ...entry.node.adapter!, settings: { ...(entry.definition?.settings.some((field) => field.name === 'capture_frequency_hz') && owns(entry.node.adapter?.settings || {}, 'frequency_hz') ? { frequency_hz: entry.node.adapter!.settings!.frequency_hz } : {}), ...settings } } })} />
    <ObjectFields name="settings (undeclared)" value={Object.fromEntries(Object.entries(entry.node.settings || {}).filter(([key]) => !entry.definition?.settings.some((field) => field.name === key)))} lang={lang} onChange={(unknown) => {
      const settings = Object.fromEntries(Object.entries(entry.node.settings || {}).filter(([key]) => entry.definition?.settings.some((field) => field.name === key)));
      onChange({ settings: { ...settings, ...unknown } });
    }} />
    {(['observation', 'health_timing', 'movement'] as const).filter((name) => entry.node[name] !== undefined || entry.definition?.lifecycle === 'adapter').map((name) => <ObjectFields key={name} name={name} schema={hardwareSchemas[name]} value={object(entry.node[name])} lang={lang} onChange={(value) => onChange({ [name]: value })} />)}
    {Object.entries(resources).map(([name, binding]) => <ObjectFields key={name} name={`resources.${name}`} value={binding as unknown as JsonObject} schema={resourceSchema} lang={lang} onChange={(value) => onChange({ resources: { ...resources, [name]: value as unknown as typeof binding } })} />)}
    {config && <><h4>{cn ? 'EOS 总预算' : 'EOS total budget'}</h4><ValueEditor name="pool_budget_bytes" schema={{ type: 'integer' }} value={config.pool_budget_bytes} lang={lang} onChange={(value) => onGraphChange((current) => updateEosConfig(current, entry.path, { pool_budget_bytes: value }))} />{related.map(([id, pool]) => <ObjectFields key={id} name={`pools.${id}`} value={pool as unknown as JsonObject} schema={poolSchema} lang={lang} onChange={(value) => onGraphChange((current) => updateEosConfig(current, entry.path, { pools: { ...object(eosConfig(current, entry.path)?.pools), [id]: value } }))} />)}{[...referenced].filter((id) => !pools[id]).map((id) => <p role="alert" key={id}>{cn ? '引用池不可用' : 'Referenced pool unavailable'}: {id}</p>)}</>}
    <details><summary>{cn ? '只读传输与负载契约上限' : 'Read-only transport and payload contract ceilings'}</summary>{[...(entry.definition?.inputs || []), ...(entry.definition?.outputs || [])].map((port, index) => <section key={`${index}:${port.name}`}><strong>{port.name} · {port.data_type}</strong><pre>{JSON.stringify({ port, payload: dataTypes.find((type) => type.id === port.data_type) ?? 'Catalog payload unavailable' }, null, 2)}</pre></section>)}</details>
    <CompleteNodeJson node={entry.node} lang={lang} onChange={onChange} />
  </section>;
}
