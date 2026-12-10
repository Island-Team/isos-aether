<a id="doc-nodes-ei-cognition-context-bounded-target-execution"></a>

# Bounded target execution

[中文][doc:node.ei-cognition.context.target:zh] | [Robot context node][doc:node.ei-cognition.context.robot] > Bounded target execution

In the RoboCasa demo, the default `target_control = false` gives the model one typed command per answer. Enable `target_control` in both the context node and the command bridge to let the model select a bounded relative target. Connect context `motion` output to bridge `motion` input. The context node tracks fresh measured feedback and sends standard hardware steps in sequence before it requests another model answer.

Controls are eligible when their capability metadata declares the motion frames and conversions. EI relies on that metadata for physical gains. Commands continue through the existing EOS hardware and Dispatcher contracts.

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

<!-- doc-links:start -->
[doc:node.ei-cognition.context.robot]: <robot.md>
[doc:node.ei-cognition.context.target:zh]: <../../../../../../docs_cn/specs/node/ei/cognition/context/target_cn.md>
[doc:nodes.ei.bridge.command]: <../../bridge/command.md>
<!-- doc-links:end -->
