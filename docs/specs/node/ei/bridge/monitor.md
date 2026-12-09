# EI bridge monitors

<a id="bridge_monitor"></a><a id="bridge_monitor--bridge--monitor"></a><a id="bridge--monitor"></a><a id="bridge_monitor--arm-status"></a><a id="bridge_monitor--eibridgemonitorarmstatusv02"></a><a id="eibridgemonitorarm_statusv02"></a>

## ei.bridge.monitor.arm_status@v0.2

Forwards explicitly supplied arm observations within EI; it neither polls EOS nor provides an EI→IsOS UI route.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | required; `one` |
| Output | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | optional; `one` |

<a id="bridge_monitor--health"></a><a id="health"></a><a id="bridge_monitor--eibridgemonitorhealthv02"></a><a id="eibridgemonitorhealthv02"></a>

## ei.bridge.monitor.health@v0.2

Turns health updates into read-only status.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `health` | `health_update@v0.2` | `in_process` / `event` | optional; `one` |
| Output | `status` | `health_status@v0.2` | `in_process` / `event` | optional; `one` |

Brief schema: `health_update@v0.2` currently require a JSON object only, `json_v1` / `application/json`, at most 65,536 bytes.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Receive and forward EI observations and events][doc:nodes.ei.bridge]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei/bridge</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Translate model answers and submit robot commands](command.md)
  - [EI bridge inputs](input.md)
  - [EI gateway link](link.md)
  - [EI bridge outputs](output.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge.md>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
