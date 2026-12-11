export const HTTP_SCHEMA_VERSION = '0.1.0';

interface ApiFailure {
  code: string;
  message: string;
  details: unknown;
  correlation_id: string;
}

export type Envelope<T> =
  | { schema_version: typeof HTTP_SCHEMA_VERSION; ok: true; data: T | null; error: null }
  | { schema_version: typeof HTTP_SCHEMA_VERSION; ok: false; data: null; error: ApiFailure };

function hasKeys(value: unknown, keys: readonly string[]): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    && Object.keys(value).length === keys.length
    && keys.every((key) => Object.prototype.hasOwnProperty.call(value, key));
}

export function isEnvelope<T>(value: unknown): value is Envelope<T> {
  if (!hasKeys(value, ['schema_version', 'ok', 'data', 'error'])
    || value.schema_version !== HTTP_SCHEMA_VERSION) return false;
  if (value.ok === true) return value.error === null;
  const error = value.error;
  return value.ok === false && value.data === null
    && hasKeys(error, ['code', 'message', 'details', 'correlation_id'])
    && typeof error.code === 'string' && typeof error.message === 'string'
    && typeof error.correlation_id === 'string';
}
