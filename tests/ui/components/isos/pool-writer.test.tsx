// @vitest-environment jsdom
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it, vi } from 'vitest';
import type { NodeGraph, NodeTypeDefinition, DataTypeDefinition } from '@/services/isos/node-graph';
import {
  addNode,
  connectNodes,
  graphNodes,
  poolWriterType,
  setWriterPool,
  renameNode,
  removeNode,
  updateNode,
} from '@/components/isos/graph/node-graph-edits';
import { PoolWriterEditor } from '@/components/isos/graph/PoolWriterEditor';
const writer: NodeTypeDefinition = {
  id: poolWriterType,
  core: 'eos',
  layer: 'pool',
  group: 'ingest',
  kind: 'software',
  lifecycle: 'internal',
  settings: [],
  inputs: [],
  outputs: [],
  capabilities: [],
};
const port = {
  name: 'frame',
  required: false,
  data_type: 'image_frame@v0.2',
  data_class: 'image',
  transport: 'in_process',
  delivery_mode: 'event',
  contract: { owner: 'isos', id: 'image_frame@v0.2', version: '1.0' },
};
const camera: NodeTypeDefinition = {
  ...writer,
  id: 'eos.hardware.mock.camera@v0.2',
  layer: 'hardware',
  group: 'mock',
  outputs: [port],
};
const types = [writer, camera];
const path = 'eos/a/pool/ingest/writer';
const source = 'eos/a/hardware/mock/front';
const data: DataTypeDefinition = {
  id: port.data_type,
  version: '1.0',
  purpose: '',
  media_type: '',
  codec: '',
  schema: {},
  max_payload_bytes: 24 * 1024 * 1024,
};
function draft(): NodeGraph {
  let graph: NodeGraph = {
    version: '0.2.2',
    robot: { id: 'r', name: 'R' },
    eos_instances: { a: {} },
    cores: {},
  };
  graph = addNode(addNode(graph, writer, 'writer', 'a'), camera, 'front', 'a');
  return connectNodes(graph, types, source, 'frame', path, 'data');
}
it('derives exact ports from an edge and atomically creates a bounded vision destination', () => {
  const graph = setWriterPool(draft(), path, 'frames', types, [data]);
  const entry = graphNodes(graph, types).find((entry) => entry.path === path)!;
  expect(entry.definition?.inputs[0]).toMatchObject({
    ...port,
    name: 'data',
    required: true,
    cardinality: 'one',
  });
  expect(graph.eos_instances?.a.pools?.frames).toEqual({
    kind: 'vision',
    source_node: path,
    source_port: 'data',
    type_id: data.id,
    max_sample_bytes: data.max_payload_bytes,
    capacity_bytes: data.max_payload_bytes * 2,
  });
  expect(entry.node.settings).toBeUndefined();
  const html = renderToStaticMarkup(
    <PoolWriterEditor
      entry={entry}
      pools={graph.eos_instances!.a.pools!}
      lang="en"
      onChange={vi.fn()}
    />,
  );
  expect(html).toContain(`${source}.frame`);
  expect(html).toContain('Destination pool');
  expect(html).toContain('frames');
  expect(html).not.toContain('Hardware');
});
it('retains pool ownership across rename and removes pool declarations on removal', () => {
  const original = setWriterPool(draft(), path, 'frames', types, [data]);
  const renamed = renameNode(original, path, 'new');
  expect(renamed.eos_instances?.a.pools?.frames.source_node).toBe('eos/a/pool/ingest/new');
  expect(removeNode(renamed, 'eos/a/pool/ingest/new').eos_instances?.a.pools).toEqual({});
  const claimed = structuredClone(original);
  claimed.eos_instances!.a.pools!.frames.source_node = source;
  expect(() => setWriterPool(claimed, path, 'frames', types, [data])).toThrow('already bound');
});
it('rejects command sources and terminates writer cycles without inventing ports', () => {
  const graph = draft();
  const bad = types.map((type) =>
    type === camera ? { ...camera, outputs: [{ ...port, data_class: 'command' }] } : type,
  );
  expect(graphNodes(graph, bad).find((entry) => entry.path === path)?.definition?.outputs).toEqual(
    [],
  );
  const cyclic = updateNode(graph, path, { inputs: { data: { node: path, output: 'data' } } });
  expect(
    graphNodes(cyclic, types).find((entry) => entry.path === path)?.definition?.outputs,
  ).toEqual([]);
  expect(() => setWriterPool(cyclic, path, 'frames', types, [data])).toThrow('Connect');
});

it('adding a second destination preserves existing history, budgets and reader bindings', () => {
  const graph = setWriterPool(draft(), path, 'frames', types, [data]);
  graph.eos_instances!.a.pools!.frames.history = {
    max_samples: 8,
    max_bytes: 8 * data.max_payload_bytes,
    max_age_ms: 1000,
  };
  graph.eos_instances!.a.pools!.frames.capacity_bytes = 12 * data.max_payload_bytes;
  const readerType = { ...writer, id: 'eos.pool.vision.export@v0.2', group: 'vision' };
  const reader = 'eos/a/pool/vision/reader';
  const withReader = updateNode(addNode(graph, readerType, 'reader', 'a'), reader, {
    resources: { data: { pool: 'frames', selection: 'history' } },
  });
  const original = structuredClone(withReader.eos_instances!.a.pools!.frames);
  const next = setWriterPool(withReader, path, 'other', types, [data]);
  expect(next.eos_instances!.a.pools!.frames).toEqual(original);
  expect(
    graphNodes(next, []).find((entry) => entry.path === reader)!.node.resources!.data.pool,
  ).toBe('frames');
  const entry = graphNodes(next, types).find((entry) => entry.path === path)!;
  expect(
    renderToStaticMarkup(
      <PoolWriterEditor
        entry={entry}
        pools={next.eos_instances!.a.pools!}
        lang="en"
        onChange={vi.fn()}
      />,
    ),
  ).toContain('frames, other');
});

it('admits explicit 8K sample sizes with finite configured capacity and budget', () => {
  const next = setWriterPool(draft(), path, 'frames', types, [data], {
    max_sample_bytes: 128 * 1024 * 1024,
    capacity_bytes: 256 * 1024 * 1024,
    pool_budget_bytes: 8 * 1024 * 1024 * 1024,
  });
  expect(next.eos_instances!.a.pools!.frames.max_sample_bytes).toBe(128 * 1024 * 1024);
  expect(next.eos_instances!.a.pool_budget_bytes).toBe(8 * 1024 * 1024 * 1024);
  const entry = graphNodes(next, types).find((entry) => entry.path === path)!;
  const html = renderToStaticMarkup(
    <PoolWriterEditor
      entry={entry}
      pools={next.eos_instances!.a.pools!}
      recommendedBytes={data.max_payload_bytes}
      budget={next.eos_instances!.a.pool_budget_bytes}
      lang="en"
      onChange={vi.fn()}
    />,
  );
  expect(html).toContain('Above recommended size');
  expect(html).toContain('8K');
  expect(html).toContain('Max sample (MiB)');
  expect(() =>
    setWriterPool(next, path, 'frames', types, [data], {
      max_sample_bytes: Infinity,
      capacity_bytes: Infinity,
      pool_budget_bytes: Infinity,
    }),
  ).toThrow('finite');
  expect(() =>
    setWriterPool(next, path, 'frames', types, [data], {
      max_sample_bytes: 128 * 1024 * 1024,
      capacity_bytes: 128 * 1024 * 1024,
      pool_budget_bytes: 8 * 1024 * 1024 * 1024,
    }),
  ).toThrow('finite');
});
