/** Shared IsOS HTTP envelope handling for browser and terminal clients. */
const HTTP_SCHEMA_VERSION = '0.1.0';

interface ApiFailure {
  code: string;
  message: string;
  details: unknown;
  correlation_id: string;
}

type Envelope<T> =
  | { schema_version: typeof HTTP_SCHEMA_VERSION; ok: true; data: T | null; error: null }
  | { schema_version: typeof HTTP_SCHEMA_VERSION; ok: false; data: null; error: ApiFailure };

export function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

export function isPositiveFinite(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0;
}

function hasKeys(value: unknown, keys: readonly string[]): value is Record<string, unknown> {
  return (
    isRecord(value) &&
    Object.keys(value).length === keys.length &&
    keys.every((key) => Object.prototype.hasOwnProperty.call(value, key))
  );
}

export function isEnvelope<T>(value: unknown): value is Envelope<T> {
  if (
    !hasKeys(value, ['schema_version', 'ok', 'data', 'error']) ||
    value.schema_version !== HTTP_SCHEMA_VERSION
  )
    return false;
  if (value.ok === true) return value.error === null;
  const error = value.error;
  return (
    value.ok === false &&
    value.data === null &&
    hasKeys(error, ['code', 'message', 'details', 'correlation_id']) &&
    typeof error.code === 'string' &&
    typeof error.message === 'string' &&
    typeof error.correlation_id === 'string'
  );
}

type LoopbackRequestInit = RequestInit & { targetAddressSpace?: 'loopback' };

export class IsosApiError extends Error {
  constructor(
    message: string,
    public readonly status: number,
    public readonly code?: string,
    public readonly correlationId?: string,
    public readonly details?: unknown,
  ) {
    super(message);
    this.name = 'IsosApiError';
  }
}

function firstDiagnostic(details: unknown): Record<string, unknown> | undefined {
  if (!isRecord(details) || !Array.isArray(details.diagnostics)) return;
  const diagnostic: unknown = details.diagnostics[0];
  return isRecord(diagnostic) ? diagnostic : undefined;
}

function diagnosticSummary(diagnostic: Record<string, unknown> | undefined): string | undefined {
  if (typeof diagnostic?.message !== 'string') return;
  const path = typeof diagnostic.path === 'string' && diagnostic.path ? `${diagnostic.path}: ` : '';
  return `${path}${diagnostic.message}`;
}

export function isLoopbackOrigin(origin: string): boolean {
  try {
    const url = new URL(origin);
    return (
      url.protocol === 'http:' &&
      url.hostname === '127.0.0.1' &&
      !!url.port &&
      url.pathname === '/' &&
      !url.search &&
      !url.hash &&
      !url.username &&
      !url.password
    );
  } catch {
    return false;
  }
}

const API_PREFIX = '/api/isos/v1';
const CONFLICT_MESSAGES = new Map([
  [
    'graph_fence_stale',
    'The active run uses an older graph. Stop or recover it, then run the saved graph.',
  ],
  ['revision_conflict', 'This graph changed in another editor. Refresh before applying.'],
]);

export function isosSocketUrl(origin: string, path: string): URL {
  if (!isLoopbackOrigin(origin))
    throw new Error('IsOS API origin must be http://127.0.0.1:<port>.');
  const url = new URL(API_PREFIX + path, origin);
  url.protocol = 'ws:';
  return url;
}

export function createIsosClient(
  origin: string,
): <T>(path: string, method?: string, body?: unknown, signal?: AbortSignal) => Promise<T> {
  if (!isLoopbackOrigin(origin))
    throw new Error('IsOS API origin must be http://127.0.0.1:<port>.');
  return async <T>(
    path: string,
    method = 'GET',
    body?: unknown,
    signal?: AbortSignal,
  ): Promise<T> => {
    if (!path.startsWith('/') || path.startsWith('//'))
      throw new Error('IsOS API path must be absolute within /api/isos/v1.');
    let response: Response;
    try {
      const options: LoopbackRequestInit = {
        method,
        credentials: 'omit',
        cache: 'no-store',
        signal,
        headers: body === undefined ? {} : { 'Content-Type': 'application/json' },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
        mode: 'cors',
        targetAddressSpace: 'loopback',
      };
      response = await fetch(new URL(API_PREFIX + path, origin).href, options);
    } catch {
      throw new Error(
        `Cannot reach IsOS at ${origin}. Run isos serve and check the service address and port.`,
      );
    }
    let envelope: Envelope<T> | null = null;
    let value: unknown;
    try {
      value = await response.json();
    } catch {
      /* HTTP failures can be plain text. */
    }
    if (value !== undefined) {
      if (
        value &&
        typeof value === 'object' &&
        'schema_version' in value &&
        value.schema_version !== HTTP_SCHEMA_VERSION
      )
        throw new Error('IsOS returned an unsupported API schema version.');
      if (!isEnvelope<T>(value)) throw new Error('IsOS returned a malformed API envelope.');
      envelope = value;
    }
    if (response.ok && !envelope)
      throw new Error(
        'The IsOS API address returned a page instead of API data. Check the API port, then run isos serve.',
      );
    if (!response.ok || !envelope?.ok || envelope.data === null) {
      const failure = envelope?.error;
      const diagnostic = firstDiagnostic(failure?.details);
      const code = (typeof diagnostic?.code === 'string' && diagnostic.code) || failure?.code;
      const conflict = response.status === 409 && code && CONFLICT_MESSAGES.get(code);
      if (conflict)
        throw new IsosApiError(conflict, 409, code, failure?.correlation_id, failure?.details);
      const summary = diagnosticSummary(diagnostic);
      const base = failure?.message || `IsOS request failed (${response.status}).`;
      const described = summary && !base.includes(summary) ? `${base}: ${summary}` : base;
      const message = failure?.correlation_id
        ? `${described} (request ${failure.correlation_id})`
        : described;
      throw new IsosApiError(
        message,
        response.status,
        code,
        failure?.correlation_id,
        failure?.details,
      );
    }
    return envelope.data;
  };
}
