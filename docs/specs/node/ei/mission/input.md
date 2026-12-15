# EI observation and activation inputs

[中文][doc:node.ei-bridge.input:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > EI observation and activation inputs

**Node declarations** [`arm_status`](../../../../../ei/node/cognition/input/arm_status.py), [`trigger`](../../../../../ei/node/mission/input/trigger/__init__.py)

Cognition admits arm observations. The Mission trigger admits operator activations and sends them to the EOS demo skill over the run-fenced owner interface.

<a id="bridge_input"></a><a id="bridge_input--bridge--input"></a><a id="bridge--input"></a><a id="bridge_input--arm-status"></a><a id="arm-status"></a><a id="bridge_input--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a>

## ei.cognition.input.arm_status@v0.2

Receives the arm monitor observation from EOS.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | required; `one` |
| Output | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | optional; `one` |

Observation carries run and revision, source, sequence, time, six joint names and positions or null, state, and reason; see the [manipulator type][doc:types.hardware.armmonitorstatev02] for the exact schema. It processes explicit input, without polling EOS; a disconnected node produces no observation.

<a id="bridge_input--trigger"></a><a id="trigger"></a><a id="bridge_input--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

## ei.mission.input.trigger@v0.2

Receives the activation event at the EI owner boundary.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | required; `one` |
| Output | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | optional; `one` |

The incoming event identifies the click. Its payload follows the [activation event contract][doc:types.button-activation].

## Configuration reference

**`ei.cognition.input.arm_status@v0.2`**

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.input.arm_status@v0.2:settings:end -->

**`ei.mission.input.trigger@v0.2`**

<!-- ei-node:ei.mission.input.trigger@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.mission.input.trigger@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.input:zh]: <../../../../../docs_cn/specs/node/ei/mission/input_cn.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.button-activation]: <../../../../api/type/descriptors.md#doc-types-button-activation>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
