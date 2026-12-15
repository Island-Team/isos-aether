# Monitor

[中文][doc:node.ei-bridge.monitor:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] | [`arm_status`](../../../../../ei/node/cognition/monitor/arm_status.py), [`health`](../../../../../ei/node/cognition/monitor/health.py)

The built-in `ei.cognition.monitor.arm_status@v0.2` forwards explicitly supplied arm samples within EI. `ei.cognition.monitor.health@v0.2` wraps backend health updates as read-only status.

<a id="bridge_monitor"></a><a id="bridge_monitor--bridge--monitor"></a><a id="bridge--monitor"></a><a id="bridge_monitor--arm-status"></a><a id="bridge_monitor--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a><a id="bridge_monitor--health"></a><a id="health"></a><a id="bridge_monitor--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

## Ports

Both nodes use in-process events. Outputs follow corresponding inputs. The arm monitor has no direct UI route or EOS polling loop.

**`observation`** on `arm_status`, input, required connection, `arm_monitor_state@v0.2`\
Receives one arm observation.

**`health`** on `health`, input, optional connection, `health_update@v0.2`\
Receives a backend health record.

**`observation`** on `arm_status`, output, optional connection, `arm_monitor_state@v0.2`\
Forwards the supplied arm observation unchanged.

**`status`** on `health`, output, optional connection, `health_status@v0.2`\
Publishes a read-only status with the supplied record under `detail`.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`observation`** on `arm_status`, `arm_monitor_state@v0.2`. [EOS arm observation contract][doc:types.hardware.armmonitorstatev02]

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

**`health`** on `health`, `health_update@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

**`observation`** on `arm_status`, `arm_monitor_state@v0.2`. [EOS arm observation contract][doc:types.hardware.armmonitorstatev02]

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

**`status`** on `health`, `health_status@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
health: "ok"
detail {
  owner: "eos"
  run_id: "run-1"
  source_time: "2026-12-15T09:00:00+08:00"
}
```

## Limits and safety

Stop fences publication and clears local retained health state.

**`observation` input**. The registered arm observation contract defines sample timing, state and unavailable positions.

**`health` input**. The JSON object has a 65,536-byte encoded ceiling.

**`observation` output**. A disconnected input produces no update.

**`status` output**. The registered status descriptor bounds the encoded wrapper independently.

### Settings

**`ei.cognition.monitor.arm_status@v0.2`**

<!-- ei-node:ei.cognition.monitor.arm_status@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.monitor.arm_status@v0.2:settings:end -->

**`ei.cognition.monitor.health@v0.2`**

<!-- ei-node:ei.cognition.monitor.health@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.monitor.health@v0.2:settings:end -->

## Links and verification

Verify health update and status shapes in the payload catalog above.

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor:zh]: <../../../../../docs_cn/specs/node/ei/cognition/monitor_cn.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
