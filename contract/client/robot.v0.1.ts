export interface RobotInput {
  schema_version: 1;
  run_id: string;
  active_revision: string;
  node: string;
  op: 'goal' | 'start' | 'stop' | 'status';
  request_id: string;
  text?: string;
}
