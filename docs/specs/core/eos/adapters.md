# EOS hardware adapters

<a id="general_hardware"></a><a id="general_hardware--general-eos-hardware-declarations"></a><a id="general-eos-hardware-declarations"></a><a id="doc-sdk-eos-hardware-general-eos-hardware-declarations"></a>

## General EOS hardware declarations

The following hardware node types are recognized by EOS in verified package contributions. The current simulator demo selects `island/mujoco-sim@source`. The installed package release and its node declarations determine which types are available. Verified packages can also declare their own hardware types in the `eos` core. Linux v2 package services execute through a run-bound endpoint, with command admission through EOS Dispatcher. The mock arm is available as a separate built-in adapter.

| Package node type | Placement | Data ports |
| --- | --- | --- |
| `eos.hardware.camera.device@v0.2` | `eos/hardware/camera/<id>` | `image_frame@v0.2` output |
| `eos.hardware.base.device@v0.2` | `eos/hardware/base/<id>` | `base_state@v0.2` output; optional `base_twist_command@v0.2` input |
| `eos.hardware.manipulator.device@v0.2` | `eos/hardware/manipulator/<id>` | `joint_state@v0.2` output; optional `joint_position_command@v0.2` input |
| `eos.hardware.base.normalized_axes@v0.2` | `eos/hardware/base/<id>` | `pose_state@v0.2` output; optional `normalized_axes_command@v0.2` input |
| `eos.hardware.manipulator.normalized_cartesian@v0.2` | `eos/hardware/manipulator/<id>` | `pose_state@v0.2` output; optional normalized axes `command` and `control_mode_command@v0.2` `mode` inputs |
| `eos.hardware.gripper.binary@v0.2` | `eos/hardware/gripper/<id>` | `gripper_state@v0.2` output; optional `gripper_binary_command@v0.2` input |
| `eos.hardware.torso.normalized_axes@v0.2` | `eos/hardware/torso/<id>` | optional `normalized_axes_command@v0.2` input; no fabricated position output |
| [`eos.hardware.gimbal.normalized_axes@v0.2`](#hardware_gimbal) | `eos/hardware/gimbal/<id>` | optional `normalized_axes_command@v0.2` input with `pan` and `tilt`; no fabricated position output |

The torso and gimbal profiles listed above use `normalized_axes_command@v0.2`. The [auxiliary hardware payloads][doc:types.hardware.auxiliary] in physical units are registered schemas awaiting node bindings. To use one on hardware, a package must declare a port and adapter for the exact datatype, and EOS must support the delivery route and Dispatcher admission.

An instance names its device identity and `node.adapter.type`. A package-backed family also requires an exact `node.adapter.package` pin. `node.adapter.settings` contains family-specific endpoint fields validated by EOS; a package service records its declared service instance there. IsOS verifies the pin and process resource declarations. EOS must check the compiled family, device kind, endpoint, process readiness, and stop capability before reporting ready. Package metadata and node settings do not become hardware payload fields. A base or manipulator may publish observations without a graph producer wired to its command input. For a selected device, EOS binds each declared actuator port to its Dispatcher even when no producer edge is wired; the owner command API can target that port. A selected, verified v2 package service executes the admitted command; undeclared ports and unsupported families remain unavailable. No adapter or backend may create another command route. Stop must close command admission and quiesce admitted actuators before any selected service child exits.

**Hardware bindings.** A package-service hardware node can name a stable `hardware_id` such as `base-0`. The node's EOS instance supplies the robot namespace. The robot's `hardware` map defines the device once. Each entry supplies the EOS instance, exact adapter package pin, service instance, and private `device_id` the adapter understands. Nodes retain their adapter family, package and service declarations and per-node settings. IsOS checks those declarations against the reference and supplies the device selector in the resolved owner projection.

IsOS preserves authored IDs. Creating a demo draft allocates missing IDs, and saving a graph with a hardware registry allocates references for newly selected package-service devices. Nodes selecting the same service device can reuse its reference. Check, Apply, and Run read the saved graph without assigning IDs. Existing graphs without a robot hardware map continue to accept node-local adapter selectors. A node-local selector supplied alongside a registry reference must match. The workbench displays the reference on bound nodes. To change the shared binding, edit the registry in the saved graph JSON.

For example, the mobile base in the [MuJoCo demo](../../../../config/graph-pool/demo-mujoco.nodes.json) uses this entry under `robots.default.hardware`.

```json
{
  "base-0": {
    "eos_instance": "primary",
    "package": {
      "id": "island/mujoco-sim",
      "version": "source"
    },
    "service_instance": "robocasa",
    "device_id": "robocasa/base/mobile-base"
  }
}
```

The demo uses robot-local hardware IDs such as `base-0` for its snapshot members and control capabilities. A control capability still names the exact Dispatcher part port. Existing saved graphs keep their authored member and capability names. Older IsOS readers require the node-local selector.

Apply verifies the selected package service and records the references and their node paths in the immutable hardware inventory. For a development `source` pin, the inventory keeps the selected slot and the applied manifest fingerprints its verified receipt. Nodes can share a reference when they name the same service device in the same EOS instance, supply matching service-selected settings, and pass owner admission. Only one node may have a Dispatcher command binding for the device. Packages with a declared camera catalog validate the selected camera at Apply. Other selectors follow their adapter’s validation and readiness contract. A reference that resolves to different selectors, or two references for the same selected service device, fails validation. `isos node info` previews the saved reference and its bindings for the reported saved revision, which can differ from the running revision. Runtime health, routing, and actuator admission remain with EOS. When alias nodes share a service settings entry, each alias supplying those settings must explicitly bind the same reference. Apply rejects a mix of referenced and unreferenced aliases for that entry.

**Command returns**. Hardware ports declare command inputs and any observations the device publishes. Native adapters return a [private command acknowledgement][doc:sdk.eos.native-callbacks-and-worker-interface] to EOS. Callers receive the [shared Dispatcher receipt][doc:types.hardware.command-receipt] or the corresponding owner API response.

<a id="general_hardware--common-data"></a>

**Shared payloads:** Fields, units, validation and examples belong to [shared hardware payloads][doc:types.hardware]. These types declare graph and payload contracts. The Linux `isos_node_v2` host observes, executes commands only after the EOS owner reserves them through Dispatcher, and demands a run-bound actuator Stop proof. The IsOS package service handoff supplies a private endpoint for the selected service instance. A declaration alone never makes an actuator ready.

For a selected service, IsOS binds the exact package pin, `service_instance`, private endpoint, generation, and configuration digest to the run. EOS validates the selected command port and payload, reserves a durable command ID through Dispatcher, and forwards one command with its private run token. Duplicate IDs return the stored result only when node, port, and payload match; ambiguous delivery inhibits new commands. On Stop, EOS closes admission and requires the adapter's run-bound `outcome:"stopped"` proof before reporting confirmation. See the [node contribution contract][doc:interfaces.server.eos.eos-package-node-contributions] and [package check contract][doc:sdk.package].

The registered payload schema defines field requirements and defaults. Position and velocity values use metres, radians, seconds, and their indicated rates. `lease_ms` is a positive millisecond duration. Numeric ranges, frame allowlists, joint count and names, command rates, and movement limits come from the selected registered type and device instance, not from a universal hardware constant. EOS runtime adapters are required to reject missing or unknown clocks, nonfinite values, mismatched vectors, invalid image size, undeclared frames, out-of-range leases, and payloads beyond the descriptor limit. These checks apply at the executable adapter boundary; unsupported families and invalid payloads fail closed.

Ports and edges require the same exact data ID; IsOS performs no implicit frame, unit, or codec conversion. An explicit registered transformer is required for a different representation. Invalid declarations or an unavailable adapter fail setup/Run admission with an owner diagnostic and never become ready. A runtime payload failure must mark the device unhealthy and reject the sample or command; an uncertain actuator stop cannot be reported as successful. These payload meanings draw from ROS 2 [JointState](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/JointState.msg), [CompressedImage](https://github.com/ros2/common_interfaces/blob/rolling/sensor_msgs/msg/CompressedImage.msg), and [REP 103](https://www.ros.org/reps/rep-0103.html) SI units and frames; they do not claim ROS message or transport compatibility. The owning EOS adapter must validate payload semantics, and the Dispatcher must validate target, limits, deadline, health, and run fence before movement.

<a id="carrier-settings-and-frequency-authority"></a>

## Carrier, settings and frequency authority

For each contributed device type, the exact installed sidecar owns the port carrier, delivery mode, expected `frequency_hz`, settings schema and defaults. Inspect the selected sidecar for its sample frequency, device ID, endpoint and adapter-setting defaults. A missing source frequency means unspecified production frequency; it is not zero Hz. Device sampling and graph delivery caps are separate. Use the selected type catalog after package verification to inspect concrete values, and validate the instance before Run. Payload fields belong to the shared API type catalog.

<a id="doc-sdk-eos-hardware-direct-only-mock-camera"></a><a id="direct-only-mock-camera"></a><a id="hardware_camera"></a><a id="hardware_camera--hardwarecamera-group"></a><a id="hardware_camera--device"></a><a id="hardware_camera--eoshardwarecameradevicev02"></a><a id="hardware_camera--node-behavior"></a><a id="hardware_camera--owner-and-lifecycle"></a>

**Camera:** The selected service produces validated image frames from its configured source. Camera selection belongs to the device. It has no actuator input. The direct-only mock camera requires frame_id and accepts sample_request; it emits a fixed 2×2 RGB8 frame. Its source clock is monotonic, source times must increase, and a request must match the configured frame and must not be in the future or more than one second old. This handler supplies no physical capture route.

<a id="hardware_base"></a><a id="hardware_base--hardwarebase-group"></a><a id="hardware_base--device"></a><a id="hardware_base--eoshardwarebasedevicev02"></a><a id="hardware_base--node-behavior"></a><a id="hardware_base--owner-and-lifecycle"></a><a id="hardware_base--normalized-axes"></a><a id="hardware_base--eoshardwarebasenormalizedaxesv02"></a><a id="hardware_base--node-behavior-1"></a><a id="hardware_base--owner-and-lifecycle-1"></a>

**Base:** The device form publishes base_state and accepts optional base_twist_command. Its normalized-axes form publishes pose_state and accepts normalized_axes_command. The declaration identifies observation and body command frames separately.

<a id="hardware_manipulator"></a><a id="hardware_manipulator--hardwaremanipulator-group"></a><a id="hardware_manipulator--device"></a><a id="hardware_manipulator--eoshardwaremanipulatordevicev02"></a><a id="hardware_manipulator--node-behavior"></a><a id="hardware_manipulator--owner-and-lifecycle"></a><a id="hardware_manipulator--normalized-cartesian"></a><a id="hardware_manipulator--eoshardwaremanipulatornormalizedcartesianv02"></a><a id="hardware_manipulator--node-behavior-1"></a><a id="hardware_manipulator--owner-and-lifecycle-1"></a>

**Manipulator:** The device form publishes joint_state and accepts optional joint_position_command. For an IsOS 1.0 command contract, movement requires positive max_joint_position_rad; max_joint_speed_rad_s is optional and positive if advertised. Older contracts require the speed limit. The mock arm rejects a speed guarantee it cannot enforce. The Cartesian form publishes pose_state and accepts optional normalized-axes command and control_mode_command mode inputs. The adapter admits only advertised modes and frames. Adapters declaring `manipulator_joint_and_pose` can add a `pose` input with `end_effector_pose_command@v0.1` and advertise the `end_effector_pose` movement mode. The profile requires a positive `max_end_effector_translation_m`. Under the IsOS 1.0 command contract a speed limit is optional.

<a id="hardware_gripper"></a><a id="hardware_gripper--hardwaregripper-group"></a><a id="hardware_gripper--binary"></a><a id="hardware_gripper--eoshardwaregripperbinaryv02"></a><a id="hardware_gripper--node-behavior"></a><a id="hardware_gripper--owner-and-lifecycle"></a>

**Gripper:** The binary form publishes gripper_state and accepts optional gripper_binary_command. EOS validates the declared device and capabilities before readiness.

<a id="hardware_torso"></a><a id="hardware_torso--hardwaretorso-group"></a><a id="hardware_torso--normalized-axes"></a><a id="hardware_torso--eoshardwaretorsonormalizedaxesv02"></a><a id="hardware_torso--node-behavior"></a><a id="hardware_torso--owner-and-lifecycle"></a>

**Torso:** The normalized-axes form accepts an optional command input. It declares no position output unless an adapter actually provides one.

<a id="hardware_gimbal"></a>

**Gimbal:** The optional command input uses normalized_axes_command with exactly pan and tilt. It declares no fabricated position output. A same-instance parts Dispatcher can bind the input to a named part such as gimbal; no second Dispatcher may claim the same node in one run.

Payload fields, validation and examples are defined once in [shared hardware payloads][doc:types.hardware].

<a id="common-data"></a><a id="device"></a><a id="eoshardwarecameradevicev02"></a><a id="node-behavior"></a><a id="owner-and-lifecycle"></a><a id="data-payloads"></a><a id="data-payload-fields"></a><a id="direct-only-mock-camera-1"></a><a id="payload-schemas-and-valid-examples"></a><a id="base--device"></a><a id="eoshardwarebasedevicev02"></a><a id="base--node-behavior"></a><a id="base--owner-and-lifecycle"></a><a id="normalized-axes"></a><a id="eoshardwarebasenormalized_axesv02"></a><a id="node-behavior-1"></a><a id="owner-and-lifecycle-1"></a><a id="base--data-payloads"></a><a id="base--data-payload-fields"></a><a id="base--payload-schemas-and-valid-examples"></a><a id="manipulator--device"></a><a id="eoshardwaremanipulatordevicev02"></a><a id="manipulator--node-behavior"></a><a id="manipulator--owner-and-lifecycle"></a><a id="normalized-cartesian"></a><a id="eoshardwaremanipulatornormalized_cartesianv02"></a><a id="manipulator--node-behavior-1"></a><a id="manipulator--owner-and-lifecycle-1"></a><a id="manipulator--data-payloads"></a><a id="manipulator--data-payload-fields"></a><a id="manipulator--payload-schemas-and-valid-examples"></a><a id="binary"></a><a id="eoshardwaregripperbinaryv02"></a><a id="gripper--node-behavior"></a><a id="gripper--owner-and-lifecycle"></a><a id="gripper--data-payloads"></a><a id="gripper--data-payload-fields"></a><a id="gripper--payload-schemas-and-valid-examples"></a><a id="torso--normalized-axes"></a><a id="eoshardwaretorsonormalized_axesv02"></a><a id="torso--node-behavior"></a><a id="torso--owner-and-lifecycle"></a><a id="torso--payload-schemas-and-valid-examples"></a><a id="eoshardwaregimbalnormalized_axesv02"></a><a id="capture-scheduling"></a>
**Capture scheduling:** A source node may expose `settings.capture_frequency_hz`. EOS uses its registered setting value or registered default for capture scheduling, ahead of the legacy `adapter.settings.frequency_hz`; the adapter value remains the fallback for node types without that declaration. This rule is generic and does not identify particular camera packages. An explicit node setting is authoritative when both forms occur. Width, height, JPEG quality, cadence and observation admission bounds remain configurable on the producer node.

**Base axes and posture:** A verified `eos.hardware.base.motion@v0.2` declaration may use `base_motion_command@v0.1` on its `command` input and `base_axes_and_posture` safety adapter. Its movement modes and capabilities include `normalized_axes` and `posture`; axes retain the declared velocity lease bound. Only the explicit standing request is admitted. The package owns transition execution and device-specific posture observations; receipt delivery does not prove the requested physical state. The same Dispatcher and Stop fences apply.

<a id="doc-sdk-eos-hardware-protobuf-commands"></a>

## Proto-declared package commands

A verified hardware package may opt into the exact `contract:{"owner":"isos","id":"<data_type>","version":"1.1"}` on an actuator input. Its namespaced datatype comes from [Protobuf package datatypes][doc:sdk.node.protobuf]. Declare `data_class:"command"`, capability and movement mode `declared_command`, and a package safety adapter for that device kind with the same mode and `supports_stop:true`. EOS accepts only the bounded closed JSON subset and versioned command metadata described there. Software and camera ports cannot claim this carrier. The existing package verification, native v2 service handoff, exact Dispatcher part route, deadlines, durable deduplication, inhibition and independent run-bound Stop proof still apply.

The 1.1 carrier passes the registered JSON payload unchanged to the selected adapter callback. Device protocols, internal transitions and effect observations belong to that adapter. EOS does not add action-name branches, and EI does not add a function for each new action. Legacy 1.0 and older mappings retain their existing behavior; matching a JSON shape alone never opts into 1.1. This is the existing command lane, not an additional device endpoint or a newly implemented gRPC service.

**Build, Apply, Run and Runtime:** Build compiles Proto and bundles generated descriptors with the adapter implementation. Apply selects exact verified package bytes and the [snapshot node's capability bindings][doc:nodes.eos.interface.statussnapshot-combined-robot-status], resolving each logical control through an existing Dispatcher part to its actual command port. It rejects duplicate control IDs, authored schema overrides, wrong parts and unbound or mistyped completion evidence. At Run, the owner repeats that resolution against the selected registry before worker startup; the manager requires the selected owner to advertise `protobuf-command-v1`. Changes require a new Apply. Runtime exports these fixed contracts with current observation eligibility and sends validated payloads through the existing admission lane.

The resolved control carries the exact datatype/version, registered schema and byte bound, logical capability, descriptions, route and a `binding_digest` (SHA-256 over the descriptor, selected target profile, Dispatcher path, part port and prerequisite list). EI supplies its own call identity and run context. Model output cannot override any route, endpoint, credential, admission role or completion rule. The active snapshot provides this view; a disk descriptor alone is not a claim that a device can execute. Inspection of the registered datatype exposes the full declaration; runtime snapshot inspection exposes the selected binding.

For a service-backed native v2 device using this carrier, an observation output bound to a status pool is sampled at the instance's declared `observation.max_rate_hz`, capped by the host's 1000 Hz limit. This keeps actuator-backed observations advancing without a separate EI polling or action branch; the adapter still owns measurement validity and source clock.

**Results and Stop:** A successful adapter delivery receipt is separate from measured effect. The Context node's default command mode reports matching successful receipts as accepted without verifying effects, and permits empty completion-check declarations. Its explicit effect-verification mode binds the descriptor's checks to admitted arguments and requires newer measured evidence; empty checks do not qualify that mode. The model can return `checks:[]` for these controls. Legacy task predicates remain supported only for legacy controls. Stop continues to require owner and adapter evidence; neither cancellation nor a transport timeout proves physical standstill. An unknown result is never automatically replayed. The new carrier adds no long-operation progress protocol, navigation qualification or emergency-stop recovery permission. Those require their owning lifecycle contracts; recovery still requires the operator's explicit confirmation.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware resources and command admission][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Command admission and dispatch](dispatcher.md)
  - [Gateway transport and request isolation](gateway.md)
  - [Hardware worker readiness and shutdown](hardware-runtime.md)
  - [Hardware adapter selection and sampling](hardware.md)
  - [EOS direct-call node library](library.md)
  - [Hardware node discovery and construction](node-host.md)
  - [EOS node and skill SDK](node-sdk.md)
  - [EOS pool resources and export nodes](pool-sdk.md)
  - [Observation storage, leases and freshness](pools.md)
  - [Inference requests and cancellation](providers.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:nodes.eos.interface.statussnapshot-combined-robot-status]: <../../node/eos/interface/egress.md#doc-nodes-eos-interface-statussnapshot-combined-robot-status>
[doc:project]: <../../../../README.md>
[doc:sdk.eos.native-callbacks-and-worker-interface]: <node-sdk.md#doc-sdk-eos-native-callbacks-and-worker-interface>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf.md>
[doc:sdk.package]: <../../../api/package.md>
[doc:types.hardware]: <../../../api/type/hardware.md>
[doc:types.hardware.auxiliary]: <../../../api/type/hardware/auxiliary.md>
[doc:types.hardware.command-receipt]: <../../../api/type/hardware.md#doc-types-hardware-command-receipt>
<!-- doc-links:end -->
