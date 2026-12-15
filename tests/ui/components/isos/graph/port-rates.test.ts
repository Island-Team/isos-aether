import { describe, expect, it } from 'vitest';
import { observedPort, portRateKey } from '@/components/isos/graph/port-rates';
import type { LogLine } from '@/services/isos/logs';

const sample: LogLine = {
  timestamp: '2026-12-15T00:00:00Z',
  source: 'eos.node_runtime',
  level: 'info',
  message: 'Measured port rate',
  event_code: 'port_rate_sample',
  core: 'eos',
  run_id: 'run',
  node_path: '/cores/eos/layers/hardware/groups/camera/nodes/front',
  fields: {
    port: 'frame',
    rate_hz: 2,
    direction: 'output',
    eos_instance: 'secondary',
  },
};

describe('graph port rate observations', () => {
  it('matches an EOS log path to the exact graph instance', () => {
    expect(observedPort(sample, 'run')).toEqual([
      portRateKey('eos/secondary/hardware/camera/front', 'output', 'frame'),
      2,
    ]);
  });

  it('keeps measured zero and retains the direction and ignores samples from other runs', () => {
    const zero = { ...sample, fields: { ...sample.fields, rate_hz: 0 } };
    expect(observedPort(zero, 'run')?.[1]).toBe(0);
    expect(observedPort(sample, 'later-run')).toBeNull();
    expect(
      observedPort({ ...sample, fields: { ...sample.fields, direction: 'input' } }, 'run'),
    ).toEqual([portRateKey('eos/secondary/hardware/camera/front', 'input', 'frame'), 2]);
  });

  it('matches manager node pointers to their graph paths', () => {
    const manager = {
      ...sample,
      core: 'isos',
      node_path: '/cores/isos/layers/ui/groups/monitor/nodes/front',
      fields: { port: 'frame', rate_hz: 10, direction: 'output' },
    };
    expect(observedPort(manager, 'run')).toEqual([
      portRateKey('isos/ui/monitor/front', 'output', 'frame'),
      10,
    ]);
  });
});
