# World

[中文][doc:node.ei-cognition.world:zh] | [Cognition nodes][doc:node.ei-cognition] | [`predictor`](../../../../../ei/node/cognition/world/predictor.py)

The built-in `ei.cognition.world.predictor@v0.2` produces a deterministic shadow prediction from a candidate motion proposal.

<a id="direct-predictor"></a><a id="direct-call-prediction"></a><a id="doc-sdk-ei-library-direct-call-prediction"></a><a id="predictor-prediction-payload-and-behavior"></a><a id="prediction-payload-and-behavior"></a><a id="predictor-predictionv02-schema"></a><a id="predictionv02-schema"></a><a id="predictor-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-1"></a>

## Ports

Use in-process direct invocation. The caller supplies `candidate` and reads the latest `output`. Graph validation rejects this node with `isolated_node_only`.

**`candidate`**, input, direct-call argument, `motion_proposal@v0.2`\
Supplies the proposed motion and source attribution.

**`output`**, output, direct read, `prediction@v0.2`\
Reports the first proposed joint delta in radians with uncertainty of 0.25 rad.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`candidate`**, `motion_proposal@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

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

**`output`**, `prediction@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
target_id: "arm-1"
predicted_value: 0.1
unit: "rad"
uncertainty_rad: 0.25
shadow_mode: true
```

Examples use the fixture clock. Update source time and expiry as applicable before a live call.

## Limits and safety

Stop closes input and confirms local quiescence. Health includes generation and source time.

**`candidate`**. The host rejects unknown settings, wrong types, stale or future source times, expired proposals and invalid values. The declared frame, when configured, must match.

**`output`**. Prediction preserves the source attribution and target ID. It contains finite `predicted_value` in radians, nonnegative `uncertainty_rad` and `shadow_mode: true`. The direct payload ceiling is 65,536 bytes. Measured EOS state and actuator authority remain with EOS.

Shadow mode is required. The direct host validates the deadline, output budget and call-rate settings. The `execution` field describes graph scheduling and the direct host rejects it.

### Settings

**`ei.cognition.world.predictor@v0.2`**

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

## Links and verification

Check the fixture inputs, output and Stop behavior in the [isolated node tests](../../../../../tests/ei/ei/test_isolated.py). [Direct-call rules][doc:node.ei-cognition.policy]

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-cognition.policy]: <policy.md>
[doc:node.ei-cognition.world:zh]: <../../../../../docs_cn/specs/node/ei/cognition/world_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
