import type { NodeInstance, ProcessStatus } from '../../services/isos/node-graph';
import { inputSources } from './node-graph-edits';

/** Session controls follow one authored goal binding; payload compatibility is independent. */
export function robotSessionTarget(entries: { path: string; node: NodeInstance }[], source: string): string | undefined {
  const targets = entries.filter(({ node }) => ['ei.cognition.context.robot_event@v0.2', 'ei.bridge.command.robot@v0.2'].includes(node.node_type)
    && inputSources(node.inputs?.goal || []).some((input) => input.node === source && input.output === 'text'));
  return targets.length === 1 ? targets[0].path : undefined;
}

export function robotInputCurrent(status: ProcessStatus | null | undefined, revision: string): boolean {
  if (!status || !status.run_id || !revision || status.run_id_state !== 'known') return false;
  const acceptsInput = (status.state === 'running' && status.data_admission_open !== false)
    || (status.state === 'degraded' && status.data_admission_open === true);
  return acceptsInput && status.active_revision === revision && status.saved_revision === revision;
}
