# Physical

[中文][doc:node.eos-perception.physical:zh] | [System architecture][doc:system.overview] | [`features`](../../../../../crates/eos-builtin-nodes/perception/physical/features.rs)

The built-in Rust node `eos.perception.physical.features@v0.2` derives a joint-limit proximity event from a caller-supplied joint sample.

## Ports

<a id="doc-nodes-eos-perception"></a><a id="direct-only-physical-features"></a>

The caller exchanges values through the Rust library. Catalog ports use `none` / `declaration`.

**`state`**, input, required for the call, declaration-only, `joint_state@v0.2`\
Evaluate one joint sample.

**`event`**, output, direct reply, declaration-only, `physical_event@v0.2`\
Return the proximity classification with its source metadata.

## Types

The linked contract owns JSON v1 encoding. Examples show values in protobuf text notation.

**`state`**, `joint_state@v0.2`, Shared [joint state][doc:types.hardware.jointstatev02]

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "arm_base"
}
joint_names: ["joint_1"]
position_rad: [3.0]
velocity_rad_s: [0.0]
```

**`event`**, `physical_event@v0.2`, [Registered payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

| Field | Type and constraint |
| --- | --- |
| `run_id`, `frame_id` | Nonempty strings, at most 128 characters each. |
| `source_time_ns` | Nonnegative integer nanoseconds. |
| `source_sequence` | Nonnegative integer. |
| `event` | Constant `joint_limit_proximity`. |
| `state` | `detected`, `clear`, or `unknown`. |
| `provenance` | Constant `input_joint_state`. |
| `rule_version` | Constant string `1`. |

```textproto
run_id: "run-001"
source_time_ns: 1000000000
frame_id: "arm_base"
source_sequence: 7
event: "joint_limit_proximity"
state: "detected"
provenance: "input_joint_state"
rule_version: "1"
```

## Limits and safety

The node runs on demand. Graph setup rejects it with `isolated_node_graph_runtime_unavailable`. Local Stop confirms quiescence and rejects later input.

**`state`**. The sample must use a monotonic clock and match the configured frame. Future timestamps, age greater than one second, a non-advancing timestamp, or mismatched vector lengths reject the call.

**`event`**. A joint position with magnitude at least 3.0 rad yields `detected`. Otherwise the node yields `clear`. The event describes the supplied sample. Physical measurement and actuator admission require their respective owner checks.

The node requires a `frame_id` string. The rule version is `1`.

## Links and verification

Check the declaration and shared [direct-call validation](../../../../../crates/eos-builtin-nodes/direct.rs). [Rust direct-call library][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-perception.physical:zh]: <../../../../../docs_cn/specs/node/eos/perception/physical_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
