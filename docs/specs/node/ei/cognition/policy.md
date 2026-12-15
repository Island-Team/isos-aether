# Policy

[中文][doc:node.ei-cognition.policy:zh] | [Cognition nodes][doc:node.ei-cognition] | [`vla`](../../../../../ei/node/cognition/policy/vla.py), [System 1 Python](../../../../../ei/node/cognition/policy/system1_python.py), [System 1 native](../../../../../ei/node/cognition/policy/system1_native.py)

The built-in System 1 Python and native policy nodes turn a grounded goal into a motion proposal. The built-in VLA node grounds language and robot state against an image reference. All three require an injected verified model provider.

<a id="direct-policy"></a><a id="direct-call-policies"></a><a id="doc-sdk-ei-library-direct-call-policies"></a><a id="policy-vla-input-payload"></a><a id="vla-input-payload"></a><a id="policy-vlainputv02-schema"></a><a id="vla_inputv02-schema"></a><a id="policy-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing"></a>

## Ports

Use in-process direct invocation. Each node accepts an `input` value and exposes its latest typed result through direct read. Graph validation rejects all three types with `isolated_node_only`.

**`input`** on `system1_python`, input, direct-call argument, `grounded_goal@v0.2`\
Supplies a grounded goal to the verified Python policy.

**`input`** on `system1_native`, input, direct-call argument, `grounded_goal@v0.2`\
Supplies the same goal through the verified native policy carrier.

**`input`** on `vla`, input, direct-call argument, `vla_input@v0.2`\
Supplies image reference metadata, an instruction and robot state.

**`output`** on `system1_python`, output, direct read, `motion_proposal@v0.2`\
Returns the validated Python policy proposal.

**`output`** on `system1_native`, output, direct read, `motion_proposal@v0.2`\
Returns the validated native policy proposal.

**`output`** on `vla`, output, direct read, `grounded_goal@v0.2`\
Returns the validated grounded goal.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`input`** on `system1_python`, `grounded_goal@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
goal_id: "goal-1"
target_id: "arm-1"
confidence: 0.8
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`input`** on `system1_native`, `grounded_goal@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
goal_id: "goal-1"
target_id: "arm-1"
confidence: 0.8
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`input`** on `vla`, `vla_input@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
image {
  resource_id: "camera-frame-4"
  digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
  source_time: "2026-01-01T00:00:00+00:00"
  frame_id: "base_link"
  width_px: 640
  height_px: 480
  encoding: "jpeg"
  calibration_id: "camera-cal-1"
}
language {
  text: "point to cup"
  language: "en"
}
robot_state {
  source_time: "2026-01-01T00:00:00+00:00"
  frame_id: "base_link"
  joint_names: ["joint-1"]
  position_rad: [0.1]
  model_version: "robot-v1"
}
```

**`output`** on `system1_python`, `motion_proposal@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
proposal_id: "proposal-1"
target_id: "arm-1"
resource_id: "joint-1"
horizon_ms: 100
delta_rad: [0.1]
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`output`** on `system1_native`, `motion_proposal@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
proposal_id: "proposal-1"
target_id: "arm-1"
resource_id: "joint-1"
horizon_ms: 100
delta_rad: [0.1]
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

**`output`** on `vla`, `grounded_goal@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
goal_id: "goal-1"
target_id: "arm-1"
confidence: 0.8
expires_at: "2026-01-01T00:00:02+00:00"
model_version: "fixture-v1"
```

### VLA input fields

The shared attribution fields and every field below are required. Nested objects reject unknown fields. The validator checks image reference metadata and digest syntax. Image bytes and calibration evidence belong to the producer.

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `image.resource_id` | string / — | Image reference. | Required; 1–128 characters. |
| `image.digest` | string / — | Declared image SHA-256. | Required; 64 lowercase hexadecimal characters. |
| `image.source_time` | date-time string / UTC offset | Image capture time. | Required; fresh within `max_input_age_ms`, at most 1 s ahead. |
| `image.frame_id` | string / — | Image frame. | Required; 1–128 characters; equals outer `frame_id`. |
| `image.width_px`, `image.height_px` | integer / px | Image dimensions. | Required; each 1–8192. |
| `image.encoding` | string / — | Image encoding. | Required; `jpeg` or `rgb8`. |
| `image.calibration_id` | string / — | Declared calibration. | Required; 1–128 characters. |
| `language.text` | string / — | Instruction. | Required; 1–4096 characters. |
| `language.language` | string / — | Language identifier. | Required; 2–16 characters. |
| `robot_state.source_time` | date-time string / UTC offset | Joint sample time. | Required; fresh within `max_input_age_ms`, at most 1 s ahead. |
| `robot_state.frame_id` | string / — | Joint frame. | Required; 1–128 characters; equals outer `frame_id`. |
| `robot_state.joint_names` | array of strings / — | Joint order. | Required; 1–64 unique names, each 1–128 characters. |
| `robot_state.position_rad` | array of numbers / rad | Joint positions in matching order. | Required; same length as names, 1–64 finite values, each −12.57 to 12.57. |
| `robot_state.model_version` | string / — | Robot model version. | Required; 1–128 characters. |

Examples use the fixture clock. Update source time and expiry as applicable before a live call.

## Limits and safety

The model nodes require `model_resource_id`, a nonempty resource selector of at most 128 characters. A provider can be injected only with a matching resource ID, exact resource file, and SHA-256 digest; bytes are checked at construction and each input. Without a provider, `health` returns `unavailable` with reason `missing_model`, and `input` rejects. Python and native System 1 types share input, output, and rejection fixtures. `deadline_ms` defaults to 1000 (1–30000); a reply after it rejects. `max_output_bytes` defaults to 65,536 (1–65,536). `max_rate_hz` defaults to 20 (positive finite rate up to 100 Hz). `max_input_age_ms` defaults to 5000 (1–60000); `frame_id` constrains the input coordinate frame. Unknown settings, wrong types, nonfinite values, stale or future source times, expired goals or proposals, and oversized payloads reject. `read` returns the last typed output without invoking work; `health` includes generation and source time; `stop` closes input and confirms local quiescence.

These types accept in-process direct calls only, with no declared graph carrier or cross-core route. `IsolatedNode.input` validates the input object and `read` returns the latest output; the native policy fixture receives serialized JSON through the `isos_node_v1` C ABI. Calls are event driven, without a publication timer; `max_rate_hz` defaults to 20 Hz, up to 100 Hz, and excess calls reject. Common defaults are `deadline_ms=1000`, `max_output_bytes=65536`, and `max_input_age_ms=5000`; absent `frame_id` does not impose an additional fixed frame. Type-specific requirements and limits are stated above.

### Settings

**`ei.cognition.policy.system1_python@v0.2`**

<!-- ei-node:ei.cognition.policy.system1_python@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `model_resource_id` | string | — | true | — |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.policy.system1_python@v0.2:settings:end -->

**`ei.cognition.policy.system1_native@v0.2`**

<!-- ei-node:ei.cognition.policy.system1_native@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `model_resource_id` | string | — | true | — |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.policy.system1_native@v0.2:settings:end -->

**`ei.cognition.policy.vla@v0.2`**

<!-- ei-node:ei.cognition.policy.vla@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `model_resource_id` | string | — | true | — |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.policy.vla@v0.2:settings:end -->

## Links and verification

The [isolated node fixtures](../../../../../tests/ei/ei/test_isolated.py) exercise the shared input, output and rejection contracts. The native fixture exercises `isos_node_v1` input, output and Stop. Production package qualification and latency evidence require their own tests.

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-cognition.policy:zh]: <../../../../../docs_cn/specs/node/ei/cognition/policy_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
