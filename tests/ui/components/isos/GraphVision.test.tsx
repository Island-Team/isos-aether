import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { defaultPreferences } from '@/components/isos/preferences';
import type { NodeGraph } from '@/services/isos/node-graph';
import { GraphVision, graphVisionMonitors } from '@/components/isos/GraphVision';

const monitorProps = { preferences: defaultPreferences(), onChange: () => undefined };
const graph = { version: '0.2.1', robot: { id: 'robot', name: 'Robot' }, cores: { isos: { layers: { ui: { groups: { monitor: { nodes: { front: { id: 'front', node_type: 'isos.ui.monitor.camera@v0.2', label: 'Front', description: '' }, rear: { id: 'rear', node_type: 'isos.ui.monitor.camera@v0.2', label: 'Rear', description: '' } } } } } } } } } as NodeGraph;

describe('graph-driven Vision page', () => {
  it('shows session controls for the explicit context controller on the Vision page', () => {
    const explicit = structuredClone(graph);
    explicit.cores.isos.layers.ui.groups.text = { nodes: { goal: { id: 'goal', node_type: 'isos.ui.text.input@v0.2', label: 'Goal', description: '' } } };
    explicit.cores.ei = { layers: { cognition: { groups: { context: { nodes: { robot: { id: 'robot', node_type: 'ei.cognition.context.robot_event@v0.2', label: 'Context', description: '', inputs: { goal: { node: 'isos/ui/text/goal', output: 'text' } } } } } } } } };
    const html = renderToStaticMarkup(<GraphVision {...monitorProps} lang="en" graph={explicit} revision="" status={null} visible={false} />);
    expect(html).toContain('>Send</button>');
    expect(html).not.toContain('>Start</button>');
    expect(html).toContain('Stop deployment');
  });

  it('shows one labeled view for each UI vision node and retains Monitor without camera nodes', () => {
    expect(graphVisionMonitors(graph).map((item) => item.path)).toEqual(['isos/ui/monitor/front', 'isos/ui/monitor/rear']);
    const html = renderToStaticMarkup(<GraphVision {...monitorProps} lang="en" graph={graph} revision="" status={null} visible={false} />);
    expect(html).toContain('Front'); expect(html).toContain('Rear');
    expect(renderToStaticMarkup(<GraphVision {...monitorProps} lang="en" graph={null} revision="" status={null} visible={false} />)).toContain('Monitor');
  });
});
