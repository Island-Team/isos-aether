// @vitest-environment jsdom
import React, { act } from 'react';
import { createRoot } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { NodeGraph, NodeTypeDefinition } from '@/services/isos/node-graph';
import { addNode, graphNodes, partNodeType, removeNode, renameNode, setDispatcherParts, setPartBinding, updateNode } from '@/components/isos/node-graph-edits';
import { PartBindingEditor } from '@/components/isos/PartBindingEditor';

const part: NodeTypeDefinition = { id: partNodeType, core: 'eos', layer: 'dispatcher', group: 'parts', kind: 'software', lifecycle: 'internal', capabilities: [], settings: [], inputs: [], outputs: [] };
const legacy = { ...part, id: 'eos.dispatcher.parts.control_event@v0.2' };
const contract = { owner: 'isos', id: 'joint_position_command@v0.2', version: '1.0' };
const armType: NodeTypeDefinition = { ...part, id: 'eos.hardware.mock.arm@v0.2', layer: 'hardware', group: 'mock', kind: 'manipulator', lifecycle: 'adapter', inputs: [{ name: 'command', required: true, data_class: 'command', data_type: contract.id, contract, transport: 'in_process', delivery_mode: 'event' }] };
const types = [part, legacy, armType];
const left = 'eos/a/dispatcher/parts/left';
const right = 'eos/a/dispatcher/parts/right';
const arm = 'eos/a/hardware/mock/arm';
const binding = { hardware_node: arm, hardware_input: 'command' };
const entry = (graph: NodeGraph, path: string) => graphNodes(graph, types).find((item) => item.path === path)!;
function draft(): NodeGraph {
  const empty: NodeGraph = { version: '0.3.1', robot: { id: 'r', name: 'R' }, robots: { r: { name: 'R' } }, eos_instances: { a: { robot_id: 'r' }, b: { robot_id: 'r' } }, cores: { isos: { layers: {} }, ei: { layers: {} } } };
  return addNode(addNode(addNode(addNode(empty, part, 'left', 'a'), part, 'right', 'a'), armType, 'arm', 'a'), armType, 'other', 'a');
}

describe('singular part binding', () => {
  it('derives a delta input and retains the exact absolute output and hardware route', () => {
    const graph = setPartBinding(draft(), left, { ...binding, input_mode: 'delta', directions: { joint_1: -1 } }, types);
    expect(entry(graph, left).definition?.inputs).toEqual([{ ...armType.inputs[0], required: false, data_type: 'joint_delta_command@v0.2', contract: { ...contract, id: 'joint_delta_command@v0.2' } }]);
    expect(entry(graph, left).definition?.outputs).toEqual([{ ...armType.inputs[0], required: false }]);
    expect(entry(graph, left).node.settings).not.toHaveProperty('port');
    expect(entry(graph, arm).node.inputs?.command).toEqual({ node: left, output: 'command' });
  });

  it('rejects duplicate ownership across old and new nodes and cross-instance binding atomically', () => {
    let graph = setPartBinding(draft(), left, binding, types);
    expect(() => setPartBinding(graph, right, binding, types)).toThrow('another part');
    graph = addNode(graph, legacy, 'legacy', 'a');
    expect(() => setDispatcherParts(graph, 'eos/a/dispatcher/parts/legacy', [{ ...binding, port: 'arm' }], types)).toThrow('another part');
    graph = addNode(graph, armType, 'arm', 'b');
    expect(() => setPartBinding(graph, right, { ...binding, hardware_node: 'eos/b/hardware/mock/arm' }, types)).toThrow('same EOS');
    expect(entry(graph, arm).node.inputs?.command).toEqual({ node: left, output: 'command' });
  });

  it('disconnects prior upstream input for mode and hardware changes and preserves direction edits', () => {
    let graph = setPartBinding(draft(), left, binding, types);
    graph = updateNode(graph, left, { inputs: { command: { node: 'eos/a/skill/demo/source', output: 'command' } } });
    graph = setPartBinding(graph, left, { ...binding, input_mode: 'delta' }, types);
    expect(entry(graph, left).node.inputs).toEqual({});
    const source = { node: 'eos/a/skill/demo/delta', output: 'command' };
    graph = updateNode(graph, left, { inputs: { command: source } });
    graph = setPartBinding(graph, left, { ...binding, input_mode: 'delta', directions: { joint_2: -1 } }, types);
    expect(entry(graph, left).node.inputs?.command).toEqual(source);
    graph = setPartBinding(graph, left, { hardware_node: 'eos/a/hardware/mock/other', hardware_input: 'command' }, types);
    expect(entry(graph, left).node.inputs).toEqual({});
    expect(entry(graph, arm).node.inputs).toEqual({});
  });

  it('keeps named legacy inputs with their hardware when parts are reordered', () => {
    let graph = addNode(draft(), legacy, 'legacy', 'a');
    const path = 'eos/a/dispatcher/parts/legacy';
    const parts = [{ ...binding, port: 'arm' }, { port: 'other', hardware_node: 'eos/a/hardware/mock/other', hardware_input: 'command' }];
    graph = setDispatcherParts(graph, path, parts, types);
    const source = { node: 'eos/a/skill/demo/source', output: 'command' };
    graph = updateNode(graph, path, { inputs: { arm: source } });
    graph = setDispatcherParts(graph, path, [...parts].reverse(), types);
    expect(entry(graph, path).node.inputs).toEqual({ arm: source });
  });

  it('updates renamed hardware and clears a removed binding and its input', () => {
    let graph = setPartBinding(draft(), left, binding, types);
    graph = renameNode(graph, arm, 'renamed');
    expect(entry(graph, left).node.settings?.hardware_node).toBe('eos/a/hardware/mock/renamed');
    graph = removeNode(graph, 'eos/a/hardware/mock/renamed');
    expect(entry(graph, left).node.settings?.hardware_node).toBe('');
    expect(entry(graph, left).node.inputs).toEqual({});
  });

  it('rejects replacing a foreign provider and unsupported conversion or direction values', () => {
    const occupied = updateNode(draft(), arm, { inputs: { command: { node: 'eos/a/dispatcher/parts/foreign', output: 'command' } } });
    expect(() => setPartBinding(occupied, left, binding, types)).toThrow('already has a provider');
    expect(() => setPartBinding(draft(), left, { ...binding, input_mode: 'delta', directions: { joint_1: 0 as 1 } }, types)).toThrow('+1 or -1');
    const vendorType = { ...armType, id: 'eos.hardware.vendor.arm@v0.2', group: 'vendor' };
    const graph = addNode(draft(), vendorType, 'arm', 'a');
    expect(() => setPartBinding(graph, left, { ...binding, hardware_node: 'eos/a/hardware/vendor/arm', input_mode: 'delta' }, [...types, vendorType])).toThrow('mock-arm');
  });

  it('renders binding, input, mode, and joint direction controls without the inspector', () => {
    const graph = setPartBinding(draft(), left, { ...binding, input_mode: 'delta', directions: { joint_1: -1 } }, types);
    const html = renderToStaticMarkup(<PartBindingEditor entry={entry(graph, left)} entries={graphNodes(graph, types)} lang="en" onChange={() => undefined} />);
    expect(entry(graph, left).definition?.inputs[0].required).toBe(false);
    expect(html).toContain('Hardware node'); expect(html).toContain('Command input'); expect(html).toContain('Input mode');
    expect(html).toContain('joint_1 direction'); expect(html).toContain('value="-1" selected'); expect(html).toContain('nodrag nowheel');
    const owned = setPartBinding(graph, right, { hardware_node: 'eos/a/hardware/mock/other', hardware_input: 'command' }, types);
    const cn = renderToStaticMarkup(<PartBindingEditor entry={entry(owned, right)} entries={graphNodes(owned, types)} lang="cn" disabled onChange={() => undefined} />);
    expect(cn).toContain('已绑定'); expect(cn).toContain('disabled'); expect(cn).toContain('部件绑定');
  });
});

it('edits controls inside the actual node card and refreshes handles when the mode changes', async () => {
  const { FlowNode } = await import('@/components/isos/NodeGraphManager');
  const { ReactFlowProvider } = await import('reactflow');
  const host = document.createElement('div'); document.body.appendChild(host);
  const root = createRoot(host);
  let graph = draft();
  const render = (): void => root.render(<ReactFlowProvider><FlowNode id={left} type="profile" selected={false} dragging={false} zIndex={0} isConnectable xPos={0} yPos={0} data={{ entry: entry(graph, left), entries: graphNodes(graph, types), error: false, mirrored: false, lang: 'en', dataTypes: [], onPart: change, readOnly: false }} /></ReactFlowProvider>);
  const change = vi.fn((next) => { graph = setPartBinding(graph, left, next, types); render(); });
  const select = (label: string): HTMLSelectElement => Array.from(host.querySelectorAll('label')).find((item) => item.textContent?.startsWith(label))!.querySelector('select')!;
  act(render);
  act(() => { const control = select('Hardware node'); control.value = arm; control.dispatchEvent(new Event('change', { bubbles: true })); });
  expect(change).toHaveBeenLastCalledWith(expect.objectContaining(binding));
  expect(host.querySelectorAll('.react-flow__handle')).toHaveLength(2);
  expect(host.querySelector('.node-graph-card__port')?.textContent).toContain('joint_position_command@v0.2');
  act(() => { const control = select('Input mode'); control.value = 'delta'; control.dispatchEvent(new Event('change', { bubbles: true })); });
  expect(entry(graph, left).node.settings?.input_mode).toBe('delta');
  expect(host.querySelector('.node-graph-card__port')?.textContent).toContain('joint_delta_command@v0.2');
  act(() => { const control = host.querySelector<HTMLSelectElement>('[aria-label="joint_1 direction"]')!; control.value = '-1'; control.dispatchEvent(new Event('change', { bubbles: true })); });
  expect(entry(graph, left).node.settings?.directions).toEqual({ joint_1: -1 });
  expect(host.querySelector('.node-part-binding.nodrag.nowheel')).not.toBeNull();
  act(() => root.unmount()); host.remove();
});

it('preserves priority and requested rate on unchanged hardware routes', () => {
  let graph = setPartBinding(draft(), left, { ...binding, input_mode: 'delta' }, types);
  const envelope = { sources: { node: left, output: 'command', priority: 4 }, desired_rate_hz: { max: 20 } };
  graph = updateNode(graph, arm, { inputs: { command: envelope } });
  graph = setPartBinding(graph, left, { ...binding, input_mode: 'delta', directions: { joint_1: -1 } }, types);
  expect(entry(graph, arm).node.inputs?.command).toEqual(envelope);
});
