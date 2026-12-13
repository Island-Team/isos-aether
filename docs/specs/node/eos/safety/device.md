<a id="doc-nodes-eos-safety"></a>

# Device guard and emergency Stop

[中文][doc:node.eos-safety.device:zh] | [System architecture][doc:system.overview] > Device guard and emergency Stop

**Node declarations** [`guard`](../../../../../crates/eos-builtin-nodes/safety/device/guard.rs), [`estop`](../../../../../crates/eos-builtin-nodes/safety/device/estop.rs)

Check measured joint state and delegate Stop to an injected service.

These nodes execute on demand through the Rust library and declare no periodic rate. Graph setup rejects these types with `isolated_node_graph_runtime_unavailable`. [Direct-call carrier, timing and Stop][doc:sdk.eos.library.isolated-eos-node-library]

The guard requires string `frame_id` and maps `state` (`joint_state@v0.2`) to `status` (`device_status@v0.2`). The emergency Stop node has no settings and maps `stop` (`stop_request@v0.2`) to `latch` (`stop_latch@v0.2`).

The guard accepts samples whose frame matches `frame_id` and whose `monotonic` source timestamp strictly advances. The guard and emergency Stop reject timestamps in the future or more than one second old. Emergency Stop also requires the request to match the active run. After the first successful latch, the node rejects further requests. [Direct-call validation](../../../../../crates/eos-builtin-nodes/direct.rs)

<a id="direct-only-device-safety"></a>

`eos.safety.device.guard@v0.2` requires `frame_id` and input `joint_state@v0.2`; absolute joint position above 3.14 rad yields `inhibited`, otherwise `ready`. `device_status@v0.2` requires `run_id`, `source_time_ns`, `frame_id`, `source_sequence`, `state` (`ready`, `degraded`, or `inhibited`), and nullable `reason`. For `eos.safety.device.estop@v0.2`, `stop_request@v0.2` requires `run_id`, `reason`, and `source_time_ns`; `stop_latch@v0.2` returns `run_id`, `latched:true`, and a bounded `proof_ref` from the Stop service. The production owner must inject the run-bound Stop service. A service error gives no proof; local Stop cannot clear the latch.

## Payload schemas and valid examples

The [registry schemas](../../../../../contract/foundation/schemas/node/payloads.json) require all listed fields and reject additional fields. Numeric values must be finite.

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

<!-- doc-links:start -->
[doc:node.eos-safety.device:zh]: <../../../../../docs_cn/specs/node/eos/safety/device_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
<!-- doc-links:end -->
