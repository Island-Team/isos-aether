# EOS hardware adapters

<a id="general_hardware"></a><a id="general_hardware--general-eos-hardware-declarations"></a><a id="general-eos-hardware-declarations"></a><a id="doc-sdk-eos-hardware-general-eos-hardware-declarations"></a>

## General EOS hardware declarations

The first seven types below are declared by the MuJoCo 0.2.2 candidate; the gimbal type is a package-contributed candidate for RoboCasa. None is a built-in EOS registration. A verified package may declare its own hardware types and choose layer and group names within the `eos` core. EOS retains the shared payload schemas and safety checks. The Linux v2 package service path executes selected nodes only after IsOS verifies the exact package and injects its run-bound service endpoint; commands require EOS Dispatcher admission and durable identity. The mock-arm adapter retains its built-in type and payloads.

| Package candidate type | Placement | Data ports |
| --- | --- | --- |
| `eos.hardware.camera.device@v0.2` | `eos/hardware/camera/<id>` | `image_frame@v0.2` output |
| `eos.hardware.base.device@v0.2` | `eos/hardware/base/<id>` | `base_state@v0.2` output; optional `base_twist_command@v0.2` input |
| `eos.hardware.manipulator.device@v0.2` | `eos/hardware/manipulator/<id>` | `joint_state@v0.2` output; optional `joint_position_command@v0.2` input |
| `eos.hardware.base.normalized_axes@v0.2` | `eos/hardware/base/<id>` | `pose_state@v0.2` output; optional `normalized_axes_command@v0.2` input |
| `eos.hardware.manipulator.normalized_cartesian@v0.2` | `eos/hardware/manipulator/<id>` | `pose_state@v0.2` output; optional normalized axes `command` and `control_mode_command@v0.2` `mode` inputs |
| `eos.hardware.gripper.binary@v0.2` | `eos/hardware/gripper/<id>` | `gripper_state@v0.2` output; optional `gripper_binary_command@v0.2` input |
| `eos.hardware.torso.normalized_axes@v0.2` | `eos/hardware/torso/<id>` | optional `normalized_axes_command@v0.2` input; no fabricated position output |
| [`eos.hardware.gimbal.normalized_axes@v0.2`](#hardware_gimbal) | `eos/hardware/gimbal/<id>` | optional `normalized_axes_command@v0.2` input with `pan` and `tilt`; no fabricated position output |

An instance names its device identity and `node.adapter.type`. A package-backed family also requires an exact `node.adapter.package` pin. `node.adapter.settings` contains family-specific endpoint fields validated by EOS; a package service records its declared service instance there. IsOS verifies the pin and process resource declarations. EOS must check the compiled family, device kind, endpoint, process readiness, and stop capability before reporting ready. Package metadata and node settings do not become hardware payload fields. A base or manipulator may publish observations without a graph producer wired to its command input. For a selected device, EOS binds each declared actuator port to its Dispatcher even when no producer edge is wired; the owner command API can target that port. A selected, verified v2 package service executes the admitted command; undeclared ports and unsupported families remain unavailable. No adapter or backend may create another command route. Stop must close command admission and quiesce admitted actuators before any selected service child exits.

<a id="general_hardware--common-data"></a>

**Shared payloads:** Fields, units, validation and examples belong to [shared hardware payloads][doc:types.hardware]. These types declare graph and payload contracts. The Linux `isos_node_v2` host observes, executes commands only after the EOS owner reserves them through Dispatcher, and demands a run-bound actuator Stop proof. The IsOS package service handoff supplies a private endpoint for the selected service instance. A declaration alone never makes an actuator ready.

For a selected service, IsOS binds the exact package pin, `service_instance`, private endpoint, generation, and configuration digest to the run. EOS validates the selected command port and payload, reserves a durable command ID through Dispatcher, and forwards one command with its private run token. Duplicate IDs return the stored result only when node, port, and payload match; ambiguous delivery inhibits new commands. On Stop, EOS closes admission and requires the adapter's run-bound `outcome:"stopped"` proof before reporting confirmation. See the [node contribution contract][doc:interfaces.server.eos.eos-package-node-contributions] and [package check contract][doc:sdk.package].

All listed payload fields are required; an omitted field has no default.  Position and velocity values use metres, radians, seconds, and their indicated rates. `lease_ms` is a positive millisecond duration. Numeric ranges, frame allowlists, joint count and names, command rates, and movement limits come from the selected registered type and device instance, not from a universal hardware constant. EOS runtime adapters are required to reject missing or unknown clocks, nonfinite values, mismatched vectors, invalid image size, undeclared frames, out-of-range leases, and payloads beyond the descriptor limit. These checks apply at the executable adapter boundary; unsupported families and invalid payloads fail closed.

Ports and edges require the same exact data ID; IsOS performs no implicit frame, unit, or codec conversion. An explicit registered transformer is required for a different representation. Invalid declarations or an unavailable adapter fail setup/Run admission with an owner diagnostic and never become ready. A runtime payload failure must mark the device unhealthy and reject the sample or command; an uncertain actuator stop cannot be reported as successful. These payload meanings draw from ROS 2 [JointState](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/JointState.msg), [CompressedImage](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/CompressedImage.msg), and [REP 103](https://www.ros.org/reps/rep-0103.html) SI units and frames; they do not claim ROS message or transport compatibility. The owning EOS adapter must validate payload semantics, and the Dispatcher must validate target, limits, deadline, health, and run fence before movement.

<a id="carrier-settings-and-frequency-authority"></a>

## Carrier, settings and frequency authority

For each contributed device type, the exact installed sidecar owns the port carrier, delivery mode, expected `frequency_hz`, settings schema and defaults. The type names below are package candidates, so EOS defines no universal sample frequency, device ID, endpoint or adapter-setting default for them. A missing source frequency means unspecified production frequency; it is not zero Hz. Device sampling and graph delivery caps are separate. Use the selected type catalog after package verification to inspect concrete values, and validate the instance before Run. Payload fields belong to the shared API type catalog.

<a id="doc-sdk-eos-hardware-direct-only-mock-camera"></a><a id="direct-only-mock-camera"></a><a id="hardware_camera"></a><a id="hardware_camera--hardwarecamera-group"></a><a id="hardware_camera--device"></a><a id="hardware_camera--eoshardwarecameradevicev02"></a><a id="hardware_camera--node-behavior"></a><a id="hardware_camera--owner-and-lifecycle"></a>

**Camera:** The selected service produces validated image frames from its configured source. Camera selection belongs to the device. It has no actuator input. The direct-only mock camera requires frame_id and accepts sample_request; it emits a fixed 2×2 RGB8 frame. Its source clock is monotonic, source times must increase, and a request must match the configured frame and must not be in the future or more than one second old. This handler supplies no physical capture route.

<a id="hardware_base"></a><a id="hardware_base--hardwarebase-group"></a><a id="hardware_base--device"></a><a id="hardware_base--eoshardwarebasedevicev02"></a><a id="hardware_base--node-behavior"></a><a id="hardware_base--owner-and-lifecycle"></a><a id="hardware_base--normalized-axes"></a><a id="hardware_base--eoshardwarebasenormalizedaxesv02"></a><a id="hardware_base--node-behavior-1"></a><a id="hardware_base--owner-and-lifecycle-1"></a>

**Base:** The device form publishes base_state and accepts optional base_twist_command. Its normalized-axes form publishes pose_state and accepts normalized_axes_command. The declaration identifies observation and body command frames separately.

<a id="hardware_manipulator"></a><a id="hardware_manipulator--hardwaremanipulator-group"></a><a id="hardware_manipulator--device"></a><a id="hardware_manipulator--eoshardwaremanipulatordevicev02"></a><a id="hardware_manipulator--node-behavior"></a><a id="hardware_manipulator--owner-and-lifecycle"></a><a id="hardware_manipulator--normalized-cartesian"></a><a id="hardware_manipulator--eoshardwaremanipulatornormalizedcartesianv02"></a><a id="hardware_manipulator--node-behavior-1"></a><a id="hardware_manipulator--owner-and-lifecycle-1"></a>

**Manipulator:** The device form publishes joint_state and accepts optional joint_position_command. For an IsOS 1.0 command contract, movement requires positive max_joint_position_rad; max_joint_speed_rad_s is optional and positive if advertised. Older contracts require the speed limit. The mock arm rejects a speed guarantee it cannot enforce. The Cartesian form publishes pose_state and accepts optional normalized-axes command and control_mode_command mode inputs. The adapter admits only advertised modes and frames.

<a id="hardware_gripper"></a><a id="hardware_gripper--hardwaregripper-group"></a><a id="hardware_gripper--binary"></a><a id="hardware_gripper--eoshardwaregripperbinaryv02"></a><a id="hardware_gripper--node-behavior"></a><a id="hardware_gripper--owner-and-lifecycle"></a>

**Gripper:** The binary form publishes gripper_state and accepts optional gripper_binary_command. EOS validates the declared device and capabilities before readiness.

<a id="hardware_torso"></a><a id="hardware_torso--hardwaretorso-group"></a><a id="hardware_torso--normalized-axes"></a><a id="hardware_torso--eoshardwaretorsonormalizedaxesv02"></a><a id="hardware_torso--node-behavior"></a><a id="hardware_torso--owner-and-lifecycle"></a>

**Torso:** The normalized-axes form accepts an optional command input. It declares no position output unless an adapter actually provides one.

<a id="hardware_gimbal"></a>

**Gimbal:** The optional command input uses normalized_axes_command with exactly pan and tilt. It declares no fabricated position output. A same-instance parts Dispatcher can bind the input to a named part such as gimbal; no second Dispatcher may claim the same node in one run.

Payload fields, validation and examples are defined once in [shared hardware payloads][doc:types.hardware].

<a id="common-data"></a><a id="device"></a><a id="eoshardwarecameradevicev02"></a><a id="node-behavior"></a><a id="owner-and-lifecycle"></a><a id="data-payloads"></a><a id="data-payload-fields"></a><a id="direct-only-mock-camera-1"></a><a id="payload-schemas-and-valid-examples"></a><a id="base--device"></a><a id="eoshardwarebasedevicev02"></a><a id="base--node-behavior"></a><a id="base--owner-and-lifecycle"></a><a id="normalized-axes"></a><a id="eoshardwarebasenormalized_axesv02"></a><a id="node-behavior-1"></a><a id="owner-and-lifecycle-1"></a><a id="base--data-payloads"></a><a id="base--data-payload-fields"></a><a id="base--payload-schemas-and-valid-examples"></a><a id="manipulator--device"></a><a id="eoshardwaremanipulatordevicev02"></a><a id="manipulator--node-behavior"></a><a id="manipulator--owner-and-lifecycle"></a><a id="normalized-cartesian"></a><a id="eoshardwaremanipulatornormalized_cartesianv02"></a><a id="manipulator--node-behavior-1"></a><a id="manipulator--owner-and-lifecycle-1"></a><a id="manipulator--data-payloads"></a><a id="manipulator--data-payload-fields"></a><a id="manipulator--payload-schemas-and-valid-examples"></a><a id="binary"></a><a id="eoshardwaregripperbinaryv02"></a><a id="gripper--node-behavior"></a><a id="gripper--owner-and-lifecycle"></a><a id="gripper--data-payloads"></a><a id="gripper--data-payload-fields"></a><a id="gripper--payload-schemas-and-valid-examples"></a><a id="torso--normalized-axes"></a><a id="eoshardwaretorsonormalized_axesv02"></a><a id="torso--node-behavior"></a><a id="torso--owner-and-lifecycle"></a><a id="torso--payload-schemas-and-valid-examples"></a><a id="eoshardwaregimbalnormalized_axesv02"></a><a id="capture-scheduling"></a>
**Capture scheduling:** A source node may expose `settings.capture_frequency_hz`. EOS uses its registered setting value or registered default for capture scheduling, ahead of the legacy `adapter.settings.frequency_hz`; the adapter value remains the fallback for node types without that declaration. This rule is generic and does not identify particular camera packages. An explicit node setting is authoritative when both forms occur. Width, height, JPEG quality, cadence and observation admission bounds remain configurable on the producer node.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS node and skill SDK][doc:sdk.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/sdk/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EOS direct-call node library](library.md)
  - [EOS pool resources and export nodes](pools.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:project]: <../../../../README.md>
[doc:sdk.eos]: <../eos.md>
[doc:sdk.package]: <../package.md>
[doc:types.hardware]: <../../type/hardware.md>
<!-- doc-links:end -->
