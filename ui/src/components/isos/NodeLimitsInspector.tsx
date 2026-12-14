import { StructuredValue as ConfigValues } from '@/components/ui/StructuredValue';
import { ToggleButton } from '@/components/ui/ToggleButton';
import { ControlInput } from '@/components/ui/ControlInput';
import React, { useEffect, useState } from 'react';
import type {
  DataTypeDefinition,
  EosPoolDefinition,
  NodeGraph,
  NodeInstance,
  NodeTypeDefinition,
} from '@/services/isos/node-graph';
import type { Language } from '@/types';
import nodeSchema from '../../../../contract/foundation/schemas/graph/node-instance.v3.schema.json';
import poolsSchema from '../../../../contract/foundation/schemas/graph/pools.schema.json';
import { CollapsibleFieldset } from '@/components/ui/CollapsibleFieldset';
import type { GraphNode } from './node-graph-edits';

type JsonObject = Record<string, unknown>;
export interface FieldSchema {
  items?: FieldSchema;
  additionalProperties?: FieldSchema | boolean;
  minItems?: number;
  maxItems?: number;
  type?: string;
  enum?: unknown[];
  default?: unknown;
  minimum?: number;
  maximum?: number;
  exclusiveMinimum?: number;
  description?: string;
  properties?: Record<string, FieldSchema>;
  required?: string[];
}
const resourceSchema = nodeSchema.properties.resources.additionalProperties as FieldSchema;
const poolSchema = poolsSchema.additionalProperties as FieldSchema;
const object = (value: unknown): JsonObject =>
  value && typeof value === 'object' && !Array.isArray(value) ? (value as JsonObject) : {};
const show = (value: unknown): string =>
  value === undefined
    ? '—'
    : Array.isArray(value)
      ? String(value.length)
      : value && typeof value === 'object'
        ? Object.keys(value).join(', ') || '—'
        : String(value);
export { StructuredValue as ConfigValues } from '@/components/ui/StructuredValue';
const owns = (value: object, key: string): boolean =>
  Object.prototype.hasOwnProperty.call(value, key);

/** Authored values and declared defaults only; this is not an owner-resolved plan. */
export function settingProvenance(
  node: NodeInstance,
  definition?: NodeTypeDefinition,
): {
  name: string;
  value: unknown;
  source: 'authored' | 'catalog default' | 'owner default unavailable' | 'authored; not declared';
}[] {
  const settings = node.settings || {};
  const fields = definition?.settings || [];
  return [...new Set([...fields.map((field) => field.name), ...Object.keys(settings)])].map(
    (name) => {
      const field = fields.find((candidate) => candidate.name === name);
      return {
        name,
        value: owns(settings, name) ? settings[name] : field?.default,
        source: owns(settings, name)
          ? field
            ? 'authored'
            : 'authored; not declared'
          : field && owns(field, 'default')
            ? 'catalog default'
            : 'owner default unavailable',
      };
    },
  );
}

/** Shape/type hints from an owner-published default; never invent a nested bound. */
export function defaultSchema(value: unknown): FieldSchema {
  if (value && typeof value === 'object' && !Array.isArray(value))
    return {
      type: 'object',
      default: value,
      properties: Object.fromEntries(
        Object.entries(value).map(([key, item]) => [key, defaultSchema(item)]),
      ),
    };
  return {
    ...(value === null ? {} : { type: Array.isArray(value) ? 'array' : typeof value }),
    default: value,
  };
}
const hardwareSchemas: Record<string, FieldSchema> = {
  observation: {
    properties: { max_rate_hz: { type: 'number' }, max_payload_bytes: { type: 'integer' } },
  },
  health_timing: {
    properties: { poll_interval_ms: { type: 'integer' }, stale_after_ms: { type: 'integer' } },
  },
  movement: { properties: { modes: { type: 'array' }, limits: { type: 'object' } } },
};

function ScalarField({
  name,
  title = name,
  value,
  schema = {},
  lang,
  onChange,
}: {
  name: string;
  title?: string;
  value: unknown;
  schema?: FieldSchema;
  lang: Language;
  onChange: (value: unknown) => void;
}): React.ReactElement {
  const noteId = React.useId();
  const [draft, setDraft] = useState('');
  const [error, setError] = useState('');
  const baseline = value === undefined ? '' : String(value);
  const boolean = schema.type === 'boolean' || typeof value === 'boolean';
  useEffect(() => {
    setDraft(baseline);
    setError('');
  }, [baseline]);
  const commit = (): void => {
    if (draft === baseline) {
      setError('');
      return;
    }
    try {
      if (!draft.trim()) {
        onChange(undefined);
        setError('');
        return;
      }
      let parsed: unknown = draft;
      if (boolean) parsed = draft === 'true';
      else if (schema.type === 'null' || value === null) parsed = null;
      else if (schema.type === 'integer' || schema.type === 'number' || typeof value === 'number') {
        parsed = Number(draft);
        if (
          !Number.isFinite(parsed) ||
          (schema.type === 'integer' && !Number.isSafeInteger(parsed))
        )
          throw Error('Expected a finite number of the declared type.');
      }
      if (
        (schema.type === 'object' &&
          (!parsed || typeof parsed !== 'object' || Array.isArray(parsed))) ||
        (schema.type === 'array' && !Array.isArray(parsed)) ||
        (schema.type === 'boolean' && typeof parsed !== 'boolean')
      )
        throw Error('Expected the declared JSON type.');
      if (
        typeof parsed === 'number' &&
        ((schema.minimum !== undefined && parsed < schema.minimum) ||
          (schema.maximum !== undefined && parsed > schema.maximum) ||
          (schema.exclusiveMinimum !== undefined && parsed <= schema.exclusiveMinimum))
      )
        throw Error('Outside the contract bounds.');
      if (schema.enum && !schema.enum.includes(parsed)) throw Error('Choose a declared value.');
      onChange(parsed);
      setError('');
    } catch (issue) {
      setError(String(issue));
    }
  };
  const input = {
    'aria-label': name,
    'aria-describedby': noteId,
    placeholder: schema.default === undefined ? undefined : String(schema.default),
    'aria-invalid': !!error,
    value: draft,
    onChange: (
      event: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>,
    ) => setDraft(event.target.value),
    onBlur: commit,
  };
  return (
    <div className="node-graph-setting">
      {boolean && !schema.enum ? (
        <ToggleButton
          label={title}
          aria-label={name}
          aria-describedby={noteId}
          checked={value === undefined ? schema.default === true : value === true}
          onChange={onChange}
        />
      ) : (
        <label>
          <span>{title}</span>
          {schema.enum || value === null ? (
            <select {...input}>
              <option value="">—</option>
              {(schema.enum || (value === null ? [null] : [true, false])).map((choice) => (
                <option key={String(choice)} value={String(choice)}>
                  {String(choice)}
                </option>
              ))}
            </select>
          ) : (
            <ControlInput
              {...input}
              type={
                schema.type === 'integer' || schema.type === 'number' || typeof value === 'number'
                  ? 'number'
                  : 'text'
              }
              step={schema.type === 'integer' ? '1' : 'any'}
              min={schema.minimum}
              max={schema.maximum}
            />
          )}
        </label>
      )}
      {boolean && value !== undefined && (
        <button
          type="button"
          aria-label={`${lang === 'cn' ? '取消设置' : 'Unset'} ${name}`}
          onClick={() => onChange(undefined)}
        >
          {lang === 'cn' ? '取消设置' : 'Unset'}
        </button>
      )}
      <small id={noteId}>
        {owns(schema, 'default')
          ? `${lang === 'cn' ? '契约默认值' : 'Contract default'}: ${show(schema.default)}`
          : value === undefined
            ? lang === 'cn'
              ? '未填写；owner 默认值未公开'
              : 'Not authored; owner default unavailable'
            : lang === 'cn'
              ? '图中显式值'
              : 'Authored value'}
        {schema.minimum !== undefined ? ` · min ${schema.minimum}` : ''}
        {schema.exclusiveMinimum !== undefined ? ` · > ${schema.exclusiveMinimum}` : ''}
        {schema.maximum !== undefined ? ` · max ${schema.maximum}` : ''}
        {schema.description ? ` · ${schema.description}` : ''}
      </small>
      {error && <small role="alert">{error}</small>}
    </div>
  );
}

const emptyValues: Record<string, unknown> = {
  string: '',
  boolean: false,
  number: 0,
  integer: 0,
  object: {},
  array: [],
  null: null,
};
type ValueProps = {
  name: string;
  title?: string;
  value: unknown;
  schema?: FieldSchema;
  lang: Language;
  onChange: (value: unknown) => void;
};

export function ValueEditor({
  name,
  title,
  value,
  schema = {},
  lang,
  onChange,
}: ValueProps): React.ReactElement {
  if (schema.type === 'array' || Array.isArray(value))
    return (
      <ArrayFields
        name={name}
        title={title}
        value={Array.isArray(value) ? value : []}
        schema={schema}
        lang={lang}
        onChange={onChange}
      />
    );
  if (schema.type === 'object' || (value && typeof value === 'object'))
    return (
      <ObjectFields
        name={name}
        title={title}
        value={object(value)}
        schema={schema}
        lang={lang}
        onChange={onChange}
      />
    );
  return (
    <ScalarField
      name={name}
      title={title}
      value={value}
      schema={schema}
      lang={lang}
      onChange={onChange}
    />
  );
}

function ArrayFields({
  name,
  title = name,
  value,
  schema = {},
  lang,
  onChange,
}: ValueProps & { value: unknown[] }): React.ReactElement {
  const item = schema.items ?? (value.length ? defaultSchema(value[0]) : { type: 'string' });
  return (
    <CollapsibleFieldset title={title}>
      {(schema.minItems !== undefined || schema.maxItems !== undefined) && (
        <small>
          {schema.minItems ?? 0}…{schema.maxItems ?? '+'} {lang === 'cn' ? '个条目' : 'items'}
        </small>
      )}
      {schema.items && (
        <CollapsibleFieldset title={lang === 'cn' ? '条目约束' : 'Item constraints'}>
          <ConfigValues value={schema.items} />
        </CollapsibleFieldset>
      )}
      {value.map((entry, index) => (
        <div key={index}>
          <ValueEditor
            name={`${name}[${index + 1}]`}
            title={String(index + 1)}
            value={entry}
            schema={schema.items}
            lang={lang}
            onChange={(next) => {
              if (next !== undefined)
                onChange(value.map((current, slot) => (slot === index ? next : current)));
            }}
          />
          <button
            type="button"
            disabled={value.length <= (schema.minItems ?? 0)}
            onClick={() => onChange(value.filter((_, slot) => slot !== index))}
          >
            {lang === 'cn' ? '移除条目' : 'Remove item'} {index + 1}
          </button>
        </div>
      ))}
      <button
        type="button"
        disabled={schema.maxItems !== undefined && value.length >= schema.maxItems}
        onClick={() =>
          onChange([
            ...value,
            emptyValues[item.type ?? 'string'] ?? (item.type === 'null' ? null : ''),
          ])
        }
      >
        {lang === 'cn' ? '添加条目' : 'Add item'}
      </button>
    </CollapsibleFieldset>
  );
}

/** Merge edits into the original object, including unrecognized fields. */
function ObjectFields({
  name,
  title = name,
  value,
  schema = {},
  lang,
  onChange,
  reservedKeys,
}: {
  name: string;
  title?: string;
  value: JsonObject;
  schema?: FieldSchema;
  reservedKeys?: ReadonlySet<string>;
  lang: Language;
  onChange: (value: JsonObject) => void;
}): React.ReactElement {
  const [fieldName, setFieldName] = useState('');
  const [fieldType, setFieldType] = useState('string');
  const keyName = fieldName.trim();
  const additional =
    typeof schema.additionalProperties === 'object' ? schema.additionalProperties : undefined;
  const fields = [...new Set([...Object.keys(schema.properties || {}), ...Object.keys(value)])];
  return (
    <CollapsibleFieldset title={title}>
      {fields.map((key) => {
        const field = schema.properties?.[key] ?? additional;
        const update = (next: unknown): void => {
          const changed = { ...value };
          if (next === undefined) delete changed[key];
          else {
            onChange({ ...value, [key]: next });
            return;
          }
          onChange(changed);
        };
        return (
          <ValueEditor
            key={key}
            name={`${name}.${key}`}
            title={key}
            value={value[key]}
            schema={field}
            lang={lang}
            onChange={update}
          />
        );
      })}
      {schema.additionalProperties !== false && (
        <>
          <label>
            {lang === 'cn' ? '字段名' : 'Field name'}
            <input value={fieldName} onChange={(event) => setFieldName(event.target.value)} />
          </label>
          {!additional?.type && (
            <label>
              {lang === 'cn' ? '字段类型' : 'Field type'}
              <select value={fieldType} onChange={(event) => setFieldType(event.target.value)}>
                {Object.keys(emptyValues).map((type) => (
                  <option key={type}>{type}</option>
                ))}
              </select>
            </label>
          )}
          <button
            type="button"
            disabled={!keyName || fields.includes(keyName) || reservedKeys?.has(keyName)}
            onClick={() => {
              onChange({ ...value, [keyName]: emptyValues[additional?.type ?? fieldType] });
              setFieldName('');
            }}
          >
            {lang === 'cn' ? '添加字段' : 'Add field'}
          </button>
        </>
      )}
    </CollapsibleFieldset>
  );
}

export function eosConfig(graph: NodeGraph, path: string): JsonObject | undefined {
  const segments = path.split('/');
  if (segments[0] !== 'eos') return undefined;
  return graph.eos_instances?.[segments[1]] as unknown as JsonObject;
}
export function updateEosConfig(graph: NodeGraph, path: string, update: JsonObject): NodeGraph {
  const segments = path.split('/');
  if (segments[0] !== 'eos' || !eosConfig(graph, path)) return graph;
  return {
    ...graph,
    eos_instances: {
      ...graph.eos_instances,
      [segments[1]]: { ...graph.eos_instances![segments[1]], ...update },
    },
  };
}

export function NodeProfileInfo({
  entry,
  dataTypes,
  lang,
}: {
  entry: GraphNode;
  dataTypes: DataTypeDefinition[];
  lang: Language;
}): React.ReactElement {
  const cn = lang === 'cn';
  const capture = settingProvenance(entry.node, entry.definition).find(
    (item) => item.name === 'capture_frequency_hz',
  );
  const legacy = entry.node.adapter?.settings?.frequency_hz;
  const declaresCapture = entry.definition?.settings.some(
    (field) => field.name === 'capture_frequency_hz',
  );
  const sourceNames = {
    authored: cn ? '图中显式值' : 'Authored',
    'catalog default': cn ? '类型目录默认值' : 'Catalog default',
    'owner default unavailable': cn
      ? '未填写；owner 默认值未公开'
      : 'Not authored; owner default unavailable',
    'authored; not declared': cn ? '图中显式值；目录未声明' : 'Authored; not declared in catalog',
  };
  return (
    <section className="node-limits-inspector">
      {(capture || legacy !== undefined) && (
        <p role="status">
          {cn ? '有效采集频率来源' : 'Effective capture cadence source'}:{' '}
          <code>{show(declaresCapture ? capture?.value : legacy)}</code> ·{' '}
          {declaresCapture
            ? capture?.value !== undefined
              ? sourceNames[capture!.source]
              : cn
                ? '类型已声明但未提供值或默认值；owner 无可用频率'
                : 'Declared setting has no authored value or default; owner cadence unavailable'
            : cn
              ? '旧版适配器后备值'
              : 'Legacy adapter fallback'}
          .{' '}
          {cn
            ? '保留的旧版 adapter.settings.frequency_hz'
            : 'Retained legacy adapter.settings.frequency_hz'}
          : <code>{show(legacy)}</code>
          {declaresCapture &&
            (cn
              ? '（类型已声明采集设置；旧值不生效）'
              : ' (inactive: type declares capture cadence)')}
        </p>
      )}
      <details className="node-graph-port-details">
        <summary>{cn ? '端口与数据契约' : 'Ports and data contracts'}</summary>
        {(
          [
            ['Inputs', '输入', entry.definition?.inputs],
            ['Outputs', '输出', entry.definition?.outputs],
          ] as const
        ).map(([en, zh, ports]) => (
          <section key={en}>
            <h3>{cn ? zh : en}</h3>
            {ports?.map(({ name, ...port }) => (
              <details key={name}>
                <summary>
                  {name} · {port.data_type}
                </summary>
                <ConfigValues
                  value={{ port, payload: dataTypes.find((type) => type.id === port.data_type) }}
                />
              </details>
            ))}
          </section>
        ))}
      </details>
    </section>
  );
}

export function NodeProfileFields({
  entry,
  graph,
  lang,
  onChange,
  onGraphChange,
  writerSizing = false,
}: {
  entry: GraphNode;
  graph: NodeGraph;
  lang: Language;
  writerSizing?: boolean;
  onChange: (value: Partial<NodeInstance>) => void;
  onGraphChange: (edit: (graph: NodeGraph) => NodeGraph) => void;
}): React.ReactElement {
  const cn = lang === 'cn';
  const isAdapter = entry.definition?.lifecycle === 'adapter';
  const config = eosConfig(graph, entry.path);
  const pools = object(config?.pools) as Record<string, EosPoolDefinition>;
  const resources = entry.node.resources || {};
  const referenced = new Set(Object.values(resources).map((binding) => binding.pool));
  const related = Object.entries(pools).filter(
    ([id, pool]) => referenced.has(id) || pool.source_node === entry.path,
  );
  const ownsWriterPool = (pool: EosPoolDefinition): boolean =>
    writerSizing && pool.source_node === entry.path && pool.source_port === 'data';
  const declared = new Set(entry.definition?.settings.map((field) => field.name));
  const undeclared = Object.fromEntries(
    Object.entries(entry.node.settings || {}).filter(([key]) => !declared.has(key)),
  );
  return (
    <>
      {(isAdapter || entry.node.observation || entry.node.health_timing || entry.node.movement) && (
        <CollapsibleFieldset title={cn ? '硬件限制' : 'Hardware limits'}>
          {(['observation', 'health_timing', 'movement'] as const)
            .filter((name) => isAdapter || entry.node[name] !== undefined)
            .map((name) => (
              <ObjectFields
                key={name}
                name={name}
                schema={hardwareSchemas[name]}
                value={object(entry.node[name])}
                lang={lang}
                onChange={(value) => onChange({ [name]: value })}
              />
            ))}
        </CollapsibleFieldset>
      )}
      {(config || Object.keys(resources).length > 0) && (
        <CollapsibleFieldset title={cn ? '资源与池' : 'Resources and pools'}>
          {Object.entries(resources).map(([name, binding]) => (
            <ObjectFields
              key={name}
              name={`resources.${name}`}
              value={binding as unknown as JsonObject}
              schema={resourceSchema}
              lang={lang}
              onChange={(value) =>
                onChange({
                  resources: { ...resources, [name]: value as unknown as typeof binding },
                })
              }
            />
          ))}
          {config && !related.some(([, pool]) => ownsWriterPool(pool)) && (
            <ValueEditor
              name="pool_budget_bytes"
              schema={{ type: 'integer' }}
              value={config.pool_budget_bytes}
              lang={lang}
              onChange={(value) =>
                onGraphChange((current) =>
                  updateEosConfig(current, entry.path, { pool_budget_bytes: value }),
                )
              }
            />
          )}
          {related.map(([id, pool]) => {
            const managed = new Set(
              ownsWriterPool(pool) ? ['max_sample_bytes', 'capacity_bytes'] : [],
            );
            const properties = Object.fromEntries(
              Object.entries(poolSchema.properties || {}).filter(([key]) => !managed.has(key)),
            );
            const settings = Object.fromEntries(
              Object.entries(pool).filter(([key]) => !managed.has(key)),
            );
            return (
              <ObjectFields
                key={id}
                name={`pools.${id}`}
                value={settings}
                schema={{ ...poolSchema, properties }}
                reservedKeys={managed}
                lang={lang}
                onChange={(value) =>
                  onGraphChange((current) => {
                    const currentPools = object(eosConfig(current, entry.path)?.pools);
                    const retained = Object.fromEntries(
                      Object.entries(object(currentPools[id])).filter(([key]) => managed.has(key)),
                    );
                    return updateEosConfig(current, entry.path, {
                      pools: { ...currentPools, [id]: { ...value, ...retained } },
                    });
                  })
                }
              />
            );
          })}
          {[...referenced]
            .filter((id) => !pools[id])
            .map((id) => (
              <p role="alert" key={id}>
                {cn ? '引用池不可用' : 'Referenced pool unavailable'}: {id}
              </p>
            ))}
        </CollapsibleFieldset>
      )}
      <CollapsibleFieldset title={cn ? '高级配置' : 'Advanced'}>
        {!isAdapter && (
          <ObjectFields
            name="adapter.settings (authored)"
            value={object(entry.node.adapter?.settings)}
            lang={lang}
            onChange={(settings) =>
              onChange({
                adapter: { type: entry.node.adapter?.type ?? '', ...entry.node.adapter, settings },
              })
            }
          />
        )}
        <ObjectFields
          name="settings (undeclared)"
          value={undeclared}
          reservedKeys={declared}
          lang={lang}
          onChange={(unknown) => {
            const known = Object.fromEntries(
              Object.entries(entry.node.settings || {}).filter(([key]) => declared.has(key)),
            );
            onChange({ settings: { ...known, ...unknown } });
          }}
        />
        {!isAdapter &&
          (['frame_id', 'joint_names'] as const).map((name) => (
            <ValueEditor
              key={name}
              name={name}
              value={entry.node[name]}
              schema={{ type: name === 'frame_id' ? 'string' : 'array' }}
              lang={lang}
              onChange={(value) => onChange({ [name]: value })}
            />
          ))}
        {(['references', 'service_bindings'] as const).map((name) => (
          <ValueEditor
            key={name}
            name={name}
            value={entry.node[name]}
            schema={
              name === 'references'
                ? { type: 'array', items: { type: 'object' } }
                : { type: 'object' }
            }
            lang={lang}
            onChange={(value) => onChange({ [name]: value })}
          />
        ))}
      </CollapsibleFieldset>
    </>
  );
}
