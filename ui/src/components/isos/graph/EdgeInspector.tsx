import React, { useEffect, useId, useState } from 'react';
import {
  getEdgePayload,
  type DataTypeDefinition,
  type NodeGraphDiagnostic,
  type NodeSource,
} from '@/services/isos/node-graph';
import { type GraphRunIdentity, type ProcessStatus } from '@/services/isos/deployment';
import { type Language } from '@/types';
import { type GraphNode } from './node-graph-edits';
import { edgeContracts, edgeInputDiagnostics, parsePriority, type EdgePorts } from './edge-editing';
import { ControlInput } from '@/components/ui/ControlInput';
import { StructuredValue } from '@/components/ui/StructuredValue';

function RetainedPayload({
  node,
  port,
  datatype,
  run,
  lang,
}: {
  node: string;
  port: string;
  datatype: string;
  run: GraphRunIdentity;
  lang: Language;
}): React.ReactElement {
  const [sample, setSample] = useState<{ payload: unknown } | null>();
  const [error, setError] = useState('');
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    getEdgePayload(node, port, datatype, run.runId, run.revision, controller.signal)
      .then((next) => {
        if (!controller.signal.aborted) setSample(next);
      })
      .catch((cause: unknown) => {
        if (!controller.signal.aborted)
          setError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => controller.abort();
  }, [node, port, datatype, run.runId, run.revision, attempt]);
  const cn = lang === 'cn';
  return (
    <section>
      <h3>{cn ? '最近保留的输出载荷' : 'Latest retained output payload'}</h3>
      {error ? (
        <p role="status">
          {cn ? '无法读取载荷' : 'Payload unavailable'} · {error}
        </p>
      ) : sample ? (
        <StructuredValue value={sample.payload} />
      ) : (
        <p>
          {sample === null
            ? cn
              ? '尚无保留的样本。'
              : 'No retained sample.'
            : cn
              ? '正在读取…'
              : 'Reading…'}
        </p>
      )}
      <button
        type="button"
        disabled={sample === undefined && !error}
        onClick={() => {
          setSample(undefined);
          setError('');
          setAttempt((count) => count + 1);
        }}
      >
        {cn ? '刷新载荷' : 'Refresh payload'}
      </button>
    </section>
  );
}

export function EdgeInspector({
  edge,
  entries,
  dataTypes = [],
  diagnostics,
  processStatus,
  lang,
  qos,
  outputRate,
  inputRate,
  actionCall,
  run,
}: {
  edge: EdgePorts;
  run?: GraphRunIdentity | null;
  entries: GraphNode[];
  dataTypes?: DataTypeDefinition[];
  diagnostics: NodeGraphDiagnostic[];
  processStatus: ProcessStatus | null;
  lang: Language;
  qos?: Omit<EdgeQosProps, 'lang'>;
  outputRate?: number;
  inputRate?: number;
  actionCall?: { caller: string; request: string };
}): React.ReactElement {
  const { sourceType, targetType, sourcePort, targetPort, sourceIdl } = edgeContracts(
    entries,
    edge,
    dataTypes,
  );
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
  const issues = edgeInputDiagnostics(edge, diagnostics);
  return (
    <article className="node-graph-edge-idl workbench-article">
      <header className="workbench-article__intro">
        <h1>
          {actionCall
            ? lang === 'cn'
              ? '动作调用'
              : 'Action call'
            : declaration
              ? lang === 'cn'
                ? '静态拓扑连接'
                : 'Static topology link'
              : lang === 'cn'
                ? '实时数据连接'
                : 'Live data connection'}
        </h1>
        <p>
          <code>{actionCall?.caller ?? `${edge.source}.${sourcePort?.name || '—'}`}</code> →{' '}
          <code>{actionCall?.request ?? `${edge.target}.${targetPort?.name || '—'}`}</code>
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
            {outputRate !== undefined && (
              <p>
                {lang === 'cn' ? '源端口实测速率' : 'Measured source output rate'}:{' '}
                {outputRate.toFixed(2)} Hz
              </p>
            )}
            {inputRate !== undefined && (
              <p>
                {(edge.inputCount ?? 1) > 1
                  ? lang === 'cn'
                    ? '目标端口实测总速率'
                    : 'Measured aggregate target input rate'
                  : lang === 'cn'
                    ? '目标端口实测速率'
                    : 'Measured target input rate'}
                : {inputRate.toFixed(2)} Hz
              </p>
            )}
            <p>
              {lang === 'cn' ? '协议' : 'Protocol'}:{' '}
              {protocol ? `${protocol.owner}/${protocol.id}@${protocol.version}` : '—'}
            </p>
            <p>
              {actionCall
                ? lang === 'cn'
                  ? '结果数据类型'
                  : 'Result datatype'
                : lang === 'cn'
                  ? '数据类型'
                  : 'Payload type'}
              : {sourceType || '—'}
              {units.length ? ` · ${units.join(', ')}` : ''}
            </p>
            {run && sourcePort ? (
              <RetainedPayload
                key={JSON.stringify([
                  run.runId,
                  run.revision,
                  edge.source,
                  sourcePort.name,
                  sourceType,
                ])}
                run={run}
                node={edge.source}
                port={sourcePort.name}
                datatype={sourceType}
                lang={lang}
              />
            ) : (
              <p>
                {lang === 'cn'
                  ? '载荷预览需要匹配的活动部署。'
                  : 'Payload preview requires a matching active deployment.'}
              </p>
            )}
            {sourceIdl && (
              <>
                <h3>{lang === 'cn' ? '载荷描述符' : 'Payload descriptor'}</h3>
                <StructuredValue value={sourceIdl} />
              </>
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
      {qos && !declaration && <EdgeQosInspector {...qos} lang={lang} />}
    </article>
  );
}

interface EdgeQosProps {
  source: NodeSource;
  readOnly: boolean;
  lang: Language;
  onChange: (change: { priority?: number }) => void;
  onInvalidChange: (invalid: boolean) => void;
}

export function EdgeQosInspector({
  source,
  readOnly,
  lang,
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
  }, [source.priority, onInvalidChange]);
  useEffect(() => () => onInvalidChange(false), [onInvalidChange]);
  const cn = lang === 'cn';
  const commitPriority = (): void => {
    if (readOnly) return;
    const value = parsePriority(priority);
    if (value === null) {
      setError(cn ? '请输入整数优先级。' : 'Enter an integer priority.');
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
      <p>
        {cn ? '草稿优先级' : 'Draft priority'}: <strong>{source.priority ?? 0}</strong> (
        {cn
          ? 'Linux nice，-20 最高；权重 20 − 优先级'
          : 'Linux nice, -20 highest; weight 20 − priority'}
        : {20 - (source.priority ?? 0)})
      </p>
      <fieldset disabled={readOnly}>
        <legend>{cn ? '选中连线的设置' : 'Selected edge settings'}</legend>
        <label>
          {cn ? '优先级（Linux nice）' : 'Priority (Linux nice)'}
          <ControlInput
            type="number"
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
            ? '允许范围为 -20 至 19。Apply 验证连线是否支持优先级。'
            : 'The accepted range is -20 to 19. Apply checks whether the edge supports priority.'}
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
