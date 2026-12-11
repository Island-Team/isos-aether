import type { CameraControlRequest, CameraControlReply } from '../../../../contract/isos/client/monitor.v0.2.0';
import { IsosApiError, request } from './api-client';
export async function controlCamera(body: CameraControlRequest): Promise<CameraControlReply> {
  return request<CameraControlReply>('/vision/control', 'POST', body);
}

/** A rejected pose is replaced by the next local pose, never replayed as a delta. */
export function cameraRateLimited(error: unknown): boolean {
  return error instanceof IsosApiError && error.status === 409 && !!error.details && typeof error.details === 'object' && 'error' in error.details && error.details.error === 'camera_rate_limited';
}
