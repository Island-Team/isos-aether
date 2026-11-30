/** Runtime checks consume the root-owned HTTP envelope schema directly. */
import contract from '../../../../contract/schemas/isos/http-envelope.v0.1.0.json';

interface ApiFailure { code: string; message: string; details: unknown; correlation_id: string }
export interface Envelope<T> { schema_version: string; ok: boolean; data: T | null; error: ApiFailure | null }
type Schema = Record<string, unknown>;
const root: Schema = contract;
export const HTTP_SCHEMA_VERSION = contract.properties.schema_version.const;
const supported = new Set(['$schema', '$id', 'title', 'description', '$defs', '$ref', 'type', 'const', 'required', 'additionalProperties', 'properties', 'oneOf']);

// Deliberately limited to this schema's vocabulary. Unsupported future keywords
// fail closed, so evolving the root schema cannot silently weaken validation.
function matches(value: unknown, schema: Schema): boolean {
  if (Object.keys(schema).some(key => !supported.has(key))) return false;
  if ('$ref' in schema) {
    if (typeof schema.$ref !== 'string' || !schema.$ref.startsWith('#/')) return false;
    let target: unknown = root;
    for (const token of schema.$ref.slice(2).split('/')) {
      if (!target || typeof target !== 'object') return false;
      target = (target as Schema)[token.replace(/~1/g, '/').replace(/~0/g, '~')];
    }
    if (!target || typeof target !== 'object' || !matches(value, target as Schema)) return false;
  }
  if ('const' in schema && value !== schema.const) return false;
  if ('type' in schema) {
    const type = schema.type;
    if (type === 'null' ? value !== null : type === 'object' ? value === null || typeof value !== 'object' || Array.isArray(value) : !['boolean', 'string'].includes(String(type)) || typeof value !== type) return false;
  }
  if (Array.isArray(schema.oneOf) && schema.oneOf.filter(branch => matches(value, branch as Schema)).length !== 1) return false;
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    const object = value as Schema;
    if (Array.isArray(schema.required) && schema.required.some(key => typeof key !== 'string' || !Object.prototype.hasOwnProperty.call(object, key))) return false;
    const properties = (schema.properties || {}) as Record<string, Schema>;
    if (schema.additionalProperties === false && Object.keys(object).some(key => !Object.prototype.hasOwnProperty.call(properties, key))) return false;
    for (const [key, definition] of Object.entries(properties)) {
      if (Object.prototype.hasOwnProperty.call(object, key) && !matches(object[key], definition)) return false;
    }
  }
  return true;
}

export function isEnvelope<T>(value: unknown): value is Envelope<T> { return matches(value, root); }
