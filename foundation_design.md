# Foundation and unified registry design

[中文][doc:foundation.design:zh] | [System architecture][doc:system.overview]

**Target design.** Authors declare ports once in the owner SDK and write plain Protobuf for new shared payloads. The schema generator serves node and shared profile contracts. Owner-local code uses its implementation types directly. IsOS stages repository and package sources in one configured contract root, then generates the type heads, node port profiles, schemas, and usage index. The [API][doc:interfaces] and [execution guides][doc:develop.node-execution] describe the available interfaces.

## Schema and type boundaries

Use the Protobuf pool when a package or node author needs the contract to build, wire, or configure custom graph nodes. This applies to datatypes on graph-facing ports, node declarations used in composition, and module profiles exposed to graph authors. A port shared by two nodes in the same core needs an exact payload identity just as a port shared across cores does.

| Contract | Source and use |
| --- | --- |
| Payload exchanged between nodes | An authored Protobuf message defines the shared value. The generator produces the type head, schema, and typed SDK handle. |
| Node interface | The owner SDK declares ports, settings, and dependencies once. IsOS projects the shared declaration into its inner catalog Protobuf and generates the schema used by discovery, inspection, and admission. |
| Shared module profile | An IsOS-owned Protobuf definition describes the profile that packages or graph authors use to configure shared modules. The generator produces a schema for saved or assembled profile values. |
| Owner-local data | Modules import or link directly to their owning Rust, Python, or TypeScript types. Their code owns validation and defaults. The types stay outside the shared schema catalog and package lock. |

IsOS, EI, and EOS follow the same rule. For example, an EI node can pass a Python-only intermediate tensor or planning record directly to an internal helper. Its public output port uses the registered shared payload. Private module profiles and package implementation helpers use the same direct-type rule. A type that a package imports solely for a library call stays a language-level dependency. An author who publishes that type on a graph port supplies or reuses its registered payload contract.

Each core also owns its server API. The IsOS Web client and TUI import their shared TypeScript API types from `contract/isos/client/`. Across HTTP or IPC, the owner decodes and validates messages through its typed boundary code. Existing owner APIs retain their own wire contracts. EI’s reviewed northbound snapshots and the IsOS HTTP response schema projection serve current readers. Retire those projections individually after typed boundary validation and route tests cover the same behavior. Keep normal lifecycle, transport, and admission checks at the owning boundary.

**Implemented authoring boundary.** Package Build emits a verified type usage index from graph port declarations, and the manager applies the same projection to IsOS, EI, and EOS graph catalogs. EI owner-only inputs can take Python models directly. They remain typed at runtime and stay outside the generated graph contracts. Existing shared payload schemas still use their current sources during the Protobuf migration.

## Unified Protobuf pool

The IsOS-managed Protobuf pool gives the compiler and catalog generator one filesystem root for repository and package builds. The repository and package checkouts remain the editing locations. Each build selects a read-only snapshot inside the pool that contains the repository or installed product’s canonical inputs, the package sources, and the exact verified dependency closure. IsOS resolves imports inside that snapshot and rejects missing imports, ambiguous paths, duplicate fully qualified symbols, and direct imports from undeclared dependencies. A transitive import follows the declaring provider’s locked closure.

**Author inputs.** A node using registered types needs one implementation file, plus the shared build entry for an external package. A package introducing payloads can add one `proto/types.proto` for all its nodes. IsOS exports the local top-level messages used by public ports of the selected build targets. Declare a standalone export in the package entry when a message has no public port yet. Imports from the product and verified dependencies use their existing exact handles. Helpers remain in the reachable descriptor set.

**Type heads.** IsOS generates catalog metadata for each exported type. The head records the exact type ID, codec, media type, purpose, and encoded byte ceiling. The generator derives the descriptor’s version and the JSON Schema’s `$id` from that type ID. The head and schema project to the existing seven-field registry descriptor. New package-owned type IDs use `pkg.p<uuid-without-hyphens>.<protobuf-symbol>@v<version>`, with UUID ownership verified before registration. Symbol mapping preserves case and rejects collisions. Authors can pin an explicit stable name in the package entry. Package renames keep the UUID namespace. Canonical and previously published IDs keep their recorded definitions. The archive index binds the exact source symbol and bytes, dependency provenance, generator version, and generated artifacts.

**Port profiles and usage.** A generated profile names the exact type on each input or output and carries the port’s delivery contract. Build inverts the profiles into a usage index keyed by exact type ID, with the declaring release, node type, port name and direction on each entry. Retain the exact provider selection for dependency handles. Inspection joins this index with the head for the selected catalog or graph. A new consumer, a renamed port, or a tighter admitted port bound updates the relevant profile or usage entry. The type head stays byte-for-byte identical. Run, revision, and source metadata belong to the existing owner delivery context or transport envelope.

**Projection.** Start with a pinned `json_v1` preset for closed records with `int32` and `bool` fields. The preset requires ordinary scalar keys and uses Protobuf `optional` to mark keys that may be absent. Preserve missing keys, zero, and false at the JSON boundary. Required keys are an IsOS projection rule. The Protobuf binary representation follows its own [field presence rules][protobuf-field-presence]. The preset supplies a generated purpose and a 4,096-byte encoded ceiling. Use explicit export settings when a contract needs units, extra constraints, exact enum strings, nullability, or a different supported codec or byte bound. Reject shapes that the selected projection cannot preserve and report the source field. Existing constraint-aware projections cover their published contracts during migration.

**Versioning.** Keep the existing package source format and owner interfaces. The scaffold supplies the package release version, and the SDK supplies the initial node suffix and payload version. Subsequent builds reuse the pins from the verified contract inventory. The normalized wire definition and runtime descriptor determine whether a published type can be reused. Comments, new consumers, and implementation-only edits preserve its type ID. A change to a published field tag, schema, codec, or descriptor byte bound requires an explicit new type version once in the package entry, such as `version = "1.1"` under `[protobuf.exports."counter.Reading"]`. Apply the same rule to the node ID when its own public interface changes. Publication checks those exact IDs against the current verified registry. Cache digests identify build inputs and artifacts.

## Shared contract folder

**Implemented for package Build.** Set `contracts.root` in the active IsOS manager configuration to select an absolute, IsOS-managed path. Package Build uses it for repository or installed canonical inputs, compiler imports, and selected package sources. Wiring the repository’s standalone generators into the same pool remains part of the target design. Its default is `<data-root>/cache/contracts/` in both source and installed mode. `isos pkg build` resolves this setting through the IsOS configuration loader, which the repository generators can reuse when they move to the pool. Package manifests describe their own inputs and use the active IsOS root.

```toml
# isos.toml
[contracts]
root = "/srv/isos/contract-pool"
```

```text
<contracts.root>/
├── sources/sha256/<file-digest>
├── snapshots/<snapshot-digest>/
│   ├── inputs.json
│   └── proto/
│       ├── options/
│       ├── isos/
│       └── packages/p<package-uuid>/types.proto
└── generated/
    ├── types/<type-input-digest>/
    │   ├── contracts.pb
    │   ├── schemas/
    │   └── bindings/
    └── builds/<build-digest>/
        ├── sdk/node-declarations.json
        ├── node-profiles.pb
        ├── type-heads.pb
        └── type-usage.json
```

IsOS copies each unique Protobuf file into the pool once by content digest and checks the bytes when reusing the entry. It stages writes privately and publishes immutable entries atomically so concurrent builds only see complete inputs. It materializes every selected import path under `snapshots/<snapshot-digest>/proto/` using read-only links to those files where supported, with verified copies as the fallback. The input index records canonical inputs from the checkout’s `contract/proto/` or the installed product’s verified source inventory. It also records package pins, import paths, and file digests. Two builds can therefore use different releases of the same package through different snapshots. The compiler’s only include tree is the selected snapshot’s `proto/` directory, which includes the pinned compiler imports. Relative import paths and exact dependency identities are stable across source and installed builds.

Owner SDK exporters write static node declarations inside the same root. They read implementation source through their ordinary toolchain. The generator reads the sealed Protobuf snapshot and the staged SDK declarations to build the combined catalog. Checkout paths and the pool’s absolute path stay out of portable artifacts. Verification, Check, Apply, and Run use the bundle or verified package artifacts directly. The pool can be rebuilt from those inputs, and installation stays in the verified package store.

## Worked example

This EI example uses a proposed generated Python module with the existing SDK declaration shape. The package selects its synchronous worker interface once. The generator reads the payloads and finds which ones to export from the node’s port declarations.

```text
counter/
├── isos-package.toml
├── worker.py
├── proto/types.proto
└── qualification/ei-worker.json
```

The author edits these files. The qualification probe exercises the typed input, output, and rejection during package Check. The SDK scaffold supplies a starting probe.

**Package entry.** `isos-package.toml` keeps package metadata and the worker target. The proposed `protobuf.mode = "pool"` opt-in uses `proto/types.proto` by convention. Set `protobuf.sources` to use a different list relative to the Protobuf source directory. Existing explicit Protobuf entries use the shared staging path with their existing annotation-based projection during migration.

```toml
format_version = 1

[package]
id = "vendor/counter"
version = "0.2.0"
uuid = "a5e5e8df-cad6-486a-acfa-7dbf48105c15"
kind = "component"

[[nodes]]
interface = "ei.owner.stage.v1"
target = "worker"

[protobuf]
mode = "pool"
```

**Payloads.** `proto/types.proto` defines a signed count and whether that count is positive.

```proto
syntax = "proto3";
package counter;

message Reading {
  int32 value = 1;
}

message Sign {
  bool positive = 1;
}
```

**Node.** `worker.py` uses generated SDK types and declares each port beside its callback or publisher. The proposed SDK shorthand resolves the node’s exact suffix from the build’s pinned inventory and initial default.

```python
from ei.lib.node import Node, Setup, node
from generated.types import Reading, Sign


@node("ei.cognition.pkg_vendor_counter.classify")
class Classify(Node):
  def setup(self, setup: Setup) -> None:
    self.sign = setup.output("sign", Sign)
    setup.input("reading", Reading, self.on_reading)

  def on_reading(self, value: Reading) -> None:
    self.sign.publish(Sign(positive=value.value > 0))
```

**Inner Protobuf.** IsOS owns the illustrative `catalog.proto` once for all packages. It defines the head and the port portion of a node profile. The full node catalog also carries settings, lifecycle, and implementation metadata. Callbacks receive the typed payloads.

```proto
syntax = "proto3";
package isos.catalog;

message TypeHead {
  string type_id = 1;
  string codec = 2;
  string media_type = 3;
  string purpose = 4;
  uint32 max_payload_bytes = 5;
}

message Port {
  string name = 1;
  string type_id = 2;
  string transport = 3;
  string delivery_mode = 4;
  string data_class = 5;
  string cardinality = 6;
  bool required = 7;

  message Protocol {
    string owner = 1;
    string id = 2;
    string version = 3;
  }

  Protocol contract = 8;
}

message NodePortProfile {
  string node_type = 1;
  string interface = 2;
  repeated Port inputs = 3;
  repeated Port outputs = 4;
}
```

The generated head for `counter.Reading` is shown in Protobuf text format. Its JSON Schema uses `urn:isos:type:<type_id>` as `$id` and defines a closed object with a required `value` key in the signed 32-bit range. IsOS also generates a head and schema for `counter.Sign`.

```textproto
type_id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Reading@v1.0"
codec: "json_v1"
media_type: "application/json"
purpose: "Payload for counter.Reading"
max_payload_bytes: 4096
```

The generated profile uses those exact types and EI’s local event port defaults. The worker’s private request/reply socket is its hosting boundary. A graph edge still needs the route proof EI accepts for the selected interface.

```textproto
node_type: "ei.cognition.pkg_vendor_counter.classify@v0.2"
interface: "ei.owner.stage.v1"
inputs {
  name: "reading"
  type_id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Reading@v1.0"
  transport: "in_process"
  delivery_mode: "event"
  data_class: "event"
  cardinality: "many"
  required: true
  contract {
    owner: "ei"
    id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Reading"
    version: "1.0"
  }
}
outputs {
  name: "sign"
  type_id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Sign@v1.0"
  transport: "in_process"
  delivery_mode: "event"
  data_class: "event"
  cardinality: "many"
  required: false
  contract {
    owner: "ei"
    id: "pkg.pa5e5e8dfcad6486aacfa7dbf48105c15.counter.Sign"
    version: "1.0"
  }
}
```

The index records that `classify.reading` consumes `Reading@v1.0` and `classify.sign` produces `Sign@v1.0`, keyed by full type identity and attributed to the exact declaring release. If another package consumes `Sign@v1.0`, its own profile adds a use to the combined catalog. The consuming package resolves the provider’s type through its verified dependency pin.

## Build, inspection, and owner admission

From the package directory, run Build with a fresh output directory.

```sh
isos pkg build --source . --output ./dist
```

| Step | What IsOS does automatically |
| --- | --- |
| Resolve and copy | Read the active pool configuration and package entry. Import the selected product, package, and exact dependency sources into the pool by digest. Reuse existing bytes and assemble the selected read-only snapshot. |
| Generate types | Compile from the snapshot and generate the descriptor set, runtime schema projections, and typed SDK bindings before the SDK loads or builds the node. Pin the tool and projection inputs. Report unsupported public payloads where a port or export requests them. |
| Generate node metadata | Export the node’s static SDK declarations into the pool. Bind port types, select local exports, and generate the type heads, node profiles, and usage index. Validate identity and owner-independent metadata. |
| Pack and verify | Copy the Python worker and probe into the archive, include the package’s exact Protobuf sources and required generated bindings, and write the generated catalog and its digests. The archive carries the registry descriptors and node entries used by installed owners. The EI SDK loads `generated.types` from the verified package payload. The usage index can also be derived from those entries during inspection. Reference canonical and dependency inputs by exact identity. Verify the staged archive and write `dist/release.json` and `dist/payload.tar.gz`. |

Build updates the pool and the requested output directory. Outputs are staged and become visible only after validation. A retry can reuse completed inputs by digest. A node-only edit reruns node export and package assembly and can reuse the type artifacts. A Protobuf edit stages new bytes and invalidates the affected type artifacts. For a changed published descriptor or node interface, Build requires a new exact pin before it packages the change. The checkout remains the source of truth, with authored files edited by the author and installation or publication handled by their own commands.

```text
dist/
├── release.json
└── payload.tar.gz
    ├── worker.py
    ├── proto/types.proto
    ├── qualification/ei-worker.json
    └── generated/
        ├── types.py
        ├── catalog.json
        ├── node-types.json
        └── types.json
```

The proposed `isos proto generate --source .` previews the same pipeline and reports the selected snapshot, resolved types and versions, port bindings, and source diagnostics. It stages the preview in the pool and exposes the package output described below. A later schema-first workflow could take a static port profile as the sole declaration for a node and generate typed callback bindings. A build rejects competing sources for one node’s profile.

The shared registry validates metadata for IsOS, EI, and EOS. The selected SDK or owner interface supplies supported carrier and lifecycle defaults. Authors declare unusual delivery requirements, dependencies, and settings beside the node. Check, Apply, and Run consume exact releases and verified artifacts. IsOS admits UI events against the active run and revision. EI owns callbacks and worker lifetime. EOS keeps resource and Dispatcher admission. Each owner verifies its routes and confirms Stop. See the [release contract][doc:sdk.package.package-release-contract] and [package authoring guide][doc:sdk.package.scaffolds] for the current interfaces.

## Package schema generation and lock

A package has one authored payload source in the usual case, `proto/types.proto`. Keep port declarations beside the implementation. The package entry selects the Protobuf sources and can override `protobuf.output`. The proposed default is `build/contracts/`, ignored in the package checkout. IsOS generates into its shared pool first and materializes the outputs at the requested package path. The output path does not participate in type identity.

```sh
isos proto generate --source .
isos proto generate --source . --write-lock
isos proto generate --source . --check
```

Ordinary generation writes a candidate for inspection and reports the proposed lock changes. Use `--write-lock` after reviewing an intentional change. The generated `contracts.lock.json` is the package file to commit alongside the Protobuf and node source. It records the public type and node IDs, schema and descriptor fingerprints, exact imports and their provider identities, and the selected generation policy. Stable inputs produce the same lock on source and installed IsOS. Local paths, build timestamps, and ephemeral preview schemas stay out of the lock. A changed published definition requires a new exact identity, and publication checks that decision against the verified registry.

IsOS writes an index under the output directory so JSON consumers can find each generated artifact. The following excerpt shows the proposed path references. Each path is relative to the catalog’s directory.

```json
{
  "type_heads": "type-heads.pb",
  "node_profiles": "node-profiles.pb",
  "schemas": ["schemas/counter/Reading.json", "schemas/counter/Sign.json"]
}
```

The verified package layout carries that index and the generated schemas and bindings used by its readers. The package manifest’s generated metadata identifies the index at `generated/catalog.json`. Package Build verifies the reviewed lock before assembling the archive and binds the index and its files to the release digest. An explicit package configuration reference to a generated schema uses a catalog-relative path or an exact type ID. It is resolved against the verified package catalog. Check, Apply, and Run consume the verified artifacts.

## Pending contract and artifact layout

**Target layout.** The repository’s `contract/` stores inputs shared at build and initialization time. Keep repository-owned Protobuf declarations and static setup inputs there. Organize declarations by core, layer, and group where that helps readers find them.

```text
contract/
├── profiles/                # Static setup profiles
└── proto/                   # Canonical Protobuf import root
    ├── shared/
    ├── isos/
    ├── ei/
    │   ├── shared/
    │   └── bridge/
    │       ├── shared/
    │       └── input/
    └── eos/
        └── hardware/
            └── camera/
```

This tree shows the target organization within the canonical Protobuf root. Keep existing import names available until their build and installed consumers migrate. Place shared definitions beside the core, layer, or group folders that use them. Group is the usual leaf. Declared ownership and versioned interfaces govern admission independently of this directory layout.

**Foundation.** Use `contract/foundation/` for repository-wide contracts that have no single execution owner. The foundation C ABI, shared transport framing description, and transport conformance fixtures live there. The target adds the inner catalog Protobuf for type heads and port profiles, and other shared identity definitions used across the cores. Keep generated catalog records and bindings in the pool. Owner settings and protocols follow the ownership rules above. `island-foundation` implements shared runtime primitives. Placement of a contract under `foundation/` does not introduce a runtime dependency on that crate.

**Node profiles.** Keep repository-owned static setup profiles in `contract/profiles/`. Build derives registered node port profiles and catalog entries from the owner SDK declarations. Saved deployments, instance overrides, and applied owner profiles belong in the selected data root.

**Generated output.** Source and package builds share the configured contract pool. The latter copy the required artifacts to the selected package output. Product assembly ships the verified canonical outputs at stable installed paths with provenance and digests. CI regenerates from a clean checkout and compares identities and output digests. Keep authored ABI headers with their SDKs, fixtures under `tests/`, and source inventories and compatibility locks with their build or release workflow.

**Schema cutover.** Use Protobuf for shared payloads, projected node contracts, and shared module profiles. Generate the JSON that existing validators and clients consume into the build output. Until a generator reproduces their active constraints and bindings, the shared validators use the current graph schemas under `foundation/schemas/graph/` and the canonical payload catalog. Retired schema definitions are removed from the active tree and their IDs are reserved against reuse. Verify historical products with their original artifacts.

## Planned package scaffold

Evaluate `isos new` as a shortcut to `isos pkg new`. Each template should include a node for the selected owner and a qualification probe. A custom-payload template adds one plain Protobuf sample at the default path. A template using canonical types imports existing handles. Add commented configuration defaults and units beside each setting. Include a JSONC customization example where a non-default value helps explain the setting. The same template must build and qualify through the proposed generator in source and installed products.

## Remaining work and qualification

1. **Define the pool contract and version policy.** Specify the package lock, catalog-relative schema references, and ownership for each core interface. Specify the configured root, content-addressed source copies and isolated snapshots, namespace ownership, exported symbols, exact import aliases, pinned provenance, and collision and version rules.
2. **Implement the IsOS generator and SDK integration.** Add the CLI and connect package Build to the same implementation. Generate heads and SDK handles from plain messages, then export and validate node profiles and build the usage index. Preserve published descriptor IDs and original evidence during migration.
3. **Verify the full package path.** Test repository and package builds with the same configured root, source-copy reuse, isolated dependency views under concurrent builds, collision rejection, version reuse and rejection, and offline authoring with the checkout hidden. Verify that a new consumer or a port rename updates usage while preserving the type head, and that a field-tag or descriptor change rejects under the old ID. Exercise fresh EI and EOS package fixtures from matching source and installed builds.
4. **Finish the registry and layout.** Share owner-independent node metadata validation and move generated artifacts behind their producers and readers. Keep authored contract sources and required published pins available.
5. **Complete owner qualification.** Cover EI native libraries and executable stages on supported release platforms. Verify typed Run, rejection, and confirmed Stop on each supported path.

[protobuf-field-presence]: https://protobuf.dev/programming-guides/field_presence/

<!-- doc-links:start -->
[doc:develop.node-execution]: <docs/develop/node-execution.md>
[doc:foundation.design:zh]: <foundation_design_cn.md>
[doc:interfaces]: <docs/api.md>
[doc:sdk.package.package-release-contract]: <docs/api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.scaffolds]: <docs/api/package/scaffolds.md>
[doc:system.overview]: <docs/architecture.md>
<!-- doc-links:end -->
