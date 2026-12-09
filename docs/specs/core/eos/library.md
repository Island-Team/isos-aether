# EOS direct-call node library

<a id="isolated_library"></a><a id="isolated_library--isolated-eos-node-library"></a><a id="doc-sdk-eos-library-isolated-eos-node-library"></a>

## Isolated EOS node library

The EOS catalog includes six built-in types available through direct library calls. They appear in `catalog.direct_only_types`; the same IDs are absent from `identity.supported_node_types`, and normal graph setup rejects them with `isolated_node_graph_runtime_unavailable`. Each input is optional in the registered type and has declaration-only transport with no catalog route. Direct calls use the Rust library API exercised by fixture tests. The runtime owner does not expose a call route. These types do not appear in the current 9-node starter graph.

The direct caller supplies a trusted `run_id` to each handler. The three `IsolatedNode` handlers and the injected Stop handler also receive current monotonic time in nanoseconds; neither value is a graph setting. The Rust handlers validate values against their exact registered JSON v1 data types. An invalid call returns a bounded error and emits no output. A stopped instance rejects input. `read` returns the last typed output without invoking hardware where that method exists.

The three `IsolatedNode` handlers expose `health_at`, which reports `degraded` with `sample_stale` when their last source time is more than one second old; the Stop, recorder, and manifest handlers expose `health` without this freshness check. `stop` confirms quiescence for local, non-actuating handlers; the emergency latch stays with the injected EOS Stop service.

| Type ID | Setting | Input → output | Behavior |
| --- | --- | --- | --- |
| `eos.hardware.mock.camera@v0.2` | required `frame_id` | `sample: sample_request@v0.2` → `frame: image_frame@v0.2` | Emits one fixed 2×2 RGB8 fixture with `clock:monotonic`. The node identity marks it mock; it does not claim a physical camera. |
| `eos.perception.physical.features@v0.2` | required `frame_id` | `state: joint_state@v0.2` → `event: physical_event@v0.2` | Reports `detected` at any absolute joint position ≥3.0 rad; otherwise `clear`. |
| `eos.safety.device.guard@v0.2` | required `frame_id` | `state: joint_state@v0.2` → `status: device_status@v0.2` | Reports `inhibited` above 3.14 rad and `ready` otherwise. Dispatcher still checks physical limits at write time. |
| `eos.safety.device.estop@v0.2` | no graph settings | `stop: stop_request@v0.2` → `latch: stop_latch@v0.2` | Delegates once to an injected EOS Stop service; unavailable without that service. Local Stop does not clear the latch. |
| `eos.evidence.episode.recorder@v0.2` | no graph settings | `record: evidence_record@v0.2` → `gap: gap_record@v0.2`; Stop → `episode: episode_reference@v0.2` | Writes bounded metadata to an owner-supplied append-only local store. Byte-budget overflow produces a gap. |
| `eos.dataset.export.manifest@v0.2` | no graph settings | `request: manifest_request@v0.2` → `manifest: dataset_manifest_reference@v0.2` | Resolves only owner-authorized episode IDs and writes a deterministic manifest with source digests and policy IDs. |

All settings reject unknown keys. `frame_id` is 1–128 ASCII letters, digits, underscore, hyphen, or dot.

The three `IsolatedNode` handlers reject a different frame, future source time, or age above one second; the Stop handler checks source-time freshness but no frame. Recorder and manifest inputs check run and payload semantics without caller-time freshness. Sensor nodes also reject non-increasing source time; joint inputs require `sample.clock:monotonic`. The joint handler rejects different joint-name, position and velocity vector lengths. These handlers interpret caller-supplied samples; they do not attest that a sample came from measured hardware.

### Data payloads

Fields and validation are collected below, with the mock-camera contract in the hardware SDK: [mock camera][doc:sdk.eos.hardware.direct-only-mock-camera], [physical features](library.md#direct-only-physical-features), [device safety](library.md#direct-only-device-safety), [episode recorder](library.md#direct-only-episode-recorder), and [manifest exporter](library.md#direct-only-manifest-export).

<a id="isolated_library--verification"></a>

### Verification

Direct-call qualification covers payload validation, unavailable dependencies, source freshness, storage failure and Stop. Reproduce the relevant checks using the [EOS development checks][doc:contributing.verify-the-changed-boundary]; complete command output stays in ignored `data/test/`.

<a id="direct-only-physical-features"></a>

## Direct-only physical features

Each new descriptor uses `version:0.2`, `media_type:application/json`, `codec:json_v1`, and a 16,384-byte payload bound. Unknown fields reject.

`eos.perception.physical.features@v0.2` requires `frame_id` and input `joint_state@v0.2`. Input has required `sample`; `sample.clock` must be `monotonic`, and joint-name, position, and velocity vector lengths must match. Output `physical_event@v0.2` requires `run_id`, `source_time_ns`, `frame_id`, `source_sequence`, `event:joint_limit_proximity`, `state` (`detected`, `clear`, or `unknown`), `provenance:input_joint_state`, and `rule_version:1`. Any absolute joint position ≥3.0 rad yields `detected`; otherwise `clear`. The handler does not attest physical measurement.

### Output schema: `physical_event@v0.2`

All fields are required; additional fields reject. The [registry schema](../../../../eos/core/profile/src/registry.rs) is authoritative.

| Field | Type and constraint |
| --- | --- |
| `run_id`, `frame_id` | Nonempty strings, at most 128 characters each. |
| `source_time_ns` | Nonnegative integer nanoseconds. |
| `source_sequence` | Nonnegative integer. |
| `event` | Constant `joint_limit_proximity`. |
| `state` | `detected`, `clear`, or `unknown`. |
| `provenance` | Constant `input_joint_state`. |
| `rule_version` | Constant string `1`. |

For a joint state at the proximity threshold, a valid output is:

```json
{
  "run_id": "run-001",
  "source_time_ns": 1000000000,
  "frame_id": "arm_base",
  "source_sequence": 7,
  "event": "joint_limit_proximity",
  "state": "detected",
  "provenance": "input_joint_state",
  "rule_version": "1"
}
```

The input `joint_state@v0.2` structure and example are defined in [shared manipulator types][doc:types.hardware.jointstatev02].

<a id="direct-only-device-safety"></a>

## Direct-only device safety

Each new descriptor uses `version:0.2`, `media_type:application/json`, `codec:json_v1`, and a 16,384-byte payload bound. Unknown fields reject.

`eos.safety.device.guard@v0.2` requires `frame_id` and input `joint_state@v0.2`; absolute joint position above 3.14 rad yields `inhibited`, otherwise `ready`. `device_status@v0.2` requires `run_id`, `source_time_ns`, `frame_id`, `source_sequence`, `state` (`ready`, `degraded`, or `inhibited`), and nullable `reason`. For `eos.safety.device.estop@v0.2`, `stop_request@v0.2` requires `run_id`, `reason`, and `source_time_ns`; `stop_latch@v0.2` returns `run_id`, `latched:true`, and a bounded `proof_ref` from the Stop service. The production owner must inject the run-bound Stop service. A service error gives no proof; local Stop cannot clear the latch.

### Payload schemas and valid examples

The [registry schemas](../../../../eos/core/profile/src/registry.rs) require all listed fields and reject additional fields. Numeric values must be finite.

### `device_status@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, frame_id` | nonempty string ≤128 | — | Run and observation frame | required; no default |
| `source_time_ns` | integer ≥0 | ns | Source sample time | required; no default |
| `source_sequence` | integer ≥0 | samples | Source sequence | required; no default |
| `state` | `ready`, `degraded`, or `inhibited` | — | Device admission state | required; no default |
| `reason` | string ≤64 or null | — | Reason for non-ready state | required; explicit null allowed |

`run_id`, `frame_id`: nonempty strings ≤128; `source_time_ns`, `source_sequence`: nonnegative integers; `state`: `ready`, `degraded`, or `inhibited`; `reason`: string ≤64 or null.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "source_time_ns": 1000000000,
  "frame_id": "arm_base",
  "source_sequence": 7,
  "state": "inhibited",
  "reason": "joint_limit"
}
```

### `stop_request@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, reason` | nonempty string ≤128 | — | Run fence and stop cause | required; no default |
| `source_time_ns` | integer ≥0 | ns | Request source time | required; no default |

`run_id`, `reason`: nonempty strings ≤128; `source_time_ns`: nonnegative integer nanoseconds.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "reason": "operator_stop",
  "source_time_ns": 1000000000
}
```

### `stop_latch@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, proof_ref` | nonempty string ≤128 | — | Run fence and Stop proof identity | required; no default |
| `latched` | true | — | Proof of latched Stop | required; no default |

`run_id`, `proof_ref`: nonempty strings ≤128; `latched`: constant `true`.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "latched": true,
  "proof_ref": "stop-proof-001"
}
```

<a id="direct-only-episode-recorder"></a>

## Direct-only episode recorder

Each new descriptor uses `version:0.2`, `media_type:application/json`, `codec:json_v1`, and a 16,384-byte payload bound. Unknown fields reject.

For `eos.evidence.episode.recorder@v0.2`, `evidence_record@v0.2` requires `run_id`, `record_id`, `source_time_ns`, `kind` (`sample`, `command`, `event`, `intervention`), and `source_ref`; it carries metadata only. Duplicate IDs and foreign runs reject. After confirmed flush, `episode_reference@v0.2` returns the run, episode ID, record count, and SHA-256 of append-only JSONL bytes. `gap_record@v0.2` reports run, episode, positive lost count, and `byte_budget` or `write_failure`. A write failure degrades health and returns a visible gap. The owner injects storage root and byte budget; they are not graph settings.

### Payload schemas and valid examples

### `evidence_record@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, record_id, source_ref` | nonempty string ≤128 | — | Run, record, and source identities | required; no default |
| `source_time_ns` | integer ≥0 | ns | Source timestamp | required; no default |
| `kind` | `sample`, `command`, `event`, or `intervention` | — | Record class | required; no default |

`run_id`, `record_id`, `source_ref`: nonempty strings ≤128; `source_time_ns`: nonnegative integer nanoseconds; `kind`: `sample`, `command`, `event`, or `intervention`.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "record_id": "record-001",
  "source_time_ns": 1000000000,
  "kind": "sample",
  "source_ref": "sample-001"
}
```

### `episode_reference@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | Run and flushed episode identities | required; no default |
| `record_count` | integer ≥0 | records | Flushed record count | required; no default |
| `sha256` | 64 lowercase hex characters | — | Digest of append-only JSONL bytes | required; no default |

`run_id`, `episode_id`: nonempty strings ≤128; `record_count`: nonnegative integer; `sha256`: 64 lowercase hexadecimal characters.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "record_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

### `gap_record@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | Run and affected episode identities | required; no default |
| `lost_count` | integer ≥1 | records | Number of lost records | required; no default |
| `reason` | `byte_budget` or `write_failure` | — | Gap cause | required; no default |

`run_id`, `episode_id`: nonempty strings ≤128; `lost_count`: positive integer; `reason`: `byte_budget` or `write_failure`.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "lost_count": 1,
  "reason": "byte_budget"
}
```

<a id="direct-only-manifest-export"></a>

## Direct-only manifest exporter

Each new descriptor uses `version:0.2`, `media_type:application/json`, `codec:json_v1`, and a 16,384-byte payload bound. Unknown fields reject.

For `eos.dataset.export.manifest@v0.2`, `manifest_request@v0.2` requires `run_id`, one or more episode references with `episode_id`, `record_count`, and `sha256`, plus `split_policy_id` and `label_policy_id`. The exporter checks owner authorization, record run and schema, changed bytes and count, then writes a deterministic `train` or `test` split. `dataset_manifest_reference@v0.2` returns run, manifest ID, episode count, and SHA-256. Identical input yields identical bytes and reference. Policy IDs record label provenance; no labels are created and no data are uploaded.

### Payload schemas and valid examples

### `manifest_request@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string ≤128 | — | Authorized run identity | required; no default |
| `episodes` | array of 1–128 unique objects | episodes | Qualified episode selection | required; no default |
| `episodes[].episode_id` | nonempty string ≤128 | — | Episode identity | required per item; no default |
| `episodes[].record_count` | integer ≥0 | records | Expected record count | required per item; no default |
| `episodes[].sha256` | 64 lowercase hex characters | — | Expected episode digest | required per item; no default |
| `split_policy_id, label_policy_id` | nonempty string ≤64 | — | Split and label provenance policy IDs | required; no default |

`run_id`: nonempty string ≤128; `episodes`: 1–128 unique objects, each with nonempty `episode_id` ≤128, nonnegative `record_count`, and 64-character lowercase hexadecimal `sha256`; `split_policy_id`, `label_policy_id`: nonempty strings ≤64.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "episodes": [{"episode_id": "episode-001", "record_count": 1, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],
  "split_policy_id": "default",
  "label_policy_id": "unlabelled"
}
```

### `dataset_manifest_reference@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, manifest_id` | nonempty string ≤128 | — | Run and written manifest identities | required; no default |
| `episode_count` | integer ≥1 | episodes | Included episode count | required; no default |
| `sha256` | 64 lowercase hex characters | — | Written manifest digest | required; no default |

`run_id`, `manifest_id`: nonempty strings ≤128; `episode_count`: positive integer; `sha256`: 64 lowercase hexadecimal characters.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "manifest_id": "manifest-001",
  "episode_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware resources and command admission][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EOS hardware adapters](adapters.md)
  - [Command admission and dispatch](dispatcher.md)
  - [Gateway transport and request isolation](gateway.md)
  - [Hardware worker readiness and shutdown](hardware-runtime.md)
  - [Hardware adapter selection and sampling](hardware.md)
  - [Hardware node discovery and construction](node-host.md)
  - [EOS node and skill SDK](node-sdk.md)
  - [EOS pool resources and export nodes](pool-sdk.md)
  - [Observation storage, leases and freshness](pools.md)
  - [Inference requests and cancellation](providers.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos]: <../eos.md>
[doc:project]: <../../../../README.md>
[doc:sdk.eos.hardware.direct-only-mock-camera]: <adapters.md#doc-sdk-eos-hardware-direct-only-mock-camera>
[doc:types.hardware.jointstatev02]: <../../../api/type/hardware/manipulator.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
