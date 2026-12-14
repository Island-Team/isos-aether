import React, { useEffect, useId, useState } from 'react';
import { type Edge } from 'reactflow';
import {
  type DataTypeDefinition,
  type NodeGraphDiagnostic,
  type NodeSource,
  type ValidatedEdge,
} from '@/services/isos/node-graph';
import { type ProcessStatus } from '@/services/isos/deployment';
import { type Language } from '@/types';
import { portInput, type GraphNode } from './node-graph-edits';
import { edgeContracts, edgeInputDiagnostics, parsePriority } from './edge-editing';
import { ControlInput } from '@/components/ui/ControlInput';

export function EdgeInspector({
  edge,
  entries,
  dataTypes = [],
  diagnostics,
  validated,
  processStatus,
  lang,
  qos,
}: {
  edge: Edge;
  entries: GraphNode[];
  dataTypes?: DataTypeDefinition[];
  diagnostics: NodeGraphDiagnostic[];
  validated: boolean;
  processStatus: ProcessStatus | null;
  lang: Language;
  qos?: Omit<EdgeQosProps, 'lang' | 'producerHint'>;
}): React.ReactElement {
  const { sourceType, targetType, sourcePort, targetPort, sourceIdl } = edgeContracts(
    entries,
    edge,
    dataTypes,
  );
  const binding = entries.find((item) => item.path === edge.target)?.node.inputs?.[
    String(edge.targetHandle).replace(/^in:/, '')
  ];
  const desired = binding ? portInput(binding).desired_rate_hz : undefined;
  const declaration =
    sourcePort?.delivery_mode === 'declaration' && targetPort?.delivery_mode === 'declaration';
  const protocol = sourcePort?.contract;
  const units = [
    ...new Set(
      Object.values(sourceIdl?.schema?.properties || {})
        .map((field) => field['x-unit'])
        .filter(Boolean),
    ),
  ];
  const issues = validated
    ? edgeInputDiagnostics(
        { ...edge, inputIndex: edge.data?.inputIndex, inputCount: edge.data?.inputCount },
        diagnostics,
      )
    : [];
  return (
    <article className="node-graph-edge-idl workbench-article">
      <header className="workbench-article__intro">
        <h1>
          {declaration
            ? lang === 'cn'
              ? '静态拓扑连接'
              : 'Static topology link'
            : lang === 'cn'
              ? '实时数据连接'
              : 'Live data connection'}
        </h1>
        <p>
          <code>
            {edge.source}.{sourcePort?.name || '—'}
          </code>{' '}
          →{' '}
          <code>
            {edge.target}.{targetPort?.name || '—'}
          </code>
        </p>
      </header>
      <section className="workbench-article__group">
        {declaration ? (
          <p>
            {lang === 'cn'
              ? '此连接只声明节点顺序，不传输数据。'
              : 'This link declares node order and carries no data.'}
          </p>
        ) : (
          <>
            <p>
              {lang === 'cn' ? '通道' : 'Channel'}: {sourcePort?.transport || '—'} ·{' '}
              {lang === 'cn' ? '传送方式' : 'Delivery'}: {sourcePort?.delivery_mode || '—'}
            </p>
            <p>
              {lang === 'cn' ? '源官方频率' : 'Official source frequency'}:{' '}
              {typeof sourcePort?.frequency_hz === 'number' ? `${sourcePort.frequency_hz} Hz` : '—'}
            </p>
            <p>
              {lang === 'cn' ? '目标输入期望范围' : 'Destination input desired range'}:{' '}
              {desired?.min ?? '—'}–{desired?.max ?? '—'} Hz
            </p>
            <p>
              {lang === 'cn' ? '协议' : 'Protocol'}:{' '}
              {protocol ? `${protocol.owner}/${protocol.id}@${protocol.version}` : '—'}
            </p>
            <p>
              {lang === 'cn' ? '数据类型' : 'Payload type'}: {sourceType || '—'}
              {units.length ? ` · ${units.join(', ')}` : ''}
            </p>
            {sourceIdl && (
              <p>
                {sourceIdl.codec} · {sourceIdl.media_type} · {sourceIdl.max_payload_bytes} bytes ·{' '}
                {lang === 'cn' ? '字段' : 'Fields'}:{' '}
                {Object.keys(sourceIdl.schema?.properties || {}).join(', ') || '—'}
              </p>
            )}
          </>
        )}
        {sourceType !== targetType && (
          <p role="alert">{lang === 'cn' ? '载荷类型不匹配。' : 'Payload types do not match.'}</p>
        )}
        {issues.map((issue, index) => (
          <p role="alert" key={index}>
            {issue.message}
          </p>
        ))}
        <p>
          {lang === 'cn' ? '部署状态' : 'Deployment state'}: {processStatus?.state || '—'}
        </p>
      </section>
      {qos && !declaration && (
        <EdgeQosInspector {...qos} lang={lang} producerHint={sourcePort?.frequency_hz} />
      )}
    </article>
  );
}

interface EdgeQosProps {
  source: NodeSource;
  authority?: ValidatedEdge;
  current: boolean;
  readOnly: boolean;
  lang: Language;
  producerHint?: number | null;
  onChange: (change: { priority?: number }) => void;
  onInvalidChange: (invalid: boolean) => void;
}

export function EdgeQosInspector({
  source,
  authority,
  current,
  readOnly,
  lang,
  producerHint,
  onChange,
  onInvalidChange,
}: EdgeQosProps): React.ReactElement {
  const [priority, setPriority] = useState(String(source.priority ?? 0));
  const [error, setError] = useState('');
  const help = useId();
  useEffect(() => {
    setPriority(String(source.priority ?? 0));
    setError('');
    onInvalidChange(false);
  }, [source.priority, current, onInvalidChange]);
  useEffect(() => () => onInvalidChange(false), [onInvalidChange]);
  const cn = lang === 'cn';
  const eligible =
    authority?.routed === true && authority.qos_eligible === true && authority.fixed === false;
  const editable = current && eligible && !readOnly;
  const commitPriority = (): void => {
    if (!editable) return;
    const value = parsePriority(priority);
    if (value === null) {
      setError(
        cn ? '优先级必须为 -20 到 19 的整数。' : 'Priority must be an integer from -20 to 19.',
      );
      onInvalidChange(true);
      return;
    }
    setError('');
    onInvalidChange(false);
    if (value !== (source.priority ?? 0)) onChange({ priority: value });
  };
  return (
    <section className="node-graph-edge-qos" aria-label={cn ? '连线服务质量' : 'Edge QoS'}>
      <h3>{cn ? '连线服务质量' : 'Edge QoS'}</h3>
      <p role="status">
        {authority ? (
          <>
            {authority.route_class} ·{' '}
            {authority.fixed
              ? cn
                ? '固定安全连线'
                : 'Fixed safety edge'
              : authority.routed
                ? cn
                  ? '已声明路由'
                  : 'Declared route'
                : cn
                  ? '仅设计用途'
                  : 'Design only'}
          </>
        ) : cn ? (
          '检查节点图后显示 IsOS 路由状态。'
        ) : (
          'Check graph to see IsOS route status.'
        )}
        {authority && !current
          ? ` · ${cn ? '草稿已更改；保存前重新检查' : 'Draft changed; recheck before saving'}`
          : ''}
      </p>
      <p>
        {cn ? '当前优先级' : 'Effective priority'}: <strong>{source.priority ?? 0}</strong> (
        {cn
          ? 'Linux nice，-20 最高；权重 20 − 优先级'
          : 'Linux nice, -20 highest; weight 20 − priority'}
        : {20 - (source.priority ?? 0)})
      </p>
      {typeof producerHint === 'number' && (
        <p>
          {cn ? '生产者预期频率（提示）' : 'Producer expected rate (hint)'}: {producerHint} Hz
        </p>
      )}
      {!eligible && (
        <p>
          {authority?.fixed
            ? cn
              ? '固定安全连线不可设置服务质量。'
              : 'Fixed safety edges cannot set QoS.'
            : authority
              ? cn
                ? '未路由连线不可设置服务质量。'
                : 'Unrouted edges cannot set QoS.'
              : cn
                ? '等待 IsOS 检查确认可编辑路由。'
                : 'Awaiting IsOS validation of an editable route.'}
        </p>
      )}
      <fieldset disabled={!editable}>
        <legend>{cn ? '选中连线的设置' : 'Selected edge settings'}</legend>
        <label>
          {cn ? '优先级（Linux nice）' : 'Priority (Linux nice)'}
          <ControlInput
            type="number"
            min={-20}
            max={19}
            step={1}
            value={priority}
            aria-describedby={help}
            onChange={(event) => {
              setPriority(event.target.value);
              onInvalidChange(parsePriority(event.target.value) === null);
            }}
            onBlur={commitPriority}
            onKeyDown={(event) => {
              if (event.key === 'Enter') event.currentTarget.blur();
            }}
          />
        </label>
        <small id={help}>
          {cn
            ? '优先级为 -20 至 19 的整数。修改后请重新检查图。'
            : 'Priority is an integer from -20 to 19. Check the graph after editing.'}
        </small>
      </fieldset>
      {error && (
        <p className="node-graph-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
