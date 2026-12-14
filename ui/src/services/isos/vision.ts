import type {
  VisionBinding as BaseVisionBinding,
  BinaryVisionFrame,
} from '../../../../contract/isos/client/isos.v0.1.9';
export type { BinaryVisionFrame } from '../../../../contract/isos/client/isos.v0.1.9';
import type {
  CameraControlReply,
  CameraControlRequest,
  FreeCameraCapability,
} from '../../../../contract/isos/client/monitor.v0.2.0';
import { IsosApiError, request, resolveIsosApiOrigin } from './api-client';
import { isosSocketUrl } from './transport';

export interface VisionBinding extends BaseVisionBinding {
  single_frame?: boolean;
  control?: FreeCameraCapability;
}
export interface VisionBindings {
  run_id: string;
  revision: string;
  bindings: VisionBinding[];
}

const MONITOR_PATH = /^isos\/ui\/monitor\/[A-Za-z0-9_.-]+$/;
const TRANSFER_PATH = /^eos\/[A-Za-z0-9_.-]+\/interface\/egress\/[A-Za-z0-9_.-]+$/;
const SOURCE_PATH = /^eos\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
export function validVisionBinding(value: unknown): value is VisionBinding {
  if (!value || typeof value !== 'object') return false;
  const item = value as Partial<VisionBinding>;
  if (item.single_frame !== undefined && typeof item.single_frame !== 'boolean') return false;
  if (item.control !== undefined) {
    const control = item.control;
    if (
      !control ||
      !/^isos\/ui\/control\/[A-Za-z0-9_.-]+$/.test(control.control_node) ||
      !/^eos\/[A-Za-z0-9_.-]+\/interface\/ingress\/[A-Za-z0-9_.-]+$/.test(control.ingress_path) ||
      control.mode !== 'free_fly' ||
      ![
        'position_limit',
        'pitch_limit_deg',
        'default_speed',
        'max_speed',
        'max_rate_hz',
        'lease_ms',
      ].every(
        (name) =>
          typeof control[name as keyof typeof control] === 'number' &&
          Number.isFinite(control[name as keyof typeof control]) &&
          Number(control[name as keyof typeof control]) > 0,
      ) ||
      control.pitch_limit_deg > 89 ||
      control.default_speed > control.max_speed ||
      control.max_rate_hz > 30
    )
      return false;
  }
  return (
    typeof item.monitor_path === 'string' &&
    MONITOR_PATH.test(item.monitor_path) &&
    typeof item.transfer_path === 'string' &&
    TRANSFER_PATH.test(item.transfer_path) &&
    typeof item.source_path === 'string' &&
    SOURCE_PATH.test(item.source_path) &&
    typeof item.label === 'string' &&
    (item.interval_ms === null ||
      (typeof item.interval_ms === 'number' &&
        Number.isSafeInteger(item.interval_ms) &&
        item.interval_ms >= 1))
  );
}
export async function getGraphVisionBindings(): Promise<VisionBindings> {
  const value = await request<VisionBindings>('/vision/bindings');
  if (
    !value ||
    typeof value.run_id !== 'string' ||
    !value.run_id ||
    !/^[0-9a-f]{64}$/.test(value.revision) ||
    !Array.isArray(value.bindings) ||
    value.bindings.some((item) => !validVisionBinding(item))
  )
    throw new Error('Invalid Vision bindings.');
  return value;
}
export async function graphVisionSocketUrl(): Promise<string> {
  return isosSocketUrl(await resolveIsosApiOrigin(true), '/vision/ws').toString();
}
export function decodeBinaryVisionFrame(
  packet: ArrayBuffer,
  binding: VisionBinding,
  runId: string,
  revision: string,
): { value: BinaryVisionFrame; blob: Blob } {
  const bytes = new Uint8Array(packet);
  if (bytes.length < 8) throw new Error('frame_invalid');
  const headerLength = new DataView(packet).getUint32(0, false);
  if (headerLength < 1 || headerLength > 4096 || 4 + headerLength + 4 > bytes.length)
    throw new Error('frame_invalid');
  const value = JSON.parse(
    new TextDecoder('utf-8', { fatal: true }).decode(bytes.subarray(4, 4 + headerLength)),
  ) as BinaryVisionFrame;
  if (
    value.op !== 'frame' ||
    value.run_id !== runId ||
    value.revision !== revision ||
    value.monitor_path !== binding.monitor_path ||
    value.transfer_path !== binding.transfer_path ||
    value.source_path !== binding.source_path
  )
    throw new Error('frame_identity_mismatch');
  if (
    !Number.isSafeInteger(value.output_sequence) ||
    value.output_sequence < 0 ||
    value.encoding !== 'jpeg' ||
    !Number.isSafeInteger(value.width_px) ||
    value.width_px < 1 ||
    !Number.isSafeInteger(value.height_px) ||
    value.height_px < 1 ||
    !Number.isSafeInteger(value.sample?.sequence) ||
    value.sample.sequence < 0 ||
    typeof value.sample.frame_id !== 'string' ||
    !value.sample.frame_id ||
    value.sample.frame_id.length > 128 ||
    !Number.isInteger(value.sample.source_time_ns) ||
    value.sample.source_time_ns < 0 ||
    typeof value.sample.clock !== 'string'
  )
    throw new Error('frame_invalid');
  const jpeg = bytes.subarray(4 + headerLength);
  // The authenticated server enforces the admitted source limit. Retain only
  // the producer packet's u32 framing bound here, with no arbitrary media cap.
  if (
    jpeg.length < 4 ||
    jpeg.length > 0xffffffff ||
    jpeg[0] !== 0xff ||
    jpeg[1] !== 0xd8 ||
    jpeg[jpeg.length - 2] !== 0xff ||
    jpeg[jpeg.length - 1] !== 0xd9
  )
    throw new Error('jpeg_invalid');
  return { value, blob: new Blob([jpeg], { type: 'image/jpeg' }) };
}

export async function controlCamera(body: CameraControlRequest): Promise<CameraControlReply> {
  return request<CameraControlReply>('/vision/control', 'POST', body);
}

/** A rejected pose is replaced by the next local pose, never replayed as a delta. */
export function cameraRateLimited(error: unknown): boolean {
  return (
    error instanceof IsosApiError &&
    error.status === 409 &&
    !!error.details &&
    typeof error.details === 'object' &&
    'error' in error.details &&
    error.details.error === 'camera_rate_limited'
  );
}
