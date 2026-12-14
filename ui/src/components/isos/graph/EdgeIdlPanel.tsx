import React from 'react';
import { type Edge } from 'reactflow';
import {
  type DataTypeDefinition,
  type NodeGraphDiagnostic,
  type ProcessStatus,
} from '@/services/isos/node-graph';
import type { Language } from '@/types';
import { portInput, type GraphNode } from './node-graph-edits';
import { edgeContracts, edgeInputDiagnostics } from './edge-idl';

export function EdgeIdlPanel({
  edge,
  entries,
  dataTypes = [],
  diagnostics,
  validated,
  processStatus,
  lang,
}: {
  edge: Edge;
  entries: GraphNode[];
  dataTypes?: DataTypeDefinition[];
  diagnostics: NodeGraphDiagnostic[];
  validated: boolean;
  processStatus: ProcessStatus | null;
  lang: Language;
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
    </article>
  );
}
