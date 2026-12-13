# Robot context node

[中文][doc:node.ei-cognition.context.robot:zh] | [Build inference requests from robot state and goals][doc:nodes.ei.cognition.context] > Robot context node

**Node declarations** [`robot_event`](../../../../../../ei/node/cognition/context/robot_event/__init__.py)

<a id="doc-nodes-ei-cognition-context-eicognitioncontextrobotv02"></a>

The event-based robot graph uses `ei.cognition.context.robot_event@v0.2` to correlate a command with its receipt. The node accepts `command_receipt@v0.2` from `eos.dispatcher.parts.control_event@v0.2` and matches successful, failed, and uncertain outcomes by `event_id`.

The demo's explicit System-1 context session reads the authored combined EOS snapshot and selected agent image, retains the operator goal, and publishes context for a separate llama node. It constructs no model client and submits no hardware commands. The legacy encapsulated robot node remains available for existing saved graphs.

Inputs are `goal` and `feedback` (`text_message@v0.1`), `snapshot` (`robot_snapshot@v0.1`), `image` (`image_frame@v0.2`), `receipt` (`command_receipt@v0.2`), and owner-operated `start`/`stop` (`model_control@v0.2`). Outputs are `intent` and `text` (`text_message@v0.1`), `snapshot`, `image`, and `cancel` (`model_control@v0.2`). Goal, snapshot, image and receipt use admitted Unix owner interfaces; local graph publications use in-process SDK delivery. Snapshot and image publications precede text. `intent` invalidates the command bridge's previously armed context when a goal changes. Connect `cancel` to both llama cancellation and bridge Stop.

**Operation identity:** This robot context and the direct robot host reserve one [foundation identity root][doc:sdk.foundation] per node Run before admitting the first session. The node-owned namespace policy is:

| Indexed suffix under that root | Owner and use |
| --- | --- |
| `_1_<session>_<iteration>` | One-based retained session index and inference iteration; the existing supplied session ID remains the deduplication key. |
| `_1_<session>_<iteration>_<step>` | One-based measured target step; each command retains its exact matching receipt identity. |
| `_2_<dispatcher>` | One-based final Stop branch; no fresh entropy is requested during Stop. |

The bridge uses the same node-owned helpers for step and Stop matching. Canonical Stop before Start derives its namespace from the supplied root and preserves physical Stop behavior; legacy explicit request/step/Stop IDs retain their existing mappings. Allocation failure rejects a new session before its ID is consumed or any command is released. Each inference and measured target step receives a distinct identity within the Run; Stop remains terminal and an uncertain receipt never causes allocation of a replacement command for replay.

The `text` string contains a JSON object with `request_id` and ordered chat `messages`. Instructions and sorted capabilities come first, then retained intent, then volatile measurements, semantic summaries, command counts and the last receipt. Images remain on the separate image port; base64 is never embedded in the text message. All text ports use the same shared text contract, without role-specific type restrictions.

**Session defaults:**

```json
{
  "max_iterations": 8,
  "request_interval_seconds": null,
  "derive_command_lease": false,
  "max_sessions": 256,
  "observation_timeout_seconds": 5,
  "max_snapshot_age_ms": 5000,
  "stop_timeout_seconds": 3,
  "max_image_bytes": 2097152,
  "max_text_bytes": 16000,
  "feedback_timeout_seconds": 90,
  "poll_interval_seconds": 0.05
}
```

**Bounds:** `max_iterations` 1–100; `request_interval_seconds` 0.05–60 when set; `max_sessions` 1–4096; `observation_timeout_seconds` 0.1–60; `max_snapshot_age_ms` 1–60000; `stop_timeout_seconds` 0.1–30; `max_image_bytes` 1–4194304; `max_text_bytes` 1024–16000 encoded bytes; `feedback_timeout_seconds` 0.1–600; `poll_interval_seconds` 0.01–1. SDK execution queue and task limits are also exposed in node settings.

One command is outstanding at a time. The session polls the authored ingress's retained receipt without resubmitting its command. With `request_interval_seconds` unset, it applies `max_iterations` and requires a newly published observation after completion. Rejection, uncertainty, inference failure and feedback timeout end that finite session without replay.

**Periodic direct control.** The RoboCasa demo sets `request_interval_seconds: 1.0` and uses direct command mode. During an active goal, the interval controls when the next inference can begin. The session runs one request at a time and skips elapsed ticks while that request is unsettled. An accepted `wait:true` or a rejected proposal can advance to the next tick without a movement receipt. A released command with an uncertain outcome ends the session without replay. When no fresh snapshot is available, the model receives an empty snapshot without a cached image. An inference failure reported by the provider can be followed by another request on a later tick. The provider owns its inference timeout. The session starts its command feedback timeout when the bridge reports a submission. Periodic mode has no iteration budget. Command identities and receipts still have separate retention bounds. `done:true` ends the goal with an unverified model assessment.

**Model-facing commands.** The demo enables `derive_command_lease` on both this node and the bridge. Context projects the capability schema for the model. See [command bridge][doc:nodes.ei.bridge.command] for the movement lease and decision admission.

Operator Stop is final within the Run and emits cancellation through the graph; owner Run Stop still fences all workers. `status.last_model_image` exposes dimensions, byte count, sample identity and JPEG hash without its body.

Session Stop reports `stop_status:pending` while the graph's cancellation and Dispatcher Stop settle. Only matching EOS Stop receipts produce `stop_status:stopped` and `physical_stop`; a missing, failed or uncertain receipt produces `stop_status:uncertain` with `stop_error`. Cancellation alone never proves physical Stop. If several dispatchers share one ingress's latest-receipt slot, unobserved earlier Stop outcomes remain uncertain; whole-owner Run Stop is the final fallback.

The stateful feedback input retains one pending submitted action and does not treat it as settlement. After a matching actual EOS receipt arrives, the session combines its control ID and payload with goal/session identity and the receipt for `last_action`, then updates submitted/completed counts. The pending slot clears after settlement, goal replacement and Stop. Late action feedback cannot arm another request. Receipt settlement for a replaced goal refreshes the next request without injecting its action or counters into the new goal.

Rejected or uncertain released attempts retain their actual receipt, exact error and bounded action evidence. Submitted counts include those attempts; completed counts increase only for successful completion. Pre-release bridge rejection is recorded as `last_feedback`, not a fabricated EOS command receipt. No failure triggers automatic replay.

**Verification.** From the repository root, run the context and bridge tests below. They exercise serial periodic requests, waiting without movement, missing observations, rejected proposals, derived leases, and matching Stop receipts through the node runtime. Physical Stop latency requires validation on the selected device.

```bash
ei/.venv/bin/python -m pytest -q \
  tests/ei/ei/test_explicit_robot_chain.py \
  tests/ei/ei/test_periodic_robot_context.py \
  tests/ei/ei/test_motion_session.py \
  tests/ei/ei/test_model_input.py \
  tests/ei/ei/test_robot_control.py
```

## Observation–action task mode

`task_control:false` preserves the existing session protocol. Opt-in `task_control:true` adds a bounded FIFO of ordinary goals, parameter clarification and task turns. With the default `task_verify_effects:false`, one user goal may span multiple model turns: one command, wait, clarification or model completion per turn. A matching successful adapter receipt settles that command; it does not end the goal or judge physical success. Explicit `task_verify_effects:true` retains the earlier sequential-plan effect-verification path. Both require `target_control:false`: these are exact native device operations, not simulator-specific target steps. The task policy and parser are node-owned in `robot_event/task.py`; `robot_event/task_runtime.py` composes the existing MissionSession, model and Bridge interfaces. Mission Core retains opaque Plan/Turn records; it does not parse commands or select hardware.

**Graph wiring:** Keep goal, snapshot, optional image, receipt and Bridge feedback bindings. Connect model `text` to context `answer`, and model `result` to context `model_result`. Connect context `arm` to Bridge `context` and context `decision` to Bridge `text`; remove the direct model-text-to-Bridge-text connection. Connect Context `request` to model `request` instead of Context `text` to model `text`; `intent` and `snapshot` retain their existing destinations. Connect `cancel` to Bridge Stop and `model_cancel` to model cancellation: Dispatcher Stop and inference cancellation have different request identities. Bind the model to `input_protocol:"model_input/1"`; the OpenAI-compatible node already requires it. Each request binds the exact image producer/sample/hash or an explicit null image reference. An absent optional image link permits text/state-only tasks. No new EOS route or actuator authority is introduced.

**Compact task text and budgets.** Each model-facing message is a lossless record with one `key=value` field per line; nested records use `{key=value,...}`, arrays use `[value,...]`, strings use JSON double quotes/escaping, and numbers, booleans and null retain their types. Every capability, schema constraint, source identity, current observation, required task baseline and action receipt remains present. There is no task-based capability filtering or silent observation truncation. The parser converts model answers to the existing typed action values; schema validation and Bridge/EOS Dispatcher admission remain mandatory. Proto-declared package commands use the exact registered schema and existing adapter conversion, not model-generated Protobuf bytes.

```text
protocol="robot_task/2"
request_id="<current request>"
snapshot_id="<current snapshot>"
kind="plan"
observation="Measured posture is standing."
message="Sitting down."
actions=[{control_id="<advertised control>",payload={pose={pose="down"}},checks=[]}]
```

The example requires that exact control/payload to be advertised. Quotes and newlines in untrusted strings stay escaped; comments, Markdown and unknown fields reject. Task requests use the dedicated `model_input@v0.1` port, with the [shared inference payload contract][doc:types.cognition] owning its wire fields. There is no independent Context request-byte policy; the earlier `max_model_request_bytes` setting and its 2 MiB gate have been removed. Remove that setting from existing configurations. Encoded `request_bytes` remains diagnostic only. The shared carrier/SDK bounds still apply; removing the task policy does not make transport unbounded. The old `max_text_bytes` still bounds legacy requests and short text outputs, not task inputs. Model token admission is owned by the [model node][doc:nodes.ei.cognition.model]: no separate input-token cap, and a default/maximum 131,072-token window shared by input and reserved output. This is the approved client window ceiling, not a live workstation measurement. Required state is never discarded to fit. A model-token preparation rejection releases no command for that turn and fails the goal without permanently blocking new explicitly started tasks; it never retries an already accepted action. Unknown command delivery and unsuccessful hardware receipts retain the existing blocking behavior.

| Setting | Default | Bound / meaning |
| --- | --- | --- |
| `task_control` | `false` | Enable this opt-in task protocol; rejects with `target_control:true`. |
| `task_verify_effects` | `false` | Verify effects using fresh observations when true; otherwise continue observation–action turns with physical effects unverified. |
| `task_queue_capacity` | `8` | 1–64 waiting goals, FIFO without preemption. |
| `task_queue_bytes` | `65536` | 16384–1048576 UTF-8 bytes of waiting goal text. |
| `task_max_clarifications` | `3` | 1–8 questions per task, also bounded by `max_iterations`. |
| `task_clarification_seconds` | `120` | 1–600 seconds per question, local monotonic time. |
| `task_verification_seconds` | `5` | 0.1–60 seconds of post-receipt effect verification; used only with `task_verify_effects:true`. |

Existing `max_iterations` bounds model turns per task; `max_sessions` also bounds retained input identities. Input digests remain reserved until a new Run; identical replay is a no-op and conflicting identity reuse rejects. The queue rejects on count/byte exhaustion without eviction. At most one task executes. New goals do not invalidate the active task. The first session requires Start, which Workbench sends after accepting the goal; model completion, verified-plan completion or an unsupported task permits automatic selection of the next waiting goal. Failure, missing required admission inputs, model failure, uncertainty and Stop inhibit progression; there is no automatic physical-command replay. Queues and the eight-entry recent task history are process-local and do not survive a Run.

**Current lifecycle limits:** While a task is planning, executing or verifying, an ordinary new goal is admitted to the waiting queue when admission is open; it does not replace the active task or require another Start. The task loop returns when that queue becomes empty, so a later goal needs Start again. Except for unsupported results and explicit input byte/token preparation refusals, handled task-execution errors set `task_blocked`, including a plan rejected before any actuator command; this closes new goal and Start admission for the remainder of the Run. There is no separate cancel-current-task, pause/resume or re-arm operation. Operator Stop closes the Dispatcher path and is terminal within the Run. The [Web controls][doc:design.isos.ui.webui] project these owner states.

**Observation and action loop:** Command mode retains the original goal and initial typed baseline throughout the task. Each request includes current observations, the latest actual submitted action/payload and matching receipt in bounded `last_action`, and session identity, iteration, accepted-action count and local monotonic `elapsed_seconds`. `last_action.settled_elapsed_seconds` records when its receipt settled relative to task start; it is not physical completion time. After each successful command, the node reads a post-receipt baseline snapshot and requires a later publication before inference resumes. This checks aggregate publication freshness, not every sensor cursor, synchronized measurements or physical completion. Native asynchronous operation results must be supplied through the graph’s independently sampled typed observation members; a receipt alone must not be interpreted as their completion. The model chooses the next action from this evidence. No device-action names, generic error thresholds or automatic effect evaluator are added. Missing new observations time out and fence progression without replay.

**Clarification input:** Ordinary `goal` text queues a new task. The webpage's separate Answer button sends a `text_message` whose `text` contains exactly `{protocol:"robot_clarification/1",request_id,text}`. The protocol literal is required, `request_id` must match the current question, and `text` is nonblank, at most 4096 UTF-8 bytes. Extra keys, a stale question, a second pending reply, and replies outside `awaiting_clarification` reject. The existing outer text, source, ordering and Run rules still apply. Reply content is data for the next single model request; it cannot directly release an action.

**Model answer:** `answer.text` uses the compact record above (legacy `robot_task/1` JSON remains accepted) with required `protocol:"robot_task/2"`, exact current `request_id` and `snapshot_id` (1–128 characters each), `kind` (`clarify`, `plan`, `unsupported`, `wait`, `done`), `observation` (1–2048 characters), and `message` (1–1024 characters). `actions` defaults to an empty array; only `plan` may contain actions and its wire bound remains 1–16. Command mode requires exactly one action per model turn; a multi-action answer is a protocol error before release, not a request for the user to split a compound goal. Subsequent turns can implement the remaining goal. Effect-verification mode retains 1–16 sequential actions. A clarification’s message is the user-facing question. Observations must distinguish evidence, inference and unknowns; generated prose is not promoted into a trusted sensor snapshot. This extends the opt-in task text-content protocol; shared text, hardware command and receipt schemas are unchanged.

**Wait and finish:** `kind:"wait"` requires empty actions and a finite `wait_seconds` of 0.05–60, using local monotonic time. This field is forbidden for other kinds. After that minimum delay, the node requires a newer snapshot before the next inference; no command or receipt is synthesized. Waiting, clarification, action and completion each consume one model turn under `max_iterations` (default 8). Repeated waits cannot run indefinitely. Stop interrupts waits. `kind:"done"` requires empty actions and ends the whole goal as `model_done` with `verified_success:false`, including when no movement was needed. The message is a model assessment, not independent verification.

Each action requires `control_id` (1–128 characters), object `payload` matching the current exact capability schema and an optional `checks` array (defaults empty, 0–8 entries; the rules below determine whether an empty list is permitted). Each check requires `member_id` (1–128 characters), `pointer` (1–256 characters, RFC6901 relative to that member's payload), `operation` (`equals`, `near`, `at_least`, `at_most`) and scalar `value` (string, boolean or finite number). Optional finite `tolerance` defaults to zero, ranges 0–1 and is absolute in the source field's units; only `near` uses it. Numeric operations reject boolean/string expected values. Extra fields, duplicate JSON keys and nonfinite values reject throughout. Sample/time/sequence metadata cannot serve as physical-effect checks.

**Execution and optional completion checks:** With `task_verify_effects:false`, the model supplies the selected control and payload and may omit `checks` or return `checks:[]`. Valid proposed checks remain inspectable in the plan but are not used to gate execution. Empty adapter completion-check declarations are allowed. With `task_verify_effects:true`, [Proto-declared controls][doc:sdk.eos.hardware.protobuf-commands] use adapter-owned predicates bound to admitted arguments; model predicates cannot weaken them and an empty adapter declaration rejects before release. Legacy controls in that mode require 1–8 model checks.

The whole answer is bounded by the model text budget, at most 16000 UTF-8 bytes. All action schemas are preflighted before any motion; effect-verification mode also preflights evidence pointers. Before submission the node rechecks capability identity and, in effect-verification mode, the first action's referenced measurement values against its model input. For floating-point threshold checks, the baseline comparison allows relative roundoff up to 1e-12 only while both readings remain on the same side of the requested comparison. The post-command threshold is evaluated exactly. The Bridge independently checks schema, prerequisites, leases, identities and freshness. Each action uses its own derived identity and requires an exact successful EOS receipt. Command mode then returns to inference with a newer snapshot as above; effect-verification mode instead waits for its declared effect evidence. A new aggregate snapshot is insufficient: every checked member must retain its source/type and have an increased source cursor sequence. Missing, contradictory or stale evidence waits only within the verification budget. A failed check does not trigger an automatic command retry.

**Status and completion:** Status additionally exposes `task_control`, `task_verify_effects`, bounded `queued_tasks` previews, recent `task_history`, `question`/`clarification_request_id` while clarifying, the current proposed plan, action and bounded `last_action`, and `last_verification` when enabled. States are `planning`, `observing`, `waiting`, `awaiting_clarification`, `executing`, `model_done`, `verifying`, `task_completed`, `unsupported`, `failed` or `cancelled`. Command mode increments cumulative `accepted_actions` after a matching successful EOS receipt and continues the same goal; Bridge submission feedback alone cannot advance it. `effect_verified` and `verified_success` remain false. `command_outcome` is `awaiting_receipt`, `accepted`, `rejected` or `unknown`; the latest value is retained in task history. Missing/lost receipts and delivery uncertainty remain unknown, fence progression and never trigger replay. Explicit effect-verification mode retains `task_completed` and `effect_verified:true` only after its selected predicates match fresh evidence; this still does not independently prove the whole natural-language goal. Hardware standstill is not inferred from a check or receipt. Confirmed/uncertain Stop semantics remain unchanged; Stop is final within the Run and closes task/reply admission.

The external simulator integration graph retains its existing direct/target session. Task mode must be explicitly wired and Applied as above; it is not automatically enabled by a new UI build. Hardware adapters without posture controls cannot execute stand/prone merely because TeamHardware's separate native HTTP API supports them. Qualification of the complete graph and live model/hardware remains separate from the SDK stub tests.

**Task verification:** From `ei/`, run `.venv/bin/python -m pytest -q tests/ei/test_robot_commands.py tests/ei/test_robot_tasks.py tests/ei/test_proto_capabilities.py tests/ei/test_robot_context_budget.py`. SDK/mock tests cover a multi-round compound goal, native operation observations, bounded waiting and Stop interruption, actual receipt/payload feedback, model completion without movement, missing new observations, schema rejection, lost/unknown receipts, delivery failure without fabricated receipts, and the retained opt-in effect-verification path. These tests perform no device I/O; complete live-model and physical-device qualification remains pending.

<a id="doc-node-ei-cognition-context-target"></a><a id="doc-nodes-ei-cognition-context-bounded-target-execution"></a>

## Bounded target execution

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

The target loop reads measured state, computes remaining error and requests one bounded step from the command bridge at the configured `step_seconds`. Each step still requires EOS Dispatcher admission and a matching receipt before proceeding. Fresh measurements are mandatory. `status.motion` exposes target progress, and the following model context includes final execution evidence. Target completion means the measured local motion target was reached, not that the operator task succeeded. Timeout, failed or uncertain execution ends the session without replay. This is bounded local target control; global planning, reachability and collision checking are not established by it. Each admitted command advances one control step. A simulator can also advance between commands on its local clock.

A goal replacement drops unsent target steps; an already admitted step settles before the next goal proceeds. The existing session iteration budget remains in force. The model does not select a new action during target execution. Stop remains final until a new Run.

**Source** [target validation](../../../../../../ei/node/bridge/command/motion.py), [stepping and completion](../../../../../../ei/node/cognition/context/robot_event/motion.py)

**Checks and recovery**

| Check | Purpose and response |
| --- | --- |
| Supported control metadata, finite target values and target bounds | A target needs a known coordinate frame, units and a bounded conversion. Reject an invalid target before issuing its first step. An operator can submit a corrected target. The model-facing schema and runtime validation use the same bounds. Component limits in the schema describe valid JSON inputs. The runtime checks the full vector norm because components within range can still produce excessive displacement together. |
| New measured feedback after a completed step | A delayed or missing observation says nothing about the robot’s current position. Wait for an advancing sample from the same clock within the earlier of the observation and target deadlines. Issue no additional step while waiting. A changed clock, frame or control definition ends the target because the previous measurements no longer establish progress. |
| Matching EOS receipt and overall time/step budget | A matching receipt establishes the previous command’s outcome. It cannot establish that the target was reached. A missing or uncertain receipt ends the target without replay. Time and step caps bound an unsuccessful closed loop. Explicit Stop closes the session for the Run. |

An interrupted target logs `motion_target_interrupted` with target and step request IDs, control ID, phase, outcome, completed steps, feedback status and wait count, timeout settings, and error type. Use `status.motion` and the correlated receipt to investigate the failure without copying target or observation payloads into the log.

## Configuration reference

**`ei.cognition.context.robot_event@v0.2`**

<!-- ei-node:ei.cognition.context.robot_event@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `task_control` | boolean | `false` | false | — |
| `task_verify_effects` | boolean | `false` | false | — |
| `task_queue_capacity` | integer | `8` | false | 1..64 |
| `task_queue_bytes` | integer | `65536` | false | 16384..1048576 |
| `task_max_clarifications` | integer | `3` | false | 1..8 |
| `task_clarification_seconds` | number | `120` | false | 1..600 |
| `task_verification_seconds` | number | `5` | false | 0.1..60 |
| `target_control` | boolean | `false` | false | — |
| `request_interval_seconds` | number | — | false | — |
| `derive_command_lease` | boolean | `false` | false | — |
| `max_iterations` | integer | `8` | false | 1..100 |
| `max_sessions` | integer | `256` | false | 1..4096 |
| `observation_timeout_seconds` | number | `5.0` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_text_bytes` | integer | `16000` | false | 1024..16000 |
| `feedback_timeout_seconds` | number | `90.0` | false | 0.1..600 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.context.robot_event@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:design.isos.ui.webui]: <../../../../core/isos/workbench.md>
[doc:node.ei-cognition.context.robot:zh]: <../../../../../../docs_cn/specs/node/ei/cognition/context/robot_cn.md>
[doc:nodes.ei.bridge.command]: <../../bridge/command.md>
[doc:nodes.ei.cognition.context]: <../context.md>
[doc:nodes.ei.cognition.model]: <../model.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos.hardware.protobuf-commands]: <../../../../core/eos/adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.foundation]: <../../../../../api/node/foundation.md>
[doc:types.cognition]: <../../../../../api/type/cognition.md>
<!-- doc-links:end -->
