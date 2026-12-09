# Shared hardware payloads

## Hardware overview

This page defines shared observation and command payloads. The main-chain review catalogs group requests by device and task intent and mark current payloads and drafts. See the [EOS hardware SDK][doc:sdk.eos.hardware] for device capabilities and graph routes and the [Dispatcher design][doc:design.eos.dispatcher] for command admission.

- [Mobile base][doc:types.hardware.base]
- [Manipulator][doc:types.hardware.manipulator]
- [Camera][doc:types.hardware.camera]
- [Hand and gripper][doc:types.hardware.hand]
- [Chore requests][doc:types.hardware.chore]
- [Torso, lift and gimbal][doc:types.hardware.auxiliary]

**Input preference.** For new hardware interfaces that take relative axis input, prefer the shared [normalized-axis command](#normalized-axes-command) when the adapter supports it. Use a physical-unit payload when the caller needs to specify a target such as a joint angle or a base velocity.

## Observations

<a id="data-payloads"></a><a id="observation-sample"></a><a id="doc-types-hardware-sample"></a><a id="common-observation-fields"></a>

### Shared `sample` metadata

Structured numeric values are finite and use the units declared for each field.

<a id="shared-sample-schema-and-example"></a>
Every observation using this shape requires the four fields below; unknown fields reject. This is the common object embedded in `image_frame`, `base_state`, `joint_state`, `pose_state`, and `gripper_state`.

| Field | Type and constraint |
| --- | --- |
| `source_time_ns` | When the source took the measurement, in nonnegative integer nanoseconds. |
| `clock` | Which time base interprets `source_time_ns`. One of `system`, `simulation`, or `monotonic`. |
| `sequence` | Orders observations within the source stream. A nonnegative integer. |
| `frame_id` | Coordinate-frame name, a nonempty string of at most 128 characters. |

The frame tells a reader how to interpret spatial values. For example, a pose with `x_m: 1` in `map` is one metre along the map's x-axis from its origin. In `base_link`, the same value is one metre along the robot base's x-axis from its origin.

Scalar values such as battery percentage have no coordinate frame to interpret. The current shared shape still requires `frame_id` wherever a payload uses it. In a future version, spatial payloads could declare a fixed frame on the port or carry a frame with each sample when it can vary.

```json
{
  "source_time_ns": 1000000000,
  "clock": "monotonic",
  "sequence": 7,
  "frame_id": "arm_base"
}
```

The [shared field schema](../../../contract/schemas/node/hardware_fields.v0.2.schema.json) defines observation metadata, 3D position and quaternion shapes. Published payloads retain their own versions and field names.

<a id="pose-state"></a><a id="pose_statev02"></a>

### `pose_state@v0.2`

Use this payload to report where a device or tool is and how it is oriented. All three fields are required. Unknown fields reject.

| Field | Purpose and constraints |
| --- | --- |
| `sample` | Gives the measurement time, source order, and coordinate frame for the pose. |
| `position_m` | Location in that frame, as exactly three finite values in `[x, y, z]` order, in metres. |
| `orientation_xyzw` | Rotation in that frame, as exactly four finite values of a unit quaternion in `[x, y, z, w]` order. |

The adapter checks quaternion norm and the declared frame. See the [registry schema](../../../eos/core/profile/src/registry.rs).

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "position_m": [0.4, 0.0, 0.3],
  "orientation_xyzw": [0.0, 0.0, 0.0, 1.0]
}
```

These types are shared by the EOS skill, dispatcher, mock hardware, observation, and interface nodes. Their exact IDs are graph port identities; a producer and consumer must agree on the ID and JSON v1 schema. The owner validates every value before use.

## Control inputs

The Dispatcher envelope carries command identity, sequence, deadline, run fence and admission context.

<a id="doc-types-hardware-motion-lease"></a>

**Motion lease.** `lease_ms` is the requested input validity window in milliseconds. Each command payload defines its own bounds. Where applicable, the selected device's declared `movement.limits.max_velocity_lease_ms` further caps the window. The adapter defines how a leased input affects its controller.

<a id="control-mode-command"></a>

### `control_mode_command@v0.2`

`mode` requests an adapter control mode such as `position`. It is a nonempty string of at most 64 characters. The adapter admits only advertised modes.

A control mode selects the kind of target the controller follows. Consider one elbow joint.

| Control mode | Example target | What the controller tries to do |
| --- | --- | --- |
| Position | 90° | Move the joint to 90° and hold that angle. |
| Velocity | 20°/s | Rotate at 20° per second while the command is valid. |
| Torque | 2 N·m | Apply 2 N·m at the joint. The resulting motion depends on the load. |

Velocity and torque illustrate the concept. The adapter declares which modes the device supports. The example below shows a schema-valid named mode. The current normalized Cartesian mapping accepts only the string tokens `0` and `1`, whose meanings come from the adapter. A separate motion request supplies the target. A device can keep one mode for the deployment. If it supports changing modes at runtime, confirm the selected mode is active before sending targets that depend on it.

```json
{
  "mode": "position"
}
```

<a id="normalized-axes-command"></a>

### `normalized_axes_command@v0.2`

Use this payload to request normalized input on named device axes.

The payload bounds each input to −1 through 1. The selected adapter defines how those values map to device behavior. The effective axis mapping and limits come from the registered device contract and the hardware node's resolved settings where the adapter exposes them. For example, `lift: 0.5` requests a positive normalized input. Its physical effect depends on the adapter's mapping and limits. EOS validates the input against the selected hardware contract, and the Dispatcher applies movement admission before release.

| Field | Purpose and constraints |
| --- | --- |
| `axes` | Maps 1–32 declared axis names to finite values from −1 to 1. The adapter defines what each axis does. |
| `lease_ms` | Requested validity window for the input, as an integer from 1 to 1000 milliseconds. |

A valid JSON payload:

```json
{
  "axes": {
    "lift": 0.5
  },
  "lease_ms": 100
}
```

<a id="normalized_axes_commandv02"></a><a id="doc-types-hardware-command-receipt"></a>

## Control command receipts

The MuJoCo graph sends [`robot_command@v0.2`](../../../contract/schemas/node/robot_command.v0.2.schema.json) and receives [`command_receipt@v0.2`](../../../contract/schemas/node/command_receipt.v0.2.schema.json). Version 0.2 uses `event_id` in place of `command_id` on both payloads. The receipt echoes the exact command identity. New generated identities use the [Foundation format][doc:sdk.foundation]. The owner uses the same value for durable admission and deduplication. The v0.1 graph variants and existing debug service continue using the following v0.1 receipt.

```json
{
  "event_id": "id1_0123456789abcdef0123456789abcdef_1",
  "ok": true,
  "outcome": "completed",
  "dispatcher": "eos/dispatcher/parts/control",
  "error": null
}
```

`command_receipt@v0.1` is the EOS Dispatcher result carried by the [multi-part Dispatcher's receipt output][doc:nodes.eos.dispatcher] and returned in the [EOS debug service response][doc:interfaces.server.eos.eos-package-node-contributions]. Its owner is `eos`. It uses JSON v1 (`application/json`) with a maximum payload of 32,768 bytes. All five fields are required and extra fields are rejected.

| Field | Meaning and constraints |
| --- | --- |
| `command_id` | Correlates the receipt with its request. String of 1–128 characters. |
| `ok` | Boolean. True for a completed command or confirmed scoped Stop. |
| `outcome` | `completed` for a successful command, `rejected` for a rejected command, `unknown` for an uncertain command outcome, `stopped` for a confirmed scoped Stop, or `stop_uncertain` for an unconfirmed scoped Stop. |
| `dispatcher` | Dispatcher node path, at most 256 characters. |
| `error` | Error detail of at most 4,096 characters, or `null` when absent. |

A completed command

```json
{
  "command_id": "arm-1",
  "ok": true,
  "outcome": "completed",
  "dispatcher": "eos/dispatcher/parts/control",
  "error": null
}
```

A command rejected before release

```json
{
  "command_id": "arm-2",
  "ok": false,
  "outcome": "rejected",
  "dispatcher": "eos/dispatcher/parts/control",
  "error": "command deadline expired before release"
}
```

The [canonical schema](../../../contract/schemas/node/command_receipt.v0.1.schema.json) defines the payload shape. A `completed` receipt records successful command handling at the adapter boundary. Use the device's observation stream to verify physical state or target attainment. The [private native adapter acknowledgement][doc:sdk.eos.native-callbacks-and-worker-interface] and the [owner API envelopes][doc:interfaces.server.eos] are separate interfaces.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Datatype interfaces][doc:types]

**Read next:**

- [Mobile base][doc:types.hardware.base]
- [Manipulator][doc:types.hardware.manipulator]
- [Camera][doc:types.hardware.camera]
- [Hand and gripper][doc:types.hardware.hand]
- [Chore requests][doc:types.hardware.chore]
- [Torso, lift and gimbal][doc:types.hardware.auxiliary]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Built-in descriptor catalog](catalog.md)
  - [Shared EI cognition data types](cognition.md)
  - [Datatype descriptors and registration](descriptors.md)
  - [Scene data types](scene.md)
- Subfolders:
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../specs/core/eos/dispatcher.md>
[doc:interfaces.server.eos]: <../server/eos.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:nodes.eos.dispatcher]: <../../specs/node/eos/dispatcher.md>
[doc:project]: <../../../README.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters.md>
[doc:sdk.eos.native-callbacks-and-worker-interface]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-native-callbacks-and-worker-interface>
[doc:sdk.foundation]: <../node/foundation.md>
[doc:types]: <../type.md>
[doc:types.hardware.auxiliary]: <hardware/auxiliary.md>
[doc:types.hardware.base]: <hardware/base.md>
[doc:types.hardware.camera]: <hardware/camera.md>
[doc:types.hardware.chore]: <hardware/chore.md>
[doc:types.hardware.hand]: <hardware/hand.md>
[doc:types.hardware.manipulator]: <hardware/manipulator.md>
<!-- doc-links:end -->
