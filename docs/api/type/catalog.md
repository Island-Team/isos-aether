# Built-in descriptor catalog

<a id="data_types--isolated-library-and-scene-descriptor-identities"></a>

## Isolated library and scene descriptor identities

The isolated node library uses the owner-profile representation `0.2.1` and node type suffix `@v0.2`; the saved graph remains `0.2.1`. It preserves the starter's existing data meanings. Its additional JSON v1 descriptors use exact IDs; the owning interfaces define their fields and executable validation. New isolated handler input ports are optional declarations; direct owner calls do not create a graph edge or route. The scene descriptors below have no handler or port.

| Owner | Existing registered IDs | Additional IDs |
| --- | --- | --- |
| EI | `resource_bundle@v0.2`, `observation_set@v0.2`, `context_snapshot@v0.2`, `selected_mission@v0.2`, `primitive_proposal@v0.2`, `health_update@v0.2` | `language_instruction@v0.2`, `vla_input@v0.2`, `grounded_goal@v0.2`, `motion_proposal@v0.2`, `prediction@v0.2`, `memory_reference@v0.2` |
| EOS | `image_frame@v0.2`, `joint_state@v0.2` and the existing hardware and arm types below | `sample_request@v0.2`, `physical_event@v0.2`, `device_status@v0.2`, `stop_request@v0.2`, `stop_latch@v0.2`, `evidence_record@v0.2`, `episode_reference@v0.2`, `gap_record@v0.2`, `manifest_request@v0.2`, `dataset_manifest_reference@v0.2` |
| EOS scene data only | — | `depth_frame_ref@v0.2`, `segmentation_mask_ref@v0.2`, `point_cloud_ref@v0.2`, `physical_detection@v0.2`, `imu_sample@v0.2`, `force_torque_sample@v0.2`, `tactile_sample@v0.2`, `contact_event@v0.2`, `audio_chunk_ref@v0.2` |

These names are distinct meanings, not aliases. EI owns cognition and proposal semantics; an EI motion proposal is never an EOS command. EOS owns measurements, physical status, evidence provenance, and Dispatcher admission. The [EI isolated library][doc:sdk.ei.library.isolated-ei-cognition-nodes] and [EOS isolated library][doc:sdk.eos.library.isolated-eos-node-library] specify direct handler validation, unavailable states, and Stop behavior. The [EOS scene data contract][doc:types.scene.eos-physical-scene-data] specifies the descriptor-only types and their limits.

The mock graph uses the JSON v1 [activation][doc:types.button-activation] and [joint-position command][doc:types.hardware.jointpositioncommandv02] descriptors. See [EOS arm control][doc:interfaces.server.eos.eos-demo-arm-activation] for command admission.

The general EOS hardware declarations add `image_frame@v0.2`, `base_state@v0.2`, `joint_state@v0.2`, `base_twist_command@v0.2`, and `joint_position_command@v0.2`. They use JSON v1 descriptors and exact edge type identity. See the [EOS general hardware contract][doc:sdk.eos.hardware.general-eos-hardware-declarations] for their semantics and command admission boundary.

<a id="doc-types-button-activation"></a>

## Activation event

`button_activation@v0.2` carries a single activation through a graph. Consumers use the event ID to correlate delivery with its result. The JSON object admits two fields, both required.

| Field | Value |
| --- | --- |
| `event_id` | A string of 1–64 ASCII letters, digits, underscores, periods or hyphens. Use a fresh ID for a distinct activation. |
| `kind` | The literal string `"activate"`. |

```json
{
  "event_id": "click-1",
  "kind": "activate"
}
```

The registered JSON v1 encoding is bounded to 1,024 bytes. See the [canonical payload schema](../../../contract/schemas/node/button_activation.v0.2.schema.json) and [button delivery and duplicate handling][doc:nodes.isos.ui.input.button-group-interface].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Datatype interfaces][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Shared EI cognition data types](cognition.md)
  - [Datatype descriptors and registration](descriptors.md)
  - [Shared hardware payloads](hardware.md)
  - [Scene data types](scene.md)
- Subfolders:
  - [hardware/](hardware/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:nodes.isos.ui.input.button-group-interface]: <../../specs/node/isos/ui/button.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:project]: <../../../README.md>
[doc:sdk.ei.library.isolated-ei-cognition-nodes]: <../../specs/core/ei/library.md#doc-sdk-ei-library-isolated-ei-cognition-nodes>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <../../specs/core/eos/adapters.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../specs/core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:types]: <../type.md>
[doc:types.button-activation]: <catalog.md#doc-types-button-activation>
[doc:types.hardware.jointpositioncommandv02]: <hardware/manipulator.md#doc-types-hardware-jointpositioncommandv02>
[doc:types.scene.eos-physical-scene-data]: <scene.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
