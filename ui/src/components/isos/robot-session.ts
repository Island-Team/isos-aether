import type { NodeInstance } from '../../services/isos/node-graph';
import { inputSources } from './node-graph-edits';

/** Session controls follow one authored goal binding; payload compatibility is independent. */
export function robotSessionTarget(entries: { path: string; node: NodeInstance }[], source: string): string | undefined {
  const targets = entries.filter(({ node }) => ['ei.cognition.context.robot_event@v0.2', 'ei.cognition.context.robot@v0.2', 'ei.bridge.command.robot@v0.2'].includes(node.node_type)
    && inputSources(node.inputs?.goal || []).some((input) => input.node === source && input.output === 'text'));
  return targets.length === 1 ? targets[0].path : undefined;
}
