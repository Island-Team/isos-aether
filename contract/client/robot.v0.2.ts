export interface RobotEventInput {
  schema_version: 2;
  run_id: string;
  active_revision: string;
  node: string;
  op: 'goal' | 'start' | 'stop' | 'status';
  event_id: string;
  text?: string;
}
