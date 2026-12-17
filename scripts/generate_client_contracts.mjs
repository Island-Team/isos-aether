#!/usr/bin/env node
/** Project the canonical client contracts into offline JSON Schema. */
import { createRequire } from 'node:module';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { randomUUID } from 'node:crypto';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(path.join(root, 'ui/package.json'));
const ts = require('typescript');

export function project(sourceText) {
  const source = ts.createSourceFile('contracts.ts', sourceText, ts.ScriptTarget.Latest, true);
  if (source.parseDiagnostics.length) throw new Error('Invalid canonical TypeScript syntax');
  const declarations = new Map();
  for (const node of source.statements) {
    if (!ts.isInterfaceDeclaration(node) && !ts.isTypeAliasDeclaration(node)) {
      throw new Error('Canonical client contracts may contain only type declarations');
    }
    if (declarations.has(node.name.text))
      throw new Error('Duplicate client type: ' + node.name.text);
    declarations.set(node.name.text, node);
  }
  const definitions = {};
  const building = new Set();
  // Structural object types are open without having a TypeScript index signature.
  // Keep that distinction out of emitted JSON: mapped utilities depend on keyof.
  const indexes = new WeakMap();
  function copy(value) {
    if (!value || typeof value !== 'object') return value;
    if (Array.isArray(value)) return value.map(copy);
    const result = Object.fromEntries(
      Object.entries(value).map(([key, item]) => [key, copy(item)]),
    );
    if (indexes.has(value)) indexes.set(result, result.additionalProperties);
    return result;
  }
  function structural(schema) {
    const seen = new Set();
    while (schema?.$ref) {
      const name = schema.$ref.slice('#/$defs/'.length);
      if (!schema.$ref.startsWith('#/$defs/') || seen.has(name))
        throw new Error('Unsupported structural client reference');
      seen.add(name);
      schema = named(name);
    }
    if (schema?.type !== 'object')
      throw new Error('Utility or inheritance target must be an object');
    return schema;
  }
  function inheritIndex(schema, inherited) {
    if (!indexes.has(inherited)) return;
    const incoming = indexes.get(inherited);
    const current = indexes.has(schema) ? indexes.get(schema) : true;
    const combined =
      current === true
        ? copy(incoming)
        : incoming === true || JSON.stringify(current) === JSON.stringify(incoming)
          ? copy(current)
          : { allOf: [copy(current), copy(incoming)] };
    schema.additionalProperties = combined;
    indexes.set(schema, combined);
  }
  function named(name) {
    if (!declarations.has(name)) throw new Error('Unresolved client type: ' + name);
    if (definitions[name]) return definitions[name];
    if (building.has(name)) throw new Error('Recursive structural expansion of ' + name);
    building.add(name);
    const node = declarations.get(name);
    let schema;
    if (ts.isTypeAliasDeclaration(node)) schema = type(node.type);
    else {
      schema = members(node.members);
      for (const clause of node.heritageClauses || [])
        for (const parent of clause.types) {
          const inherited = structural(
            parent.typeArguments?.length
              ? type(ts.factory.createTypeReferenceNode(parent.expression, parent.typeArguments))
              : named(parent.expression.getText(source)),
          );
          schema.properties = { ...copy(inherited.properties || {}), ...schema.properties };
          schema.required = [
            ...new Set([...(inherited.required || []), ...(schema.required || [])]),
          ];
          inheritIndex(schema, inherited);
        }
    }
    definitions[name] = schema;
    building.delete(name);
    return schema;
  }
  function literal(node) {
    if (ts.isStringLiteral(node)) return node.text;
    if (ts.isNumericLiteral(node)) return Number(node.text);
    if (node.kind === ts.SyntaxKind.TrueKeyword) return true;
    if (node.kind === ts.SyntaxKind.FalseKeyword) return false;
    if (node.kind === ts.SyntaxKind.NullKeyword) return null;
    throw new Error('Unsupported client literal: ' + node.getText(source));
  }
  function members(nodes) {
    const properties = {};
    const required = [];
    let additionalProperties = true; // TypeScript structural types permit extra fields.
    let indexed = false;
    for (const node of nodes) {
      if (ts.isIndexSignatureDeclaration(node)) {
        if (
          indexed ||
          node.parameters.length !== 1 ||
          node.parameters[0].type?.kind !== ts.SyntaxKind.StringKeyword
        ) {
          throw new Error('Only one string index signature is supported');
        }
        indexed = true;
        additionalProperties = type(node.type);
      } else if (ts.isPropertySignature(node) && node.type) {
        if (
          !ts.isIdentifier(node.name) &&
          !ts.isStringLiteral(node.name) &&
          !ts.isNumericLiteral(node.name)
        ) {
          throw new Error('Unsupported computed client property');
        }
        const name = node.name.text;
        if (Object.hasOwn(properties, name)) throw new Error('Duplicate client property: ' + name);
        properties[name] = type(node.type);
        if (!node.questionToken) required.push(name);
      } else throw new Error('Unsupported client member: ' + node.getText(source));
    }
    const schema = { type: 'object', properties, required, additionalProperties };
    if (indexed) indexes.set(schema, additionalProperties);
    return schema;
  }
  function type(node) {
    switch (node.kind) {
      case ts.SyntaxKind.StringKeyword:
        return { type: 'string' };
      case ts.SyntaxKind.NumberKeyword:
        return { type: 'number' };
      case ts.SyntaxKind.BooleanKeyword:
        return { type: 'boolean' };
      case ts.SyntaxKind.UnknownKeyword:
        return true;
      case ts.SyntaxKind.ParenthesizedType:
        return type(node.type);
      case ts.SyntaxKind.LiteralType:
        return { const: literal(node.literal) };
      case ts.SyntaxKind.ArrayType:
        return { type: 'array', items: type(node.elementType) };
      case ts.SyntaxKind.UnionType:
        return { anyOf: node.types.map(type) };
      case ts.SyntaxKind.IntersectionType:
        return { allOf: node.types.map(type) };
      case ts.SyntaxKind.TypeLiteral:
        return members(node.members);
      case ts.SyntaxKind.IndexedAccessType: {
        if (!ts.isTypeReferenceNode(node.objectType) || !ts.isLiteralTypeNode(node.indexType)) {
          throw new Error('Unsupported indexed client type');
        }
        const schema = structural(type(node.objectType));
        const property = literal(node.indexType.literal);
        if (!Object.hasOwn(schema.properties || {}, property)) {
          if (indexes.has(schema)) return copy(indexes.get(schema));
          throw new Error('Unresolved client property: ' + property);
        }
        return copy(schema.properties[property]);
      }
      case ts.SyntaxKind.TypeReference: {
        const name = node.typeName.getText(source);
        const args = node.typeArguments || [];
        if (
          name === 'Record' &&
          args.length === 2 &&
          args[0].kind === ts.SyntaxKind.StringKeyword
        ) {
          const schema = { type: 'object', additionalProperties: type(args[1]) };
          indexes.set(schema, schema.additionalProperties);
          return schema;
        }
        if (
          (name === 'Pick' || name === 'Omit') &&
          args.length === 2 &&
          ts.isTypeReferenceNode(args[0])
        ) {
          const schema = copy(structural(type(args[0])));
          const keys = ts.isUnionTypeNode(args[1]) ? args[1].types : [args[1]];
          const names = keys.map((key) => {
            if (!ts.isLiteralTypeNode(key)) throw new Error('Utility keys must be literals');
            const value = literal(key.literal);
            if (typeof value !== 'string' && typeof value !== 'number')
              throw new Error('Utility keys must be strings or numbers');
            return String(value);
          });
          if (name === 'Omit' && indexes.has(schema)) {
            // Exclude<keyof T, literal> leaves string|number intact for a string
            // index signature. Its mapped type retains only the indexed value.
            const indexed = { type: 'object', additionalProperties: copy(indexes.get(schema)) };
            indexes.set(indexed, indexed.additionalProperties);
            return indexed;
          }
          if (name === 'Pick') {
            const properties = {};
            const required = [];
            for (const key of names) {
              if (Object.hasOwn(schema.properties || {}, key)) {
                properties[key] = copy(schema.properties[key]);
                if ((schema.required || []).includes(key)) required.push(key);
              } else if (indexes.has(schema)) {
                properties[key] = copy(indexes.get(schema));
                required.push(key);
              } else throw new Error('Unresolved utility property: ' + key);
            }
            // Picking literal keys removes the index signature itself.
            return { type: 'object', properties, required, additionalProperties: true };
          }
          schema.properties ||= {};
          for (const key of names) delete schema.properties[key];
          schema.required = (schema.required || []).filter((key) =>
            Object.hasOwn(schema.properties, key),
          );
          return schema;
        }
        if (args.length) throw new Error('Unsupported generic client type: ' + name);
        if (!declarations.has(name)) throw new Error('Unresolved client type: ' + name);
        return { $ref: '#/$defs/' + name };
      }
      default:
        throw new Error('Unsupported canonical client type: ' + ts.SyntaxKind[node.kind]);
    }
  }
  for (const name of declarations.keys()) named(name);
  return {
    $schema: 'https://json-schema.org/draft/2020-12/schema',
    title: 'IsOS client wire and presentation contracts',
    $defs: Object.fromEntries(Object.entries(definitions).sort(([a], [b]) => a.localeCompare(b))),
  };
}

function main() {
  const args = process.argv.slice(2);
  const check = args[0] === '--check';
  if (check) args.shift();
  if (args.length && (args.length !== 2 || args[0] !== '--output' || !args[1])) {
    throw new Error('Usage: generate_client_contracts.mjs [--check] [--output DIR]');
  }
  const outputRoot = args[1] || path.join(root, 'data/generated/contracts/installer/schemas/isos');
  if (!check) mkdirSync(outputRoot, { recursive: true });
  const contracts = [
    ['isos', 'client-models', '0.1.6'],
    ['isos', 'client-models', '0.1.7'],
    ['isos', 'client-models', '0.1.8'],
    ['isos', 'client-models', '0.1.9'],
    ['isos', 'client-models', '0.1.10'],
    ['packages', 'packages-models', '0.1.5', 'Package installation plans and provenance'],
    ['text-monitor', 'text-monitor', '0.2.0', 'Run-scoped speech messages'],
    ['text-monitor', 'text-monitor', '0.3.0', 'Latest run-scoped speaker output'],
    ['monitor', 'monitor-models', '0.2.0', 'Monitor camera control and inference contracts'],
    ['model-request-trace', 'model-request-trace', '0.1.0', 'Model monitor request context'],
  ];
  for (const [name, schemaName, version, title] of contracts) {
    const source = `client/${name}.v${version}.ts`;
    const target = path.join(outputRoot, `${schemaName}.v${version}.json`);
    const projection = project(readFileSync(path.join(root, 'contract/isos', source), 'utf8'));
    // The published projection pins its original source label as part of its identity.
    const value = {
      $schema: projection.$schema,
      $id: `https://island.team/isos/contracts/isos/${schemaName}.v${version}.json`,
      title: title ?? projection.title,
      'x-source': source,
      $defs: projection.$defs,
    };
    const output = JSON.stringify(value, null, 2) + '\n';
    if (check) {
      if (readFileSync(target, 'utf8') !== output)
        throw new Error(`Stale client contract projection: ${target}`);
    } else {
      const temporary = `${target}.${randomUUID()}.tmp`;
      try {
        writeFileSync(temporary, output, { flag: 'wx' });
        renameSync(temporary, target);
      } finally {
        rmSync(temporary, { force: true });
      }
    }
  }
  console.log('Checked canonical client types and JSON Schema projection');
}
if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url)
  main();
