# Foundation and unified registry design

[中文][doc:foundation.design:zh] | [System architecture][doc:system.overview]

**Target design.** IsOS uses one package workflow, one versioned type registry, and a common node profile for three in-process paths and one out-of-process path. The repository keeps its own authored Protobuf sources and static node profiles in `contract/`. External packages carry their own Protobuf sources. Builds write generated catalogs, schemas, and bindings to `data/`. The CLI exports node declarations from SDK source and registers them through the same verified package store in source-built and installed products. The existing [registry][doc:sdk.node.registry-and-inspection] and [package source entry][doc:sdk.package.scaffolds] remain the implemented contracts during the migration.

## Implementation status

**Available today.** The three owners use a shared saved graph and exact verified package pins. IsOS and EOS use the Rust node SDK directly. EI uses its Python SDK and submits datatype declarations to the same Rust validator through a versioned binding. IsOS hosts built-in UI events, and EI↔EOS graph delivery uses the framed owner bridge. Guided builds default to `isos-package.toml` version 1. They can compile package-local Protobuf and write digest-bound release catalogs. The JSON v3 reader remains available for existing checkouts. `isos config migrate` moves configuration selection to the data root after copying the old tree. Start with the [execution guides][doc:develop.node-execution], [registry][doc:sdk.node.registry-and-inspection], and [package authoring guide][doc:sdk.package.scaffolds].

**Open.** Package Protobuf compilation accepts local files and official contract includes. Importing Protobuf from an exact verified dependency remains open. Datatype validation is shared. Extending the common validator to owner-independent node metadata and completing the static profile and generated artifact layout are still targets. The full source and installed host matrix still needs EI native library and executable stage coverage and qualification on the other release platforms.

**Linux x86_64 qualification.** The same TOML and Protobuf fixture produced identical catalog references and contributions in source and installed builds, and both archives passed `pkg verify`. The Mock UI graph reached confirmed Stop in both builds. The installed bundle also passed the external EI Python package lifecycle with the checkout hidden and loopback as the only network interface. The installed Rust SDK passed offline authoring with an initially empty Cargo home.

## Execution methods

The execution path describes one call boundary. A node can use multiple paths on its way to a device or service.

| Path | Boundary | Availability and lifecycle |
| --- | --- | --- |
| Direct Rust SDK call | IsOS or EOS invokes a typed node compiled into its owner. The generated native registry resolves the declaration to a factory. | Built-ins in both source and installed builds. The owner creates the node, invokes callbacks and proves Stop. |
| Direct Python SDK call | EI invokes typed Python callbacks in its owner through the EI SDK. | Built-ins in both product modes. EI owns queues, callback lifetime, cancellation and Stop. |
| In-process C ABI plugin | A supported owner loads an exact, verified library and calls its versioned C function table. Rust and C++ can export that table. | Verified external packages where the owner advertises the ABI. The owner validates the ABI and owns opaque handles, buffer lifetimes and Stop. |
| Out-of-process client and service | The client calls a separate process over an admitted IPC or network protocol. | The owning process supervises its direct workers. An independently deployed service owns its lifecycle. The client owns deadlines and cancellation. |

The native registry is build-generated discovery for the SDK declarations. It does not grant module loading or another execution path. A repository contributor can add a direct-call built-in and rebuild the product. Customers of a prebuilt product add nodes through the external interfaces its owners advertise. IsOS and EOS use the Rust `island-foundation` library directly for shared worker primitives. EOS keeps its Dispatcher admission and device Stop proof when a native hardware adapter calls a service. [Developer guides][doc:develop.node-execution]

## Shared profiles and IsOS UI events

One saved graph profile selects each node's exact type ID, enabled state, settings, ports and connections through the active registry. The registered declaration owns the implementation reference and typed interface. Its presentation metadata lets a client select a supported renderer. Owner projections retain the same node identity and effective settings. Implementations validate schema and admission at their own boundary.

The IsOS Rust server owns UI node instances. The browser renders supported components and submits a typed event to a selected node. A button press or input-block submission is a request to the server. The server checks node identity, run and revision, event availability and payload type before invoking the node. Outputs enter the existing IsOS route and delivery checks. Renderer metadata gives the browser no route, actuator or package-loading authority. The external IsOS UI worker interface is retired in this cutover.

Build the same registry and components for source and installed releases. The installed bundle carries the reviewed generated inventory that the source build prepares. Check, Apply and Run resolve the same profiles and validate the same interfaces in both modes. Qualify them against the installed artifact with the source checkout hidden. A path that requires a checkout at runtime remains a developer workflow or is omitted from the product interface.

## Shared foundation and unified type registry

**Shared mechanisms.** Keep one `island-foundation` for generic clocks, identities, diagnostics, bounded I/O, framing, and memory. Share declaration compilation and registry validation in the Rust `island-node-sdk`. IsOS and EOS call the SDK directly. The planned Python binding will let EI call the same owner-independent registry validator during export, discovery, and Apply. EI keeps Python callbacks, queues, and cancellation in its existing SDK and reuses the foundation binding for shared runtime primitives.

**Authored type.** A type declaration identifies a Protobuf message by its import-root-relative file path and fully qualified symbol. It also supplies its stable registry ID and version, codec, byte bound, and validation constraints. Author portable constraints in Protobuf options when the projection can preserve their meaning, including required presence, explicit null, finite choices, and collection bounds. Fields the projection cannot preserve must be resolved before migrating that type. Folder placement helps authors find a definition. The declared ID and schema determine its meaning.

**Registry entry.** The Build step resolves Protobuf imports and emits a deterministic, versioned descriptor inventory. A registry entry carries the canonical type identity, message selector, generated descriptor, and source digest. Collections use exact references, and repeated references to the same definition share an entry. A conflicting schema, codec, or byte bound under an existing identity rejects. Installation provenance is recorded separately. A contributed node declares typed ports that refer to these registered identities.

A generated type catalog can project a package type like this. The package verifier binds the catalog and its referenced Protobuf bytes to the release digest.

```json
{
  "schema_version": 1,
  "types": [{"id": "vendor.counter.sample@v0.1", "proto": {"path": "counter.proto", "message": "vendor.counter.Sample"}, "codec": "json_v1", "max_payload_bytes": 4096}]
}
```

**Scope and admission.** The manager composes the canonical inventory and the exact selected packages into a read-only catalog. Each owner resolves its supported implementation, ports, and routes from that catalog. Type equality supplies payload compatibility. Owner admission supplies delivery, resource access, instantiation, and actuator authority. Use the same descriptor and collision fixtures through Rust and the EI binding. [Datatype contract][doc:sdk.node.unified-datatype-registration]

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

**Current defaults.** A source launch uses the checkout’s `config/` and `data/isos/`. An installed launch uses `$XDG_CONFIG_HOME/isos` for editable configuration and `$XDG_DATA_HOME/island/isos` for data. The table describes the target layout.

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

**Planned CLI.** `isos new` can be a short entry to the existing `isos pkg new` workflow. Create a complete default template for the selected interface with a package identity, source target, sample Protobuf type, SDK node, editable configuration, and qualification probe. EI stage and EOS software templates use the same layout and choose their owner’s build inputs. A fresh template should build and register through the normal CLI with its supplied defaults.

| File | Role |
| --- | --- |
| `isos-package.toml` | Default editable authoring input for package metadata, source roots, and SDK targets. |
| `config/package.toml` | Default editable input for package and deployment settings, with commented defaults and units. |
| `config/package.example.jsonc` | Handwritten guide for customization. Explain each important field, its default, and when to change it. |
| `release.json`, `node-types.json`, `types.json` | Machine-generated strict JSON in the build output and verified package. |

Use TOML for editable source and deployment configuration. Carry only explicit overrides into authoring and configuration resolution. Keep defaults in the owning declarations, with the scaffold’s comments and JSONC guide showing the same values. The JSONC guide explains customization, while generated JSON reports the package and declarations to readers. Introduce the default TOML source format as a versioned change. The current entry format and replacement format are separate authoring contracts; the cutover removes retired readers after the replacement is qualified.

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

1. **Share registration first.** Expose the owner-independent Rust validator to EI through a versioned SDK binding. Run the same descriptor, identity, collision and malformed-input fixtures through direct Rust and Python calls. Exercise export, discovery and Apply with both source and installed builds.
2. **Add the package build and release contracts.** Define the versioned TOML authoring entry and generated catalog references in the release manifest. Build EI and EOS packages with local Protobuf and an exact dependency import. Check deterministic export, source and archive digests, collision rejection, and verification against existing exact releases. Qualify the replacement workflow before retiring the current guided reader.
3. **Migrate layout after establishing producers and readers.** Inventory authored schemas, generated projections, active Protobuf imports and historical pins. Move artifacts only after their producers and consumers switch. Preserve published identities and keep authored input until a replacement reproduces its semantics. Migrate default config roots separately while exercising explicit overrides.
4. **Qualify the supported interface matrix.** Replay the same verified package and graph across source builds and matching installed bundles with the checkout hidden. Record product, archive, graph and Run identities, typed output, rejections and confirmed Stop. Add coverage for EI native libraries and direct executable stages and run the matrix on the supported release platforms. Measure end-to-end cost where throughput matters.

<!-- doc-links:start -->
[doc:contracts]: <docs/api/type/descriptors.md#doc-contract-sources>
[doc:develop.node-execution]: <docs/develop/node-execution.md>
[doc:foundation.design:zh]: <foundation_design_cn.md>
[doc:sdk.node.registry-and-inspection]: <docs/api/node/registry-and-inspection.md>
[doc:sdk.node.unified-datatype-registration]: <docs/api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.scaffolds]: <docs/api/package/scaffolds.md>
[doc:system.overview]: <docs/architecture.md>
<!-- doc-links:end -->
