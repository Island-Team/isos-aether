import { isRecord } from '@/services/isos/transport';

export type MemoryRecord = Record<string, unknown>;

export function record(value: unknown): MemoryRecord {
  return isRecord(value) ? value : {};
}

export function records(value: unknown): MemoryRecord[] {
  return Array.isArray(value) ? value.filter(isRecord) : [];
}

export function field(value: unknown): string {
  return typeof value === 'string' && value ? value : '';
}

/** Current plans are maps, finished plans store the final display order as a list. */
export function orderedEntries(value: unknown, order: unknown): [string, unknown][] {
  const entries = new Map(Object.entries(record(value)));
  const result: [string, unknown][] = [];
  if (Array.isArray(order))
    for (const id of order) {
      if (typeof id === 'string' && entries.has(id)) {
        result.push([id, entries.get(id)]);
        entries.delete(id);
      }
    }
  return result.concat([...entries]);
}

export function steps(value: unknown, order: unknown): MemoryRecord[] {
  return Array.isArray(value)
    ? records(value)
    : orderedEntries(value, order).map(([id, step]) => ({ ...record(step), id }));
}
