# Foundation and unified registry design

[中文][doc:foundation.design:zh] | [System architecture][doc:system.overview]

**Target design.** IsOS uses one package workflow, one versioned type registry, and three execution methods. The repository keeps its own authored Protobuf sources and static node profiles in `contract/`. External packages carry their own Protobuf sources. Builds write generated catalogs, schemas, and bindings to `data/`. The CLI exports node declarations from SDK source and registers them through the same verified package store in source-built and installed products. The existing [registry][doc:sdk.node.registry-and-inspection] and [package source entry][doc:sdk.package.scaffolds] remain the implemented contracts during the migration.

## Execution methods

The three methods describe individual call boundaries. A node can use more than one method on its route to a device or service.

| Method | Boundary | Lifecycle |
| --- | --- | --- |
| Direct in-process SDK call | The host invokes typed methods in its own language. IsOS and EOS use the Rust SDK, and EI uses the Python SDK. | The owner constructs the instance and controls callback lifetime and Stop. |
| In-process C ABI plugin | The host loads a verified library and calls its versioned C function table. C is the supported plugin ABI. Rust and C++ can export it, and EI can call a supported table through its Python binding. | The owner validates the ABI and controls opaque handles, borrowed buffers, and Stop. The library runs with the host process’s privileges. |
| Out-of-process client/service | The caller uses a declared protocol such as framed Unix-socket messages, HTTP, or gRPC. The service runs in a separate process. | A supervised worker has an owning process. An independently deployed service has its own lifecycle, and the client owns connection deadlines and cancellation. |

EOS can call a hardware adapter through the C ABI and let that adapter call a separate device service through IPC. EOS retains Dispatcher admission and device Stop proof across both calls. Keep C ABI calls coarse where practical. For high-rate media, qualify bounded binary buffers or pool handoff with the full cost of copies, serialization, and scheduling. [Native ABI][doc:sdk.native]

## Shared foundation and unified type registry

**Shared mechanisms.** Keep one `isos-foundation` for generic clocks, identities, diagnostics, bounded I/O, framing, and memory. Share declaration compilation and registry validation in the Rust `node-sdk`. IsOS and EOS call the SDK directly. EI uses a thin Python binding for owner-independent registry checks during export, discovery, and Apply. EI keeps Python callbacks, queues, and cancellation in its existing SDK and reuses the foundation binding for shared runtime primitives.

**Authored type.** A type declaration identifies a Protobuf message by its import-root-relative file path and fully qualified symbol. It also supplies its stable registry ID and version, codec, byte bound, and validation constraints. Author portable constraints in Protobuf options when the projection can preserve their meaning, including required presence, explicit null, finite choices, and collection bounds. Fields the projection cannot preserve must be resolved before migrating that type. Folder placement helps authors find a definition. The declared ID and schema determine its meaning.

**Registry entry.** The Build step resolves Protobuf imports and emits a deterministic, versioned descriptor inventory. A registry entry carries the canonical type identity, message selector, generated descriptor, and source digest. Collections use exact references, and repeated references to the same definition share an entry. A conflicting schema, codec, or byte bound under an existing identity rejects. Installation provenance is recorded separately. A contributed node declares typed ports that refer to these registered identities.

A generated type catalog can project a package type like this. The package verifier binds the catalog and its referenced Protobuf bytes to the release digest.

```json
{
  "schema_version": 1,
  "types": [{"id": "vendor.counter.sample@v0.1", "proto": {"path": "counter.proto", "message": "vendor.counter.Sample"}, "codec": "json_v1", "max_payload_bytes": 4096}]
}
```

**Scope and admission.** The manager composes the canonical inventory and the exact selected packages into a read-only catalog. Each owner resolves its supported implementation, ports, and routes from that catalog. Type equality supplies payload compatibility. Owner admission supplies delivery, resource access, instantiation, and actuator authority. Use the same descriptor and collision fixtures through Rust and the EI binding, including qualified legacy readers. [Datatype contract][doc:sdk.node.unified-datatype-registration]

## Static contracts and generated catalogs

The repository’s `contract/` stores inputs shared at build and initialization time. Keep repository-owned Protobuf declarations and authored node profiles there. Organize declarations by core, layer, and group where that helps readers find them.

```text
contract/
├── profiles/                # Authored static node profiles
├── shared/                  # Protobuf shared across cores
├── isos/
├── ei/
│   ├── shared/              # Types shared across EI layers
│   └── bridge/
│       ├── shared/          # Types shared across Bridge groups
│       └── input/           # Group types
└── eos/
    └── hardware/
        └── camera/          # Group types
```

Place shared definitions beside the core, layer, or group folders that use them. Group is the usual leaf. Declared ownership and versioned interfaces govern admission independently of this directory layout.

**Node profiles.** Keep the authored, repository-owned node profile definitions for setup and validation in `contract/profiles/`. The Build step derives profile schemas and catalog entries from the static inputs and owner SDK declarations. Saved deployments, instance overrides, and applied owner profiles belong in the selected data root.

**Package-owned Protobuf.** Each external package carries its own authored Protobuf under its declared `proto_root`, defaulting to `proto/` inside the package. Resolve imports using the repository’s static contracts and the exact verified package and dependency inputs. Remove external Protobuf from the repository contract tree. Supply third-party imports through their pinned owning build inputs.

**Generated output.** Build writes the node and type catalogs, descriptor sets, JSON Schemas, generated code, and fingerprints to ignored `data/generated/contracts/<input-digest>/`. Package builds emit generated node and type catalogs and archives under `data/generated/packages/` or an explicitly selected output path. Source runners consume the prepared output. Release assembly ships the verified generated artifacts at stable installed paths with provenance and digests. Check, Apply, and Run consume those artifacts without regenerating them. CI regenerates from a clean checkout and compares contract identities and output digests. Keep authored ABI headers with the owning SDK, test fixtures under `tests/`, and any required source inventory and compatibility locks under their owning build or release workflow outside `contract/`.

**Schema migration.** Remove all tracked JSON Schema files after their producers and consumers switch to generated output or a verified compatibility artifact. An authored schema needs a replacement source that reproduces its documented semantics before deletion. A published schema or descriptor retains its pinned identity and original representation wherever an existing release or receipt still requires it. Verify older releases from their original verified artifacts. Treat a changed definition as a new identity.

**Contract cleanup.** Retain repository-owned static profiles and Protobuf used by supported native nodes, setup readers, or active wire interfaces, including their recursive imports. Move package-owned schemas to their packages and generated catalogs to `data/`. Remove unused static definitions after checking those consumers and preserving any required published identities in verified compatibility artifacts. [Current contract source map][doc:contracts]

## Development and release data roots

Choose the default data root from the product mode. Resolve the repository root from the development launcher or the selected checkout, so starting from another directory uses the same configuration.

| Mode | Default data root | Editable configuration | Verified packages and generated run state |
| --- | --- | --- | --- |
| Repository development | `<repo>/data/isos/` | `<repo>/data/isos/config/` | `<repo>/data/isos/state/` |
| Installed release | `~/.local/share/island/isos/` | `~/.local/share/island/isos/config/` | `~/.local/share/island/isos/state/` |

In both modes, operator graphs and deployment settings live under the editable configuration root. Package slots use `state/packages/` and applied owner profiles use `state/generated/`. Build-generated catalogs originate under `<repo>/data/generated/`. The installed release ships a verified copy of its catalog under `~/.local/isos/` with the release; its mutable state remains under the release data root. Factory defaults supply missing settings. Explicit home, configuration, or store overrides remain available for portable and isolated runs.

## External package discovery

**Generated JSON entry.** Extend the release metadata with the locations of the generated node catalog, datatype catalog, and Protobuf root. Use one versioned index in the existing `release.json`. The example shows the planned fields and default archive-relative paths.

```json
{
  "catalog": {
    "node_catalog": "node-types.json",
    "type_catalog": "types.json",
    "proto_root": "proto"
  }
}
```

Missing or empty values for these path fields use the displayed defaults. A package can contribute only types or only nodes. A catalog the package does supply must match its declared contribution and the verified archive. Paths remain inside that archive. Each external type entry refers to a path under `proto_root` and an exact message symbol, with its generated descriptor and digest checked on admission. Node entries refer to declared types, the execution owner, and the supported interface. Installation discovers nodes from the verified catalog.

**Source export.** The CLI resolves the package’s configured source root or defaults to `src/`. It delegates discovery to the owning SDK and exports declarations from compiled or explicitly loaded SDK-registered modules. Include declarations reached through the selected build target and its local library modules. Dependency declarations remain in their owning package inventory. Rust uses the SDK compiler and export entry point. Python uses the prepared EI exporter during the authorized build, where importing an author module can execute its top-level code. The CLI joins exported types with their Protobuf selectors, validates identity and collisions through the shared registry, and emits deterministic `node-types.json` and `types.json`. Installed owners use the verified export and start only the selected implementation.

## Package scaffold and editable configuration

**Planned CLI.** `isos new` can be a short entry to the existing `isos pkg new` workflow. Create a complete default template for the selected interface with a package identity, source target, sample Protobuf type, SDK node, editable configuration, and qualification probe. The default remains the IsOS UI worker. EI stage and EOS software templates use the same layout and choose their owner’s build inputs. A fresh template should build and register through the normal CLI with its supplied defaults.

| File | Role |
| --- | --- |
| `isos-package.toml` | Default editable authoring input for package metadata, source roots, and SDK targets. |
| `config/package.toml` | Default editable input for package and deployment settings, with commented defaults and units. |
| `config/package.example.jsonc` | Handwritten guide for customization. Explain each important field, its default, and when to change it. |
| `release.json`, `node-types.json`, `types.json` | Machine-generated strict JSON in the build output and verified package. |

Use TOML for editable source and deployment configuration. Carry only explicit overrides into authoring and configuration resolution. Keep defaults in the owning declarations, with the scaffold’s comments and JSONC guide showing the same values. The JSONC guide explains customization, while generated JSON reports the package and declarations to readers. Introduce the default TOML source format as a versioned change and keep existing JSON and legacy TOML source entries readable through their existing rules.

For a sample counter, the TOML template can document the effective default, and the JSONC guide can show the equivalent customization. These examples illustrate the planned template convention.

```toml
# Amount added for each admitted input. Default: 1.
# step = 1
```

```jsonc
{
  // Default: 1. Use 2 to count in pairs.
  "step": 2
}
```

## Migration and qualification

1. Inventory native nodes, setup profiles, active wire contracts, dependencies, and historical pins. Identify the repository-owned static sources, package-owned declarations, and compatible replacements for tracked schemas.
2. Stage the retained static Protobuf and node profiles in `contract/`. Build the catalogs and other derived artifacts under `data/`, and verify deterministic generation and historical identity checks.
3. Move development configuration to the repository data root and release configuration to its local user data root. Preserve explicit overrides. Exercise the shared CLI export, TOML scaffold, default paths, collisions, and exact package lookup from both product modes.
4. Remove tracked schemas and unused Protobuf files after the affected readers migrate. Qualify exact packages in a source checkout and an installed bundle with the checkout hidden. Check typed input and output, failure and Stop, and measure the full execution path where throughput matters.

<!-- doc-links:start -->
[doc:contracts]: <docs/api/type/descriptors.md#doc-contract-sources>
[doc:foundation.design:zh]: <foundation_design_cn.md>
[doc:sdk.native]: <docs/api/node/native.md>
[doc:sdk.node.registry-and-inspection]: <docs/api/node/registry-and-inspection.md>
[doc:sdk.node.unified-datatype-registration]: <docs/api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.scaffolds]: <docs/api/package/scaffolds.md>
[doc:system.overview]: <docs/architecture.md>
<!-- doc-links:end -->
