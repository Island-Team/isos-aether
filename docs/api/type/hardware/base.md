# Mobile base

This page supports main-chain type review. Draft entries describe request intent and candidate inputs. Type IDs, encoding, validation and routing are pending. Lateral velocity depends on base capability. Zero velocity requests a leased twist. The owner handles run Stop.

See [shared hardware payloads][doc:types.hardware] for `normalized_axes_command`.

| Request | Inputs | Status |
| --- | --- | --- |
| Body velocity | Forward, lateral and yaw velocity with a lease | Current payload |
| Zero velocity | Zero on all twist axes with a lease | Current payload |
| Relative translation | Planar displacement in metres in the starting body frame | Draft |
| Relative turn | Signed yaw displacement in radians | Draft |
| Pose goal | Planar position and yaw in a named navigation frame | Draft |
| Path following | Ordered planar poses in one navigation frame | Draft |
| Wheel velocity | Ordered wheel names and angular rates in rad/s with a lease | Draft |
| Steering and drive | Steering angle in rad and longitudinal speed in m/s with a lease | Draft |
| Dock / undock | Configured dock identifier and requested operation | Draft |
| Cancel base goal | Active goal reference | Draft |

## Current payloads

<a id="base-state"></a>

### `base_state@v0.2`

`sample`, `x_m`, `y_m`, `yaw_rad`, `vx_m_s`, `vy_m_s`, and `yaw_rate_rad_s`. Pose (`x_m`, `y_m`, `yaw_rad`) uses the observation sample frame; linear velocities (`vx_m_s`, `vy_m_s`) use the selected hardware body command frame. The hardware declaration identifies both frames; a command frame is not inferred from the device ID.

<a id="base-twist-command"></a>

### `base_twist_command@v0.2`

`frame_id`, `vx_m_s`, `vy_m_s`, `yaw_rate_rad_s`, and `lease_ms`. EOS checks frame and lease bounds. `lease_ms` uses the [shared motion lease semantics][doc:types.hardware.motion-lease].

`base_twist_hold_command@v0.2` accepts the same fields with optional `lease_ms`. When omitted, the selected hardware applies its documented default hold. EOS still validates an explicit lease against the selected movement limits.

A representative base observation and a separate command payload are:

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "simulation",
    "sequence": 7,
    "frame_id": "map"
  },
  "x_m": 1.25,
  "y_m": 0.5,
  "yaw_rad": 0.1,
  "vx_m_s": 0.2,
  "vy_m_s": 0.0,
  "yaw_rate_rad_s": 0.05
}
```

```json
{
  "frame_id": "base_link",
  "vx_m_s": 0.2,
  "vy_m_s": 0.0,
  "yaw_rate_rad_s": 0.05,
  "lease_ms": 100
}
```

All fields are required, unknown fields reject, and numbers are finite. frame_id is nonempty and at most 128 characters; lease_ms is a positive integer.

The [registry schemas](../../../../eos/core/profile/src/registry.rs) require all listed fields and reject additional fields. Numeric values must be finite.

### `base_motion_command@v0.1`

An exclusive union of the existing `normalized_axes_command@v0.2` shape or `{"posture":"stand"}`. Mixing posture with axes or a lease rejects. The selected base adapter must explicitly advertise both supported movement modes; this payload does not grant a new command route. A delivery receipt confirms adapter admission, not standing. Verify the physical effect with fresh device-specific observations. Only `stand` is supported by this version; it provides no arbitrary posture or height control. The selected adapter owns transition bounds and Stop evidence.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Shared hardware payloads][doc:types.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type/hardware</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Torso, lift and gimbal](auxiliary.md)
  - [Camera](camera.md)
  - [Chore requests](chore.md)
  - [Hand and gripper](hand.md)
  - [Manipulator](manipulator.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README.md>
[doc:types.hardware]: <../hardware.md>
[doc:types.hardware.motion-lease]: <../hardware.md#doc-types-hardware-motion-lease>
<!-- doc-links:end -->
