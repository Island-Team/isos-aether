# Hand and gripper

This page supports main-chain type review. Draft entries describe request intent and candidate inputs. Type IDs, encoding, validation and routing are pending.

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
  - [Manipulator](manipulator.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README.md>
[doc:types.hardware]: <../hardware.md>
<!-- doc-links:end -->
