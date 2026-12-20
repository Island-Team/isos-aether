import { request } from '@/services/isos/api-client';
import type { GraphRunIdentity } from '@/services/isos/deployment';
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
  claimedHardware,
  disconnectInput,
  poolWriterType,
  setDispatcherParts,
  setPartBinding,
  setWriterPool,
  isMultiDispatcher,
  inputSources,
  dispatcherBindings,
  partNodeType,
  type WriterPoolLimits,
  type DispatcherPart,
  type PartBinding,
  type GraphNode,
  sameEosInstance,
} from './node-graph-edits';
import { CatalogSelector, settingOptionGroup } from './CatalogSelector';
import { nodeExtensionSupport } from './node-extensions';
import { NodeProfileFields, NodeProfileInfo, ValueEditor } from './NodeLimitsInspector';
import { CollapsibleFieldset } from '@/components/ui/CollapsibleFieldset';
import {
  MissingEndpointNotice,
  NodeEndpointAvailability,
  NodeEndpointDetails,
  NodeIdentity,
} from './NodeDetails';
import { adapterSettingDataType, SettingEditor } from './SettingEditor';

const openAIType = 'ei.cognition.model.openai@v0.2';

type OpenAIConnection = { api_key_ref?: string; connection_profile?: string };

function OpenAIConnectionEditor({
  baseUrl,
  model,
  profile,
  stored,
  lang,
  onChange,
}: {
  baseUrl: string;
  model: string;
  profile: string;
  stored: boolean;
  lang: Language;
  onChange: (connection?: OpenAIConnection) => void;
}): React.ReactElement {
  const cn = lang === 'cn';
  const [url, setUrl] = useState(baseUrl);
  const [name, setName] = useState(profile);
  const [selectedModel, setSelectedModel] = useState(model);
  const [key, setKey] = useState('');
  const [saved, setSaved] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(false);
  const active = React.useRef<AbortController>();
  const update = React.useRef(onChange);
  update.current = onChange;
  useEffect(() => () => active.current?.abort(), []);

  const save = async (): Promise<void> => {
    const controller = new AbortController();
    active.current = controller;
    setPending(true);
    setError(false);
    setSaved(false);
    try {
      const result = await request<OpenAIConnection>(
        '/model-credentials',
        'POST',
        {
          base_url: url,
          api_key: key,
          ...(name ? { connection_profile: name, model: selectedModel } : {}),
        },
        controller.signal,
      );
      if (!controller.signal.aborted) {
        setKey('');
        setUrl('');
        setSelectedModel('');
        setSaved(true);
        update.current(result);
      }
    } catch {
      if (!controller.signal.aborted) setError(true);
    } finally {
      if (!controller.signal.aborted) setPending(false);
    }
  };

  return (
    <div className="node-graph-setting">
      <label>
        {cn ? '连接配置名称' : 'Connection profile'}
        <ControlInput
          value={name}
          placeholder={cn ? '例如 mujoco-openai' : 'e.g. mujoco-openai'}
          disabled={pending}
          onChange={(event) => {
            setName(event.target.value);
            setSaved(false);
          }}
        />
      </label>
      {name && (
        <label>
          {cn ? '模型名称' : 'Model name'}
          <ControlInput
            autoComplete="off"
            value={selectedModel}
            disabled={pending}
            onChange={(event) => setSelectedModel(event.target.value)}
          />
        </label>
      )}
      <label>
        {cn ? '基础 URL' : 'Base URL'}
        <ControlInput
          type="password"
          autoComplete="off"
          value={url}
          placeholder={
            profile
              ? cn
                ? '输入本地服务 URL'
                : 'Enter local service URL'
              : stored
                ? cn
                  ? '已保存连接'
                  : 'Connection saved'
                : undefined
          }
          disabled={pending}
          onChange={(event) => setUrl(event.target.value)}
        />
      </label>
      <label>
        {cn ? 'API 密钥' : 'API key'}
        <ControlInput
          type="password"
          autoComplete="new-password"
          value={key}
          placeholder={
            name
              ? cn
                ? '可选密钥，留空则不认证'
                : 'Optional key, empty for no authentication'
              : stored
                ? cn
                  ? '输入密钥以替换连接'
                  : 'Enter key for replacement'
                : undefined
          }
          disabled={pending}
          onChange={(event) => setKey(event.target.value)}
        />
      </label>
      <button
        type="button"
        onClick={() => void save()}
        disabled={
          !url ||
          pending ||
          (!!name && (!/^[a-z][a-z0-9_-]{0,47}$/.test(name) || !selectedModel.trim()))
        }
      >
        {cn ? '保存连接' : 'Save private connection'}
      </button>
      {stored && (
        <button type="button" disabled={pending} onClick={() => onChange()}>
          {cn ? '解除连接绑定' : 'Unlink connection'}
        </button>
      )}
      {saved && <p role="status">{cn ? '已保存本地连接。' : 'Local connection saved.'}</p>}
      {error && (
        <p role="alert">{cn ? '无法保存专用连接。' : 'Could not save the private connection.'}</p>
      )}
    </div>
  );
}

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
  lang,
  onChange,
}: {
  node: NodeInstance;
  path: string;
  definition: NodeTypeDefinition;
  options: NodeOptions | null;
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
    onChange({ adapter: { ...adapter, settings: { ...adapterSettings, [key]: value } } });
  };
  const adapterTypeGroup = settingOptionGroup(options, path, 'adapter.type');
  const nodeCaptureSetting = definition.settings?.some(
    (field) => field.name === 'capture_frequency_hz',
  );
  const adapterSettingNames = [
    ...new Set([
      ...Object.keys(adapterSettings).filter((key) => key !== 'socket_path'),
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
          disabled={!!registryReference}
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
              ? '节点库中没有适配器族。'
              : 'The node library has no matching adapter families.'
            : lang === 'cn'
              ? '正在加载适配器选项…'
              : 'Loading adapter choices…'}
        </p>
      )}
      {adapterSettingNames.map((key) => {
        const value = adapterSettings[key];
        if (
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
        return (
          <SettingEditor
            key={key}
            field={{
              name: key,
              data_type: adapterSettingDataType(key),
              required:
                key === 'service_instance' ||
                (key === 'frequency_hz' && definition.kind === 'camera' && !!definition.package),
              max: key === 'frequency_hz' ? 1000 : undefined,
            }}
            value={adapterSettings[key]}
            onChange={(value) => setAdapter(key, value)}
          />
        );
      })}
      <SettingEditor
        field={{ name: 'frame_id', data_type: 'string', required: true }}
        value={node.frame_id}
        onChange={(value) => onChange({ frame_id: String(value) })}
      />
      {(definition.kind === 'manipulator' || node.joint_names !== undefined) && (
        <SettingEditor
          field={{ name: 'joint_names', data_type: 'string_array', required: true }}
          value={node.joint_names}
          onChange={(value) => onChange({ joint_names: value as string[] })}
        />
      )}
    </div>
  );
}

function PortConnections({
  entry,
  lang,
  onDisconnect,
}: {
  entry: GraphNode;
  lang: Language;
  onDisconnect: (input: string, source: string, output: string) => void;
}): React.ReactElement {
  return (
    <section className="node-graph-port-connections">
      <h3>{lang === 'cn' ? '输入连接' : 'Input connections'}</h3>
      {Object.entries(entry.node.inputs || {}).map(([name, binding]) => (
        <CollapsibleFieldset key={name} title={name}>
          <ul>
            {inputSources(binding).map((source) => (
              <li key={`${source.node}:${source.output}`}>
                {source.node}.{source.output}{' '}
                <button
                  type="button"
                  aria-label={`${COPY[lang].remove} ${name}`}
                  onClick={() => onDisconnect(name, source.node, source.output)}
                >
                  ×
                </button>
              </li>
            ))}
          </ul>
        </CollapsibleFieldset>
      ))}
    </section>
  );
}

function commandInputs(node?: GraphNode) {
  return node?.definition?.inputs.filter((port) => port.data_class === 'command') ?? [];
}

function dispatcherHardware(path: string, entries: GraphNode[]): GraphNode[] {
  return entries.filter(
    (entry) =>
      sameEosInstance(path, entry.path) &&
      entry.path.split('/')[2] === 'hardware' &&
      commandInputs(entry).length > 0,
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
  const selected = dispatcherBindings(entry);
  const partsSetting = entry.definition?.settings.find((setting) => setting.name === 'parts');
  const minimum = partsSetting?.min_items;
  const maximum = partsSetting?.max_items;
  const atCapacity = maximum !== undefined && selected.length >= maximum;
  const hardware = dispatcherHardware(entry.path, entries);
  const claimed = claimedHardware(entries, entry.path);
  const available = hardware.filter(
    (candidate) =>
      !selected.some((part) => part.hardware_node === candidate.path) &&
      !claimed.has(candidate.path),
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
        const commands = commandInputs(candidate);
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
                  change(index, {
                    hardware_node: event.target.value,
                    hardware_input: commandInputs(chosen)[0]?.name ?? '',
                  });
                }}
              >
                <option value="">—</option>
                {hardware
                  .filter(
                    (item) =>
                      item.path === part.hardware_node ||
                      (!selected.some((other) => other.hardware_node === item.path) &&
                        !claimed.has(item.path)),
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
          const input = commandInputs(target)[0];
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
  interactionRun,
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
  interactionRun: GraphRunIdentity | null;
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
        <NodeIdentity entry={entry} lang={lang} />
        <p>
          <strong>{copy.lifecycle}:</strong> {entry.definition?.lifecycle || '—'}
        </p>
        <MissingEndpointNotice entry={entry} lang={lang} />
        <NodeEndpointDetails entry={entry} lang={lang} />
        {interactionRun && (
          <NodeEndpointAvailability
            key={JSON.stringify([entry.path, interactionRun.runId, interactionRun.revision])}
            path={entry.path}
            runId={interactionRun.runId}
            revision={interactionRun.revision}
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
            {entry.definition?.capabilities?.map((capability) => (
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
        {!!entry.definition?.settings?.length && (
          <section
            className="node-graph-settings-fields"
            aria-label={lang === 'cn' ? '节点参数' : 'Node parameters'}
          >
            <h3>{lang === 'cn' ? '节点参数' : 'Node parameters'}</h3>
            {entry.node.node_type === openAIType && (
              <OpenAIConnectionEditor
                key={JSON.stringify([
                  entry.path,
                  entry.node.settings?.base_url,
                  entry.node.settings?.api_key_ref,
                  entry.node.settings?.connection_profile,
                ])}
                baseUrl={String(
                  entry.node.settings?.connection_profile || entry.node.settings?.api_key_ref
                    ? ''
                    : (entry.node.settings?.base_url ??
                        entry.definition.settings.find((field) => field.name === 'base_url')
                          ?.default ??
                        ''),
                )}
                model={String(entry.node.settings?.model ?? '')}
                profile={String(entry.node.settings?.connection_profile ?? '')}
                stored={
                  typeof entry.node.settings?.api_key_ref === 'string' ||
                  typeof entry.node.settings?.connection_profile === 'string'
                }
                lang={lang}
                onChange={(connection) => {
                  const settings = { ...entry.node.settings };
                  if (connection?.connection_profile) {
                    if (settings.connection_profile === connection.connection_profile) return;
                    settings.connection_profile = connection.connection_profile;
                    delete settings.api_key_ref;
                    delete settings.api_key_env;
                    delete settings.base_url;
                    delete settings.model;
                  } else if (connection?.api_key_ref) {
                    settings.api_key_ref = connection.api_key_ref;
                    delete settings.connection_profile;
                    delete settings.api_key_env;
                    delete settings.base_url;
                  } else {
                    delete settings.api_key_ref;
                    delete settings.connection_profile;
                  }
                  onChange({ settings });
                }}
              />
            )}
            {entry.definition.settings
              .filter(
                (field) =>
                  !(isMultiDispatcher(entry.node.node_type) && field.name === 'parts') &&
                  !(
                    entry.node.node_type === openAIType &&
                    (['base_url', 'api_key_ref', 'connection_profile'].includes(field.name) ||
                      (!!entry.node.settings?.connection_profile &&
                        ['model', 'api_key_env'].includes(field.name)))
                  ) &&
                  !(
                    entry.node.node_type === partNodeType &&
                    ['hardware_node', 'hardware_input', 'input_mode', 'directions'].includes(
                      field.name,
                    )
                  ),
              )
              .map((field) => {
                const openAI = entry.node.node_type === openAIType;
                const optionsField = entry.definition?.settings?.find(
                  (item) => item.name === 'reasoning_options',
                );
                const options = entry.node.settings?.reasoning_options ?? optionsField?.default;
                const choices = Array.isArray(options)
                  ? options.filter((item): item is string => typeof item === 'string')
                  : [];
                const effectiveField =
                  openAI && field.name === 'reasoning_options'
                    ? { ...field, data_type: 'string_array' as const }
                    : openAI && field.name === 'reasoning_effort'
                      ? { ...field, choices }
                      : field;
                return (
                  <SettingEditor
                    key={field.name}
                    field={effectiveField}
                    lang={lang}
                    value={entry.node.settings?.[field.name]}
                    presentation={extensionSupport?.presentation[field.name]}
                    constraints={extensionSupport?.constraints[field.name]}
                    onChange={(value) => {
                      const settings = { ...entry.node.settings };
                      if (value === undefined) delete settings[field.name];
                      else settings[field.name] = value;
                      if (
                        openAI &&
                        (field.name === 'base_url' || (field.name === 'api_key_env' && value))
                      )
                        delete settings.api_key_ref;
                      if (openAI && field.name === 'reasoning_options') {
                        const available = value ?? optionsField?.default;
                        if (
                          !Array.isArray(available) ||
                          !available.includes(settings.reasoning_effort)
                        )
                          delete settings.reasoning_effort;
                      }
                      onChange({ settings });
                    }}
                  />
                );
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
        <PortConnections
          entry={entry}
          lang={lang}
          onDisconnect={(input, source, output) =>
            onGraphChange((current) => disconnectInput(current, entry.path, input, source, output))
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
  const claimed = claimedHardware(entries, entry.path);
  const hardware = dispatcherHardware(entry.path, entries);
  const target = hardware.find((item) => item.path === binding.hardware_node);
  const commands = commandInputs(target);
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
              hardware_input: commandInputs(chosen)[0]?.name ?? '',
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
  const [draft, setDraft] = useState({
    max_sample_bytes: String(pool.max_sample_bytes / mib),
    capacity_bytes: String(pool.capacity_bytes / mib),
    pool_budget_bytes: String(budget / mib),
  });
  const fields = [
    { key: 'max_sample_bytes', en: 'Max sample (MiB)', cn: '最大样本 (MiB)' },
    { key: 'capacity_bytes', en: 'Pool capacity (MiB)', cn: '池容量 (MiB)' },
    { key: 'pool_budget_bytes', en: 'EOS total budget (MiB)', cn: 'EOS 总预算 (MiB)' },
  ] as const;
  const values = {
    max_sample_bytes: Number(draft.max_sample_bytes) * mib,
    capacity_bytes: Number(draft.capacity_bytes) * mib,
    pool_budget_bytes: Number(draft.pool_budget_bytes) * mib,
  };
  const valid =
    Object.values(values).every((value) => Number.isSafeInteger(value) && value > 0) &&
    values.capacity_bytes >= values.max_sample_bytes * 2 + (pool.history?.max_bytes || 0) &&
    values.capacity_bytes <= values.pool_budget_bytes;
  return (
    <details>
      <summary>{lang === 'cn' ? '样本与内存预算' : 'Sample and memory limits'}</summary>
      {fields.map(({ key, en, cn }) => (
        <label key={key}>
          {lang === 'cn' ? cn : en}
          <ControlInput
            aria-label={en}
            type="number"
            min="0"
            step="any"
            value={draft[key]}
            onChange={(event) => setDraft({ ...draft, [key]: event.target.value })}
          />
        </label>
      ))}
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
