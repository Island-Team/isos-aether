# Datatype contracts

[中文][doc:types.descriptors:zh] | [API][doc:interfaces] > Datatype contracts

A datatype descriptor gives the IsOS, EI, and EOS cores one contract for the values that pass between ports. The shared registry combines built-in descriptors from the product contract sources with namespaced contributions from verified packages. Each owner validates values and applies its delivery and admission rules.

**Descriptors.** A descriptor fixes a payload's versioned identity, encoding, schema, and byte bound. Ports use its exact ID.

**Built-in types.** The [descriptor catalog](#doc-built-in-descriptors) lists owner-profile and scene IDs and links to their payload contracts.

**Contract sources.** Schema development starts with the [authored sources](#doc-contract-sources). The product builds and checks generated resources against the shared lock.

<a id="datatype-descriptors-and-registration"></a><a id="data_types"></a><a id="data_types--node-data-types"></a><a id="doc-sdk-node-node-data-types"></a>

## Descriptor fields

A release contribution or core catalog declares a datatype once. Registered [ports][doc:sdk.node.node-ports] reference its exact `id`. IsOS rejects duplicate IDs, missing payload metadata, and mismatched port identities before Apply. Use a new versioned ID for an incompatible structure or meaning. Producers own their payload bytes and authorization.

| Field | Type / unit | Meaning and validation | Absence/default |
| --- | --- | --- | --- |
| `id` | nonblank string / type ID | Stable identity used by ports and edges. Package-contributed IDs end in `@v<version>`. | Required. |
| `version` | nonblank string / schema version | Version of this payload meaning, independent of package and HTTP versions. | Required. |
| `purpose` | nonblank string / display text | Explains what consumers may use the value for. | Required. |
| `media_type` | nonblank string / MIME type | Describes representation; `json_v1` requires `application/json`. Consumers must also check codec and schema. | Required. |
| `codec` | nonblank string / encoding ID | Identifies exact encoding such as JSON, UTF-8, image, pixel, or audio encoding. | Required. |
| `schema` | valid JSON Schema object / payload structure | Owner-defined shape and units for structured values or planes. `x-unit`, when present, is a nonblank string. | Required. |
| `max_payload_bytes` | integer 1–100,000,000 / bytes | Caps one encoded payload before presentation or delivery. | Required. |

The same fields can describe records, text, time series, images, pixel planes, depth, detections, and audio. A renderer chooses a method only after checking the registered port, codec, media type, schema, bound, and its own capabilities; [UI selection][doc:sdk.isos.generic-output-data-selection] describes that choice. Type names alone do not authorize decoding.

IsOS checks descriptor completeness, JSON Schema syntax, unit annotations, and the declared byte bound at package verification or Apply. The owner checks each encoded value against that bound, the schema, and its semantic rules, including source identity, freshness, frame, unit, finite numbers, vector and image dimensions, and resource availability. An exact data ID does not imply conversion, delivery, or permission to actuate. Large media and datasets use bounded references; a new binary codec requires a decoder and byte bound before registration.

<a id="doc-sdk-node-unified-datatype-registration"></a>

## Unified datatype registration

Root `contract/` resources define reusable payloads. IsOS and EOS use the shared Rust node SDK directly. The Python EI SDK passes datatype declarations and exact references to the same validator through a versioned binding. Each owner constructs its selected registry from canonical descriptors and verified package contributions before runtime. Nodes import canonical SDK payloads or declare a namespaced local payload beside their implementation. The SDK derives registration and export metadata from those declarations.

**Reuse a package datatype:** Publish its descriptor once in the provider release's `node_contributions.data_types`. In the consuming package, declare the provider's exact package ID and version in `dependencies` and use the descriptor's exact ID in each port's `data_type`. The port still declares its own delivery contract. IsOS lists installed descriptors in the node catalog's `data_types` and resolves selected descriptors from the graph's verified dependency closure. EOS loads those descriptors before validating contributed ports. The verified package sidecar stores the descriptor. IsOS blocks package removal while an installed package or protected graph requires it. After the provider is removed, its descriptor drops out of the installed catalog unless another verified package supplies the same definition. Apply rejects a graph with a missing required provider.

A descriptor retains exactly the seven fields above. Equal repeated references resolve to one definition; any difference in version, purpose, media type, codec, schema or encoded bound rejects. A local/package declaration cannot claim a canonical identity, even with an identical definition. Package pins and origin are separate provenance, not part of payload meaning. Identical contributed definitions can be shared by multiple verified packages; the selected catalog keeps deterministic attribution. New contributed identities use a dotted namespace and an exact `@v<major>.<minor>` suffix matching `version`; canonical compatibility retains existing published identities.

Registry lookup is exact, deterministic and immutable to callers. SDK validation resolves schema references offline before message handling; unresolved references reject registration. JSON Schema dialect follows an explicit `$schema` or defaults to draft 2020-12. Generic byte/schema checks assert supported standard formats and use the registered descriptor and an explicitly admitted bound. Owner facades retain semantic validation and authorization: matching datatypes never create routes or grant movement. Existing EOS quaternion/channel checks and the separately admitted image-size policy remain owner contracts, not generic registry exceptions inferred by nodes.

`node info` exposes each used datatype's complete descriptor, its canonical/package provenance and the owning port binding. Declaration metadata and effective runtime bounds must remain distinguishable. Configuration, service dependencies and unsupported capabilities must be explicit; an unavailable registry/owner cannot be replaced with guessed payload metadata. The shared conformance fixture `contract/foundation/fixtures/datatype-registry-v1.fixture.json` checks identity, collisions, canonical protection and encoded payload rejection in both SDKs.

<a id="doc-built-in-descriptors"></a><a id="built-in-descriptor-catalog"></a>

## Built-in descriptors

The built-in catalog lists registered owner-profile and scene descriptors alongside their versioned payload contracts.

<a id="data_types--isolated-library-and-scene-descriptor-identities"></a>

### Isolated library and scene descriptor identities

The isolated node library uses the owner-profile representation `0.2.1` and node type suffix `@v0.2`; the saved graph remains `0.2.1`. It preserves the starter's existing data meanings. Its additional JSON v1 descriptors use exact IDs; the owning interfaces define their fields and executable validation. New isolated handler input ports are optional declarations; direct owner calls do not create a graph edge or route. The scene descriptors below have no handler or port.

| Owner | Existing registered IDs | Additional IDs |
| --- | --- | --- |
| EI | `resource_bundle@v0.2`, `observation_set@v0.2`, `context_snapshot@v0.2`, `selected_mission@v0.2`, `primitive_proposal@v0.2`, `health_update@v0.2` | `language_instruction@v0.2`, `vla_input@v0.2`, `grounded_goal@v0.2`, `motion_proposal@v0.2`, `prediction@v0.2`, `memory_reference@v0.2` |
| EOS | `image_frame@v0.2`, `joint_state@v0.2` and the existing hardware and arm types below | `sample_request@v0.2`, `physical_event@v0.2`, `device_status@v0.2`, `stop_request@v0.2`, `stop_latch@v0.2`, `evidence_record@v0.2`, `episode_reference@v0.2`, `gap_record@v0.2`, `manifest_request@v0.2`, `dataset_manifest_reference@v0.2` |
| EOS scene data only | — | `depth_frame_ref@v0.2`, `segmentation_mask_ref@v0.2`, `point_cloud_ref@v0.2`, `physical_detection@v0.2`, `imu_sample@v0.2`, `force_torque_sample@v0.2`, `tactile_sample@v0.2`, `contact_event@v0.2`, `audio_chunk_ref@v0.2` |

These names are distinct meanings, not aliases. EI owns cognition and proposal semantics; an EI motion proposal is never an EOS command. EOS owns measurements, physical status, evidence provenance, and Dispatcher admission. The [EI isolated library][doc:sdk.ei.library.isolated-ei-cognition-nodes] and [EOS isolated library][doc:sdk.eos.library.isolated-eos-node-library] specify direct handler validation, unavailable states, and Stop behavior. The [EOS scene data contract][doc:types.scene.eos-physical-scene-data] specifies the descriptor-only types and their limits.

The mock graph uses the JSON v1 [activation](#doc-types-button-activation) and [joint-position command][doc:types.hardware.jointpositioncommandv02] descriptors. See [EOS arm control][doc:interfaces.server.eos.eos-demo-arm-activation] for command admission.

The general EOS hardware declarations add `image_frame@v0.2`, `base_state@v0.2`, `joint_state@v0.2`, `base_twist_command@v0.2`, and `joint_position_command@v0.2`. They use JSON v1 descriptors and exact edge type identity. See the [EOS general hardware contract][doc:sdk.eos.hardware.general-eos-hardware-declarations] for their semantics and command admission boundary.

<a id="doc-types-button-activation"></a>

### Activation event

`button_activation@v0.2` carries a single activation through a graph. Consumers use the event ID to correlate delivery with its result. The JSON object admits two fields, both required.

| Field | Value |
| --- | --- |
| `event_id` | A string of 1–64 ASCII letters, digits, underscores, periods or hyphens. Use a fresh ID for a distinct activation. |
| `kind` | The literal string `"activate"`. |

```json
{
  "event_id": "click-1",
  "kind": "activate"
}
```

The registered JSON v1 encoding is bounded to 1,024 bytes. See the [canonical payload schema](../../../contract/foundation/schemas/node/button_activation.v0.2.schema.json) and [button delivery and duplicate handling][doc:nodes.isos.ui.input.button-group-interface].

<a id="doc-contract-sources"></a><a id="shared-contracts-and-source-resources"></a>

## Contract sources

<a id="doc-contract-source-tree"></a><a id="contract-source"></a>

IsOS maintains the shared machine-readable definitions under [`contract/`](../../../contract). EI and EOS read these resources. The public meanings of [node declarations][doc:sdk.node] and server messages belong to their interfaces. Use the source table to locate the files that define or generate the contracts.

| Area | Authoritative inputs and derived outputs |
| --- | --- |
| Datatype descriptors | [`foundation/schemas/node/payloads.json`](../../../contract/foundation/schemas/node/payloads.json) and its offline schema references define canonical graph payloads. |
| Node declarations and native ABI | [`node/`](../../../contract/node) contains the native headers. The shared node schemas and conformance fixtures live under `foundation/`. |
| EOS services and payloads | [`proto/`](../../../contract/proto) defines the wire contracts. Build generates the 40 action, body, and world JSON Schemas and `schemas/eos.manifest.json`. The EOS HTTP annotations generate `schemas/north-http.openapi.json`. |
| EI operator models | The [EI models](../../../ei/core/bridge/operator/models) own the wire shape. The owner lock pins published identities and digests. EI Build exports JSON under `data/generated/contracts/ei/northbound/`. |
| IsOS client and owner messages | [`isos/client/`](../../../contract/isos/client) holds the versioned TypeScript contracts for the UI and package operations. Build writes their JSON projections into ignored output. The shared setup reply lives under [Foundation](../../../contract/foundation/schemas/setup/setup-reply.v3.json). |
| Shared transport | [`foundation/transport/aib1.json`](../../../contract/foundation/transport/aib1.json), `foundation/schemas/transport/`, and shared fixtures define the [CPU bridge][doc:sdk.infra]. |
| Private model validation | [`foundation/schemas/models/`](../../../contract/foundation/schemas/models) contains provider-neutral request and response schemas. Private implementation records stay with the component that owns them. |

The root also contains the release support matrix (`version-support.toml`), reviewed catalog and lock, and the shared foundation ABI. Keep product and SDK conformance inputs beside the contracts they exercise. Test-only IsOS HTTP, manager, and setup examples live in `tests/fixtures/isos-interfaces/`. Compatibility schemas stay at their pinned identities while supported readers or release evidence reference them.

The generated EOS resources are ignored in the checkout and shipped at fixed paths under `share/isos/contract/`. A fresh checkout must Build before catalog, fingerprint, and generated-output checks. A `--no-build` install checks existing files. Check, Apply, and Run consume those files without generating them.

**What belongs in Git.** Commit authored JSON Schemas for graph and payload validation. EI operator models have a reviewed digest lock and generated JSON exports. Commit the authored Protobuf and TypeScript inputs and the catalog and fingerprint lock. Build writes reproducible EOS and IsOS client schemas into `data/generated/contracts/installer/schemas/`. The lock still pins public generated schemas for reproducible installation. Release assembly stages them under the logical `contract/schemas/` paths. Rust generates its embedded client projection into Cargo’s output directory. Local previews and intermediate schemas live in ignored build directories.

**Inspect canonical types.** Run `isos type list` for exact IDs, `isos type list --json` for a JSON array, or `isos type info joint_state@v0.2` for the full descriptor. These commands read the compiled canonical registry offline. Use [package payload bindings][doc:sdk.package.bindings] for official SDK files and the owning node's inspection for package-contributed port types.

**Build contract artifacts.** With `protoc` and Node.js on PATH, the EI build environment prepared, and UI dependencies installed with `npm ci --prefix ui`, run from the repository root.

```sh
cmake --preset default
cmake --build build/aether --target contract_proto
cmake --build build/aether --target contract_schemas
```

`contract_proto` compiles the authored `contract/proto/` tree to `build/aether/contracts/sources.pb`, including imported definitions. `contract_schemas` generates EOS action, body, and world JSON Schemas, their manifest, North HTTP OpenAPI, and IsOS client JSON Schemas under `data/generated/contracts/installer/schemas/`. The targets are independent. Source installation uses the same generators and stages only files in the reviewed contract inventory. `--no-build` requires prepared artifacts that match the lock.

<a id="doc-contract-node-source"></a><a id="isos-node-contract-source"></a>

**Node schemas.** `foundation/schemas/graph/` holds the current registered type schema, normalized owner instance schema, saved instance schema, and pool schema. The saved graph map key identifies the instance. The owner projection carries its explicit `id`.

<a id="doc-contract-proto-source"></a><a id="protobuf-contract-source"></a>

**Protobuf sources.** Imports are relative to `contract/proto/`. Keep the `island.eos.*` package names stable and regenerate affected bindings when source import paths change. `google/api/` supplies the minimal compatible HTTP annotation definitions under their standard import paths.

<a id="doc-contract-southbound-source"></a><a id="southbound-hardware-boundary"></a>

**Southbound hardware.** The EOS Rust runtime owns the [southbound interface][doc:sdk.eos.contract-source-map]. Dispatcher admits commands for the selected adapters.

<a id="contract-catalog"></a>

### Contract catalog

IsOS maintains [`contract/catalog.json`](../../../contract/catalog.json). This is a discovery and ownership catalog for shared contract artifacts, independent of the graph's `<core>/<layer>/<group>/<node>` type and instance identities. A catalog entry has a stable `id`, `purpose`, `origin`, `kind`, `owner`, `consumers`, `domains`, and `paths`. `owner` names the source maintainer; `consumers` name readers. `origin` says whether files are authored, checked against another model, generated, or vendored. These labels do not grant runtime authority or replace the owning wire interfaces.

One artifact belongs to exactly one catalog. `paths` are logical patterns relative to the contract root. The catalog resolves generated EOS paths from the prepared Build directory in a checkout and from the contract root in an installed share. Every `.proto`, `.h`, `.json`, and `.ts` artifact in those inputs requires a classification. Markdown guides and the catalog file are excluded. A pattern must match at least one file. The supported kinds are `graph-schema`, `native-abi`, `protobuf-service`, `protobuf-message`, `protobuf-dependency`, `json-schema`, `generated-json-schema`, and `generated-openapi`. Catalog IDs and domain labels use lowercase hyphenated names. Owners and consumers use `isos`, `ei`, or `eos`.

When adding a contract, classify it by purpose and consumers, update the path patterns, and run the validator. Update the owning interface page and regenerate the affected outputs.

**Inspect the catalog.** Run these commands from the repository root.

```sh
# Prepare the EOS build artifacts before checking the catalog.
ei/.venv/bin/python scripts/generate_eos_contracts.py
ei/.venv/bin/python scripts/generate_eos_contracts.py --check
ei/.venv/bin/python scripts/generate_north_http_openapi.py
ei/.venv/bin/python scripts/generate_north_http_openapi.py --check
# Check metadata, coverage and duplicate assignments; summarize purpose and counts.
python3 scripts/check_contract_catalog.py
# Explain one file and its generating Protobuf source.
python3 scripts/check_contract_catalog.py --explain schemas/actions/arm_movej.v1.json
# Filter assignments by labels; --catalog is also available.
python3 scripts/check_contract_catalog.py --list --domain perception --consumer ei
# Cover accepted, unclassified, duplicate and file-explanation cases.
python3 -m unittest tests/test_contract_catalog.py
```

The catalog ships under `share/isos/contract/`. Its paths remain relative to that contract root.

<a id="doc-contracts-unified-contract-validation"></a>

### Unified contract validation

`manifest.lock.json` pins catalog coverage, artifact digests and schema identities. Duplicate identities with different definitions, unclassified artifacts, unresolved or remote references and changes to an already pinned schema identity fail validation. Give changed schemas new identities and review semantic compatibility at the owning interface. The catalog’s `retired_schema_ids` records explicitly withdrawn identities without retaining their schema definitions.

**Refresh generated outputs.** Review additions and assign new identities where schemas change before running these commands.

```sh
# Update the reviewed lock, then generate constants; never edit generated Rust/Python constants.
python3 scripts/check_contract_catalog.py --write-lock
python3 scripts/generate_transport_contracts.py
# Detect client and northbound model drift.
node scripts/generate_client_contracts.mjs --check
python3 scripts/ei/check_northbound_schemas.py
```

EI checks loaded contract JSON against the compiled manifest fingerprint and pinned artifact digest. The [CPU bridge session contract][doc:sdk.infra] defines when owners compare the full digest and reject incompatible peers. After changing authored inputs or generated consumers, run the contracts scope of the [repository checks][doc:contributing.verify-the-changed-boundary].

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:interfaces]: <../../api.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.isos.ui.input.button-group-interface]: <../../specs/node/isos/ui/button.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:sdk.ei.library.isolated-ei-cognition-nodes]: <../../specs/core/ei/library.md#doc-sdk-ei-library-isolated-ei-cognition-nodes>
[doc:sdk.eos.contract-source-map]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-contract-source-map>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../specs/core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:sdk.infra]: <../node/infra.md>
[doc:sdk.isos.generic-output-data-selection]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.node]: <../../api.md#doc-api-nodes>
[doc:sdk.node.node-ports]: <../node/declaration.md#doc-sdk-node-node-ports>
[doc:sdk.package.bindings]: <../package/bindings.md>
[doc:types.descriptors:zh]: <../../../docs_cn/api/type/descriptors_cn.md>
[doc:types.hardware.jointpositioncommandv02]: <hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
[doc:types.scene.eos-physical-scene-data]: <scene.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
