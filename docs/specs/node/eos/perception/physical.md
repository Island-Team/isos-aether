<a id="doc-nodes-eos-perception"></a>

# Physical features

[中文][doc:node.eos-perception.physical:zh] | [System architecture][doc:system.overview] > Physical features

**Node declarations** [`features`](../../../../../crates/eos-builtin-nodes/perception/physical/features.rs)

Derive physical events from caller-supplied joint samples.

These nodes execute on demand through the Rust library and declare no periodic rate. Graph setup rejects these types with `isolated_node_graph_runtime_unavailable`. [Direct-call carrier, timing and Stop][doc:sdk.eos.library.isolated-eos-node-library]

Input `state` carries `joint_state@v0.2`; output `event` carries `physical_event@v0.2`.

<a id="direct-only-physical-features"></a>

`eos.perception.physical.features@v0.2` requires `frame_id` and input `joint_state@v0.2`. Input has required `sample`; `sample.clock` must be `monotonic`, and joint-name, position, and velocity vector lengths must match. Output `physical_event@v0.2` requires `run_id`, `source_time_ns`, `frame_id`, `source_sequence`, `event:joint_limit_proximity`, `state` (`detected`, `clear`, or `unknown`), `provenance:input_joint_state`, and `rule_version:1`. Any absolute joint position ≥3.0 rad yields `detected`; otherwise `clear`. The handler does not attest physical measurement.

## Output schema: `physical_event@v0.2`

All fields are required; additional fields reject. The [registry schema](../../../../../contract/foundation/schemas/node/payloads.json) is authoritative.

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

<!-- doc-links:start -->
[doc:node.eos-perception.physical:zh]: <../../../../../docs_cn/specs/node/eos/perception/physical_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
