<a id="doc-nodes-ei-cognition-context-bounded-target-execution"></a>

# Bounded target execution

`target_control` defaults to `false`, which lets the model select one typed command per answer in the RoboCasa demo. To use target mode, enable it on both context and command bridge, and connect context `motion` output to bridge `motion` input. In target mode the model selects a bounded relative target; context executes that target using fresh measured feedback and sequenced standard hardware steps before requesting another model answer. No EOS hardware command or Dispatcher contract changes. Only controls with explicit capability motion metadata are eligible: EI never invents physical gains from normalized axes.

Base targets use `translation_m` (two components) and `yaw_rad`; arm targets use `translation_m` (three components) and `rotation_vector_rad` (three components); torso uses `delta_m`; gripper uses `action`. Base translation uses the initial local heading. Arm translation and axis-angle rotation use the advertised measured pose frame; absolute poses are not accepted. Motion metadata supplies the supported frames and conversions. Movement targets include normalized `effort` capped at 0.5 and a finite `timeout_seconds` of at most 20 seconds; gripper targets also have a timeout. Effort bounds controller input and does not guarantee a speed in metres per second. The command bridge owns target admission; see [command bridge][doc:nodes.ei.bridge.command].

The target payload schema rejects extra fields and requires finite values. The following limits apply in target mode; component tolerances require every listed component to pass.

| Target | Accepted displacement | Measured completion tolerance |
| --- | --- | --- |
| Base | Translation vector norm ≤0.25 m; `abs(yaw_rad)` ≤0.5 rad | Each planar position error ≤5 mm; yaw error ≤0.02 rad |
| Arm | Translation vector norm ≤0.1 m; rotation-vector norm ≤0.5 rad | Each position error ≤3 mm; each rotation-error component ≤0.02 rad |
| Torso | `abs(delta_m)` ≤0.05 m | Joint position error ≤2 mm |
| Gripper | `action` is `open` or `close`, using declared endpoint channels | Each declared channel error ≤2 mm; does not prove grasp |

Movement `effort` is 0.05 through the profile's `max_effort`, which cannot exceed 0.5. Every target requires `timeout_seconds` from 0.2 through 20 seconds. The timeout uses wall-clock time, including dispatch and observation. Execution also stops at 400 steps. Capability `motion.step_seconds` must be 0.01 through 0.1 seconds. Only explicitly qualified adapters that apply one environment step per command and reset the input afterward are supported; native persistent velocity profiles are not qualified for this executor.

The target loop reads measured state, computes remaining error and requests one bounded step from the command bridge at the configured `step_seconds`. Each step still requires EOS Dispatcher admission and a matching receipt before proceeding. Fresh measurements are mandatory. `status.motion` exposes target progress, and the following model context includes final execution evidence. Target completion means the measured local motion target was reached, not that the operator task succeeded. Timeout, failed or uncertain execution ends the session without replay. This is bounded local target control; global planning, reachability and collision checking are not established by it. Simulation advances through these command steps; no autonomous idle physics loop is implied.

A goal replacement drops unsent target steps; an already admitted step settles before the next goal proceeds. The existing session iteration budget remains in force. The model does not select a new action during target execution. Stop remains final until a new Run.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Robot context node][doc:node.ei-cognition.context.robot]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei/cognition/context</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Robot context node](robot.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition.context.robot]: <robot.md>
[doc:nodes.ei.bridge.command]: <../../bridge/command.md>
[doc:project]: <../../../../../../README.md>
<!-- doc-links:end -->
