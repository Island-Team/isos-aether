/** Only owner-confirmed virtual spectator cameras advertise this descriptor. */
export interface FreeCameraCapability { mode: 'free_fly'; control_node: string; ingress_path: string; position_limit: number; pitch_limit_deg: number; default_speed: number; max_speed: number; max_rate_hz: number; lease_ms: number }
export interface CameraPose { position: number[]; yaw_deg: number; pitch_deg: number }
export interface CameraControlRequest { run_id: string; revision: string; ui_path: string; control_node: string; source_path: string; operation: 'acquire' | 'pose' | 'release'; session_id: string; sequence: number; position?: number[]; yaw_deg?: number; pitch_deg?: number }
export interface CameraControlReply extends CameraPose { session_id: string; sequence: number; lease_ms: number; max_rate_hz: number }
export interface InferenceMonitorData { request_id?: string; status?: string; model?: string | null; text?: string | null; elapsed_ms?: number | null; usage?: { prompt_tokens: number; completion_tokens: number; total_tokens: number } | null; finish_reason?: string | null; error_code?: string | null; http_status?: number | null }
export interface ModelMonitorSnapshot { run_id: string; revision: string; monitors: { monitor_path: string; label: string; source_path: string; result: InferenceMonitorData | null; info: InferenceMonitorData | null }[] }
