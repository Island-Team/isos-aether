import { expect, it } from 'vitest';
import type { NodeInstance } from '@/services/isos/node-graph';
import { robotSessionTarget } from '@/components/isos/robot-session';

const source = 'isos/ui/text/goal';
function entry(path: string, nodeType: string, goal: unknown = { node: source, output: 'text' }): { path: string; node: NodeInstance } {
  return { path, node: { id: path.split('/').at(-1)!, node_type: nodeType, label: '', description: '', inputs: { goal } } as NodeInstance };
}

it('discovers the explicit context controller through wrapped authored goal bindings', () => {
  const controller = entry('ei/cognition/context/robot', 'ei.cognition.context.robot_event@v0.2', { sources: [{ node: source, output: 'text' }], desired_rate_hz: { max: 1 } });
  const infer = entry('ei/cognition/model/llama', 'ei.cognition.model.llama@v0.2');
  expect(robotSessionTarget([infer, controller], source)).toBe(controller.path);
  expect(robotSessionTarget([controller], 'isos/ui/text/other')).toBeUndefined();
});

it('preserves legacy sessions and declines ambiguous bindings instead of picking the first', () => {
  const legacy = entry('ei/bridge/command/robot', 'ei.bridge.command.robot@v0.2');
  const controller = entry('ei/cognition/context/robot', 'ei.cognition.context.robot_event@v0.2');
  expect(robotSessionTarget([legacy], source)).toBe(legacy.path);
  expect(robotSessionTarget([controller, legacy], source)).toBeUndefined();
  expect(robotSessionTarget([legacy, controller], source)).toBeUndefined();
});
