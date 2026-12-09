# EI bridge inputs

<a id="bridge_input"></a><a id="bridge_input--bridge--input"></a><a id="bridge--input"></a><a id="bridge_input--arm-status"></a><a id="arm-status"></a><a id="bridge_input--eibridgeinputarmstatusv02"></a><a id="eibridgeinputarm_statusv02"></a>

## ei.bridge.input.arm_status@v0.2

Receives the arm monitor observation from EOS.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | required; `one` |
| Output | `observation` | `arm_monitor_state@v0.2` | `in_process` / `event` | optional; `one` |

Observation carries run and revision, source, sequence, time, six joint names and positions or null, state, and reason; see the [manipulator type][doc:types.hardware.armmonitorstatev02] for the exact schema. It processes explicit input, without polling EOS; a disconnected node produces no observation.

<a id="bridge_input--trigger"></a><a id="trigger"></a><a id="bridge_input--eibridgeinputtriggerv02"></a><a id="eibridgeinputtriggerv02"></a>

## ei.bridge.input.trigger@v0.2

Receives the activation event at the EI owner boundary.

**Ports:**

| Direction | Port | Data type | Carrier / delivery | Connection constraint |
| --- | --- | --- | --- | --- |
| Input | `activation` | `button_activation@v0.2` | `unix_socket` / `event` | required; `one` |
| Output | `activation` | `button_activation@v0.2` | `in_process` / `event` | optional; `one` |

The incoming event identifies the click. Its payload follows the [activation event contract][doc:types.button-activation].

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
  - [EI gateway link](link.md)
  - [EI bridge monitors](monitor.md)
  - [EI bridge outputs](output.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge.md>
[doc:project]: <../../../../../README.md>
[doc:types.button-activation]: <../../../../api/type/catalog.md#doc-types-button-activation>
[doc:types.hardware.armmonitorstatev02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-armmonitorstatev02>
<!-- doc-links:end -->
