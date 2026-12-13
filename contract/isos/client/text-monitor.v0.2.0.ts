export interface SpeechMessage { message_id: string; source_id: string; source_time: string; sequence: number; text: string }
export interface TextMonitorSnapshot { run_id: string; revision: string; monitors: { monitor_path: string; source_path: string; messages: SpeechMessage[] | null }[] }
