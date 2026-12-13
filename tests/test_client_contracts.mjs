import { test } from 'node:test';
import assert from 'node:assert/strict';
import { project } from '../scripts/generate_client_contracts.mjs';
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
const require = createRequire(new URL('../ui/package.json', import.meta.url));
const ts = require('typescript');

function typeErrors(text) {
  const filename = '/tmp/isos-client-contract-projection.ts';
  const options = { strict: true, noEmit: true };
  const host = ts.createCompilerHost(options);
  const readSource = host.getSourceFile.bind(host);
  host.getSourceFile = (name, ...args) => name === filename
    ? ts.createSourceFile(name, text, ts.ScriptTarget.Latest, true)
    : readSource(name, ...args);
  return ts.getPreEmitDiagnostics(ts.createProgram([filename], options, host))
    .map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, ' '));
}

test('projects inheritance, nullability, records and omitted fields', () => {
  const schema = project('export interface A { id: string; value?: number | null } export interface B extends A { id: string; extra: Record<string, boolean> } export type C = Omit<B, "id">;');
  assert.deepEqual(schema.$defs.B.required, ['id', 'extra']);
  assert.deepEqual(schema.$defs.A.properties.value.anyOf, [{type:'number'}, {const:null}]);
  assert.equal(schema.$defs.C.properties.id, undefined);
  assert.equal(schema.$defs.C.properties.extra.additionalProperties.type, 'boolean');
});

test('rejects unresolved names, duplicate definitions and executable statements', () => {
  assert.throws(() => project('export interface A { value: Missing }'), /Unresolved/);
  assert.throws(() => project('export interface A {} export interface A {}'), /Duplicate/);
  assert.throws(() => project('export const value = 1;'), /only type declarations/);
});


test('Omit over a string index signature matches TypeScript mapped-key semantics', () => {
  const source = `interface Base { id: string; required: string; [key: string]: unknown }
    type Alias = Base;
    type Omitted = Omit<Alias, 'id'>;`;
  assert.deepEqual(typeErrors(source + '\nconst accepted: Omitted = {};'), []);
  assert.deepEqual(project(source).$defs.Omitted, { type: 'object', additionalProperties: true });
});

test('inheritance retains restrictive index signatures through aliases', () => {
  const schema = project(`interface Base { [key: string]: string }
    type Alias = Base;
    interface Derived extends Alias { required: string }
    interface Child extends Derived { another: string }`);
  assert.deepEqual(schema.$defs.Child.additionalProperties, { type: 'string' });
  assert.deepEqual(schema.$defs.Child.required, ['required', 'another']);
  assert.deepEqual(schema.$defs.Child.properties.required, { type: 'string' });
});

test('Pick retains named literal types, synthesizes indexed keys, and removes the index signature', () => {
  const schema = project(`interface Base { known: 'fixed'; [key: string]: string }
    type Picked = Pick<Base, 'known' | 'missing'>;
    type Remainder = Omit<Picked, 'known'>;
    type IndexedValue = Base['missing'];`);
  assert.deepEqual(schema.$defs.Picked.properties, { known: { const: 'fixed' }, missing: { type: 'string' } });
  assert.deepEqual(schema.$defs.Picked.required, ['known', 'missing']);
  assert.equal(schema.$defs.Picked.additionalProperties, true);
  assert.deepEqual(schema.$defs.Remainder.required, ['missing']);
  assert.deepEqual(schema.$defs.IndexedValue, { type: 'string' });
});

test('Record utilities preserve their indexed value and plain open objects keep their named members', () => {
  const schema = project(`type Dictionary = Record<string, number>;
    type Without = Omit<Dictionary, 'one'>;
    type Selected = Pick<Dictionary, 'one'>;
    interface Plain { id: string; required: string }
    type PlainWithout = Omit<Plain, 'id'>;`);
  assert.deepEqual(schema.$defs.Without, { type: 'object', additionalProperties: { type: 'number' } });
  assert.deepEqual(schema.$defs.Selected.required, ['one']);
  assert.deepEqual(schema.$defs.Selected.properties.one, { type: 'number' });
  assert.deepEqual(schema.$defs.PlainWithout.required, ['required']);
});

test('rejects unsupported index signatures and invalid Pick keys instead of weakening schemas', () => {
  assert.throws(() => project('interface A { [key: number]: string }'), /string index/);
  assert.throws(() => project(`interface A { known: string } type B = Pick<A, 'missing'>;`), /Unresolved utility property/);
});

test('current FlatNodeGraph projection follows its indexed Omit declaration', () => {
  const source = readFileSync(new URL('../contract/isos/client/isos.v0.1.7.ts', import.meta.url), 'utf8');
  const schema = project(source);
  assert.deepEqual(schema.$defs.FlatNodeGraph.properties.nodes.additionalProperties, {
    type: 'object', additionalProperties: true,
  });
  assert.deepEqual(schema.$defs.BinaryVisionFrame.properties.encoding, { const: 'jpeg' });
  assert.equal(schema.$defs.BinaryVisionFrame.properties.frame, undefined);
});

test('port-aware catalogs preserve the previous client projection', () => {
  const catalog = (version) =>
    project(
      readFileSync(new URL(`../contract/isos/client/isos.v${version}.ts`, import.meta.url), 'utf8'),
    ).$defs;
  const previous = catalog('0.1.7');
  const current = catalog('0.1.8');
  assert.equal(previous.PortDefinition.properties.port_type, undefined);
  assert.equal(current.PortDefinition.properties.port_type.$ref, '#/$defs/PortType');
  assert.deepEqual(
    current.PortType.anyOf.map((v) => v.const),
    ['sub', 'pub', 'action', 'service'],
  );
  assert.equal(
    current.NodeTypeDefinition.properties.endpoints.items.$ref,
    '#/$defs/NodeEndpointDefinition',
  );
  assert.deepEqual(previous.PortDefinition.required, current.PortDefinition.required);
});
