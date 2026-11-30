/** Visual graph layout; independent of the executable graph revision. */
export interface WebUiGraphLayout {
  schema_version: '0.1.0';
  positions: Record<string, { x: number; y: number }>;
  mirrors: Record<string, boolean>;
}
export interface WebUiGraphLayoutDocument { revision: string; layout: WebUiGraphLayout }
