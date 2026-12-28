# Shared EI cognition data types

[中文][doc:types.cognition:zh] | [API][doc:interfaces] > Shared EI cognition data types

EI cognition nodes share payload contracts for attributed text, part status, model context and semantic actions. The registered types preserve observation identity and ordering as data moves through the context chain.

The canonical schemas and payload descriptors live in root [`contract/foundation/schemas/node/`](../../../contract/foundation/schemas/node), including [`payloads.json`](../../../contract/foundation/schemas/node/payloads.json). Python consumers under the owning `ei/core/{cognition,mission,bridge}/` modules implement private validation and DTOs; they do not replace the shared schema authority.

**Plain text.** [`string@v0.1`](../../../contract/foundation/schemas/node/string.v0.1.schema.json) carries a single JSON string, for example `"Hello"`. The value has 1–16,384 Unicode code points. Its `json_v1` / `application/json` encoding, including quotes and escapes, is at most 65,536 UTF-8 bytes. Transport attribution stays outside this value.

<a id="doc-types-cognition-context-and-semantic-action-values"></a>

## Context and semantic action values

The context chain uses four `@v0.1` types with `json_v1`, `application/json` and a 65,536-byte serialized UTF-8 limit. Unknown top-level fields reject, and all fields below are required. Identity fields use ASCII `[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}`. These text envelopes require no coordinate frame; any physical units or frame identities remain explicit in the part-owned `status` contents.

| Type | Fields | Purpose |
| --- | --- | --- |
| [`text_message@v0.1`](../../../contract/foundation/schemas/node/text_message.v0.1.schema.json) | `message_id`, `source_id`, `source_time`, `sequence`, `text` | Reusable attributed text, including an operator goal. |
| [`part_status@v0.1`](../../../contract/foundation/schemas/node/part_status.v0.1.schema.json) | `message_id`, `source_id`, `source_time`, `sequence`, `part_id`, `status` | Explicit logical-part status supplied to a part context builder. |
| [`context_section@v0.1`](../../../contract/foundation/schemas/node/context_section.v0.1.schema.json) | `message_id`, `source_id`, `source_time`, `sequence`, `part_id`, `text` | Rendered part context preserving the observation source and ordering. |
| [`semantic_action@v0.1`](../../../contract/foundation/schemas/node/semantic_action.v0.1.schema.json) | `action_id`, `request_id`, `context_id`, `target`, `primitive`, `version`, `arguments` | Strict structured model output for a configured Bridge translation. |

`source_time` is an offset-aware RFC3339 timestamp with uppercase `T` and `Z` or a numeric UTC offset, at most nine fractional-second digits and 40 characters. `sequence` is an integer from 0 through 9,007,199,254,740,991. `text` contains 1–16,384 characters. `status` and `arguments` are JSON objects with at most 64 properties; each property name contains 1–128 characters. Their internal values are interpreted by the owning part interface or configured primitive argument schema, subject to the complete payload byte limit. `version` is a nonempty string of at most 32 characters. All other semantic action fields except `arguments` are identity fields.

The compiler uses the explicit compile request identity as `context_id`; the resulting action must preserve that value and the inference request identity in `request_id`. The operator goal retains its original `message_id`. A semantic action grants no execution authority: Bridge still requires an exact configured target/primitive/version mapping and validates primitive arguments before emitting a proposal for EOS admission. A free-form explanation is not an executable action.

```json
{
  "message_id": "arm-status-42",
  "source_id": "eos:robot/arm",
  "source_time": "2026-11-21T09:00:00+08:00",
  "sequence": 42,
  "part_id": "arm",
  "status": {
    "moving": false,
    "frame_id": "base_link",
    "joint_positions_rad": [0, 0, 0, 0, 0, 0]
  }
}
```

## Isolated policy values

These `@v0.2` values are reused by multiple direct EI cognition nodes. They use `json_v1`, `application/json`, version `0.2`, and a 65,536-byte maximum. Every object requires `source_id` (1–128 characters), offset-aware `source_time`, nonnegative `sequence`, and `frame_id` (1–128 characters). Unknown fields reject. A source time older than the configured `max_input_age_ms` or more than one second in the future rejects. There is no implicit frame or unit conversion.

| Type | Additional required fields and bounds | Used by |
| --- | --- | --- |
| `grounded_goal@v0.2` | `goal_id`, `target_id`, `model_version` (each 1–128 characters), `confidence` (0–1), future `expires_at`. | VLA output and both System 1 inputs. |
| `motion_proposal@v0.2` | `proposal_id`, `target_id`, `resource_id`, `model_version` (each 1–128 characters), `horizon_ms` (1–1000), `delta_rad` (1–32 finite radian values, each within ±0.25), future `expires_at`. This is a proposal, never a command. | Both System 1 outputs and predictor input. |

The node-specific [policy][doc:sdk.ei.library.direct-call-policies], [predictor][doc:sdk.ei.library.direct-call-prediction], and memory contracts define their own remaining payload fields, settings, and effects.

## Schema authority and example time

The executable JSON Schemas are [`grounded_goal.v0.2.schema.json`](../../../contract/foundation/schemas/node/grounded_goal.v0.2.schema.json) and [`motion_proposal.v0.2.schema.json`](../../../contract/foundation/schemas/node/motion_proposal.v0.2.schema.json); `node/node.py` loads their canonical descriptors; [`test_isolated.py`](../../../tests/ei/ei/test_isolated.py) validates the examples against them. The examples below use the fixture clock `2026-01-01T00:00:00+00:00`; replace the source times and future expiry when invoking a live node. All listed fields are required, and unknown fields reject.

| Shared field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `source_id` | string / — | Source identity. | Required; 1–128 characters. |
| `source_time` | date-time string / UTC offset | Time of source observation. | Required; offset-aware; no older than `max_input_age_ms` or more than 1 s in the future. |
| `sequence` | integer / — | Source sequence. | Required; at least 0. |
| `frame_id` | string / — | Coordinate frame. | Required; 1–128 characters; no implicit conversion. |

## `grounded_goal@v0.2` schema

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `goal_id` | string / — | Goal identity. | Required; 1–128 characters. |
| `target_id` | string / — | Target identity. | Required; 1–128 characters. |
| `confidence` | number / fraction | Model confidence. | Required; 0–1 inclusive. |
| `expires_at` | date-time string / UTC offset | Goal expiry. | Required; offset-aware and later than validation time. |
| `model_version` | string / — | Producing model version. | Required; 1–128 characters. |

A valid `grounded_goal@v0.2` payload, including the shared attribution fields, is:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "goal_id": "goal-1",
  "target_id": "arm-1",
  "confidence": 0.8,
  "expires_at": "2026-01-01T00:00:02+00:00",
  "model_version": "fixture-v1"
}
```

## `motion_proposal@v0.2` schema

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `proposal_id` | string / — | Proposal identity. | Required; 1–128 characters. |
| `target_id` | string / — | Target identity. | Required; 1–128 characters. |
| `resource_id` | string / — | Proposed resource. | Required; 1–128 characters. |
| `horizon_ms` | integer / ms | Prediction horizon. | Required; 1–1000. |
| `delta_rad` | array of numbers / rad | Proposed joint deltas. | Required; 1–32 finite entries, each −0.25 to 0.25. |
| `expires_at` | date-time string / UTC offset | Proposal expiry. | Required; offset-aware and later than validation time. |
| `model_version` | string / — | Producing model version. | Required; 1–128 characters. |

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "proposal_id": "proposal-1",
  "target_id": "arm-1",
  "resource_id": "joint-1",
  "horizon_ms": 100,
  "delta_rad": [0.1],
  "expires_at": "2026-01-01T00:00:02+00:00",
  "model_version": "fixture-v1"
}
```

<a id="model-inference-values"></a><a id="doc-types-cognition-model-inference-values"></a>

## Model inference values

The executable schema authority for `model_request@v0.2`, `model_control@v0.2` and `model_result@v0.2` is root [`contract/foundation/schemas/node/`](../../../contract/foundation/schemas/node). [`node/cognition/model/model.py`](../../../ei/node/cognition/model/model.py) applies runtime validation, including bounded image and response handling; EI setup publishes the shared descriptors. These are `json_v1` / `application/json` objects for the [model node][doc:nodes.ei.cognition.model], independent of isolated policy/world payloads above. Unknown keys reject. No endpoint, model weights or backend-specific identity is embedded in these shared request types.

**Large model input.** [`model_input@v0.1`](../../../contract/foundation/schemas/node/model_input.v0.1.schema.json) is the separate `json_v1` / `application/json` request carrier, at most 4,194,304 encoded bytes. It requires `protocol:"model_input/1"`, the same request identity and role values, 1–32 `messages`, and `image_ref` (explicit null or a record with `source_node`, `source_time_ns`, `clock`, `sequence`, `frame_id`, `data_sha256`). Text content is nonempty, at most 1,048,576 characters per string; multipart content has 1–8 items with the same text/image shapes. The graph model adapter rejects inline images on this port: images must match the separately connected producer and exact sample/hash. Unknown fields reject, including extra image-reference fields. Timestamp/sequence are nonnegative integers, clock is `system|simulation|monotonic`, frame ID is 1–128 characters and the digest is 64 lowercase hexadecimal digits. This carrier does not alter `text_message@v0.1` or `model_request@v0.2`. Byte capacity is independent of the receiving model's token budget.

The following request fields describe `model_request@v0.2`.

| Request field | Type / unit | Purpose and validation |
| --- | --- | --- |
| `request_id` | string / — | Required ASCII `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`; correlation and retained duplicate identity. |
| `messages` | array / messages | Required 1–32 messages; total compact UTF-8 request JSON at most 512 KiB. |
| `messages[].role` | string / — | Required `system`, `user` or `assistant`. |
| `messages[].content` | string or array / — | Required nonempty text of at most 65,536 characters, or 1–8 typed content parts. |
| text part | object / — | Exactly `{type:"text",text:<nonempty string>}`; text at most 65,536 characters. |
| image part | object / — | Exactly `{type:"image_url",image_url:{url:<data URL>}}`; only inline base64 PNG/JPEG, valid base64 and matching file signature, decoded size 1–262,144 bytes. Image decoding/semantic validity remains backend admission. Remote URLs and file paths reject. |

`model_control@v0.2` contains only the required `request_id` with the same validation. Compiler uses it for `compile` and OpenAI for `cancel`. There are no missing-field defaults in request or control values.

| Result field | Type / unit | Purpose and absence behavior |
| --- | --- | --- |
| `request_id`, `run_id`, `revision` | string / — | Required request identity and exact owner run/revision fence. |
| `status` | string / — | Required `running`, `completed`, `incomplete`, `failed`, `cancelled` or `timeout`. |
| `model` | string / — | Required field, null before discovery when no alias is configured; parsed completion reports the exact selected alias. |
| `text` | string / — | Final content when a valid completion reply exists; absent on other paths. Not provider reasoning. |
| `finish_reason` | string / — | `stop` or `length` when completion reply exists; otherwise absent. Only nonblank text with `stop` is completed. |
| `usage` | object / tokens | When supplied in parsed results: `prompt_tokens`, `completion_tokens`, `total_tokens`, nonnegative integers; omitted backend counters default to zero. Absent before a parsed completion. |
| `elapsed_ms` | number / ms | Local monotonic duration after worker settlement; absent on initial running/immediate cancel snapshots. |
| `error_code` | string / — | On failure: `backend_unavailable`, `backend_http_error`, `invalid_response`, `request_too_large`, `response_too_large`, `model_unavailable` or `model_ambiguous`; otherwise absent. |
| `http_status` | integer / — | Backend status only on non-200 HTTP failure; otherwise absent. |

Result compact JSON is at most 65,536 bytes. No token count, transport acknowledgement, thinking toggle or generated text is physical observation or actuator authority. New incompatible fields or meanings require the owning type version to change.

<a id="ei-owner-and-mission-objects"></a>

## Mission graph event

The [`mission_event@v0.1` schema](../../../contract/foundation/schemas/node/mission_event.v0.1.schema.json) defines an EI-local, JSON-encoded record with `kind` and object `data`. The encoded limit is 262,144 bytes. The node group declares which current record kinds each port accepts and produces. [EI Mission][doc:nodes.ei.mission]

## EI owner and Mission objects

`gateway_endpoint@v0.2`, `discovery_result@v0.2`, `operation_result@v0.2`, `health_status@v0.2`, `mission_intent@v0.2`, `mission_lifecycle@v0.2` and `plan_state@v0.2` retain their existing catalog identities. Their canonical descriptors now live in the [payload catalog](../../../contract/foundation/schemas/node/payloads.json). Each is a JSON object using `json_v1`, `application/json`, version `0.2`, with a 65,536-byte encoded limit (65,561 bytes for `health_status`, allowing a maximum-size health update plus its fixed wrapper); unknown object properties are permitted at the envelope boundary. The envelope supplies no defaults, units, execution authority or new route. Receivers validate their domain fields using the owning [gateway][doc:nodes.ei.bridge], health monitor, [Mission queue][doc:nodes.ei.mission] or gated planner contract. Gateway configuration and Mission intent remain owner-injected, and planner graph execution remains unavailable. These envelopes are independent of the `ei.stage.*@v0.1` managed-runtime values.

<!-- doc-links:start -->
[doc:interfaces]: <../../api.md>
[doc:nodes.ei.bridge]: <../../specs/node/ei/composition.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model.md>
[doc:nodes.ei.mission]: <../../specs/node/ei/mission.md>
[doc:sdk.ei.library.direct-call-policies]: <../../specs/node/ei/cognition/policy.md#doc-sdk-ei-library-direct-call-policies>
[doc:sdk.ei.library.direct-call-prediction]: <../../specs/node/ei/cognition/world.md#doc-sdk-ei-library-direct-call-prediction>
[doc:types.cognition:zh]: <../../../docs_cn/api/type/cognition_cn.md>
<!-- doc-links:end -->
