# Direct-call prediction

[中文][doc:node.ei-cognition.world:zh] | [Cognition nodes][doc:node.ei-cognition] > Direct-call prediction

**Node declarations** [`predictor`](../../../../../ei/node/cognition/world/predictor.py)

<a id="direct-predictor"></a><a id="direct-call-prediction"></a><a id="doc-sdk-ei-library-direct-call-prediction"></a>

`ei.cognition.world.predictor@v0.2` accepts `candidate`: `motion_proposal@v0.2` and emits `prediction@v0.2`. It is a deterministic shadow baseline available for direct one-node invocation only; graph validation rejects it with `isolated_node_only`.

<a id="predictor-prediction-payload-and-behavior"></a><a id="prediction-payload-and-behavior"></a>

## Prediction payload and behavior

`prediction@v0.2` uses the shared attribution fields plus `target_id`, finite `predicted_value`, `unit:"rad"`, nonnegative `uncertainty_rad`, and `shadow_mode:true`. It never replaces measured EOS state or issues an actuator command. `shadow_mode` defaults to true and must stay true. `max_input_age_ms` defaults to 5000 (1–60000), and `frame_id` constrains the input frame. Unknown settings, wrong types, stale or future source times, expired proposals, nonfinite values, and payloads over 65,536 bytes reject. The port declaration is optional; a direct caller chooses the `candidate` port and value. `read` returns the last prediction without invoking work; `health` includes generation and source time; `stop` closes input.

For example, the predictor accepts this candidate:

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

It emits a shadow prediction with the same source identity:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "target_id": "arm-1",
  "predicted_value": 0.1,
  "unit": "rad",
  "uncertainty_rad": 0.25,
  "shadow_mode": true
}
```

<a id="predictor-predictionv02-schema"></a><a id="predictionv02-schema"></a>

### `prediction@v0.2` schema

The executable descriptor is [`DATA_TYPES` in `node/node.py`](../../../../../ei/node/node.py). The shared attribution fields and every field below are required; unknown fields reject.

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `target_id` | string / — | Predicted target. | Required; 1–128 characters. |
| `predicted_value` | number / rad | Predicted value. | Required; finite. |
| `unit` | string / — | Value unit. | Required; exactly `rad`. |
| `uncertainty_rad` | number / rad | Prediction uncertainty. | Required; finite and at least 0. |
| `shadow_mode` | boolean / — | Marks non-actuating prediction. | Required; exactly `true`. |

> **Tip:** The candidate and prediction examples use the fixed [test fixture](../../../../../tests/ei/ei/test_isolated.py) time. Update timestamps and expiry before a live call to avoid stale-input rejection.

<a id="predictor-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-1"></a>
Invocation and timing follow the [common direct-call rules][doc:node.ei-cognition.policy].

## Registered settings

The tables come from the registered declarations. Every type uses the output port name `output`. The inherited `execution` object describes graph scheduling. The direct host rejects that key. The direct host validates `deadline_ms`, `max_output_bytes` and `max_rate_hz`; enforcement of those limits belongs to the policy handlers.

### `ei.cognition.world.predictor@v0.2`

<!-- ei-node:ei.cognition.world.predictor@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `shadow_mode` | boolean | `true` | false | — |

<!-- ei-node:ei.cognition.world.predictor@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-cognition.policy]: <policy.md>
[doc:node.ei-cognition.world:zh]: <../../../../../docs_cn/specs/node/ei/cognition/world_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
