import { describe, expect, it, vi } from 'vitest';
import {
  decodeBinaryVisionFrame,
  validVisionBinding,
  type VisionBinding,
} from '@/services/isos/vision';

const binding: VisionBinding = {
  monitor_path: 'isos/ui/monitor/front',
  transfer_path: 'eos/primary/hardware/camera/front',
  source_path: 'eos/primary/hardware/camera/front',
  label: 'Front',
  interval_ms: 200,
};
const sample = {
  source_time_ns: 1,
  clock: 'simulation',
  sequence: 2,
  frame_id: 'front-2',
};
const revision = 'a'.repeat(64);

describe('graph Vision frame admission', () => {
  it('accepts instance-scoped bindings with the correct monitor scope', () => {
    expect(validVisionBinding(binding)).toBe(true);
    const current = {
      ...binding,
      transfer_path: 'eos/primary/pool/vision/export',
      source_path: 'eos/primary/pool/vision/export',
    };
    expect(validVisionBinding({ ...current, single_frame: true })).toBe(true);
    for (const invalid of [
      { ...current, single_frame: 'true' },
      { ...current, transfer_path: 'eos/interface/egress/front' },
      { ...current, source_path: 'eos/pool/vision/export' },
      { ...current, monitor_path: 'eos/primary/ui/vision/front' },
      { ...current, monitor_path: 'isos/extra/ui/vision/front' },
      { ...current, transfer_path: 'eos/primary/hardware/camera/front' },
      { ...current, encoding: 'png' },
      { ...current, source_path: 'ei/cognition/vision/frame' },
      { ...current, source_path: 'eos/primary/extra/pool/vision/export' },
      { ...current, source_path: 'eos//pool/vision/export' },
    ])
      expect(validVisionBinding(invalid)).toBe(false);
  });
  it('rejects malformed or unsafe optional free camera capabilities', () => {
    const control = {
      mode: 'free_fly',
      control_node: binding.monitor_path,
      ingress_path: 'eos/primary/hardware/camera/control',
      position_limit: 1000,
      pitch_limit_deg: 89,
      default_speed: 2,
      max_speed: 10,
      max_rate_hz: 30,
      lease_ms: 3000,
    };
    expect(validVisionBinding({ ...binding, control })).toBe(true);
    const source = 'eos/primary/hardware/camera/control';
    const combined = {
      ...binding,
      frame_connected: false,
      source_path: source,
      transfer_path: source,
      control: {
        ...control,
        control_node: binding.monitor_path,
        ingress_path: source,
      },
    };
    expect(validVisionBinding(combined)).toBe(true);
    expect(
      validVisionBinding({
        ...combined,
        control: {
          ...combined.control,
          ingress_path: 'eos/secondary/hardware/camera/control',
        },
      }),
    ).toBe(false);
    for (const invalid of [
      null,
      { ...control, max_rate_hz: 0 },
      { ...control, ingress_path: 'eos/interface/ingress/free_camera' },
      { ...control, pitch_limit_deg: 180 },
      { ...control, position_limit: Infinity },
      { ...control, default_speed: 20 },
    ])
      expect(validVisionBinding({ ...binding, control: invalid })).toBe(false);
  });
});

describe('binary graph Vision frames', () => {
  const packet = (overrides: Record<string, unknown> = {}, jpegBytes = 4): ArrayBuffer => {
    const header = new TextEncoder().encode(
      JSON.stringify({
        op: 'frame',
        run_id: 'run-1',
        revision: 'a'.repeat(64),
        monitor_path: binding.monitor_path,
        transfer_path: binding.transfer_path,
        source_path: binding.source_path,
        output_sequence: 3,
        sample,
        width_px: 1280,
        height_px: 720,
        encoding: 'jpeg',
        ...overrides,
      }),
    );
    const bytes = new Uint8Array(4 + header.length + jpegBytes);
    new DataView(bytes.buffer).setUint32(0, header.length, false);
    bytes.set(header, 4);
    bytes.set([0xff, 0xd8], 4 + header.length);
    bytes.set([0xff, 0xd9], bytes.length - 2);
    return bytes.buffer;
  };
  it('accepts a fenced JPEG packet without base64 conversion', () => {
    const decoded = decodeBinaryVisionFrame(packet(), binding, 'run-1', 'a'.repeat(64));
    expect(decoded.value.width_px).toBe(1280);
    expect(decoded.value.height_px).toBe(720);
    expect(decoded.payload.byteLength).toBe(4);
  });
  it('accepts direct camera bindings and preserves RGB bytes', () => {
    const direct = {
      ...binding,
      transfer_path: binding.source_path,
      encoding: 'rgb8',
    } as const;
    expect(validVisionBinding(direct)).toBe(true);
    const rgb = packet(
      {
        transfer_path: direct.transfer_path,
        encoding: 'rgb8',
        width_px: 2,
        height_px: 1,
      },
      6,
    );
    const bytes = new Uint8Array(rgb);
    bytes.set([1, 2, 3, 4, 5, 6], bytes.length - 6);
    expect([...decodeBinaryVisionFrame(rgb, direct, 'run-1', revision).payload]).toEqual([
      1, 2, 3, 4, 5, 6,
    ]);
    expect(() =>
      decodeBinaryVisionFrame(rgb, { ...direct, encoding: 'jpeg' }, 'run-1', revision),
    ).toThrow('frame_encoding_mismatch');
    expect(() =>
      decodeBinaryVisionFrame(
        packet(
          {
            transfer_path: direct.transfer_path,
            encoding: 'rgb8',
            width_px: 1,
            height_px: 1,
          },
          6,
        ),
        direct,
        'run-1',
        revision,
      ),
    ).toThrow('rgb8_invalid');
  });
  it('accepts nonnegative system-clock nanoseconds above the safe integer range', () => {
    const system = {
      ...sample,
      clock: 'system',
      source_time_ns: 1_800_000_000_000_000_000,
    };
    expect(
      decodeBinaryVisionFrame(packet({ sample: system }), binding, 'run-1', revision).value.sample
        .clock,
    ).toBe('system');
    expect(() =>
      decodeBinaryVisionFrame(
        packet({ sample: { ...system, source_time_ns: -1 } }),
        binding,
        'run-1',
        revision,
      ),
    ).toThrow('frame_invalid');
  });
  it('accepts server-admitted JPEG packets larger than 20 MiB', () => {
    const decoded = decodeBinaryVisionFrame(
      packet({}, 21 * 1024 * 1024),
      binding,
      'run-1',
      'a'.repeat(64),
    );
    expect(decoded.payload.byteLength).toBe(21 * 1024 * 1024);
  });
  it('rejects stale bindings and malformed frame lengths', () => {
    expect(() =>
      decodeBinaryVisionFrame(
        packet({ source_path: 'eos/primary/hardware/camera/other' }),
        binding,
        'run-1',
        'a'.repeat(64),
      ),
    ).toThrow('frame_identity_mismatch');
    const malformed = packet();
    new DataView(malformed).setUint32(0, 4097, false);
    expect(() => decodeBinaryVisionFrame(malformed, binding, 'run-1', 'a'.repeat(64))).toThrow(
      'frame_invalid',
    );
  });
});

it('uses the runtime API port for camera sockets after a server restart', async () => {
  vi.resetModules();
  vi.stubGlobal('window', { location: { hostname: '127.0.0.1' } });
  let port = 17000;
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => ({
      ok: true,
      json: async () => ({ api_origin: `http://127.0.0.1:${port}` }),
    })),
  );
  try {
    const { graphVisionSocketUrl } = await import('@/services/isos/vision');
    expect(await graphVisionSocketUrl()).toBe('ws://127.0.0.1:17000/api/isos/v1/vision/ws');
    port = 17002;
    expect(await graphVisionSocketUrl()).toBe('ws://127.0.0.1:17002/api/isos/v1/vision/ws');
  } finally {
    vi.unstubAllGlobals();
  }
});
