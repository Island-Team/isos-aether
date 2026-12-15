# EI bridge monitors

[中文][doc:node.ei-bridge.monitor:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > EI bridge monitors

**Node declarations** [`arm_status`](../../../../../ei/node/cognition/monitor/arm_status.py), [`health`](../../../../../ei/node/cognition/monitor/health.py)

EI Bridge monitors expose arm observations and health status through read-only interfaces. Use the monitor that matches the observation or status the consumer needs.

<a id="bridge_monitor"></a><a id="bridge_monitor--bridge--monitor"></a><a id="bridge--monitor"></a><a id="bridge_monitor--arm-status"></a><a id="bridge_monitor--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a>

## ei.cognition.monitor.arm_status@v0.2

Forwards explicitly supplied arm observations within EI; it neither polls EOS nor provides an EI→IsOS UI route.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | required; `one` |
| Output | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | optional; `one` |

<a id="bridge_monitor--health"></a><a id="health"></a><a id="bridge_monitor--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

## ei.cognition.monitor.health@v0.2

Turns health updates into read-only status.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `health` | `health_update@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `status` | `health_status@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `health_update@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

## Configuration reference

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

<!-- doc-links:start -->
[doc:node.ei-bridge.monitor:zh]: <../../../../../docs_cn/specs/node/ei/cognition/monitor_cn.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
