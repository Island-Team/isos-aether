# Direct-call policies

[中文][doc:node.ei-cognition.policy:zh] | [Cognition nodes][doc:node.ei-cognition] > Direct-call policies

**Node declarations** [`vla`](../../../../../ei/node/cognition/policy/vla.py)

<a id="direct-policy"></a><a id="direct-call-policies"></a><a id="doc-sdk-ei-library-direct-call-policies"></a>

These direct-call nodes have no graph route. `ei-config catalog` describes them, but graph validation rejects an instance with `isolated_node_only`. They do not invoke an actuator.

| Node type | Input port and type | Output type | Availability |
| --- | --- | --- | --- |
| `ei.cognition.policy.system1_python@v0.2` | `input`: `grounded_goal@v0.2` | `motion_proposal@v0.2` | Verified model provider required. |
| `ei.cognition.policy.system1_native@v0.2` | `input`: `grounded_goal@v0.2` | `motion_proposal@v0.2` | Verified model provider required; the `isos_node_v1` native fixture exercises input, output, and Stop, but does not qualify an installed package or establish a latency bound. |
| `ei.cognition.policy.vla@v0.2` | `input`: `vla_input@v0.2` | `grounded_goal@v0.2` | Verified model provider required. |

The model nodes require `model_resource_id`, a nonempty resource selector of at most 128 characters. A provider can be injected only with a matching resource ID, exact resource file, and SHA-256 digest; bytes are checked at construction and each input. Without a provider, `health` returns `unavailable` with reason `missing_model`, and `input` rejects. Python and native System 1 types share input, output, and rejection fixtures. `deadline_ms` defaults to 1000 (1–30000); a reply after it rejects. `max_output_bytes` defaults to 65,536 (1–65,536). `max_rate_hz` defaults to 20 (positive finite rate up to 100 Hz). `max_input_age_ms` defaults to 5000 (1–60000); `frame_id` constrains the input coordinate frame. Unknown settings, wrong types, nonfinite values, stale or future source times, expired goals or proposals, and oversized payloads reject. `read` returns the last typed output without invoking work; `health` includes generation and source time; `stop` closes input and confirms local quiescence.

<a id="policy-vla-input-payload"></a><a id="vla-input-payload"></a>

## VLA input payload

`vla_input@v0.2` uses the shared attribution fields and requires `image`, `language`, and `robot_state` objects. `image` carries resource ID, SHA-256 digest, source time, frame, width and height of 1–8192 pixels, `jpeg` or `rgb8` encoding, and calibration ID. `language` carries `text` (1–4096 characters) and `language` (2–16 characters); the same two fields define `language_instruction@v0.2`. `robot_state` carries source time, frame, 1–64 unique joint names, equally many finite `position_rad` values within ±12.57, and model version. Image and robot times must each be fresh, and their frames must match the outer frame. Image bytes are not embedded: the direct validator checks reference metadata and digest syntax but does not fetch the bytes or verify their digest or calibration.

<a id="policy-vlainputv02-schema"></a><a id="vla_inputv02-schema"></a>

### `vla_input@v0.2` schema

The authoritative executable descriptor is [`DATA_TYPES` in `node/node.py`](../../../../../ei/node/node.py). The outer object also requires the shared attribution fields. Every field below is required; nested objects reject additional fields.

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

This [fixture input](../../../../../tests/ei/ei/test_isolated.py) is valid at the fixture time `2026-01-01T00:00:00+00:00`:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "image": {
    "resource_id": "camera-frame-4",
    "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "source_time": "2026-01-01T00:00:00+00:00",
    "frame_id": "base_link",
    "width_px": 640,
    "height_px": 480,
    "encoding": "jpeg",
    "calibration_id": "camera-cal-1"
  },
  "language": {
    "text": "point to cup",
    "language": "en"
  },
  "robot_state": {
    "source_time": "2026-01-01T00:00:00+00:00",
    "frame_id": "base_link",
    "joint_names": ["joint-1"],
    "position_rad": [0.1],
    "model_version": "robot-v1"
  }
}
```

`language_instruction@v0.2` is a separate attributed data type with the shared fields plus required `text` and `language` fields and the same bounds shown above.

The separate `language_instruction@v0.2` data type has this valid example at the fixture clock:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "text": "point to cup",
  "language": "en"
}
```

<a id="policy-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing"></a>

## Invocation carrier and timing

These types accept in-process direct calls only, with no declared graph carrier or cross-core route. `IsolatedNode.input` validates the input object and `read` returns the latest output; the native policy fixture receives serialized JSON through the `isos_node_v1` C ABI. Calls are event driven, without a publication timer; `max_rate_hz` defaults to 20 Hz, up to 100 Hz, and excess calls reject. Common defaults are `deadline_ms=1000`, `max_output_bytes=65536`, and `max_input_age_ms=5000`; absent `frame_id` does not impose an additional fixed frame. Type-specific requirements and limits are stated above.

## Registered settings

The tables come from the registered declarations. Every type uses the output port name `output`. The inherited `execution` object describes graph scheduling. The direct host rejects that key.

### `ei.cognition.policy.system1_python@v0.2`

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

### `ei.cognition.policy.system1_native@v0.2`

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

### `ei.cognition.policy.vla@v0.2`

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

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-cognition.policy:zh]: <../../../../../docs_cn/specs/node/ei/cognition/policy_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
