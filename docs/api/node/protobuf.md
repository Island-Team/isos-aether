# Protobuf package datatypes

[中文][doc:sdk.node.protobuf:zh] | [Node port connections][doc:sdk.node.data-and-connections] > Protobuf package datatypes

A package author can use Protobuf to describe a bounded JSON payload. At build time, the generator reads the authored `.proto` types and structured options and emits the seven-field SDK descriptor. Its schema defines the allowed fields, types, and constraints for the actual payload of a call. EI and EOS consume the registered descriptor at runtime. The old embedded JSON Schema string is no longer used. [Hardware command admission][doc:sdk.eos.hardware.protobuf-commands] defines the additional execution requirements.

## Build a descriptor

Use an EI build environment with `protobuf` and `grpcio-tools`. From the source repository:

```sh
ei/.venv/bin/python -m ei.lib.node.proto \
  --proto-root tests/fixtures/proto_capabilities --include contract/proto \
  --output data/build/posture-contracts posture.proto
ei/.venv/bin/python -m ei.lib.node.proto \
  --proto-root tests/fixtures/proto_capabilities --include contract/proto \
  --output data/build/posture-contracts --check posture.proto
```

`--proto-root`, one or more source paths and `--output` are required. Repeat `--include` for import roots. Build emits `contracts.pb` with transitive imports and `data_types.json`, an array suitable for the package sidecar's existing `data_types` member. Include these generated artifacts in the verified package build, alongside its implementation; do not hand-edit or commit the example's output. `--check` compares both complete outputs and exits nonzero when either is absent or stale. Generation fails before writing outputs if a source cannot be projected. No package installation, network call, Run or movement occurs.

The shared options come from [capability.proto](../../../contract/proto/options/capability.proto). The [posture fixture](../../../tests/fixtures/proto_capabilities/posture.proto) shows one parameter type supporting both standing and prone. Additional compatible actions change the package implementation and Proto declaration, then require a new Build and Apply. A declaration never supplies an absent driver.

## Hardware command example

**Adapter.** An adapter package includes the generated descriptor array in its sidecar and implements an exact typed command input. Follow [EOS command registration][doc:sdk.eos.hardware.protobuf-commands] to select the command carrier, safety adapter, Dispatcher part and snapshot binding. Its measured posture output must expose the same posture strings through the resource alias declared by its completion check. A new enum value requires a new datatype identity; editing an existing registered schema in place rejects.

**Integration checks.** The repository tests compile this source, register the result through EOS profile admission, derive the model view from the selected command port and exercise both posture values through the EI Context/Bridge with simulated observations. Adapter-owned predicates override a deliberately incorrect model predicate. These are mock integration checks, not hardware qualification. Reproducible verification belongs to [Contributing][doc:contributing.verify-the-changed-boundary].

**Gait.** [gait.proto](../../../tests/fixtures/proto_capabilities/gait.proto) adds the independent `robot.gait.set` example with illustrative walk/trot choices through the same generator and runtime interfaces. It does not claim a particular robot supports those choices. The real EOS owner/worker integration test builds a temporary native v2 adapter, exercises both postures through Dispatcher, rejects conflicting IDs and invalid arguments, inspects the generated snapshot and requires a base Stop proof.

## Type and constraint options

Attach `(island.node.v1.payload)` to each exported message. Ordinary nested messages supply structure without becoming exported identities. Options are Build metadata, not arguments supplied by a model.

| Payload field | Meaning and validation |
| --- | --- |
| `id`, `version` | Exact namespaced SDK datatype identity and matching `major.minor` version; both required. The usual descriptor collision rules apply. |
| `description` | Required nonempty descriptor purpose. Commands permit at most 1024 UTF-8 bytes. |
| `max_payload_bytes` | Required positive encoded JSON byte bound; commands permit 1–16384 bytes. This does not enlarge owner envelope or snapshot limits. |
| `capability` | Optional logical command name, 1–128 ASCII letters, digits, dots, underscores or hyphens when present. Absence exports an ordinary datatype. |
| `stop_semantics`, `completion_semantics` | Required nonempty descriptions for commands, each at most 1024 UTF-8 bytes. Descriptions never substitute for implemented Stop or measured evidence. |
| `completion_checks` | Optional array of at most eight adapter-owned equality checks. Each has `member_id` (1–128 UTF-8 bytes), `pointer` (RFC6901 object-field path, at most 256 bytes), and `argument` (a required top-level scalar argument). The expected value is that argument's admitted value. Metadata fields `sample`, `sequence` and `timestamp` cannot prove effects. Apply requires a matching scalar observation and admitted prerequisite resource. Empty checks do not qualify automatic effect verification; [Execute][doc:nodes.ei.bridge.command] requires explicit configuration to accept unverified effects. |

Attach `(island.node.v1.rules)` to fields. All records are closed: undeclared keys reject. `required:true` requires key presence; omission otherwise preserves absence, without inserting Protobuf default values. `json_name`, including Protobuf's default lowerCamelCase spelling, is the exact JSON key.

| Rule | Projection and bounds |
| --- | --- |
| `required` | Defaults false; adds the field to the object's required-key set when true. |
| `minimum`, `maximum` | Optional finite numeric bounds; both are required for floating-point fields. Integer bounds must remain integral and within the declared 32-bit Protobuf range. Inverted ranges reject. |
| `min_length`, `max_length` | String character bounds. A string requires `max_length` in 1–16384; minimum defaults to zero. |
| `min_items`, `max_items` | Repeated-field cardinality; maximum is required in 1–1024, minimum defaults to zero. Element constraints still apply to every item. |
| `description`, `unit`, `frame`, `positive_direction` | Optional semantic metadata, projected as `description`, `x-unit`, `x-frame`, `x-positive-direction`. Authors must explicitly document physical units, frames and directions; a field name does not define them. |

Enums use `(island.node.v1.wire_value)` on each usable value to define its exact JSON string. An unannotated zero/unspecified value is excluded; unannotated nonzero values and duplicate wire strings reject. There are at most 256 choices, each at most 1024 UTF-8 bytes. Booleans, bounded signed/unsigned 32-bit integers, floating-point values, strings, enums, nested objects and bounded repeated fields are supported. Objects have at most 64 fields; nesting is bounded to eight levels. Each object may contain one explicit `oneof` with 2–32 members. The JSON carrier requires exactly one member key, including when its value is false or zero; it projects to a closed object plus `oneOf` required-key alternatives. Members cannot individually declare `required:true`. Synthetic proto3 optional groups preserve ordinary optional-key behavior. Maps, multiple explicit oneofs per object, recursion, bytes and 64-bit integers reject explicitly. This finite JSON carrier does not claim Protobuf JSON or binary-wire compatibility; in particular, large integer identifiers must not silently become floating-point numbers.

## Compatibility and deployment

Generated command schemas carry `x-isos-command` with `format:"protobuf_command/1"` and the declared capability, descriptions and completion rules. This annotation is part of descriptor identity. EOS validates the bounded schema subset again when registering the command port.

A generated `oneof` validates which operation arguments are present; it does not supply per-operation physical completion rules. The current completion annotation binds required top-level scalar arguments to declared observation fields. It does not derive nested argument mappings, operation-specific outcome interpretation or task wait steps. [Task execution][doc:nodes.ei.cognition.context] still requires admitted controls; its optional effect-verification mode additionally requires qualified completion evidence. Descriptor registration and standalone orchestration tests do not prove physical qualification. Updating constraints or enum choices under an existing ID rejects; publish a new exact datatype version and bind the new package release.

## From Build to Runtime

The deployment sequence is **Build → configure and Check → Apply → Run → Runtime**. Build prepares a release; Check and Apply prepare a selected deployment. These operations do not submit an actuator command.

| Stage | Responsibility and retained result |
| --- | --- |
| Build | Compile Proto types and structured constraints into `contracts.pb` and `data_types.json`; bundle the generated descriptors with the adapter implementation in the package. A build produces an artifact, not a published release or an applied deployment. |
| Configure and Check | Install the verified exact package release, select its node types, settings, ports and capability bindings, save the graph, and Check the saved revision. Package configuration Check remains a separate operation where required. |
| Apply | Admit the selected package bytes and saved graph revision, resolve Dispatcher and observation bindings, and prepare fixed owner configuration. Apply consumes generated descriptors; it does not compile Proto. |
| Run | Recheck the applied inputs and required owner features, assign a run identity, and start the selected implementation. Initialization loads the selected descriptors without regenerating schemas. |
| Runtime | Construct a new JSON payload for each call from model or program input, validate it against the selected descriptor, and submit it through EOS admission to the adapter. A receipt and independent completion evidence retain their existing meanings. |

**Updating a declaration:** A change to payload fields, constraints or choices requires a new datatype identity when its schema changes, a new package Build and verified release, selection and Check of that release, then Apply and Run. A graph-only settings or binding change follows Check, Apply and Run with the selected package. New argument values within the applied schema are ordinary runtime calls. Restarting an unchanged deployment does not compile edited Proto files or adopt a different package.

**Retained JSON:** Generated schemas and descriptors still ship in the product or package, or are embedded in a consumer. Shared EOS action/body/world schema JSON and its manifest are ignored Build outputs rather than tracked source files. Actual call data, deployment configuration, fixtures and examples retain their own roles. Remove duplicate handwritten payload-format definitions once their supported callers use the generated descriptor; do not remove those runtime inputs or generated artifacts.

Shared EOS action, body and world schemas use the separate [shared EOS source projection][doc:sdk.eos.contract-source-map] and its structured `options/schema.proto` rules. Their embedded `json_schema` string option has been removed while their published JSON schema identities and validation meanings are preserved. The shared projection's types and compatibility rules do not enlarge this package command subset. The existing `CapabilityService` Proto is not made into a new online execution service by this tool.

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/mission/command.md>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context.md>
[doc:sdk.eos.contract-source-map]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-contract-source-map>
[doc:sdk.eos.hardware.protobuf-commands]: <../../specs/core/eos/adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.node.data-and-connections]: <data-and-connections.md>
[doc:sdk.node.protobuf:zh]: <../../../docs_cn/api/node/protobuf_cn.md>
<!-- doc-links:end -->
