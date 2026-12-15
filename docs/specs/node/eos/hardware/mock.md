# Mock hardware

[中文][doc:node.eos-hardware.mock:zh] | [Control and observe the mock arm][doc:nodes.eos.hardware] | [arm](../../../../../crates/eos-builtin-nodes/hardware/mock/arm.rs), [arm_observer](../../../../../crates/eos-builtin-nodes/hardware/mock/arm_observer.rs), [camera](../../../../../crates/eos-builtin-nodes/hardware/mock/camera.rs)

The `mock-arm` adapter takes six joint targets through `eos.hardware.mock.arm@v0.2`. The separate `eos.hardware.mock.arm_observer@v0.2` reads the arm sampler independently. The Rust direct-call node `eos.hardware.mock.camera@v0.2` produces a fixed RGB8 fixture.

<a id="hardware_mock"></a><a id="hardware_mock--hardwaremock-group"></a><a id="hardwaremock-group"></a><a id="doc-nodes-eos-hardware-hardwaremock-group"></a><a id="hardware_mock--arm"></a><a id="arm"></a><a id="hardware_mock--eos-mock-arm-hardware-boundary"></a><a id="eos-mock-arm-hardware-boundary"></a><a id="doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary"></a><a id="hardware_mock--arm-observer"></a><a id="arm-observer"></a><a id="hardware_mock--eoshardwaremockarmobserverv02"></a><a id="hardware_mock--node-behavior"></a><a id="node-behavior"></a><a id="hardware_mock--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a><a id="eoshardwaremockarm_observerv02"></a>

## Ports

The arm and observer use in-process JSON events. Dispatcher sends admitted commands to the arm, while observation proceeds independently. Camera port declarations describe direct-call arguments and return values.

**`command`** on `arm`, input, requires Dispatcher connection, `joint_position_command@v0.2`\
Accepts ordered, named absolute targets using `isos/joint_position_command@v0.2/1.0`.

**`sample`** on `camera`, input, no graph connection, `sample_request@v0.2`\
Supplies the sample clock and frame for a direct call.

**`observation`** on `arm`, output, sampling requires no downstream connection, `arm_monitor_state@v0.2`\
Publishes the arm's run-scoped samples.

**`observation`** on `arm_observer`, output, sampling requires no downstream connection, `arm_monitor_state@v0.2`\
Independently reads the same sampler. The observer has no graph input.

**`frame`** on `camera`, output, declaration-only, `image_frame@v0.2`\
Returns a fixed 2×2 RGB8 frame per successful call.

## Types

The examples use illustrative protobuf text notation. Each registered datatype defines its JSON v1 encoding. The `null` in each arm sample represents a required nullable JSON field.

**`command`** on `arm`, [`joint_position_command@v0.2`][doc:types.hardware.jointpositioncommandv02].

```textproto
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
position_rad: [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
```

**`sample`** on `camera`, [`sample_request@v0.2`][doc:types.hardware.camera].

```textproto
source_time_ns: 1000000000
clock: "monotonic"
sequence: 7
frame_id: "camera_optical"
```

**`observation`** on `arm`, [`arm_monitor_state@v0.2`][doc:types.hardware.armmonitorstatev02].

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

**`observation`** on `arm_observer`, [`arm_monitor_state@v0.2`][doc:types.hardware.armmonitorstatev02].

```textproto
run_id: "run_1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
source_node: "eos/hardware/mock/arm_observer"
sequence: 1
sampled_at_monotonic_ns: 1000000000
joint_names: ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"]
joint_positions_rad: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
state: "ready"
reason_code: null
```

**`frame`** on `camera`, [`image_frame@v0.2`][doc:types.hardware.imageframev02].

```textproto
sample {
  source_time_ns: 1000000000
  clock: "monotonic"
  sequence: 7
  frame_id: "camera_optical"
}
width_px: 2
height_px: 2
encoding: "rgb8"
data: "AAECAwQFBgcICQoL"
```

<a id="sampling-settings-and-health"></a><a id="carrier-and-default-configuration"></a>

## Limits and safety

The arm starts each run at six zero positions. Stop closes movement admission before stopping the part and worker, and observations report `stopped`. Camera Stop closes local direct-call input.

**`command`** on `arm`. Dispatcher checks the active run and command. The worker rechecks the admission token, names, count, finite values, health and limits at the write boundary. The configured position limit is capped at 3.14 rad. Identical command IDs do not execute twice. Reusing an ID with a changed payload rejects, and uncertain release is never retried automatically. The mock sets absolute positions instantly. A demo skill can compute an increment and convert it to a standard absolute target. Direct standard commands need no button activation.

**`sample`** on `camera`. The frame must match the configured frame. A `monotonic` source timestamp must advance and be neither future-dated nor older than one second.

**`observation`** on `arm`. The arm samples immediately after each admitted movement. Samples beyond the freshness timeout are `stale` and nonfinite or out-of-bounds samples are `degraded`. Both states block movement until a fresh valid sample restores `ready`. Only `ready` samples carry positions.

**`observation`** on `arm_observer`. Cadence and health follow the arm sampler.

**`frame`** on `camera`. Frames are produced on demand. Graph setup rejects the camera with `isolated_node_graph_runtime_unavailable`.

The `mock-arm` adapter declares six ordered joints and the `joint_positions` capability. It accepts `sample_interval_ms` (1–1000 ms, default 10 ms) and `freshness_timeout_ms` (2–5000 ms, default 50 ms, at least twice the sample interval). The default interval is 100 Hz. The observer has no settings. The camera requires `frame_id`, with no default, using 1–128 ASCII letters, digits, underscores, hyphens or periods. Unknown settings are rejected. The former `delta` input and mock-specific delta payload are rejected. The adapter supports instantaneous position control and has no velocity port, speed setting or trajectory guarantee.

## Links and verification

Verify command admission, cached reads and direct-call lifecycle at their owning interfaces. [Control API][doc:interfaces.server.eos.eos-demo-arm-activation], [status pool][doc:nodes.eos.hardware.hardware-status-pool], [observation API][doc:interfaces.server.eos.eos-mock-arm-observation], [direct-call library][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:node.eos-hardware.mock:zh]: <../../../../../docs_cn/specs/node/eos/hardware/mock_cn.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:nodes.eos.hardware.hardware-status-pool]: <status.md#doc-nodes-eos-hardware-hardware-status-pool>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.camera]: <../../../../api/type/hardware/camera.md>
[doc:types.hardware.imageframev02]: <../../../../api/type/hardware/camera.md#doc-types-hardware-imageframev02>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
