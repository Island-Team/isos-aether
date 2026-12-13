# Mock hardware nodes

[中文][doc:node.eos-hardware.mock:zh] | [Control and observe the mock arm][doc:nodes.eos.hardware] > Mock hardware nodes

**Node declarations** [`arm`](../../../../../crates/eos-builtin-nodes/hardware/mock/arm.rs), [`arm_observer`](../../../../../crates/eos-builtin-nodes/hardware/mock/arm_observer.rs), [`camera`](../../../../../crates/eos-builtin-nodes/hardware/mock/camera.rs)

The mock arm exposes separate paths for control and observation. It accepts joint targets, while its observer reads an independent arm sampler.

<a id="hardware_mock"></a><a id="hardware_mock--hardwaremock-group"></a><a id="hardwaremock-group"></a><a id="doc-nodes-eos-hardware-hardwaremock-group"></a><a id="hardware_mock--arm"></a><a id="arm"></a><a id="hardware_mock--eos-mock-arm-hardware-boundary"></a><a id="eos-mock-arm-hardware-boundary"></a><a id="doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary"></a>

## EOS mock arm hardware boundary

`eos.hardware.mock.arm@v0.2` is a six-joint Manipulator/Adapter. Its control port uses the same contract as the standard manipulator:

| Direction | Port | Exact type | Behavior |
| --- | --- | --- | --- |
| Input | `command` | `joint_position_command@v0.2` | Accepts absolute named joint targets through Dispatcher admission |
| Output | `observation` | `arm_monitor_state@v0.2` | Publishes run-scoped arm observations independently of control |

See the [standard joint-position command][doc:types.hardware.jointpositioncommandv02] for fields, units, validation, and a complete example. The input uses the standard `isos/joint_position_command@v0.2/1.0` port contract and command data class. The former `delta` input and mock-specific delta control payload are rejected.

The mock assigns absolute positions instantaneously; it models neither velocity nor trajectories. It does not advertise or accept `max_joint_speed_rad_s` and has no velocity control port. A manipulator requiring speed enforcement must use an adapter that implements that capability.

The `mock-arm` adapter declares six ordered joints, `joint_positions` capability, health timing, and movement limits. It starts at zero for each run; setting a target does not accumulate it. Dispatcher validates the active run and admission; the worker checks the admission token, joint names and count, finite values, health, and position limits again at its write boundary. Repeated command IDs do not execute twice; changed payloads under the same ID reject. An uncertain release is not retried automatically.

The demo skill may compute a small increment internally from current state, but it converts that result to a standard absolute target before the control port. Direct standard commands do not require a button activation first. Stop closes admission before stopping the part and worker. Sampling retains its existing observation contract; see the [status pool][doc:nodes.eos.hardware.hardware-status-pool] and [EOS control API][doc:interfaces.server.eos.eos-demo-arm-activation].

<a id="hardware_mock--arm-observer"></a><a id="arm-observer"></a><a id="hardware_mock--eoshardwaremockarmobserverv02"></a><a id="eoshardwaremockarm_observerv02"></a>

## eos.hardware.mock.arm_observer@v0.2

<a id="hardware_mock--node-behavior"></a><a id="node-behavior"></a>
**Node behavior:** Reads the sole mock-arm sampler independently.

**Input:** No graph input.

**Output:** `observation`: `arm_monitor_state@v0.2`, in process.

<a id="hardware_mock--owner-and-lifecycle"></a><a id="owner-and-lifecycle"></a>
**Owner and lifecycle:** The observation source follows the active run; it cannot admit or move an actuator.

See [arm-monitor][doc:interfaces.server.eos.eos-mock-arm-observation].

<a id="sampling-settings-and-health"></a>

## Sampling, settings and health

The optional Advanced node settings default to:

```json
{
  "sample_interval_ms": 10,
  "freshness_timeout_ms": 50
}
```

`sample_interval_ms` accepts 1–1000 ms (10 ms is 100 Hz); `freshness_timeout_ms` accepts 2–5000 ms and must be at least twice the sampling interval. The mock samples and validates its six joints at that interval. Its initial sample is six zeros; each admitted movement samples immediately after updating the joints. A sample older than the configured freshness timeout is `stale`; a nonfinite or out-of-bounds joint sample is `degraded`. Both block movement until a fresh valid sample restores `ready`. Stop closes movement admission and reports `stopped`. Only a `ready` observation includes positions.

<a id="carrier-and-default-configuration"></a>
**Carrier and default configuration:** The arm command and observation ports use `in_process` and registered JSON payloads. `command` is command-class data; `observation` is observation-class data. The observer declares no settings or independent sampling frequency: it reads the arm sampler. Unknown settings reject. The configured position limit is capped at 3.14 rad; the instant-position mock advertises no speed or trajectory guarantee. Observation schema and non-ready omission rules are in [arm monitor state][doc:types.hardware.armmonitorstatev02].

## Direct-call mock camera

`eos.hardware.mock.camera@v0.2` produces a fixed 2×2 RGB8 fixture on each accepted direct call. Input `sample` carries `sample_request@v0.2` and output `frame` carries `image_frame@v0.2`. The caller must set `frame_id` to a 1–128 character string of ASCII letters, digits, underscores, hyphens or dots. There is no default. The request must match that frame and carry a strictly advancing source time on the monotonic clock, at most one second old. There is no periodic timer.

The node uses the Rust direct-call host. Graph setup rejects it with `isolated_node_graph_runtime_unavailable`. Stop closes local input. [Direct-call timing and lifecycle][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:node.eos-hardware.mock:zh]: <../../../../../docs_cn/specs/node/eos/hardware/mock_cn.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:nodes.eos.hardware.hardware-status-pool]: <status.md#doc-nodes-eos-hardware-hardware-status-pool>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
[doc:types.hardware.jointpositioncommandv02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
<!-- doc-links:end -->
