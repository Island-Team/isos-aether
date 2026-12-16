export interface SpeechSample { sequence: number; text: string }
export interface TextMonitorSnapshot { run_id: string; revision: string; monitors: { monitor_path: string; source_path: string; available: boolean; speech: SpeechSample | null }[] }
