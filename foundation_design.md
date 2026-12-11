# Foundation and unified registry design

[中文][doc:foundation.design:zh] | [System architecture][doc:system.overview]

**Target design.** IsOS uses one package workflow, one versioned type registry, and a common node profile for three in-process paths and one out-of-process path. The repository keeps its own authored Protobuf sources and static node profiles in `contract/`. External packages carry their own Protobuf sources. Builds write generated catalogs, schemas, and bindings to `data/`. The CLI exports node declarations from SDK source and registers them through the same verified package store in source-built and installed products. The existing [registry][doc:sdk.node.registry-and-inspection] and [package source entry][doc:sdk.package.scaffolds] remain the implemented contracts during the migration.

## Implementation status

**Available today.** The three owners use a shared saved graph and exact verified package pins. IsOS and EOS use the Rust node SDK directly. EI uses its Python SDK and submits datatype declarations to the same Rust validator through a versioned binding. IsOS hosts built-in UI events, and EI↔EOS graph delivery uses the framed owner bridge. Guided builds use `isos-package.toml` version 1. They can compile package-local Protobuf and write digest-bound release catalogs. `isos config migrate` prepares an existing configuration tree for the data root. Start with the [execution guides][doc:develop.node-execution], [registry][doc:sdk.node.registry-and-inspection], and [package authoring guide][doc:sdk.package.scaffolds].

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

**Shared mechanisms.** `island-foundation` provides generic runtime primitives. IsOS and EOS call `island-node-sdk` directly. EI calls its datatype validator through a versioned Python binding and owns Python callbacks, queues, and cancellation. Sharing the remaining owner-independent node metadata checks is a separate migration gate.

**Type sources.** Registry identity comes from the descriptor’s exact ID, version, codec, schema and byte bound. A package may project the annotations in its own Protobuf into datatype descriptors during Build. References to an exact Protobuf message and source digest per projected type remain a design target. The current catalog indexes exact retained source files at package scope.

**Scope and admission.** The manager composes the canonical inventory and the exact selected packages into a read-only catalog. Each owner resolves its supported implementation, ports, and routes from that catalog. Type equality supplies payload compatibility. Owner admission supplies delivery, resource access, instantiation, and actuator authority. Use the same descriptor and collision fixtures through Rust and the EI binding. [Datatype contract][doc:sdk.node.unified-datatype-registration]

## Static contracts and generated catalogs

**Target layout.** The repository’s `contract/` stores inputs shared at build and initialization time. Keep repository-owned Protobuf declarations and authored node profiles there. Organize declarations by core, layer, and group where that helps readers find them.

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

**Package-owned Protobuf.** Each external package carries its own authored Protobuf under the root declared by its source entry. Resolve imports from the official includes and listed local files today. Extending lookup to exact verified package dependencies remains open. Remove external Protobuf from the repository contract tree. Supply third-party imports through their pinned owning build inputs.

**Generated output.** Build writes the node and type catalogs, descriptor sets, JSON Schemas, generated code, and fingerprints to ignored `data/generated/contracts/<input-digest>/`. Package builds emit generated node and type catalogs and archives under `data/generated/packages/` or an explicitly selected output path. Source runners consume the prepared output. Release assembly ships the verified generated artifacts at stable installed paths with provenance and digests. Check, Apply, and Run consume those artifacts without regenerating them. CI regenerates from a clean checkout and compares contract identities and output digests. Keep authored ABI headers with the owning SDK, test fixtures under `tests/`, and any required source inventory and compatibility locks under their owning build or release workflow outside `contract/`.

**Schema migration.** Remove all tracked JSON Schema files after their producers and consumers switch to generated output or a verified compatibility artifact. An authored schema needs a replacement source that reproduces its documented semantics before deletion. A published schema or descriptor retains its pinned identity and original representation wherever an existing release or receipt still requires it. Verify older releases from their original verified artifacts. Treat a changed definition as a new identity.

**Contract cleanup.** Retain repository-owned static profiles and Protobuf used by supported native nodes, setup readers, or active wire interfaces, including their recursive imports. Move package-owned schemas to their packages and generated catalogs to `data/`. Remove unused static definitions after checking those consumers and preserving any required published identities in verified compatibility artifacts. [Current contract source map][doc:contracts]

## Development and release data roots

Source and installed launches now resolve editable configuration under their selected data root. Source development uses `<repo>/data/isos/config/`. An installed user launch uses `$XDG_DATA_HOME/island/isos/config/`, falling back to `~/.local/share` for `XDG_DATA_HOME`. Run the explicit [configuration migration][doc:start.cli.configuration] with the manager stopped to copy a previous default root. Named profiles, portable homes and explicit paths retain their own selection rules.

## External package discovery

The guided builder exports declarations through the selected owner SDK and writes the generated node and datatype catalogs to the archive. A prepared EI launcher can import the selected author module during an authorized Python build. Archive verification checks catalog data and file digests without executing those declarations. The [release contract][doc:sdk.package.package-release-contract] defines the archive index and the [authoring contract][doc:sdk.package.scaffolds] defines Protobuf inputs. The selected owner starts the verified implementation after graph admission.

## Package scaffold and editable configuration

**Planned CLI.** `isos new` can be a short entry to the existing `isos pkg new` workflow. Create a complete default template for the selected interface with a package identity, source target, sample Protobuf type, SDK node, editable configuration, and qualification probe. EI stage and EOS software templates use the same layout and choose their owner’s build inputs. A fresh template should build and register through the normal CLI with its supplied defaults.

| File | Role |
| --- | --- |
| `isos-package.toml` | Editable authoring input for package metadata, source roots, and SDK targets. |
| `config/package.toml` | Default editable input for package and deployment settings, with commented defaults and units. |
| `config/package.example.jsonc` | Handwritten guide for customization. Explain each important field, its default, and when to change it. |
| `release.json`, `generated/catalog.json`, `generated/node-types.json`, `generated/types.json` | Machine-generated strict JSON in the build output and verified package. |

Use TOML for editable source and deployment configuration. Carry only explicit overrides into authoring and configuration resolution. Keep defaults in the owning declarations, with the scaffold’s comments and JSONC guide showing the same values. The JSONC guide explains customization, while generated JSON reports the package and declarations to readers. Use the [authoring contract][doc:sdk.package.scaffolds] for the current source format and checkout migration.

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

1. **Share the remaining node registration checks.** Extend shared validation from datatype declarations to owner-independent node metadata. Reuse the conformance fixtures through direct Rust and EI calls. Exercise export, discovery and Apply with both source and installed builds.
2. **Extend Protobuf dependency imports.** Resolve imports from the package’s exact verified dependency closure. Exercise the new imports in EI and EOS builds and verify deterministic catalog export, source and archive digests, collision rejection and verification of existing releases.
3. **Migrate layout after establishing producers and readers.** Inventory authored schemas, generated projections, active Protobuf imports and historical pins. Move artifacts only after their producers and consumers switch. Preserve published identities and keep authored input until a replacement reproduces its semantics.
4. **Qualify the supported interface matrix.** Replay the same verified package and graph across source builds and matching installed bundles with the checkout hidden. Record product, archive, graph and Run identities, typed output, rejections and confirmed Stop. Add coverage for EI native libraries and direct executable stages and run the matrix on the supported release platforms. Measure end-to-end cost where throughput matters.

<!-- doc-links:start -->
[doc:contracts]: <docs/api/type/descriptors.md#doc-contract-sources>
[doc:develop.node-execution]: <docs/develop/node-execution.md>
[doc:foundation.design:zh]: <foundation_design_cn.md>
[doc:sdk.node.registry-and-inspection]: <docs/api/node/registry-and-inspection.md>
[doc:sdk.node.unified-datatype-registration]: <docs/api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.package-release-contract]: <docs/api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.scaffolds]: <docs/api/package/scaffolds.md>
[doc:start.cli.configuration]: <docs/start/configuration.md>
[doc:system.overview]: <docs/architecture.md>
<!-- doc-links:end -->
