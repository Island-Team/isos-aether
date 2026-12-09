# Datatype descriptors and registration

<a id="data_types"></a><a id="data_types--node-data-types"></a><a id="doc-sdk-node-node-data-types"></a>

Built-in payload identities, schemas, codecs and byte limits come from root `contract/schemas/node/payloads.json`; consumers resolve its offline schema references. Reusing an identity with different content is rejected. Publish a new versioned identity for changed meaning and preserve the previous definition. Verified external packages supply their own immutable namespaced schemas. Identical definitions across package releases share one registry entry; node and package selection still retains exact release identity. See [shared contract governance][doc:contracts.unified-contract-validation].

This contract is for producers, consumers, and IsosUI renderers. A release contribution or core catalog declares a data type once; registered [ports][doc:sdk.node.node-ports] reference its exact `id`. IsOS rejects duplicate IDs, missing payload metadata, and mismatched port identities before Apply. An incompatible structure or meaning needs a distinct versioned ID. A producer owns payload bytes and authorization.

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

Root `contract/` resources remain the authority for reusable payload definitions; no new network registry is introduced. The Rust shared node SDK and Python EI SDK implement one registry contract. Each owner constructs its selected registry from canonical descriptors and verified package contributions before runtime. Nodes import canonical SDK payloads or declare a namespaced local payload beside their node; SDK compilation derives registration and export metadata. Adding a normal node does not require a handwritten Core catalog entry.

**Reuse a package datatype:** Publish its descriptor once in the provider release's `node_contributions.data_types`. In the consuming package, declare the provider's exact package ID and version in `dependencies` and use the descriptor's exact ID in each port's `data_type`. The port still declares its own delivery contract. IsOS lists installed descriptors in the node catalog's `data_types` and resolves selected descriptors from the graph's verified dependency closure. EOS loads those descriptors before validating contributed ports. The verified package sidecar stores the descriptor. IsOS blocks package removal while an installed package or protected graph requires it. After the provider is removed, its descriptor drops out of the installed catalog unless another verified package supplies the same definition. Apply rejects a graph with a missing required provider.

A descriptor retains exactly the seven fields above. Equal repeated references resolve to one definition; any difference in version, purpose, media type, codec, schema or encoded bound rejects. A local/package declaration cannot claim a canonical identity, even with an identical definition. Package pins and origin are separate provenance, not part of payload meaning. Identical contributed definitions can be shared by multiple verified packages; the selected catalog keeps deterministic attribution. New contributed identities use a dotted namespace and an exact `@v<major>.<minor>` suffix matching `version`; canonical compatibility retains existing published identities.

Registry lookup is exact, deterministic and immutable to callers. SDK validation resolves schema references offline before message handling; unresolved references reject registration. JSON Schema dialect follows an explicit `$schema` or defaults to draft 2020-12. Generic byte/schema checks assert supported standard formats and use the registered descriptor and an explicitly admitted bound. Owner facades retain semantic validation and authorization: matching datatypes never create routes or grant movement. Existing EOS quaternion/channel checks and the separately admitted image-size policy remain owner contracts, not generic registry exceptions inferred by nodes.

`node info` exposes each used datatype's complete descriptor, its canonical/package provenance and the owning port binding. Declaration metadata and effective runtime bounds must remain distinguishable. Configuration, service dependencies and unsupported capabilities must be explicit; an unavailable registry/owner cannot be replaced with guessed payload metadata. The shared conformance fixture `contract/node/datatype-registry-v1.fixture.json` checks identity, collisions, canonical protection and encoded payload rejection in both SDKs.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Datatype interfaces][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Built-in descriptor catalog](catalog.md)
  - [Shared EI cognition data types](cognition.md)
  - [Shared hardware payloads](hardware.md)
  - [Scene data types](scene.md)
- Subfolders:
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts.unified-contract-validation]: <../../contract.md#doc-contracts-unified-contract-validation>
[doc:project]: <../../../README.md>
[doc:sdk.isos.generic-output-data-selection]: <../../specs/core/isos/node-sdk.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.node.node-ports]: <../node/declaration.md#doc-sdk-node-node-ports>
[doc:types]: <../type.md>
<!-- doc-links:end -->
