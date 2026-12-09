# Torso, lift and gimbal

This page describes command payloads for torsos, lifts, and gimbals. Existing adapter interfaces use the [shared normalized-axis command][doc:types.hardware]. See the [EOS hardware SDK][doc:sdk.eos.hardware] for bindings. The registered physical-unit payloads have no node ports today. Draft entries are open for review.

| Request | Inputs | Status |
| --- | --- | --- |
| Normalized axis motion | Declared axes and normalized values with a lease | Current payload |
| Lift position | Height in metres from a declared datum | `lift_position_command@v0.1` |
| Lift velocity | Signed vertical velocity in m/s with a lease | `lift_velocity_command@v0.1` |
| Torso orientation | Named axes and target angles in rad | `torso_orientation_command@v0.1` |
| Gimbal orientation | Pan and tilt angles in rad in a declared mount frame | `gimbal_orientation_command@v0.1` |
| Gimbal tracking | Target reference and source frame | Draft |
| Home / hold | Configured reference pose or hold request | Draft |

## Registered payloads

These payloads use JSON v1 and allow up to 16,384 encoded bytes each. All fields are required and unknown fields reject. Frame names contain 1 to 128 characters. Heights, speeds and angles are finite numbers. A future node binding must declare its supported frames, axes and device limits.

<a id="lift-position-command"></a>

### `lift_position_command@v0.1`

`frame_id` names the datum frame. `height_m` is the target height in metres relative to that datum. See the [registered schema](../../../../contract/schemas/node/lift_position_command.v0.1.schema.json).

```json
{
  "frame_id": "lift_base",
  "height_m": 0.4
}
```

<a id="lift-velocity-command"></a>

### `lift_velocity_command@v0.1`

`velocity_m_s` is signed speed in metres per second along the lift axis. `lease_ms` is an integer from 1 to 1000 milliseconds and uses the [shared motion lease][doc:types.hardware.motion-lease]. See the [registered schema](../../../../contract/schemas/node/lift_velocity_command.v0.1.schema.json).

```json
{
  "velocity_m_s": -0.1,
  "lease_ms": 100
}
```

<a id="torso-orientation-command"></a>

### `torso_orientation_command@v0.1`

`frame_id` names the reference frame. `angles_rad` maps 1 to 32 axis names to target angles in radians. Axis names contain 1 to 64 characters. See the [registered schema](../../../../contract/schemas/node/torso_orientation_command.v0.1.schema.json).

```json
{
  "frame_id": "torso_base",
  "angles_rad": {
    "yaw": 0.2
  }
}
```

<a id="gimbal-orientation-command"></a>

### `gimbal_orientation_command@v0.1`

`frame_id` names the mount frame. `pan_rad` and `tilt_rad` are target angles in radians. See the [registered schema](../../../../contract/schemas/node/gimbal_orientation_command.v0.1.schema.json).

```json
{
  "frame_id": "gimbal_mount",
  "pan_rad": 0.3,
  "tilt_rad": -0.1
}
```

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Shared hardware payloads][doc:types.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type/hardware</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Mobile base](base.md)
  - [Camera](camera.md)
  - [Chore requests](chore.md)
  - [Hand and gripper](hand.md)
  - [Manipulator](manipulator.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README.md>
[doc:sdk.eos.hardware]: <../../../specs/core/eos/adapters.md>
[doc:types.hardware]: <../hardware.md>
[doc:types.hardware.motion-lease]: <../hardware.md#doc-types-hardware-motion-lease>
<!-- doc-links:end -->
