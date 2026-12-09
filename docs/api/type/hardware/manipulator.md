# Manipulator

This page supports main-chain type review. Draft entries describe request intent and candidate inputs. Type IDs, encoding, validation and routing are pending. Joint increments enter the Dispatcher, which converts them to absolute joint positions.

See [shared hardware payloads][doc:types.hardware] for `pose_state`, `normalized_axes_command`, `control_mode_command`.

| Request | Inputs | Status |
| --- | --- | --- |
| Joint position / increment | Ordered joint names and absolute positions or increments in rad | Current payload |
| Joint velocity | Ordered joint names and rates in rad/s with a lease | Draft |
| Joint trajectory | Joint order and time-ordered position waypoints | Draft |
| Tool pose | Absolute pose in a named frame or transform relative to the measured tool pose | Current payload |
| Tool velocity | Linear and angular velocity in a declared frame with a lease | Draft |
| Cartesian path | Ordered tool poses in one frame | Draft |
| Normalized Cartesian motion | Declared axes and normalized values with a lease | Current payload |
| Select control mode | Advertised mode name | Current payload |
| Named posture | Configured posture identifier | Draft |
| Hold / cancel | Request a hold or cancel an identified trajectory | Draft |

## Current payloads

<a id="joint-position-command"></a><a id="joint_position_commandv02"></a><a id="doc-types-hardware-jointpositioncommandv02"></a>

### `joint_position_command@v0.2`

The standard joint-position command shared by mock and package manipulators. Version `0.2`, media type `application/json`, codec `json_v1`, maximum payload 16,384 bytes. Input and admitted output use the same schema. The selected port determines the part; the payload contains no target or authorization fields.

| Field | Type and validation | Unit | Required/default |
| --- | --- | --- | --- |
| `joint_names` | Nonempty array of unique nonempty strings; must fully match declared hardware joint order | — | Required; no default |
| `position_rad` | Nonempty finite numeric array; same length as joint names; within hardware limits | rad | Required; no default |

Values are absolute target positions, not increments. Unknown fields reject. The mock requires its declared six joints; package adapters use their own declarations. The [registry schema](../../../../eos/core/profile/src/registry.rs) defines structure; the hardware boundary checks order, length, health, and limits.

```json
{
  "joint_names": ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"],
  "position_rad": [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
}
```

<a id="joint-delta-command"></a><a id="joint_delta_commandv02"></a><a id="doc-types-hardware-jointdeltacommandv02"></a>

### `joint_delta_command@v0.2`

Joint increments accepted by the single-part Dispatcher in delta mode. Version `0.2`, media type `application/json`, codec `json_v1`, maximum payload 16,384 bytes; the port contract is `isos/joint_delta_command@v0.2/1.0`. This is a Dispatcher input representation, not an additional hardware command route. The selected part converts it to the existing absolute joint-position contract before release.

| Field | Type and validation | Unit | Required/default |
| --- | --- | --- | --- |
| `joint_names` | Nonempty array of unique nonempty strings; fully matches the selected hardware's declared joint order. | — | Required; no default |
| `delta_rad` | Nonempty array of finite numbers with the same length as `joint_names`; each increment is subject to the resolved target's hardware limits. | rad | Required; no default |

Unknown fields reject. Positive and negative values are increments in the configured direction for each joint. A zero increment requests the current observed position; it does not bypass readiness or admission. The payload contains no run identity, authorization, endpoint, or retry policy. Those remain in the owner admission context. Reusing a command ID with different increments rejects; an identical retry does not accumulate another increment.

```json
{
  "joint_names": ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"],
  "delta_rad": [0.05, -0.04, 0.03, -0.02, 0.01, -0.01]
}
```

<a id="arm-monitor-state"></a><a id="arm_monitor_statev02"></a><a id="doc-types-hardware-armmonitorstatev02"></a>

### `arm_monitor_state@v0.2`

The mock hardware observer and status pool share this JSON object. It has exactly these fields:

| Field | Type | Unit | Purpose and validation | Absence/default and compatibility |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string, ≤128 characters | — | Active run identity. | Required; no default. |
| `revision` | 64 lowercase hex characters | — | Applied graph revision. | Required; no default. |
| `source_node` | string matching `eos/hardware/mock/[A-Za-z0-9_-]+` | graph path | Graph-bound observation source. | Required; no default. |
| `sequence` | integer ≥1 | sample count | Monotonic sequence within this worker run. | Required; no default. |
| `sampled_at_monotonic_ns` | integer ≥0 | ns | Monotonic sample time. | Required; no default. |
| `joint_names` | six unique nonempty strings | — | Joint order in the graph. | Required; no default. |
| `joint_positions_rad` | six finite numbers or null | rad | Positions when ready; null in other states. | Required, including explicit null. |
| `state` | `ready`, `degraded`, `stale`, or `stopped` | — | Observation validity. | Required; no default. |
| `reason_code` | string or null | — | Null when ready; otherwise cause such as `sample_timeout`. | Required, including explicit null. |

All fields are required and unknown fields reject. [`builtin_data_schema`](../../../../eos/core/profile/src/registry.rs) is the executable definition; runtime validation also checks state and reason consistency. A valid payload is:

```json
{
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "source_node": "eos/hardware/mock/arm_observer",
  "sequence": 1,
  "sampled_at_monotonic_ns": 1000000000,
  "joint_names": ["joint_1", "joint_2", "joint_3", "joint_4", "joint_5", "joint_6"],
  "joint_positions_rad": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
  "state": "ready",
  "reason_code": null
}
```

The monitor rejects stale or invalid observations; the [arm monitor API][doc:interfaces.server.eos.eos-mock-arm-observation] exposes the current status-pool snapshot.

<a id="manipulator--data-payloads"></a><a id="joint-state"></a><a id="joint_statev02"></a><a id="doc-types-hardware-jointstatev02"></a>

### `joint_state@v0.2`

`sample`, ordered `joint_names`, `position_rad`, and `velocity_rad_s`; EOS checks that vector lengths match.

The `joint_state@v0.2` schema requires all four fields and rejects unknown fields. `joint_names` is a nonempty array of unique nonempty strings; `position_rad` and `velocity_rad_s` are nonempty arrays of finite numbers in rad and rad/s. The three arrays must have matching lengths. The [shared sample schema][doc:types.hardware.sample] supplies source time, clock, sequence, and frame. See the [registry schema](../../../../eos/core/profile/src/registry.rs).

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "joint_names": ["shoulder", "elbow"],
  "position_rad": [0.1, -0.2],
  "velocity_rad_s": [0.0, 0.0]
}
```

<a id="manipulator--data-payload-fields"></a><a id="end-effector-pose-command"></a>

### `end_effector_pose_command@v0.1`

An absolute pose specifies `reference: "absolute"` and a nonempty `frame_id` supported by the adapter. A relative pose specifies `reference: "relative"` and omits `frame_id`. The relative transform is composed with the measured tool frame at command execution. Both forms require `position_m` with three finite coordinates in metres and `orientation_quat_xyzw` with four finite components of a unit quaternion. Adapters enforce supported frames, workspace and convergence limits. The descriptor uses version `0.1` and JSON v1, with a maximum encoded payload of 16,384 bytes.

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
  - [Mobile base](base.md)
  - [Camera](camera.md)
  - [Chore requests](chore.md)
  - [Hand and gripper](hand.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:project]: <../../../../README.md>
[doc:types.hardware]: <../hardware.md>
[doc:types.hardware.sample]: <../hardware.md#doc-types-hardware-sample>
<!-- doc-links:end -->
