import { ControlInput } from '@/components/ui/ControlInput';
import React, { useState } from 'react';
import type { EosPoolDefinition } from '@/services/isos/node-graph';
import type { Language } from '@/types';
import { inputSources, type GraphNode, type WriterPoolLimits } from './node-graph-edits';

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
