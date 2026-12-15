<a id="doc-nodes-eos-dispatcher"></a><a id="eos-dispatcher-nodes"></a>

# Dispatcher part nodes

[中文][doc:node.eos-dispatcher.parts:zh] | [System architecture][doc:system.overview] > Dispatcher part nodes

**Node declarations** [`part`](../../../../../crates/eos-builtin-nodes/dispatcher/parts/part.rs), [`control_event`](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_event.rs), [`control_remote`](../../../../../crates/eos-builtin-nodes/dispatcher/parts/control_remote.rs)

Dispatcher admits commands for bound robot hardware. Select a `part` instance to check commands for one hardware input, or a `control_event` instance for named parts of the same robot.

<a id="dispatcher_parts"></a><a id="dispatcherparts-group"></a><a id="doc-nodes-eos-dispatcher-dispatcherparts-group"></a><a id="eosdispatcherpartspartv02"></a>

## `eos.dispatcher.parts.part@v0.2`

Each instance controls one hardware part. Create separate instances for the left arm, right arm, head, or other selected actuators. The node is a graph-facing configuration of the shared Rust Dispatcher admission module; it does not create a second actuator route. Existing `control_event` instances remain supported with their multi-part bindings and unchanged payloads.

The node has one input and one output, both named `command`. Its output always uses the exact selected hardware command contract. In `direct` mode, the input has that same contract. In `delta` mode, the input uses [`joint_delta_command@v0.2`][doc:types.hardware.jointdeltacommandv02]; the admitted output is a standard absolute joint-position target. Hardware binding determines the carrier and delivery mode. Commands are processed on arrival, with no implicit frequency or default movement.

| Setting | Type, purpose and validation | Default |
| --- | --- | --- |
| `hardware_node` | Hardware actuator node path in the same EOS instance; no other Dispatcher may claim that hardware. | Required |
| `hardware_input` | Exact declared command-class hardware input name. | Required |
| `input_mode` | `direct` forwards the selected command representation; `delta` converts joint increments using fresh observed positions; currently supported by the built-in mock arm. Unsupported hardware/mode combinations reject validation. | `direct` |
| `directions` | Object keyed by declared joint names; each value is number `1` or `-1`. Reverses the corresponding joint target in direct mode or increment in delta mode. Unknown joints reject. Nonempty direction maps currently require the built-in mock arm. | Empty object; omitted joints use `1` |

Direct mode without directions preserves the hardware payload. With directions, it multiplies absolute joint targets about zero; it applies no calibration offset. Direction conversion currently requires the built-in mock arm.

Delta conversion computes `target = observed_position + direction × delta_rad` for each joint. It requires a ready, fresh position sample and rejects nonfinite or out-of-limit targets. It does not integrate base velocity, invent feedback for normalized axes, or infer a gripper opening from binary actions. Those hardware contracts remain usable in direct mode. A delta is resolved inside durable admission, after command identity deduplication; an identical retry returns the retained outcome rather than adding the increment again. An uncertain outcome blocks automatic release.

The node card exposes the hardware binding and input mode; detailed direction settings edit the same saved configuration. Bind the hardware command input to this node's `command` output. The executable graph producer is currently the built-in demo skill in direct mode. Delta mode uses the owner command API with no graph producer; arbitrary package interface/skill command ingress requires additional owner routing support. Setup rejects those connected producers with `unsupported_execution` and a `part_graph_input_unavailable` diagnostic. Changing mode changes the input contract, so incompatible producer edges must be corrected before Apply. No configuration contains a private service endpoint.

Stop closes this node's Dispatcher admission and stops its owned hardware using the existing scoped owner operation. Other part nodes retain their own admission state; shared hardware workers remain a shared dependency. The [owner API][doc:interfaces.server.eos.eos-package-node-contributions] owns command and Stop exchanges, and the [runtime design][doc:design.eos.dispatcher] owns reservation and release ordering.

<a id="eosdispatcherpartscontrolv02"></a>

## `eos.dispatcher.parts.control_event@v0.2`

The `request` and `receipt` ports carry `robot_command@v0.2` and `command_receipt@v0.2` with the same `event_id`. The private Dispatcher journal retains the exact supplied ID.

```mermaid
flowchart LR
    I[Interface] --> D[Dispatcher]
    I --> S[Skill]
    S --> D
    D --> H[Hardware]
```

One Dispatcher serves several hardware parts of one robot. Each selected part has an input and output with the same name, for example `base`, `arm_left`, `arm_right`, `torso`, `head`, and `gripper`. These are illustrative part port names, not a fixed port set. One robot may have multiple Dispatchers; a hardware part has one Dispatcher owner.

A live graph command input on Dispatcher accepts an EOS interface or skill source. Every live command-class hardware input, including an input named `mode`, must use the exact Dispatcher output bound to that hardware node and input. Matching a payload type or declaring a package route does not grant actuator admission. Declaration-only library ports provide no executable command route.

**Settings.** `parts` is required and accepts 1–256 bindings. Each entry contains the required strings `port`, `hardware_node`, and `hardware_input`. The schema rejects additional keys.

The command ingress publishes the canonical `robot_command@v0.2` envelope to this node’s static `request` input over an explicit in-process graph edge. Dispatcher checks that the envelope targets this exact node and a configured `parts` binding, then delegates to its owner’s existing admission mechanism. Ingress never calls Dispatcher as a service. The separate `receipt: command_receipt@v0.2` Unix output identifies the outcome retained by the owner for Execute. A queued request does not imply movement. Stop requests use the same `request` input with `op: stop`.

**System 2 receipt reads.** Execute calls the private `POST /v1/observe` with the active Run ID, revision and owner-local Dispatcher path. The owner returns the latest retained `receipt` for that Dispatcher. Execute checks the Dispatcher identity and matches the command’s `event_id`. An older command’s receipt cannot settle a new request. The owner preserves the last receipt across producer loss and clears it when the Run is torn down.

The `request` input is optional: API-only and existing typed-part graphs need not connect it. Graph `inputs` can omit the hardware-specific part inputs when commands use `request`. Existing typed part inputs remain supported for qualified direct producers. Each hardware input still binds its exact Dispatcher output. Part names `request` and `receipt` are reserved and cannot be selected in `parts`; duplicate part names or hardware claims reject validation.

## `eos.dispatcher.parts.control_remote@v0.2`

Connect EI Execute’s `command` output directly to the optional `request` input on the same EOS instance that supplies Execute’s snapshot. This variant uses the same `parts`, receipt and scoped Stop contracts as `control_event`. The `request` input uses the run- and revision-fenced Foundation Unix data session. `settings.max_command_bytes` bounds the serialized command envelope from 256 to 32768 bytes and defaults to 32768. The owner admits only the declared source and port, and Dispatcher checks the exact target and part before submitting to its admission mechanism.

**Verification.** Run `cargo test -p eos-owner direct_sdk_request_preserves_dispatcher_target_stop_and_byte_bound` for target matching, the byte limit and post-Stop rejection. Run `cargo test -p eos-owner execute_reads_dispatcher_outcome_without_a_reverse_link` for receipt correlation and stale Run or revision rejection across both ingress paths.

<a id="port-interface"></a>

## Port interface

| Direction | Port | Contract used | Behavior |
| --- | --- | --- | --- |
| Input | `request` | `robot_command@v0.2`, `in_process`, event | Receives a command envelope for this Dispatcher and an authored part, or scoped Stop. |
| Output | `receipt` | `command_receipt@v0.2`, `unix_socket`, event | Reports the actual admission outcome. |
| Input | Selected part name `P` | Exact type descriptor of that part's hardware command input | Receives one typed command for admission. |
| Output | Same name `P` | Same command type and payload schema as the input | Releases an admitted command to the corresponding hardware part. |

Each pair inherits the hardware input's type ID, version, data class, media type, codec, size bound, transport, and delivery mode. Renaming a part does not change that contract. The commands below have data class `command`, JSON object payloads, media type `application/json`, and codec `json_v1`. The hardware and shared type pages own their exact field schemas; use those contracts for payload fields and examples.

The hardware-specific input/output pairs carry the same movement shape. A part output means an admitted command, not completion. No receipt fields are added to movement payloads. Actual admission results use the separate `receipt` output; there is no built-in `stop`, `cancel`, `enable`, or `result` port. Run identity, deadlines, authorization, and durable command IDs are handled by the admission context; callers must not add them to movement payloads whose schemas reject unknown fields. Hardware status uses the separate [status node][doc:nodes.eos.hardware].

<a id="validation-and-failure-behavior"></a>
**Validation and failure behavior:** Type schemas reject unknown fields and invalid numeric values. EOS also checks the hardware's declared joints, axes, frame, lease, health, freshness, and limits. Closed admission, expired context, or an uncertain prior release does not become a new movement output; uncertain outcomes must not be retried automatically.

The node defines no multiple-producer arbitration, priority selection, or synchronized multi-part transaction. The implementation selects one hardware input per part and rejects selecting the same hardware twice, so hardware with both `command` and `mode` inputs does not automatically receive two supported routes. Run requires every actuator hardware node to have an owner and exposes only that owner’s selected input to the command API. An unselected `mode` input remains unavailable even when the type declares it. Several part ports do not guarantee parallel execution or independent locks; hardware workers may be shared within one EOS owner.

Each Dispatcher owns its admission child and durable journal. Stop closes admission and stops its owned parts as an owner lifecycle operation. The [runtime design][doc:design.eos.dispatcher] describes shared journal and release mechanisms; the [EOS API][doc:interfaces.server.eos] defines owner requests and results. See the [registry](../../../../../crates/eos-profile/src/registry.rs) and [effective port derivation](../../../../../crates/eos-profile/src/lib.rs) for executable port definitions.

<a id="configuration-and-timing"></a>
**Configuration and timing:** The selected hardware bindings determine the named port set; no universal default part list exists. Each pair inherits the selected hardware carrier and delivery contract. Commands are admitted on arrival, with no periodic output frequency or fabricated default command. Graph edge rate caps, adapter command limits and command deadlines remain independent checks; a cap never authorizes movement.

<!-- doc-links:start -->
[doc:design.eos.dispatcher]: <../../../core/eos/dispatcher.md>
[doc:interfaces.server.eos]: <../../../../api/server/eos.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../../api/server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:node.eos-dispatcher.parts:zh]: <../../../../../docs_cn/specs/node/eos/dispatcher/parts_cn.md>
[doc:nodes.eos.hardware]: <../hardware.md>
[doc:system.overview]: <../../../../architecture.md>
[doc:types.hardware.jointdeltacommandv02]: <../../../../api/type/hardware/manipulator.md#doc-types-hardware-jointdeltacommandv02>
<!-- doc-links:end -->
