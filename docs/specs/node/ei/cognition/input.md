# Input

[中文][doc:node.ei-cognition.input:zh] | [EI Cognition][doc:node.ei-cognition] | [`arm_status`](../../../../../ei/node/cognition/input/arm_status.py)

The built-in `ei.cognition.input.arm_status@v0.2` forwards read-only six-joint arm observations to the EI monitor.

## Ports

In-process events use the `ei/arm-monitor-local/1` contract. Each output follows an incoming sample.

**`observation`** on `arm_status`, input, required connection, `arm_monitor_state@v0.2`\
Receives an arm monitor sample from EOS.

**`observation`** on `arm_status`, output, optional connection, `arm_monitor_state@v0.2`\
Forwards the received sample unchanged.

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

## Limits and safety

Stop closes delivery for the ended run.

**`observation` input**. Samples carry source identity and monotonic sample time. Unavailable joint positions are represented by explicit null.

**`observation` output**. The node forwards explicit input. A disconnected input produces no sample.

### Settings

**`ei.cognition.input.arm_status@v0.2`**

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:end -->

## Links and verification

Compare the declared forwarding route with the receiving monitor. [EI Monitor][doc:node.ei-bridge.monitor]

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor]: <monitor.md>
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-cognition.input:zh]: <../../../../../docs_cn/specs/node/ei/cognition/input_cn.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
