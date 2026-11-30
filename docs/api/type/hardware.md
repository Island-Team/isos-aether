# Shared hardware payloads

<a id="data-payloads"></a><a id="observation-sample"></a><a id="common-observation-fields"></a>

## Common observation fields

These hardware data IDs include the standard `joint_position_command@v0.2` used by the starter and package manipulators. The observation-only `arm_monitor_state@v0.2` remains separate. This first version uses `version:"0.2"`, `media_type:"application/json"`, and `codec:"json_v1"` for these descriptors. Structured values use finite numbers and SI units. Command identity, sequence, deadline, run fence, and admission belong to the Dispatcher envelope rather than these payloads.

<a id="shared-sample-schema-and-example"></a>
**Shared `sample` schema and example:**

Every observation using this shape requires the four fields below; unknown fields reject. This is the common object embedded in `image_frame`, `base_state`, `joint_state`, `pose_state`, and `gripper_state`.

| Field | Type and constraint |
| --- | --- |
| `source_time_ns` | Nonnegative integer nanoseconds in the declared clock. |
| `clock` | `system`, `simulation`, or `monotonic`. |
| `sequence` | Nonnegative integer. |
| `frame_id` | Nonempty string, at most 128 characters. |

```json
{
  "source_time_ns": 1000000000,
  "clock": "monotonic",
  "sequence": 7,
  "frame_id": "arm_base"
}
```

<a id="pose-state"></a><a id="pose_statev02"></a>

## `pose_state@v0.2`

`pose_state@v0.2` requires `sample`, `position_m` (exactly three finite metre values), and `orientation_xyzw` (exactly four finite quaternion values); unknown fields reject. The adapter also checks unit norm and the declared frame. Its [registry schema](../../../eos/core/profile/src/registry.rs) gives the machine-readable shape.

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "position_m": [
    0.4,
    0.0,
    0.3
  ],
  "orientation_xyzw": [
    0.0,
    0.0,
    0.0,
    1.0
  ]
}
```

These types are shared by the EOS skill, dispatcher, mock hardware, observation, and interface nodes. Their exact IDs are graph port identities; a producer and consumer must agree on the ID and JSON v1 schema. The owner validates every value before use.

<a id="joint-position-command"></a><a id="joint_position_commandv02"></a><a id="doc-types-hardware-jointpositioncommandv02"></a>

## `joint_position_command@v0.2`

The standard joint-position command shared by mock and package manipulators. Version `0.2`, media type `application/json`, codec `json_v1`, maximum payload 16,384 bytes. Input and admitted output use the same schema. The selected port determines the part; the payload contains no target or authorization fields.

| Field | Type and validation | Unit | Required/default |
| --- | --- | --- | --- |
| `joint_names` | Nonempty array of unique nonempty strings; must fully match declared hardware joint order | — | Required; no default |
| `position_rad` | Nonempty finite numeric array; same length as joint names; within hardware limits | rad | Required; no default |

Values are absolute target positions, not increments. Unknown fields reject. The mock requires its declared six joints; package adapters use their own declarations. The [registry schema](../../../eos/core/profile/src/registry.rs) defines structure; the hardware boundary checks order, length, health, and limits.

```json
{
  "joint_names": [
    "joint_1",
    "joint_2",
    "joint_3",
    "joint_4",
    "joint_5",
    "joint_6"
  ],
  "position_rad": [
    0.05,
    -0.04,
    0.03,
    -0.02,
    0.01,
    -0.01
  ]
}
```

<a id="joint-delta-command"></a><a id="joint_delta_commandv02"></a><a id="doc-types-hardware-jointdeltacommandv02"></a>

## `joint_delta_command@v0.2`

Joint increments accepted by the single-part Dispatcher in delta mode. Version `0.2`, media type `application/json`, codec `json_v1`, maximum payload 16,384 bytes; the port contract is `isos/joint_delta_command@v0.2/1.0`. This is a Dispatcher input representation, not an additional hardware command route. The selected part converts it to the existing absolute joint-position contract before release.

| Field | Type and validation | Unit | Required/default |
| --- | --- | --- | --- |
| `joint_names` | Nonempty array of unique nonempty strings; fully matches the selected hardware's declared joint order. | — | Required; no default |
| `delta_rad` | Nonempty array of finite numbers with the same length as `joint_names`; each increment is subject to the resolved target's hardware limits. | rad | Required; no default |

Unknown fields reject. Positive and negative values are increments in the configured direction for each joint. A zero increment requests the current observed position; it does not bypass readiness or admission. The payload contains no run identity, authorization, endpoint, or retry policy. Those remain in the owner admission context. Reusing a command ID with different increments rejects; an identical retry does not accumulate another increment.

```json
{
  "joint_names": [
    "joint_1",
    "joint_2",
    "joint_3",
    "joint_4",
    "joint_5",
    "joint_6"
  ],
  "delta_rad": [
    0.05,
    -0.04,
    0.03,
    -0.02,
    0.01,
    -0.01
  ]
}
```

<a id="arm-monitor-state"></a><a id="arm_monitor_statev02"></a><a id="doc-types-hardware-armmonitorstatev02"></a>

## `arm_monitor_state@v0.2`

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

All fields are required and unknown fields reject. [`builtin_data_schema`](../../../eos/core/profile/src/registry.rs) is the executable definition; runtime validation also checks state and reason consistency. A valid payload is:

```json
{
  "run_id": "run_1",
  "revision": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "source_node": "eos/hardware/mock/arm_observer",
  "sequence": 1,
  "sampled_at_monotonic_ns": 1000000000,
  "joint_names": [
    "joint_1",
    "joint_2",
    "joint_3",
    "joint_4",
    "joint_5",
    "joint_6"
  ],
  "joint_positions_rad": [
    0.0,
    0.0,
    0.0,
    0.0,
    0.0,
    0.0
  ],
  "state": "ready",
  "reason_code": null
}
```

The monitor rejects stale or invalid observations; the [arm monitor API][doc:interfaces.server.eos.eos-mock-arm-observation] exposes the current status-pool snapshot.

<a id="manipulator--data-payloads"></a><a id="joint-state"></a><a id="joint_statev02"></a><a id="doc-types-hardware-jointstatev02"></a>

## `joint_state@v0.2`

`sample`, ordered `joint_names`, `position_rad`, and `velocity_rad_s`; EOS checks that vector lengths match.

The `joint_state@v0.2` schema requires all four fields and rejects unknown fields. `joint_names` is a nonempty array of unique nonempty strings; `position_rad` and `velocity_rad_s` are nonempty arrays of finite numbers in rad and rad/s. The three arrays must have matching lengths. The [shared sample schema](#observation-sample) supplies source time, clock, sequence, and frame. See the [registry schema](../../../eos/core/profile/src/registry.rs).

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "arm_base"
  },
  "joint_names": [
    "shoulder",
    "elbow"
  ],
  "position_rad": [
    0.1,
    -0.2
  ],
  "velocity_rad_s": [
    0.0,
    0.0
  ]
}
```

<a id="image-frame"></a><a id="doc-types-hardware-imageframev02"></a>

## `image_frame@v0.2`

`image_frame@v0.2` uses JSON v1 and the shared observation sample structure.

| Field | Type / unit | Validation |
| --- | --- | --- |
| `sample` | object / source clock | Required source_time_ns, clock, sequence and frame_id; see [sample](#observation-sample). |
| `width_px`, `height_px` | integer / px | Required positive dimensions. |
| `encoding` | enum / — | Required jpeg or rgb8. |
| `data` | string / base64 | Required bounded image bytes; decoded rgb8 length equals width × height × 3 and decoded JPEG dimensions must match. |

The built-in descriptor recommends a 20 MiB encoded JSON payload and uses that bound by default. An explicitly admitted image pool or source observation may select a larger finite byte limit; EOS propagates that limit through the source, pass-through writer and matching export caches and checks the complete memory plan. There is no fixed 4K, 8K or other resolution ceiling in this payload type. Dimensions, encoding, byte length and the exact schema still require validation; unsupported device, codec or transport paths can impose separate limits. Other registered types retain their descriptor byte ceilings. See [pool sizing][doc:sdk.eos.pools]. Unknown fields reject. Exact schemas are in [registry](../../../eos/core/profile/src/registry.rs).

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "camera_optical"
  },
  "width_px": 2,
  "height_px": 2,
  "encoding": "rgb8",
  "data": "AAAAAAAAAAAAAAAA"
}
```

This is the domain payload, not the binary WebSocket framing. Actual Vision JPEG delivery and external native capture support remain constrained by their separate interfaces. Registering this type supplies no camera or capture route.

EOS native [media ABI v3][doc:sdk.native.binary-media-abi-v3] carries the same fields as small JSON metadata with raw image bytes separately; `data` is omitted only at that qualified native boundary. JSON payloads retain the exact base64 field above. This transport optimization does not change the domain type ID or its version.

<a id="point-cloud"></a>

## `point_cloud@v0.2`

`point_cloud@v0.2` is a bounded JSON XYZ cloud. Its registered schema in [the node declarations](../../../contract/schemas/node/point_cloud.v0.2.schema.json) is authoritative.

| Field | Type / unit | Meaning and validation |
| --- | --- | --- |
| `frame_id` | string / coordinate-frame identity | Required nonblank value, at most 128 characters. |
| `clock` | enum / clock domain | Required `system`, `monotonic` or `simulation`. |
| `source_time_ns` | integer / ns | Required nonnegative source measurement timestamp. |
| `sequence` | integer / sample sequence | Required nonnegative producer sequence, distinct from pool publication order. |
| `points` | array / metres | Required, at most 262144 entries; each is exactly three finite coordinates within ±1000000 metres. Empty clouds are allowed. |

Unknown fields reject; encoded payload is at most 16 MiB. This declaration provides a data format, not a point-cloud capture, calibration, filtering or fusion algorithm. The older `point_cloud_ref@v0.2` remains a separate artifact-reference contract.

<a id="base-state"></a>

## `base_state@v0.2`

`sample`, `x_m`, `y_m`, `yaw_rad`, `vx_m_s`, `vy_m_s`, and `yaw_rate_rad_s`. Pose (`x_m`, `y_m`, `yaw_rad`) uses the observation sample frame; linear velocities (`vx_m_s`, `vy_m_s`) use the selected hardware body command frame. The hardware declaration identifies both frames; a command frame is not inferred from the device ID.

<a id="base-twist-command"></a>

## `base_twist_command@v0.2`

`frame_id`, `vx_m_s`, `vy_m_s`, `yaw_rate_rad_s`, and `lease_ms`. EOS checks frame and lease bounds.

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

The [registry schemas](../../../eos/core/profile/src/registry.rs) require all listed fields and reject additional fields. Numeric values must be finite.

<a id="gripper-state"></a>

## `gripper_state@v0.2`

`sample`: required common observation object; `channels`: 1–32 objects with nonempty `name` ≤64, finite numeric `value`, and nonempty `unit` ≤32. Channel objects reject unknown fields.

A valid JSON payload:

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "simulation",
    "sequence": 7,
    "frame_id": "gripper_base"
  },
  "channels": [
    {
      "name": "opening",
      "value": 0.04,
      "unit": "m"
    }
  ]
}
```

<a id="gripper-binary-command"></a>

## `gripper_binary_command@v0.2`

`action`: `open` or `close`.

A valid JSON payload:

```json
{
  "action": "open"
}
```

<a id="control-mode-command"></a>

## `control_mode_command@v0.2`

`mode`: nonempty string ≤64, admitted only if advertised by the adapter.

A valid JSON payload:

```json
{
  "mode": "position"
}
```

<a id="sample-request"></a>

## `sample_request@v0.2`

Version 0.2, application/json, json_v1; maximum encoded payload 16,384 bytes, with unknown fields rejected.

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `source_time_ns` | integer ≥0 | ns | Requested source time | required; no default |
| `sequence` | integer ≥1 | samples | Requested sample sequence | required; no default |
| `frame_id` | nonempty string ≤128 | — | Declared frame | required; no default |
| `clock` | monotonic | — | Clock identity | required constant |

A valid JSON payload:

```json
{
  "source_time_ns": 1000000000,
  "sequence": 7,
  "frame_id": "camera_optical",
  "clock": "monotonic"
}
```

<a id="normalized-axes-command"></a>

## `normalized_axes_command@v0.2`

`axes`: map of 1–32 declared axis names to finite numbers from −1 to 1; `lease_ms`: integer 1–1000.

A valid JSON payload:

```json
{
  "axes": {
    "lift": 0.5
  },
  "lease_ms": 100
}
```

<a id="data-payload-fields"></a><a id="normalized_axes_commandv02"></a><a id="manipulator--data-payload-fields"></a>

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Shared data types][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Shared EI cognition data types](cognition.md)
  - [Scene data types](scene.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:project]: <../../../README.md>
[doc:sdk.eos.pools]: <../sdk/eos/pools.md>
[doc:sdk.native.binary-media-abi-v3]: <../sdk/native.md#doc-sdk-native-binary-media-abi-v3>
[doc:types]: <../type.md>
<!-- doc-links:end -->
