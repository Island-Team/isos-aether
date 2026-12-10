# Hand and gripper

[中文][doc:types.hardware.hand:zh] | [Shared hardware payloads][doc:types.hardware] > Hand and gripper

The current gripper payload requests a binary open or close action. The draft hand and gripper requests describe additional control goals and candidate inputs. Their type IDs, encoding, validation, and routing are pending.

| Request | Inputs | Status |
| --- | --- | --- |
| Open / close | Binary gripper action | Current payload |
| Set aperture | Target jaw separation in metres | Draft |
| Set grip force | Requested force in newtons | Draft |
| Set finger positions | Ordered finger joint names and target angles in rad | Draft |
| Set finger velocities | Ordered finger joint rates in rad/s with a lease | Draft |
| Select grasp preset | Configured grasp identifier | Draft |
| Hold grasp | Request to hold the current grasp | Draft |
| Release grasp | Request to release the held object | Draft |

## Current payloads

<a id="gripper-state"></a>

### `gripper_state@v0.2`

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
  "channels": [{"name": "opening", "value": 0.04, "unit": "m"}]
}
```

<a id="gripper-binary-command"></a>

### `gripper_binary_command@v0.2`

`action`: `open` or `close`.

A valid JSON payload:

```json
{
  "action": "open"
}
```

<!-- doc-links:start -->
[doc:types.hardware]: <../hardware.md>
[doc:types.hardware.hand:zh]: <../../../../docs_cn/api/type/hardware/hand_cn.md>
<!-- doc-links:end -->
