import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { defaultPreferences } from '@/components/isos/preferences';
import type { NodeGraph } from '@/services/isos/node-graph';
import { graphNodes } from '@/components/isos/graph/node-graph-edits';
import { GraphVision, graphVisionMonitors } from '@/components/isos/monitor/GraphVision';

const monitorProps = { preferences: defaultPreferences(), onChange: () => undefined };
const graph = {
  version: '0.2.2',
  robot: { id: 'robot', name: 'Robot' },
  cores: {
    isos: {
      layers: {
        ui: {
          groups: {
            monitor: {
              nodes: {
                front: {
                  id: 'front',
                  node_type: 'isos.ui.monitor.camera@v0.2',
                  label: 'Front',
                  description: '',
                },
                rear: {
                  id: 'rear',
                  node_type: 'isos.ui.monitor.camera@v0.2',
                  label: 'Rear',
                  description: '',
                },
              },
            },
          },
        },
      },
    },
  },
} as NodeGraph;

describe('graph-driven Vision page', () => {
  it('shows the chat composer and deployment Stop with a bound text sender', () => {
    const explicit = structuredClone(graph);
    explicit.cores.isos.layers.ui.groups.text = {
      nodes: {
        sender: {
          id: 'sender',
          node_type: 'isos.ui.text.speak_text@v0.2',
          label: 'Sender',
          description: '',
        },
      },
    };
    explicit.cores.ei = {
      layers: {
        cognition: {
          groups: {
            context: {
              nodes: {
                environment: {
                  id: 'environment',
                  node_type: 'ei.cognition.context.environment@v0.2',
                  label: 'Context',
                  description: '',
                  inputs: { hear_text: { node: 'isos/ui/text/sender', output: 'text' } },
                },
              },
            },
          },
        },
      },
    };
    const html = renderToStaticMarkup(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={explicit}
        revision=""
        status={null}
        visible={false}
      />,
    );
    expect(html).toContain('>Send</button>');
    expect(html).not.toContain('>Start</button>');
    expect(html).toContain('Stop deployment');
  });

  it('shows one labeled view for each UI vision node and retains Monitor without camera nodes', () => {
    expect(graphVisionMonitors(graphNodes(graph, [])).map((item) => item.path)).toEqual([
      'isos/ui/monitor/front',
      'isos/ui/monitor/rear',
    ]);
    const html = renderToStaticMarkup(
      <GraphVision
        {...monitorProps}
        lang="en"
        graph={graph}
        revision=""
        status={null}
        visible={false}
      />,
    );
    expect(html).toContain('Front');
    expect(html).toContain('Rear');
    expect(
      renderToStaticMarkup(
        <GraphVision
          {...monitorProps}
          lang="en"
          graph={null}
          revision=""
          status={null}
          visible={false}
        />,
      ),
    ).toContain('Monitor');
  });
});
