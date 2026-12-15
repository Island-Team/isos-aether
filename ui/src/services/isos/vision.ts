import type {
  VisionBinding as BaseVisionBinding,
  BinaryVisionFrame as JpegVisionFrame,
} from '../../../../contract/isos/client/isos.v0.1.10';
export type BinaryVisionFrame = Omit<JpegVisionFrame, 'encoding'> & {
  encoding: 'jpeg' | 'rgb8';
};
import type {
  CameraControlReply,
  CameraControlRequest,
  FreeCameraCapability,
} from '../../../../contract/isos/client/monitor.v0.2.0';
import { IsosApiError, request, resolveIsosApiOrigin } from './api-client';
import { isosSocketUrl, isPositiveFinite } from './transport';

export interface VisionBinding extends BaseVisionBinding {
  single_frame?: boolean;
  frame_connected?: boolean;
  encoding?: 'any' | BinaryVisionFrame['encoding'];
  control?: FreeCameraCapability;
}
export interface VisionBindings {
  run_id: string;
  revision: string;
  bindings: VisionBinding[];
}

const MONITOR_PATH = /^isos\/ui\/monitor\/[A-Za-z0-9_.-]+$/;
const SOURCE_PATH = /^eos(?:\/[A-Za-z0-9_.-]+){4}$/;
const CONTROLLER_PATH = /^eos\/[A-Za-z0-9_.-]+\/hardware\/camera\/[A-Za-z0-9_.-]+$/;
export function validVisionBinding(value: unknown): value is VisionBinding {
  if (!value || typeof value !== 'object') return false;
  const item = value as Partial<VisionBinding>;
  if (typeof item.source_path !== 'string' || !SOURCE_PATH.test(item.source_path)) return false;
  if (item.single_frame !== undefined && typeof item.single_frame !== 'boolean') return false;
  if (item.frame_connected !== undefined && typeof item.frame_connected !== 'boolean') return false;
  if (item.encoding !== undefined && !['any', 'jpeg', 'rgb8'].includes(item.encoding)) return false;
  if (item.control !== undefined) {
    const control = item.control;
    if (
      !control ||
      typeof control.ingress_path !== 'string' ||
      control.control_node !== item.monitor_path ||
      !CONTROLLER_PATH.test(control.ingress_path) ||
      control.ingress_path.split('/')[1] !== item.source_path.split('/')[1] ||
      control.mode !== 'free_fly' ||
      ![
        control.position_limit,
        control.pitch_limit_deg,
        control.default_speed,
        control.max_speed,
        control.max_rate_hz,
        control.lease_ms,
      ].every(isPositiveFinite) ||
      control.pitch_limit_deg > 89 ||
      control.default_speed > control.max_speed ||
      control.max_rate_hz > 30
    )
      return false;
  }
  return (
    typeof item.monitor_path === 'string' &&
    MONITOR_PATH.test(item.monitor_path) &&
    item.transfer_path === item.source_path &&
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
): { value: BinaryVisionFrame; payload: Uint8Array<ArrayBuffer> } {
  const bytes = new Uint8Array(packet);
  if (bytes.length < 8) throw new Error('frame_invalid');
  const headerLength = new DataView(packet).getUint32(0, false);
  if (headerLength < 1 || headerLength > 4096 || 4 + headerLength + 3 > bytes.length)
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
    (value.encoding !== 'jpeg' && value.encoding !== 'rgb8') ||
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
  if (binding.encoding && binding.encoding !== 'any' && binding.encoding !== value.encoding)
    throw new Error('frame_encoding_mismatch');
  const payload = bytes.subarray(4 + headerLength);
  // The server enforces the admitted source limit. Keep the binary framing
  // bound and verify that the bytes match the declared encoding in the browser.
  if (payload.length > 0xffffffff) throw new Error('frame_invalid');
  if (value.encoding === 'rgb8') {
    const expected = value.width_px * value.height_px * 3;
    if (!Number.isSafeInteger(expected) || payload.length !== expected)
      throw new Error('rgb8_invalid');
  } else if (
    payload.length < 4 ||
    payload[0] !== 0xff ||
    payload[1] !== 0xd8 ||
    payload[payload.length - 2] !== 0xff ||
    payload[payload.length - 1] !== 0xd9
  ) {
    throw new Error('jpeg_invalid');
  }
  return { value, payload };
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
