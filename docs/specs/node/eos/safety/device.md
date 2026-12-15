# Device safety

[中文][doc:node.eos-safety.device:zh] | [System architecture][doc:system.overview] | [guard](../../../../../crates/eos-builtin-nodes/safety/device/guard.rs), [estop](../../../../../crates/eos-builtin-nodes/safety/device/estop.rs), [direct](../../../../../crates/eos-builtin-nodes/direct.rs)

The Rust direct-call library provides `eos.safety.device.guard@v0.2` to check measured joint state and `eos.safety.device.estop@v0.2` to delegate Stop to an injected service.

<a id="doc-nodes-eos-safety"></a>

## Ports

The ports are static graph declarations. Callers submit values and receive typed results through on-demand direct calls.

**`state`**, input, no graph connection, `joint_state@v0.2`\
Submits measured joints to the guard.

**`stop`**, input, no graph connection, `stop_request@v0.2`\
Requests Stop for the active run through estop.

**`status`**, output, declaration-only, `device_status@v0.2`\
Returns the guard's evaluation of the sample.

**`latch`**, output, declaration-only, `stop_latch@v0.2`\
Returns the latch result backed by the Stop service proof.

## Types

The examples use illustrative protobuf text notation. Each registered datatype defines its JSON v1 encoding. The EOS payloads require every shown field, accept finite numbers and reject unknown fields.

**`state`**, [`joint_state@v0.2`][doc:types.hardware.jointstatev02].

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "arm_base"
}
joint_names: ["shoulder", "elbow"]
position_rad: [0.1, -0.2]
velocity_rad_s: [0.0, 0.0]
```

**`stop`**, [stop_request@v0.2](../../../../../contract/foundation/schemas/node/stop_request.v0.2.schema.json).

```textproto
run_id: "run-001"
reason: "operator_stop"
source_time_ns: 1000000000
```

**`status`**, [device_status@v0.2](../../../../../contract/foundation/schemas/node/device_status.v0.2.schema.json).

```textproto
run_id: "run-001"
source_time_ns: 1000000000
frame_id: "arm_base"
source_sequence: 7
state: "inhibited"
reason: "joint_limit"
```

**`latch`**, [stop_latch@v0.2](../../../../../contract/foundation/schemas/node/stop_latch.v0.2.schema.json).

```textproto
run_id: "run-001"
latched: true
proof_ref: "stop-proof-001"
```

Identities and the Stop request reason are nonempty strings of at most 128 characters. `source_time_ns` and `source_sequence` are nonnegative integers, and time is in ns. The status contract accepts `ready`, `degraded` and `inhibited` and requires `reason` as a string of at most 64 characters or explicit JSON null.

<a id="direct-only-device-safety"></a>

## Limits and safety

Graph setup rejects these nodes with `isolated_node_graph_runtime_unavailable`. The nodes have no periodic rate. Local Stop closes input. Confirmed run Stop requires a proof from the injected run-bound service.

**`state`**. The frame must match `frame_id`, the `monotonic` source timestamp must advance, and joint vectors must have matching lengths. Future samples and samples older than one second are rejected.

**`stop`**. The request must match the active run and be neither future-dated nor more than one second old. The first successful latch closes further requests.

**`status`**. An absolute position above 3.14 rad yields `inhibited`. Other valid samples yield `ready`.

**`latch`**. A service error or invalid proof yields no result. Local Stop leaves the latch in place.

The guard requires a string `frame_id` setting. Estop has no settings.

## Links and verification

Verify direct calls, time validation and Stop in the library contract. [EOS direct-call library][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-safety.device:zh]: <../../../../../docs_cn/specs/node/eos/safety/device_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
[doc:types.hardware.jointstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointstatev02>
<!-- doc-links:end -->
