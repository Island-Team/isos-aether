import type { LogLine } from './node-graph';

export function visible(value: string): string {
  return value
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .replace(/[\u0000-\u001f\u007f-\u009f]/g, (character) =>
      character === '\n'
        ? '\\n'
        : character === '\t'
          ? '\\t'
          : `\\u${character.charCodeAt(0).toString(16).padStart(4, '0')}`,
    );
}

/** Presentation changes neither the canonical source nor the structured record. */
export function readableLogParts(line: LogLine): {
  source: string;
  level: string;
  prefix: string;
  message: string;
  tail: string;
} {
  const diagnostic = line.fields?.diagnostic_message;
  const path = line.fields?.diagnostic_path || line.node_path;
  const stage = line.fields?.diagnostic_stage;
  const context = typeof path === 'string' ? path : typeof stage === 'string' ? stage : '';
  const message = typeof diagnostic === 'string' ? diagnostic : line.message;
  const prefix = `[${visible(line.timestamp)}]: ${context ? `${visible(context)}: ` : ''}`;
  return {
    source: `${visible(line.source.split('@')[0])}@IsOS-aether-v0.2.2`,
    level: `[${visible(line.level.toUpperCase())}]`,
    prefix,
    message,
    tail: prefix + visible(message),
  };
}

/** Shared compact presentation; details remain in the JSONL record. */
export function readableLogLine(line: LogLine): string {
  const { source, level, tail } = readableLogParts(line);
  return `${source}${level}${tail}`;
}

export function logLevelColor(
  level: string,
): 'red' | 'yellow' | 'green' | 'blue' | 'gray' | undefined {
  switch (level.toLowerCase()) {
    case 'error':
      return 'red';
    case 'warn':
    case 'warning':
      return 'yellow';
    case 'info':
      return 'green';
    case 'debug':
      return 'blue';
    case 'trace':
      return 'gray';
    default:
      return undefined;
  }
}
