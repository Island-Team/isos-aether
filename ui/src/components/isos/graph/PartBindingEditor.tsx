import React from 'react';
import type { Language } from '@/types';
import {
  dispatcherBindings,
  sameEosInstance,
  type GraphNode,
  type PartBinding,
} from './node-graph-edits';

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
