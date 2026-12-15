/** A built-in or graph-local plane ID. */
export type GraphPlane = string;

/** Visual graph layout; independent of the executable graph revision. */
export interface WebUiGraphLayout {
  schema_version: '0.1.0';
  /** Canvas positions keyed by node path or editor projection ID. */
  positions: Record<string, { x: number; y: number }>;
  planes?: Record<string, GraphPlane>;
  /** Named planes beyond Main, Memory and Pool, including empty ones. */
  custom_planes?: GraphPlane[];
  /** Ordered port names by node path and displayed side. */
  port_order?: Record<string, { input?: string[]; output?: string[] }>;
  mirrors: Record<string, boolean>;
}
export interface WebUiGraphLayoutDocument { revision: string; layout: WebUiGraphLayout }
