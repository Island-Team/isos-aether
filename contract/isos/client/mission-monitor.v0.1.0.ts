/** Read-only inspection of the served deployment's EI Mission journal. */
export interface MissionMonitorEvent {
  sequence: number;
  kind: string;
  run_id: string | null;
  revision: string | null;
  recorded_at: string | null;
  epoch: number;
  record: Record<string, unknown>;
}

export interface MissionMonitorRun {
  id: string;
  revision: string | null;
  epoch: number;
  started_at: string | null;
  stopped_at: string | null;
}

export interface MissionMonitorSnapshot {
  schema_version: '0.1.0';
  deployment: string;
  mission: { text: string; digest: string };
  runs: MissionMonitorRun[];
  runs_before: number | null;
  run_id: string | null;
  plan: MissionMonitorEvent | null;
  tasks: MissionMonitorEvent[];
  tasks_before: number | null;
  history: MissionMonitorEvent[];
  history_before: number | null;
  detail: MissionMonitorEvent | null;
  attempt: MissionMonitorEvent[];
}
