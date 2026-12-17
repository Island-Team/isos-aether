# Applied robot hardware profile

[中文][doc:design.isos.robot-profile:zh] | [Model control of simulated robots][doc:design.isos.robot] > Applied robot hardware profile

The Robot Profile is a fixed pool-layer node that exposes the selected robot's identity, observation reference and callable control reference. IsOS prepares both outputs during Apply. The status pools provide live measurements and control eligibility. Mission uses the callable reference to build typed actions.

## Hardware package template

Use the same declaration pattern for each device, including cameras, arms and user-defined hardware. A robot can combine devices from several verified packages. The saved graph supplies the robot ID and display name and selects the device instances. The package supplies the device description and its adapter.

| Authoring surface | What the author supplies |
| --- | --- |
| Datatype source | Reuse an existing exact datatype or declare a versioned custom datatype. For Protobuf, use structured field options to describe the meaning of every command and observation field, including nested fields. Supply units, frames and positive directions where relevant. Declare actual wire constraints and payload bounds. Build projects the options into the registered descriptor. |
| Hardware node declaration | Describe the device and declare each typed observation output and optional command input. Declare operator settings, capabilities, implementation and required owner interfaces through the EOS SDK. A read-only device declares no commands. A control-only device can omit observation outputs where its admitted control contract allows it. |
| Verified package | Bundle the exported node declaration, custom datatype descriptors and adapter implementation under the normal manifest and verification workflow. SDK-exported node declarations provide the node profile. |
| Deployment configuration | Select the exact package and device, set the declared instance values, select which observation outputs feed typed status pools and bind selected command inputs through Dispatcher. Inspection presents effective public settings and their provenance alongside the verified field descriptions. |

The adapter implements device communication, health, sampling, commands and applicable Stop behavior. The template supports new devices through existing qualified EOS interfaces and registered codecs. Use the package posture example for the typed command authoring path. [EOS node SDK][doc:sdk.eos] · [Protobuf datatypes][doc:sdk.node.protobuf] · [Posture example][doc:examples.eos-capability]

## Apply

Set `robot.profile_node` in the saved graph to opt in. Its value is the exact saved path of the robot’s single `eos.pool.status.robot_profile@v0.2` instance. A read-only robot can opt in with an empty control list. Graphs that omit both the selection and the node retain their current behavior. The graph selects the EOS instance hosting the profile node. The manager assembles the robot-wide artifact from owner-validated declarations. Deployment currently supports one EOS instance. Hosting the artifact carries no additional pool or command access.

1. Verify the saved graph revision, selected hardware, package receipts and effective configuration. Resolve logical device IDs using the saved hardware registry where present and bind their node paths to their owning EOS instances.
2. Resolve each selected observation member to its admitted status pool, producer port and exact datatype descriptor. Retain the configured member ID and freshness policy. When a pool uses an ingest writer, preserve the verified hardware origin in the reference. Resolve observation bindings against the selected owner and preserve that owner's sampling rules.
3. Resolve each selected control through its existing Dispatcher part to the exact target command input and registered datatype. IsOS 1.1 controls use `settings.capability_bindings` with the typed prerequisite and completion-evidence checks. For authored `settings.capabilities.controls`, match the existing IsOS 1.0 command port, Dispatcher part, hardware target and observation prerequisites. Its argument schema adds constraints to the registered datatype. Save the selected control binding before Apply so operators can inspect the route.
4. Build the raw profile and render Markdown from it. Store both with the applied generation and an integrity manifest. Publish the applied generation only after all owner validations and output bounds pass. Reapply after a change to the selected hardware, bindings, descriptors, or configuration. Run verifies the same applied inputs before exposing the profile.

Reject missing or duplicate required profile nodes, invalid host placement, unresolved required resources, incompatible datatype references, ambiguous device identities, and invalid Dispatcher bindings. Report the relevant node, control or member in the diagnostic. The hardware template calls for field descriptions for newly authored types. A supported older descriptor can retain a missing description, which the reference explicitly marks as undocumented. A failed Apply preserves the previous applied generation.

## Raw profile and generated programming reference

The Markdown reference lists observation sources and datatype IDs. It spells out callable control arguments and their deployment constraints. Full observation schemas remain in the raw profile.

The raw output uses `robot_profile@v0.1`. The Markdown string uses `robot_profile_markdown@v0.1`. Each view has a 32,768-byte encoded JSON limit.

| Section | Content |
| --- | --- |
| Robot and generation | Robot identity and name, applied revision, and profile digest |
| Devices | Stable logical device ID, human-readable description, owning EOS instance, selected node identity, exact package provenance where applicable, and allowlisted effective configuration |
| Observations | Member and device IDs, typed source binding, exact descriptor reference, read meaning, and freshness policy |
| Controls | Stable control ID and callable name, logical device, argument datatype reference, existing admitted Dispatcher binding and digest, observation prerequisites, and described result and completion semantics |
| Datatypes | Deduplicated exact descriptors referenced by observations and controls, with field meanings and physical metadata |

Use the same descriptor identity as the SDK registry. Canonically order devices, members, controls and descriptors by their stable IDs. Derive the profile digest from canonical content before adding the digest field. The generation manifest binds the two encoded outputs. Publish only the public configuration selected for inspection. Exclude credentials, private paths, endpoints and calibration artifacts. Charge byte bounds for both views before committing the generation and reject oversized profiles without truncating schemas or control lists.

Generate a code-style signature for **every** selected control. Encode the EOS instance and control ID into a valid callable name. Escape punctuation so different IDs retain different names. Record the exact callable-to-control mapping in the raw profile. Show nested records, arrays, enum choices and alternatives in the reference as supported by the exact descriptor. Preserve the distinction between absent and nullable fields where the datatype supports it. Where a wire key is unsuitable as an identifier, document the exact key in a structured argument. Escape package-authored prose as reference data when rendering Markdown.

When the graph selects IsOS 1.0 controls, the applied artifact includes a `legacy_control_policies` object keyed by the same callable names. Each entry contains the graph's `argument_schema` and any declared `units`, `frame`, `positive_directions`, `motion`, and `stop_payload`. The Markdown includes those constraints and operational details. The control binding digest includes the resolved route, registered descriptor, prerequisites and policy. The artifact also records `legacy_control_policies_digest`, the SHA-256 of that compact JSON object with sorted keys, under the same 32,768-byte limit. Callers validate arguments against both the registered descriptor and the selected policy. EOS owns command admission and Stop.

For example, a package can describe a gripper with a position observation and a requested opening. Its generated reference could contain this illustrative signature.

```python
control_primary__opening_args = TypedDict("control_primary__opening_args", {
    "opening_m": float,
})
def control_primary__opening(arguments: control_primary__opening_args) -> Action: ...
```

Each callable returns one typed `Action` for `append_step` or `replace_step`. Execution validates its arguments and submits actions on the selected Dispatcher lane. Dispatcher owns runtime admission and reports a receipt. Evidence that the gripper reached its target comes from observations. [Dispatcher design][doc:design.eos.dispatcher]

## Fixed pool node

The Robot Profile node has two read-only outputs, `profile_raw` and `profile_markdown`. It has zero graph inputs and no periodic work. On Run the selected pool host exposes both views from one immutable applied artifact. Repeated reads return the same values for that generation, including before live observation warm-up. Reads obey host grants, byte budgets and run fencing. Stop closes run-local reads and rejects late publication. The saved applied artifact remains available through authorized IsOS inspection.

Store this data as an applied configuration resource in the pool host, with one retained value per format. Ordinary status pools continue to retain live samples with freshness limits and cursors. The Robot Profile has no sample age or history. Device measurements, timestamps, health and live control availability remain in the runtime snapshot. Profile publication grants no new data or command route. Each consuming route needs the ordinary owner qualification.

Graph admission rejects removal of the selected node, a second instance, or an instance without the selection. To disable the feature, remove the node and its `robot.profile_node` selection together. The owner serves the outputs through the existing run-fenced latest-output inspection path. Graph connections from the profile require a separately qualified route.

For a graph with an existing EOS instance named `primary`, add the following entries to the existing robot and node maps.

```json
{
  "robot": {
    "id": "robot",
    "name": "Robot",
    "profile_node": "eos/primary/pool/status/profile"
  },
  "nodes": {
    "eos/primary/pool/status/profile": {
      "node_type": "eos.pool.status.robot_profile@v0.2",
      "label": "Robot profile"
    }
  }
}
```

Declare status pools to select observations. Add `settings.capability_bindings` to a status snapshot node to select typed Dispatcher controls. Apply the graph, then inspect the verified profile and read the retained outputs during a run.

```sh
isos node info eos/primary/pool/status/profile --json
isos node echo eos/primary/pool/status/profile profile_raw --once
isos node echo eos/primary/pool/status/profile profile_markdown --once
```

## Qualification

The isolated Mock CLI smoke passed Apply, Launch, both profile reads and confirmed Stop. Apply rejected a missing profile node, and output reads rejected after Stop. Run `cargo test -p eos-runtime --test proto_capability` for the typed package fixture, which verifies immutable profile reads alongside advancing live state.

Run `cargo test -p eos-profile --test capability` and `cargo test -p isos-server --bin isos robot_profile` to check legacy route reconciliation, argument policy identity, typed capability resolution and callable reference generation. EOS setup also rendered the four selected MuJoCo controls from the matching saved projection and installed source package.

Exercise an exact verified custom actuator release and a read-only device with a custom observation descriptor. Verify that Apply and installed Run expose identical profile bytes for the same generation, that repeated reads leave the profile unchanged while observations advance, and that the raw and Markdown views cover the same controls and fields. Exercise duplicate callable-name candidates, nested arguments, and an unavailable prerequisite. When the deployment supports multiple EOS instances, qualify the combined artifact across those owners. Reject missing or duplicate profile nodes, unbound controls, wrong command and observation types, modified applied bytes and output overflow. Confirm authorized inspection, run-local read fencing after Stop, and compatibility for a graph that does not select the feature.

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../eos/dispatcher.md>
[doc:design.isos.robot]: <robot.md>
[doc:design.isos.robot-profile:zh]: <../../../../docs_cn/specs/core/isos/robot-profile_cn.md>
[doc:examples.eos-capability]: <../../../../examples/eos-capability/README.md>
[doc:sdk.eos]: <../eos/node-sdk.md>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf.md>
<!-- doc-links:end -->
