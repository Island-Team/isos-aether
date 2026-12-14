import type { GraphPlane } from './graph-canvas-state';
import { planeLabel } from './GraphPlanes';
import { ToggleButton } from '@/components/ui/ToggleButton';
import { ControlInput } from '@/components/ui/ControlInput';
import React, { useEffect, useState } from 'react';
import {
  type NodeOptions,
  type DataTypeDefinition,
  type NodeGraph,
  type NodeInstance,
  type NodeTypeDefinition,
  type EosPoolDefinition,
} from '@/services/isos/node-graph';
import { type Language } from '@/types';
import {
  bindPrimitiveTarget,
  disconnectInput,
  poolWriterType,
  setDispatcherParts,
  setPartBinding,
  setWriterPool,
  updateDesiredRate,
  isMultiDispatcher,
  inputSources,
  portInput,
  dispatcherBindings,
  partNodeType,
  type WriterPoolLimits,
  type DispatcherPart,
  type PartBinding,
  type GraphNode,
  sameEosInstance,
} from './node-graph-edits';
import { parseFrequency } from './edge-editing';
import { CatalogSelector, settingOptionGroup } from './CatalogSelector';
import { nodeExtensionSupport } from './node-extensions';
import {
  ConfigValues,
  NodeProfileFields,
  NodeProfileInfo,
  ValueEditor,
} from './NodeLimitsInspector';
import { CollapsibleFieldset } from '@/components/ui/CollapsibleFieldset';
import {
  MissingEndpointNotice,
  NodeEndpointAvailability,
  NodeEndpointDetails,
  NodeIdentity,
} from './NodeDetails';
import { adapterSettingDataType, SettingEditor, settingValue } from './SettingEditor';

const COPY = {
  en: {
    id: 'Node ID',
    label: 'Label',
    settings: 'Settings',
    remove: 'Remove node',
    capabilities: 'Capabilities',
    lifecycle: 'Lifecycle',
  },
  cn: {
    id: '节点 ID',
    label: '标签',
    settings: '设置',
    remove: '删除节点',
    capabilities: '能力',
    lifecycle: '生命周期',
  },
} as const;

function HardwareFields({
  node,
  path,
  definition,
  options,
  optionsCurrent = true,
  adapterPreviewAvailable = false,
  lang,
  onChange,
}: {
  node: NodeInstance;
  path: string;
  definition: NodeTypeDefinition;
  options: NodeOptions | null;
  optionsCurrent?: boolean;
  adapterPreviewAvailable?: boolean;
  lang: Language;
  onChange: (change: Partial<NodeInstance>) => void;
}): React.ReactElement {
  const adapter = node.adapter || { type: '', settings: {} };
  const adapterSettings = adapter.settings || {};
  const registryReference =
    typeof node.hardware_id === 'string' && adapterSettings.device_id === undefined
      ? node.hardware_id
      : undefined;
  const setAdapter = (key: string, value: unknown): void => {
    if (key === 'service_instance') {
      onChange({ adapter: { ...adapter, settings: { service_instance: value } } });
      return;
    }
    if (key === 'device_id') {
      const choice = settingOptionGroup(options, path, 'adapter.settings.device_id')?.options.find(
        (item) => item.value === value && item.available,
      );
      const profile = choice?.profile;
      if (profile && (!adapter.type || profile.adapter?.type === adapter.type)) {
        onChange({
          adapter: {
            ...adapter,
            ...profile.adapter,
            settings: {
              ...adapterSettings,
              ...profile.adapter?.settings,
              service_instance: adapterSettings.service_instance,
            },
          },
          frame_id: profile.frame_id,
          capabilities: profile.capabilities,
          health_timing: profile.health_timing,
          observation: profile.observation,
          movement: undefined,
          joint_names: undefined,
        });
        return;
      }
    }
    onChange({ adapter: { ...adapter, settings: { ...adapterSettings, [key]: value } } });
  };
  const adapterTypeGroup = settingOptionGroup(options, path, 'adapter.type');
  const adapterSettingGroups = (options?.setting_options || []).filter(
    (group) => group.node_path === path && group.setting.startsWith('adapter.settings.'),
  );
  const nodeCaptureSetting = definition.settings.some(
    (field) => field.name === 'capture_frequency_hz',
  );
  const adapterSettingNames = [
    ...new Set([
      ...Object.keys(adapterSettings).filter((key) => key !== 'socket_path'),
      ...adapterSettingGroups.map((group) => group.setting.slice('adapter.settings.'.length)),
      ...(adapter.package ? ['service_instance'] : []),
      ...(definition.kind === 'camera' && definition.package
        ? ['service_instance', 'device_id', 'frequency_hz']
        : []),
    ]),
  ]
    .filter(
      (key) =>
        (!registryReference || (key !== 'device_id' && key !== 'service_instance')) &&
        !(key === 'frequency_hz' && nodeCaptureSetting),
    )
    .sort();
  return (
    <div className="node-graph-hardware-fields">
      <h3>Adapter</h3>
      {registryReference && (
        <p>
          {lang === 'cn' ? '机器人硬件引用' : 'Robot hardware reference'}{' '}
          <code>{registryReference}</code>
        </p>
      )}
      {adapterTypeGroup ? (
        <CatalogSelector
          group={adapterTypeGroup}
          disabled={!!registryReference || (!optionsCurrent && !adapterPreviewAvailable)}
          label={lang === 'cn' ? '适配器族' : 'Adapter family'}
          value={adapter.type}
          lang={lang}
          onChange={(value) =>
            onChange({
              adapter: {
                ...adapter,
                type: value,
                ...(definition.package ? { package: definition.package } : {}),
              },
            })
          }
        />
      ) : (
        <p role="status" className={options ? 'node-graph-error' : undefined}>
          {options
            ? lang === 'cn'
              ? '适配器选项不可用。请检查 EOS 服务。'
              : 'Adapter options are unavailable. Check the EOS service.'
            : lang === 'cn'
              ? '正在加载适配器选项…'
              : 'Loading adapter choices…'}
        </p>
      )}
      {adapterSettingNames.map((key) => {
        const group = settingOptionGroup(options, path, `adapter.settings.${key}`);

        const value = adapterSettings[key];
        if (
          !group &&
          value != null &&
          (typeof value === 'object' ||
            typeof value === 'boolean' ||
            (typeof value === 'number' && key !== 'frequency_hz'))
        ) {
          return (
            <ValueEditor
              key={key}
              name={key}
              value={value}
              lang={lang}
              onChange={(next) => setAdapter(key, next)}
            />
          );
        }
        return group ? (
          <CatalogSelector
            key={key}
            group={group}
            disabled={!optionsCurrent}
            pin={adapter.package}
            label={key}
            value={String(adapterSettings[key] || '')}
            lang={lang}
            onChange={(value) => setAdapter(key, value)}
          />
        ) : definition.kind === 'camera' &&
          definition.package &&
          (key === 'service_instance' || key === 'device_id') ? (
          <p key={key} role="status" className={options ? 'node-graph-error' : undefined}>
            {options
              ? lang === 'cn'
                ? `${key} 的已验证选项不可用。请检查软件包配置。`
                : `Verified ${key} choices are unavailable. Check package configuration.`
              : lang === 'cn'
                ? `正在加载 ${key} 选项…`
                : `Loading ${key} choices…`}
          </p>
        ) : (
          <SettingEditor
            key={key}
            name={key}
            dataType={adapterSettingDataType(key)}
            required={
              key === 'service_instance' ||
              (key === 'frequency_hz' && definition.kind === 'camera' && !!definition.package)
            }
            max={key === 'frequency_hz' ? 1000 : undefined}
            value={adapterSettings[key]}
            onChange={(value) => setAdapter(key, value)}
          />
        );
      })}
      <SettingEditor
        name="frame_id"
        dataType="string"
        required
        value={node.frame_id}
        onChange={(value) => onChange({ frame_id: String(value) })}
      />
      {(definition.kind === 'manipulator' || node.joint_names !== undefined) && (
        <SettingEditor
          name="joint_names"
          dataType="string_array"
          required
          value={node.joint_names}
          onChange={(value) => onChange({ joint_names: value as string[] })}
        />
      )}
    </div>
  );
}

function PortRateEditor({
  entry,
  entries,
  lang,
  onChange,
  onDisconnect,
}: {
  entry: GraphNode;
  entries: GraphNode[];
  lang: Language;
  onChange: (input: string, rate: { min?: number; max?: number }) => void;
  onDisconnect: (input: string, source: string, output: string) => void;
}): React.ReactElement {
  const [drafts, setDrafts] = useState<Record<string, { min: string; max: string }>>({});
  const [error, setError] = useState<Record<string, string>>({});
  const cn = lang === 'cn';
  const bindings = Object.entries(entry.node.inputs || {});
  useEffect(() => {
    setDrafts(
      Object.fromEntries(
        bindings.map(([name, binding]) => {
          const rate = portInput(binding).desired_rate_hz;
          return [
            name,
            {
              min: rate?.min === undefined ? '' : String(rate.min),
              max: rate?.max === undefined ? '' : String(rate.max),
            },
          ];
        }),
      ),
    );
    setError({});
  }, [entry.node.inputs]);
  const commit = (name: string): void => {
    const draft = drafts[name];
    if (!draft) return;
    const min = parseFrequency(draft.min);
    const max = parseFrequency(draft.max);
    if (min === null || max === null || (min !== undefined && max !== undefined && min > max)) {
      setError((current) => ({
        ...current,
        [name]: cn
          ? '期望频率必须为有限正数，且最小值不能大于最大值。'
          : 'Desired rates must be finite and positive, with minimum no greater than maximum.',
      }));
      return;
    }
    setError((current) => ({ ...current, [name]: '' }));
    onChange(name, {
      ...(min === undefined ? {} : { min }),
      ...(max === undefined ? {} : { max }),
    });
  };
  return (
    <section className="node-graph-port-rates">
      <h3>{cn ? '输入端口期望频率' : 'Input port desired rates'}</h3>
      {bindings.map(([name, binding]) => (
        <CollapsibleFieldset key={name} title={name}>
          <ul aria-label={cn ? '输入连接' : 'Input connections'}>
            {' '}
            {inputSources(binding).map((source) => {
              const producer = entries.find((item) => item.path === source.node);
              const rate = producer?.definition?.outputs.find(
                (port) => port.name === source.output,
              )?.frequency_hz;
              return (
                <li key={`${source.node}:${source.output}`}>
                  {source.node}.{source.output} · {typeof rate === 'number' ? `${rate} Hz` : '—'}{' '}
                  <button
                    type="button"
                    aria-label={`${COPY[lang].remove} ${name}`}
                    onClick={() => onDisconnect(name, source.node, source.output)}
                  >
                    ×
                  </button>
                </li>
              );
            })}
          </ul>
          {(['min', 'max'] as const).map((bound) => (
            <label key={bound}>
              {bound === 'min'
                ? cn
                  ? '期望最小值（Hz）'
                  : 'Desired minimum (Hz)'
                : cn
                  ? '期望最大值（Hz）'
                  : 'Desired maximum (Hz)'}
              <ControlInput
                type="number"
                min="0"
                step="any"
                value={drafts[name]?.[bound] ?? ''}
                onChange={(event) =>
                  setDrafts((current) => ({
                    ...current,
                    [name]: { ...current[name], [bound]: event.target.value },
                  }))
                }
                onBlur={() => commit(name)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') event.currentTarget.blur();
                }}
              />
            </label>
          ))}
          {error[name] && (
            <p role="alert" className="node-graph-error">
              {error[name]}
            </p>
          )}
        </CollapsibleFieldset>
      ))}
    </section>
  );
}

function DispatcherPartsEditor({
  entry,
  entries,
  lang,
  onParts,
}: {
  entry: GraphNode;
  entries: GraphNode[];
  lang: Language;
  onParts: (parts: DispatcherPart[]) => void;
}): React.ReactElement {
  const [nextHardware, setNextHardware] = useState('');
  const selected = Array.isArray(entry.node.settings?.parts)
    ? (entry.node.settings.parts as DispatcherPart[])
    : [];
  const partsSetting = entry.definition?.settings.find((setting) => setting.name === 'parts');
  const minimum = partsSetting?.min_items;
  const maximum = partsSetting?.max_items;
  const atCapacity = maximum !== undefined && selected.length >= maximum;
  const instance = entry.path.split('/')[1];
  const hardware = entries.filter(
    (candidate) =>
      candidate.path.startsWith(`eos/${instance}/hardware/`) &&
      candidate.definition?.inputs.some((port) => port.data_class === 'command'),
  );
  const claimedElsewhere = new Set(
    entries
      .filter(
        (candidate) => candidate.path !== entry.path && dispatcherBindings(candidate).length > 0,
      )
      .flatMap((candidate) => dispatcherBindings(candidate).map((part) => part.hardware_node)),
  );
  const available = hardware.filter(
    (candidate) =>
      !selected.some((part) => part.hardware_node === candidate.path) &&
      !claimedElsewhere.has(candidate.path),
  );
  const change = (index: number, update: Partial<DispatcherPart>): void =>
    onParts(selected.map((part, position) => (position === index ? { ...part, ...update } : part)));
  return (
    <section className="node-graph-binding">
      <h3>{lang === 'cn' ? '硬件部件端口' : 'Hardware part ports'}</h3>
      <p>
        {lang === 'cn'
          ? '每个硬件节点只能由一个 Dispatcher 拥有；端口继承硬件命令输入的数据契约。'
          : 'One Dispatcher owns each hardware node; ports inherit its command input data contract.'}
      </p>
      {(minimum !== undefined || maximum !== undefined) && (
        <small className="node-graph-setting__metadata">
          {minimum ?? 0}…{maximum ?? '∞'} {lang === 'cn' ? '个部件' : 'parts'}
        </small>
      )}
      {selected.map((part, index) => {
        const candidate = hardware.find((item) => item.path === part.hardware_node);
        const commands =
          candidate?.definition?.inputs.filter((port) => port.data_class === 'command') || [];
        return (
          <fieldset key={`${index}:${part.hardware_node}`}>
            <legend>{part.port || `${index + 1}`}</legend>
            <label>
              {lang === 'cn' ? '端口名称' : 'Port name'}
              <input
                value={part.port}
                onChange={(event) => change(index, { port: event.target.value.toLowerCase() })}
              />
            </label>
            <label>
              {lang === 'cn' ? '硬件节点' : 'Hardware node'}
              <select
                value={part.hardware_node}
                onChange={(event) => {
                  const chosen = hardware.find((item) => item.path === event.target.value);
                  onParts(
                    selected.map((item, position) =>
                      position === index
                        ? {
                            ...item,
                            hardware_node: event.target.value,
                            hardware_input:
                              chosen?.definition?.inputs.find(
                                (port) => port.data_class === 'command',
                              )?.name || '',
                          }
                        : item,
                    ),
                  );
                }}
              >
                <option value="">—</option>
                {hardware
                  .filter(
                    (item) =>
                      item.path === part.hardware_node ||
                      (!selected.some((other) => other.hardware_node === item.path) &&
                        !claimedElsewhere.has(item.path)),
                  )
                  .map((item) => (
                    <option key={item.path} value={item.path}>
                      {item.path}
                    </option>
                  ))}
              </select>
            </label>
            <label>
              {lang === 'cn' ? '命令输入' : 'Command input'}
              <select
                value={part.hardware_input}
                onChange={(event) => change(index, { hardware_input: event.target.value })}
              >
                {commands.map((port) => (
                  <option key={port.name} value={port.name}>
                    {port.name} · {port.data_type}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              onClick={() => onParts(selected.filter((_, position) => position !== index))}
            >
              {lang === 'cn' ? '移除部件' : 'Remove part'}
            </button>
          </fieldset>
        );
      })}
      <label>
        {lang === 'cn' ? '选择硬件部件' : 'Choose hardware part'}
        <select
          value={available.some((item) => item.path === nextHardware) ? nextHardware : ''}
          onChange={(event) => setNextHardware(event.target.value)}
        >
          <option value="">—</option>
          {available.map((item) => (
            <option key={item.path} value={item.path}>
              {item.path}
            </option>
          ))}
        </select>
      </label>
      <button
        type="button"
        disabled={atCapacity || !available.some((item) => item.path === nextHardware)}
        onClick={() => {
          const target = available.find((item) => item.path === nextHardware);
          const input = target?.definition?.inputs.find((port) => port.data_class === 'command');
          if (!target || !input) return;
          const base = target.node.id.replace(/[^a-z0-9_-]/g, '_');
          let port = base;
          for (let index = 2; selected.some((part) => part.port === port); index += 1)
            port = `${base.slice(0, 45)}_${index}`;
          onParts([...selected, { port, hardware_node: target.path, hardware_input: input.name }]);
          setNextHardware('');
        }}
      >
        {lang === 'cn' ? '添加部件端口' : 'Add part port'}
      </button>
    </section>
  );
}

export function GraphInspector({
  entry,
  graph,
  onGraphChange,
  entries,
  dataTypes,
  lang,
  options,
  optionsCurrent = true,
  optionsFailed = false,
  adapterPreviewAvailable = false,
  runId,
  activeRevision,
  currentRun,
  onChange,
  types,
  onEditMessage,
  onRename,
  onRemove,
  plane,
  graphPlanes,
  onMoveToPlane,
  liveInfo,
  readOnly,
}: {
  entry: GraphNode;
  graph: NodeGraph;
  onGraphChange: (edit: (graph: NodeGraph) => NodeGraph) => void;
  entries: GraphNode[];
  dataTypes: DataTypeDefinition[];
  lang: Language;
  options: NodeOptions | null;
  optionsCurrent?: boolean;
  optionsFailed?: boolean;
  adapterPreviewAvailable?: boolean;
  runId: string | null;
  activeRevision: string | null;
  currentRun: boolean;
  onChange: (change: Partial<NodeInstance>) => void;
  types: NodeTypeDefinition[];
  onEditMessage: (text: string, error?: boolean) => void;
  onRename: (id: string) => void;
  onRemove: () => void;
  plane: GraphPlane;
  graphPlanes: GraphPlane[];
  onMoveToPlane: (plane: GraphPlane) => void;
  liveInfo?: React.ReactNode;
  readOnly: boolean;
}): React.ReactElement {
  const copy = COPY[lang];
  const [id, setId] = useState(entry.node.id);
  const extensionSupport = entry.definition ? nodeExtensionSupport(entry.definition) : null;
  const bindingTarget =
    entries.find((target) => {
      const value = target.node.inputs?.command;
      return value && inputSources(value).some((source) => source.node === entry.path);
    })?.path || '';
  useEffect(() => setId(entry.node.id), [entry.path, entry.node.id]);
  const write = (update: (current: NodeGraph) => NodeGraph): void => {
    try {
      onGraphChange(update);
      onEditMessage('');
    } catch (error) {
      onEditMessage(error instanceof Error ? error.message : String(error), true);
    }
  };
  const poolOwner = graph.eos_instances?.[entry.path.split('/')[1]];

  return (
    <article className="node-graph-inspector workbench-article">
      <header className="workbench-article__intro">
        <h1>{entry.node.label || entry.node.id}</h1>
        <p>
          {entry.definition?.description ||
            (lang === 'cn'
              ? '当前目录没有定义说明。'
              : 'No definition description in this catalog.')}
        </p>
      </header>
      <section
        className="node-graph-profile-info workbench-article__group"
        aria-label={lang === 'cn' ? '节点信息' : 'Node information'}
      >
        {extensionSupport?.error && (
          <p role="alert" className="node-graph-error">
            {extensionSupport.error}
          </p>
        )}
        {(entry.definition?.lifecycle === 'adapter' ||
          entry.definition?.settings.some((field) => field.selector)) &&
          !optionsCurrent && (
            <p role={optionsFailed ? 'alert' : 'status'}>
              {optionsFailed
                ? lang === 'cn'
                  ? '选项刷新失败。请检查拥有方服务并刷新。'
                  : 'Choice refresh failed. Check the owner service and refresh.'
                : lang === 'cn'
                  ? '选项正在刷新；旧选项暂不可用。'
                  : 'Refreshing choices; previous choices are temporarily unavailable.'}
            </p>
          )}
        <NodeIdentity entry={entry} lang={lang} />
        <p>
          <strong>{copy.lifecycle}:</strong> {entry.definition?.lifecycle || '—'}
        </p>
        <MissingEndpointNotice entry={entry} lang={lang} />
        <NodeEndpointDetails entry={entry} lang={lang} />
        {currentRun && runId && activeRevision && (
          <NodeEndpointAvailability
            key={JSON.stringify([entry.path, runId, activeRevision])}
            path={entry.path}
            runId={runId}
            revision={activeRevision}
            lang={lang}
          />
        )}
        <NodeProfileInfo entry={entry} dataTypes={dataTypes} lang={lang} />
        {liveInfo}
      </section>
      <fieldset
        className="node-graph-readonly-fieldset node-graph-profile-settings workbench-article__section"
        disabled={readOnly}
        aria-label={copy.settings}
      >
        <h2>{copy.settings}</h2>
        <CollapsibleFieldset title={lang === 'cn' ? '节点标识' : 'Node identity'}>
          <label>
            {copy.id}
            <input
              value={id}
              onChange={(event) => setId(event.target.value.toLowerCase())}
              onBlur={() => {
                if (id !== entry.node.id) onRename(id.trim());
              }}
              onKeyDown={(event) => {
                if (event.key === 'Enter') event.currentTarget.blur();
              }}
            />
          </label>
          <label>
            {copy.label}
            <input
              value={entry.node.label}
              onChange={(event) => onChange({ label: event.target.value })}
            />
          </label>
          <label>
            {lang === 'cn' ? '实例描述' : 'Instance description'}
            <textarea
              rows={2}
              value={entry.node.description}
              onChange={(event) => onChange({ description: event.target.value })}
            />
          </label>
        </CollapsibleFieldset>
        <CollapsibleFieldset title={copy.capabilities}>
          <div className="node-graph-capabilities">
            {entry.definition?.capabilities.map((capability) => (
              <ToggleButton
                label={capability}
                key={capability}
                checked={entry.node.capabilities?.includes(capability) || false}
                onChange={(checked) =>
                  onChange({
                    capabilities: checked
                      ? [...(entry.node.capabilities || []), capability]
                      : (entry.node.capabilities || []).filter((item) => item !== capability),
                  })
                }
              />
            ))}
          </div>
        </CollapsibleFieldset>
        {/^(?:eos\.dispatcher|isos\.eos_dispatcher)\.primitive_/.test(entry.node.node_type) && (
          <section className="node-graph-binding">
            <h3>{lang === 'cn' ? '原语绑定' : 'Primitive binding'}</h3>
            <p className="node-graph-card__command-route">
              {lang === 'cn'
                ? 'UI → EOS · 直接类型化命令，经 EOS Dispatcher 准入；此控制端点不是图端口。'
                : 'UI → EOS · direct typed command through EOS Dispatcher admission; this control endpoint is not a graph port.'}
            </p>
            <p>
              {options?.primitive_bindings.find(
                (option) => option.node_type === entry.node.node_type,
              )?.reason || ''}
            </p>
            <label>
              {lang === 'cn' ? '目标硬件' : 'Target hardware'}
              <select
                value={bindingTarget}
                onChange={(event) =>
                  write((current) =>
                    bindPrimitiveTarget(current, types, entry.path, event.target.value),
                  )
                }
              >
                <option value="">—</option>
                {bindingTarget &&
                  !options?.targets.some((target) => target.path === bindingTarget) && (
                    <option value={bindingTarget}>{bindingTarget}</option>
                  )}
                {options?.targets
                  .filter(
                    (target) =>
                      target.device_kind ===
                      (entry.node.node_type.includes('_base') ? 'base' : 'manipulator'),
                  )
                  .map((target) => (
                    <option key={target.path} value={target.path} disabled={!target.available}>
                      {target.path}
                      {target.available ? '' : ` — ${target.reason || 'unavailable'}`}
                    </option>
                  ))}
              </select>
            </label>
            {!options && (
              <p role="status">
                {lang === 'cn' ? '节点选项服务不可用' : 'Node options service unavailable'}
              </p>
            )}
          </section>
        )}

        {!!entry.definition?.settings.length && (
          <section
            className="node-graph-settings-fields"
            aria-label={lang === 'cn' ? '节点参数' : 'Node parameters'}
          >
            <h3>{lang === 'cn' ? '节点参数' : 'Node parameters'}</h3>
            {entry.definition.settings
              .filter(
                (field) =>
                  !(isMultiDispatcher(entry.node.node_type) && field.name === 'parts') &&
                  !(
                    entry.node.node_type === partNodeType &&
                    ['hardware_node', 'hardware_input', 'input_mode', 'directions'].includes(
                      field.name,
                    )
                  ),
              )
              .map((field) => {
                const group = settingOptionGroup(options, entry.path, field.name);
                const update = (value: unknown): void => {
                  const settings = { ...entry.node.settings };
                  if (value === undefined) delete settings[field.name];
                  else settings[field.name] = value;
                  onChange({ settings });
                };
                const authored = entry.node.settings?.[field.name];
                const value = authored === undefined ? field.default : authored;
                const structured = [
                  'object',
                  'string_table',
                  'array',
                  'object_array',
                  'endpoint',
                ].includes(field.data_type);
                const defaultNote =
                  field.default === undefined || structured
                    ? undefined
                    : `${lang === 'cn' ? '默认值' : 'Default'} ${settingValue(field.default, field.data_type)}`;
                const browserInput = field.selector?.provider === 'ui';
                if (group && !browserInput)
                  return (
                    <CatalogSelector
                      key={field.name}
                      disabled={!optionsCurrent}
                      group={group}
                      pin={entry.node.package}
                      help={[defaultNote, field.description].filter(Boolean).join(' · ')}
                      label={field.name}
                      value={String(value ?? '')}
                      lang={lang}
                      onChange={(next) => {
                        if (next || !field.required) update(next || undefined);
                      }}
                    />
                  );
                if (field.selector)
                  return (
                    <div key={field.name} className="node-graph-catalog-selector">
                      {value !== null && typeof value === 'object' ? (
                        <>
                          <strong>{field.name}</strong>
                          <ConfigValues value={value} />
                        </>
                      ) : (
                        <label>
                          {field.name}
                          <input disabled value={value == null ? '' : String(value)} />
                        </label>
                      )}
                      {defaultNote && <small>{defaultNote}</small>}
                      {field.description && <small>{field.description}</small>}
                      <p role={browserInput ? 'alert' : 'status'} className="node-graph-error">
                        {browserInput
                          ? lang === 'cn'
                            ? '当前图不支持浏览器输入选择器。'
                            : 'Browser input selectors are unsupported by the current graph.'
                          : lang === 'cn'
                            ? '此节点的可用选项尚未就绪。请检查拥有方服务，然后刷新选项。'
                            : 'Options for this node are unavailable. Check the owner service, then refresh options.'}
                      </p>
                    </div>
                  );
                const editor = (
                  <SettingEditor
                    key={field.name}
                    lang={lang}
                    name={field.name}
                    dataType={field.data_type}
                    required={field.required}
                    description={field.description}
                    unit={field.unit}
                    min={field.min}
                    max={field.max}
                    minItems={field.min_items}
                    maxItems={field.max_items}
                    itemsSchema={field.items_schema}
                    choices={field.choices}
                    presentation={extensionSupport?.presentation[field.name]}
                    constraints={extensionSupport?.constraints[field.name]}
                    defaultValue={field.default}
                    value={field.data_type === 'object' ? authored : structured ? value : authored}
                    onChange={update}
                  />
                );
                return editor;
              })}
          </section>
        )}
        {entry.node.node_type === partNodeType && (
          <CollapsibleFieldset title={lang === 'cn' ? '部件配置' : 'Part configuration'}>
            <PartBindingEditor
              entry={entry}
              entries={entries}
              lang={lang}
              onChange={(binding) =>
                write((current) => setPartBinding(current, entry.path, binding, types))
              }
            />
          </CollapsibleFieldset>
        )}
        {isMultiDispatcher(entry.node.node_type) && (
          <DispatcherPartsEditor
            entry={entry}
            entries={entries}
            lang={lang}
            onParts={(parts) =>
              write((current) => setDispatcherParts(current, entry.path, parts, types))
            }
          />
        )}
        {entry.definition?.lifecycle === 'adapter' && (
          <CollapsibleFieldset title={lang === 'cn' ? '硬件配置' : 'Hardware configuration'}>
            <HardwareFields
              node={entry.node}
              path={entry.path}
              definition={entry.definition}
              options={options}
              optionsCurrent={optionsCurrent}
              adapterPreviewAvailable={adapterPreviewAvailable}
              lang={lang}
              onChange={onChange}
            />
          </CollapsibleFieldset>
        )}
        <CollapsibleFieldset title={lang === 'cn' ? '图平面' : 'Graph plane'}>
          <label>
            {lang === 'cn' ? '移动到平面' : 'Move to plane'}
            <select
              value={plane}
              onChange={(event) => onMoveToPlane(event.target.value as GraphPlane)}
            >
              {graphPlanes.map((item) => (
                <option value={item} key={item}>
                  {planeLabel(item, lang)}
                </option>
              ))}
            </select>
          </label>
        </CollapsibleFieldset>
        <PortRateEditor
          entry={entry}
          entries={entries}
          lang={lang}
          onDisconnect={(input, source, output) =>
            onGraphChange((current) => disconnectInput(current, entry.path, input, source, output))
          }
          onChange={(input, rate) =>
            onGraphChange((current) => updateDesiredRate(current, entry.path, input, rate))
          }
        />
        {entry.node.node_type === poolWriterType && (
          <CollapsibleFieldset title={lang === 'cn' ? '池写入配置' : 'Pool writer configuration'}>
            <PoolWriterEditor
              entry={entry}
              pools={poolOwner?.pools || {}}
              lang={lang}
              disabled={readOnly}
              budget={poolOwner?.pool_budget_bytes}
              recommendedBytes={
                dataTypes.find((type) => type.id === entry.definition?.outputs[0]?.data_type)
                  ?.max_payload_bytes
              }
              onChange={(id, limits) =>
                write((current) => setWriterPool(current, entry.path, id, types, dataTypes, limits))
              }
            />
          </CollapsibleFieldset>
        )}
        <NodeProfileFields
          entry={entry}
          graph={graph}
          lang={lang}
          onChange={onChange}
          onGraphChange={onGraphChange}
          writerSizing={entry.node.node_type === poolWriterType}
        />
        <button type="button" className="node-graph-remove" onClick={onRemove}>
          {copy.remove}
        </button>
      </fieldset>
    </article>
  );
}

/** Both the canvas and inspector author the same binding through an atomic graph edit. */
export function PartBindingEditor({
  entry,
  entries,
  lang,
  disabled = false,
  onChange,
  onLayout,
}: {
  entry: GraphNode;
  entries: GraphNode[];
  lang: Language;
  disabled?: boolean;
  onChange: (binding: PartBinding) => void;
  onLayout?: () => void;
}): React.ReactElement {
  const binding = dispatcherBindings(entry)[0];
  const claimed = new Set(
    entries
      .filter((item) => item.path !== entry.path)
      .flatMap(dispatcherBindings)
      .map((part) => part.hardware_node),
  );
  const hardware = entries.filter(
    (item) =>
      sameEosInstance(entry.path, item.path) &&
      item.path.includes('/hardware/') &&
      item.definition?.inputs.some((port) => port.data_class === 'command'),
  );
  const target = hardware.find((item) => item.path === binding.hardware_node);
  const commands = target?.definition?.inputs.filter((port) => port.data_class === 'command') || [];
  const convertible =
    target?.node.node_type === 'eos.hardware.mock.arm@v0.2' &&
    !target.node.package &&
    commands.some(
      (port) =>
        port.name === binding.hardware_input && port.data_type === 'joint_position_command@v0.2',
    );
  const joints =
    target?.node.joint_names ||
    (convertible ? Array.from({ length: 6 }, (_, index) => `joint_${index + 1}`) : []);
  const update = (change: Partial<PartBinding>): void => onChange({ ...binding, ...change });
  return (
    <fieldset
      disabled={disabled}
      className="node-part-binding nodrag nowheel"
      onPointerDown={(event) => event.stopPropagation()}
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <legend>{lang === 'cn' ? '部件绑定' : 'Part binding'}</legend>
      <label>
        {lang === 'cn' ? '硬件节点' : 'Hardware node'}
        <select
          value={binding.hardware_node}
          onChange={(event) => {
            const chosen = hardware.find((item) => item.path === event.target.value);
            update({
              hardware_node: event.target.value,
              hardware_input:
                chosen?.definition?.inputs.find((port) => port.data_class === 'command')?.name ||
                '',
              input_mode: 'direct',
              directions: {},
            });
          }}
        >
          <option value="">{lang === 'cn' ? '选择硬件' : 'Choose hardware'}</option>
          {binding.hardware_node && !target && (
            <option value={binding.hardware_node} disabled>
              {binding.hardware_node} · {lang === 'cn' ? '不可用' : 'unavailable'}
            </option>
          )}
          {hardware.map((item) => (
            <option key={item.path} value={item.path} disabled={claimed.has(item.path)}>
              {item.node.label || item.node.id} · {item.path}
              {claimed.has(item.path) ? (lang === 'cn' ? ' · 已绑定' : ' · owned') : ''}
            </option>
          ))}
        </select>
      </label>
      <label>
        {lang === 'cn' ? '命令输入' : 'Command input'}
        <select
          value={binding.hardware_input}
          disabled={!target}
          onChange={(event) =>
            update({ hardware_input: event.target.value, input_mode: 'direct', directions: {} })
          }
        >
          <option value="">—</option>
          {binding.hardware_input &&
            !commands.some((port) => port.name === binding.hardware_input) && (
              <option value={binding.hardware_input} disabled>
                {binding.hardware_input} · {lang === 'cn' ? '不可用' : 'unavailable'}
              </option>
            )}
          {commands.map((port) => (
            <option key={port.name} value={port.name}>
              {port.name} · {port.data_type}
            </option>
          ))}
        </select>
      </label>
      <label>
        {lang === 'cn' ? '输入模式' : 'Input mode'}
        <select
          value={binding.input_mode || 'direct'}
          onChange={(event) =>
            update({ input_mode: event.target.value as PartBinding['input_mode'] })
          }
        >
          <option value="direct">{lang === 'cn' ? '直接命令' : 'Direct'}</option>
          <option value="delta" disabled={!convertible}>
            {lang === 'cn' ? '增量（rad）' : 'Delta (rad)'}
          </option>
        </select>
      </label>
      {!convertible && (
        <small>
          {lang === 'cn'
            ? '增量和方向转换目前支持模拟机械臂。'
            : 'Delta and direction conversion currently support the mock arm.'}
        </small>
      )}
      {convertible && (
        <details onToggle={onLayout}>
          <summary>{lang === 'cn' ? '关节方向' : 'Joint directions'}</summary>
          {joints.map((joint) => (
            <label key={joint}>
              {joint}
              <select
                aria-label={`${joint} ${lang === 'cn' ? '方向' : 'direction'}`}
                value={binding.directions?.[joint] ?? 1}
                onChange={(event) =>
                  update({
                    directions: {
                      ...binding.directions,
                      [joint]: Number(event.target.value) as 1 | -1,
                    },
                  })
                }
              >
                <option value={1}>{lang === 'cn' ? '+1 正向' : '+1 Normal'}</option>
                <option value={-1}>{lang === 'cn' ? '−1 反向' : '−1 Reversed'}</option>
              </select>
            </label>
          ))}
        </details>
      )}
      <small>
        {lang === 'cn'
          ? '更改绑定或模式会断开原输入连线。'
          : 'Changing binding or mode disconnects the prior input.'}
      </small>
    </fieldset>
  );
}

export function PoolWriterEditor({
  entry,
  pools,
  lang,
  disabled,
  budget,
  recommendedBytes,
  onChange,
}: {
  entry: GraphNode;
  pools: Record<string, EosPoolDefinition>;
  lang: Language;
  disabled?: boolean;
  budget?: number;
  recommendedBytes?: number;
  onChange: (id: string, limits?: WriterPoolLimits) => void;
}): React.ReactElement {
  const [name, setName] = useState('');
  const source = entry.node.inputs?.data ? inputSources(entry.node.inputs.data)[0] : undefined;
  const bound = Object.entries(pools).filter(
    ([, pool]) => pool.source_node === entry.path && pool.source_port === 'data',
  );
  const [choice, setChoice] = useState('');
  const selected = bound.some(([id]) => id === choice) ? choice : bound[0]?.[0] || '';
  const type = entry.definition?.outputs[0]?.data_type;
  return (
    <fieldset
      className="node-part-binding nodrag nowheel"
      disabled={disabled}
      onPointerDown={(event) => event.stopPropagation()}
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <legend>{lang === 'cn' ? '数据池写入' : 'Pool writer'}</legend>
      <small>
        {lang === 'cn' ? '来源' : 'Source'}:{' '}
        {source
          ? `${source.node}.${source.output}`
          : lang === 'cn'
            ? '连接 data 输入'
            : 'Connect data input'}
      </small>
      <label>
        {lang === 'cn' ? '目标池' : 'Destination pool'}
        <select
          aria-label="Destination pool"
          value={selected}
          disabled={!type}
          onChange={(event) => {
            if (event.target.value) {
              setChoice(event.target.value);
              onChange(event.target.value);
            }
          }}
        >
          <option value="">—</option>
          {Object.entries(pools).map(([id, pool]) => (
            <option
              key={id}
              value={id}
              disabled={
                pool.type_id !== type ||
                pool.source_node !== entry.path ||
                pool.source_port !== 'data'
              }
            >
              {id}
            </option>
          ))}
        </select>
      </label>
      <label>
        {lang === 'cn' ? '新池 ID' : 'New pool ID'}
        <input
          aria-label="New pool ID"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
      </label>
      <button
        type="button"
        disabled={!type || !name}
        onClick={() => {
          onChange(name);
          setChoice(name);
        }}
      >
        {lang === 'cn' ? '创建 / 绑定' : 'Create / bind'}
      </button>
      {selected && (
        <PoolSizing
          key={`${selected}:${pools[selected].max_sample_bytes}:${pools[selected].capacity_bytes}:${budget}`}
          pool={pools[selected]}
          budget={budget || 1024 * 1024 * 1024}
          recommendedBytes={recommendedBytes}
          lang={lang}
          onChange={(limits) => onChange(selected, limits)}
        />
      )}
      {bound.length > 0 && (
        <small>
          {lang === 'cn' ? '写入池' : 'Writes to'}: {bound.map(([id]) => id).join(', ')}
        </small>
      )}
      <small>
        {type || '—'} ·{' '}
        {lang === 'cn' ? '默认仅保留最新样本' : 'Latest sample; history off by default'}
      </small>
    </fieldset>
  );
}

function PoolSizing({
  pool,
  budget,
  recommendedBytes,
  lang,
  onChange,
}: {
  pool: EosPoolDefinition;
  budget: number;
  recommendedBytes?: number;
  lang: Language;
  onChange: (limits: WriterPoolLimits) => void;
}): React.ReactElement {
  const mib = 1024 * 1024;
  const [sample, setSample] = useState(String(pool.max_sample_bytes / mib));
  const [capacity, setCapacity] = useState(String(pool.capacity_bytes / mib));
  const [total, setTotal] = useState(String(budget / mib));
  const values = {
    max_sample_bytes: Number(sample) * mib,
    capacity_bytes: Number(capacity) * mib,
    pool_budget_bytes: Number(total) * mib,
  };
  const valid =
    Object.values(values).every((value) => Number.isSafeInteger(value) && value > 0) &&
    values.capacity_bytes >= values.max_sample_bytes * 2 + (pool.history?.max_bytes || 0) &&
    values.capacity_bytes <= values.pool_budget_bytes;
  return (
    <details>
      <summary>{lang === 'cn' ? '样本与内存预算' : 'Sample and memory limits'}</summary>
      <label>
        {lang === 'cn' ? '最大样本 (MiB)' : 'Max sample (MiB)'}
        <ControlInput
          aria-label="Max sample (MiB)"
          type="number"
          min="0"
          step="any"
          value={sample}
          onChange={(event) => setSample(event.target.value)}
        />
      </label>
      <label>
        {lang === 'cn' ? '池容量 (MiB)' : 'Pool capacity (MiB)'}
        <ControlInput
          aria-label="Pool capacity (MiB)"
          type="number"
          min="0"
          step="any"
          value={capacity}
          onChange={(event) => setCapacity(event.target.value)}
        />
      </label>
      <label>
        {lang === 'cn' ? 'EOS 总预算 (MiB)' : 'EOS total budget (MiB)'}
        <ControlInput
          aria-label="EOS total budget (MiB)"
          type="number"
          min="0"
          step="any"
          value={total}
          onChange={(event) => setTotal(event.target.value)}
        />
      </label>
      {pool.type_id === 'image_frame@v0.2' && (
        <small>
          {lang === 'cn'
            ? '4K RGB 的 JSON/base64 样本约 32 MiB；8K 约 127 MiB。总预算还需覆盖所有输出、读取和运行时开销。'
            : '4K RGB JSON/base64 samples need about 32 MiB; 8K about 127 MiB. Total budget must also cover all outputs, reads and runtime overhead.'}
        </small>
      )}
      {recommendedBytes && values.max_sample_bytes > recommendedBytes && (
        <small role="status">
          {lang === 'cn'
            ? '超过建议大小；可配置更大图像，但会增加复制、延迟和内存成本。'
            : 'Above recommended size: larger images are supported with increased copying, latency and memory cost.'}
        </small>
      )}
      {!valid && (
        <small role="alert">
          {lang === 'cn'
            ? '容量至少覆盖两个样本及历史，且不超过总预算。'
            : 'Capacity must cover two samples plus history and fit the total budget.'}
        </small>
      )}
      <button type="button" disabled={!valid} onClick={() => onChange(values)}>
        {lang === 'cn' ? '应用内存限制' : 'Apply memory limits'}
      </button>
    </details>
  );
}
