<a id="bridge-command-translation"></a>

# Translate model answers and submit robot commands

[中文][doc:nodes.ei.bridge.command:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > Translate model answers and submit robot commands

**Node declarations** [`translator`](../../../../../ei/node/bridge/command/translator/__init__.py), [`robot`](../../../../../ei/node/bridge/command/robot/__init__.py), [`dispatch_event`](../../../../../ei/node/bridge/command/dispatch_event/__init__.py)

An EI command bridge submits an admitted model answer through EOS. The translator first matches the model result to its request and emits a primitive proposal. The existing robot node remains available for graphs that run observation, inference, and submission in one session.

## ei.bridge.command.translator@v0.2

This implemented EI-owned software node translates strict model output into one explicitly configured primitive proposal. It belongs at `ei/bridge/command/<id>`. It performs no network I/O, capability discovery, planning or actuator submission. EOS Dispatcher admission remains mandatory for movement; there is currently no executable built-in translator-to-gateway route.

The declaration is [`translator/__init__.py`](../../../../../ei/node/bridge/command/translator/__init__.py) and includes the node settings. `translator/runtime.py` owns deterministic translation.

### Ports, carrier and availability

<!-- ei-node:ei.bridge.command.translator@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `request` | `model_request@v0.2` | event | `in_process` / `event` | many / true |
| Input | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / true |
| Output | `proposal` | `primitive_proposal@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.bridge.command.translator@v0.2:ports:end -->

```mermaid
flowchart LR
    C[Context compiler] -->|request| T[Translator]
    C -->|request| M[Model inference]
    M -->|result| T
```

The [context compiler][doc:nodes.ei.cognition.context] fans its request out to the translator and [model inference][doc:nodes.ei.cognition.model]. Inference sends its result to the translator.

The translator's `request` input arms one current inference request and starts a local monotonic deadline. A `running` snapshot emits nothing, including during request fanout before arming. Other results require the armed request, current run and applied revision. Explicit inputs drive publication; there is no timer or fixed output rate. Readiness means local admission is open.

### Settings

<!-- ei-node:ei.bridge.command.translator@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `target` | string | — | true | — |
| `primitive` | string | — | true | — |
| `version` | string | — | true | — |
| `backend` | string | — | true | — |
| `device` | string | — | true | — |
| `argument_schema` | object | — | true | — |
| `deadline_ms` | integer | `60000` | false | 1..300000 |
| `proposal_ttl_ms` | integer | `1000` | false | 1..30000 |
| `max_requests` | integer | `256` | false | 1..4096 |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.command.translator@v0.2:settings:end -->

All binding fields are required. `target`, `primitive` and `version` must exactly match the semantic action. `backend` and `device` come only from the operator's configuration. Identity strings accept the shared ASCII identifier form, up to 128 characters; `version` is a nonempty string up to 32 characters. Unknown settings reject.

`argument_schema` is required: an object JSON Schema restricted to `type`, `properties`, `items`, `required`, `additionalProperties`, `minimum`, `maximum`, `enum`, `minItems`, `maxItems`, `minLength`, `maxLength`, `minProperties`, `maxProperties`, `description`, and `title`. The root type must be `object`; every explicitly typed object must set `additionalProperties:false`. References, regular expressions and composition keywords reject. The compact schema is bounded to 8192 UTF-8 bytes and eight nested schema levels. Select numeric and collection bounds appropriate for the primitive. This schema validates arguments but does not establish that a hardware capability exists.

`deadline_ms` bounds time from request admission to accepting a result. `proposal_ttl_ms` sets the proposal's UTC expiry from acceptance. `max_requests` caps all admitted request identities for this node lifetime. Expired, replaced and completed identities remain reserved; there is no eviction. Capacity exhaustion requires a fresh node/run. These are local nondurable fences, not EOS operation deduplication.

### Payload and behavior

[Shared cognition types][doc:types.cognition] and the canonical [semantic action schema](../../../../../contract/foundation/schemas/node/semantic_action.v0.1.schema.json) own reusable payload fields. Inference text must be exactly one JSON object conforming to `semantic_action@v0.1`, without Markdown fences, extra fields, duplicate keys or nonfinite values. The action's `request_id` and `context_id` must both equal the armed request ID. `action_id` is model-supplied identity; it does not authorize execution or replace request fencing. Only a `completed` inference with `finish_reason:"stop"` and no error can produce a proposal. Arguments must satisfy the configured schema.

A newly admitted unique request replaces the prior active request. An identical request replay is a no-op, including after completion or replacement; it never rearms the request or refreshes its deadline. Changed content under an admitted request ID rejects. Results from another request/run/revision, expired results, incomplete or failed inference and unsupported target/primitive/version reject with no proposal. Acceptance consumes the active request before emission. An identical accepted-result replay is a no-op; changed result content under that ID rejects. Duplicate polls and identical compile replays cannot produce another proposal. Errors surface through the owner input failure boundary.

Owner graph fanout is synchronous and nontransactional. If inference is busy, a new compile can fail after the translator has already armed the new ID, or before it sees that ID, depending on graph traversal order. No proposal for that unsubmitted request is produced. Settle or cancel existing inference, then use a fresh compile ID after a partial fanout failure. A request fence checks identity and the local request deadline; it does not recheck section source freshness at execution. This proposal boundary supplies no automatic iteration or transactional submission guarantee.

The proposal uses the existing `primitive_proposal@v0.2` shape: configured backend, device, primitive, version and `target_id`; validated arguments; and a timezone-aware UTC `expires_at`. It is a local proposal requiring downstream execution bookkeeping and EOS admission, not an executable hardware command. Mission scheduling and automatic iteration are unavailable in this slice.

### Stop

Stop closes admission and clears the active request under the node lock. It performs no blocking I/O. Inputs after Stop reject and readiness becomes false. Previously emitted proposals require downstream lifecycle handling; this local Stop does not constitute physical EOS Stop.

<a id="doc-nodes-ei-bridge-command-eibridgecommandrobotv02"></a>

## ei.bridge.command.robot@v0.2

A compact System-1 session wraps deterministic context composition, the existing HTTP inference service, strict JSON action admission, EOS dispatcher submission and the next observation read. It supports any available hardware controls described by the admitted snapshot; no arm, base, torso or gripper identity is built into EI.

| Port | Direction | Exact type | Behavior |
|---|---|---|---|
| `goal` | input | `text_message@v0.1` | Retained intent until replaced or run Stop; empty text and conflicting/reordered source events reject. |
| `snapshot` | input | `robot_snapshot@v0.1` | One authored EOS status-snapshot source; the owner automatically reads it each iteration. |
| `image` | optional input | `image_frame@v0.2` | One `eos.interface.egress.image_snapshot@v0.2.frame` export from the same EOS owner; automatic read before inference. JPEG only, within existing inference and bridge bounds. |
| `start` | input | `model_control@v0.2` | `request_id` starts one finite session. Identical session-ID replay never restarts it. |
| `stop` | input | `model_control@v0.2` | Cancels inference and prevents further actions. |
| `result` | output | `model_result@v0.2` | Retained inference result, diagnostic evidence rather than task success. |

All inputs are optional in the static declaration. Run admission requires exactly one authored EOS `snapshot` binding and an attributed goal source; Start requires a goal and owner-installed routes. Graph settings cannot select arbitrary sockets. The goal, snapshot and image ingress ports are explicitly declared Unix-socket bridges with exact source contracts and registered route claims. No timer or feedback edge is required. The owner reads `snapshot` through EOS `/v1/observe` and optional `image` through the fenced binary media lane, and sends exact typed hardware commands through `/v1/command` with explicit dispatcher and part identity. EOS retains hardware authority. Model responses cannot select sockets or another EOS owner.

`RobotSettings` inherits the [model inference settings][doc:nodes.ei.cognition.model], with `enable_thinking:false` as its default. **Direct** mode sets this existing flag to `false` and asks the provider to disable thinking; **Thinking** mode sets it to `true` and enables provider reasoning. Both modes use the same context, action schema and EOS admission. The flag is sent as `chat_template_kwargs.enable_thinking`; model-server support determines whether the provider honors it. Reasoning text does not enter the robot context or become an action. Additional defaults are `max_iterations:8` (1–100), `observation_timeout_seconds:5` (0.1–60), and `max_snapshot_age_ms:5000` (1–60000). One session runs at a time, with `max_sessions:256` (1–4096) retained session identities per run. Inference and observation polling sleep 50 ms between checks; they are control-plane polling, not a robot servo loop. Source measurement clock and provenance remain in the exact nested payload. Stale members are omitted and diagnosed; a control depends only on its declared `prerequisites` member IDs. After each command settles, the owner reads a baseline snapshot and requires a later publication before the next inference.

The robot node exposes `max_image_bytes` (default 2097152, range 1–4194304) and `max_request_bytes` (default 4194304, range 1024–8388608) for its private direct inference session. These finite budgets permit full-resolution JPEGs without resizing; the operator can lower them for performance. The existing public `model_request@v0.2` graph input retains its 262144-byte image and 524288-byte request limits. The robot reads its selected image through an EOS-issued binary media ticket, closes the stream and releases pool resources before inference; other available agent cameras remain in their independent vision pools. Rebinding the image interface's `data` resource selects the model camera. Free/spectator camera routing belongs to the UI graph. A rejected or stopped image read does not submit a model control command.

Snapshot `capabilities.controls` supplies each control's stable `id`, owner-local hardware `node`, `port`, `dispatcher`, `part_port`, exact JSON `schema`, physical description, units, frame, positive directions and optional prerequisites. Optional `stop_payload` provides an exact neutral command. The context contains stable instructions, then sorted admitted capability definitions, retained goal, and finally effective available control IDs, deterministic pose/joint/channel semantic summaries, request identity, volatile typed observations, diagnostics and image. This order preserves the reusable prompt prefix across iterations; actual provider cache hits depend on the selected model server. Rendering is deterministic JSON with physical metadata, with no second model inventing a semantic state. Missing velocity, grasp and unsupported parts remain absent.

The volatile suffix also includes `session` (identity, current/max iteration, submitted and completed command counts for this goal) and one `last_action` evidence record. It contains the actual submitted control ID/payload, goal identity, session/iteration and the EOS receipt; it is never populated by an unsent model proposal. A completed receipt counts an EOS command boundary, not verified goal success. Unknown/rejected/failed outcomes remain explicit and still end automatic iteration without replay. This evidence lets a model distinguish a completed one-shot request from a task requiring more observations and actions.

Action feedback is bounded to 8192 encoded bytes. Oversized payloads are explicitly omitted with a SHA-256 identity rather than replaced with fabricated values; only receipt identity/outcome fields are retained, excluding reasoning text. The latest record and counts persist for the same goal within a Run and reset on goal replacement. An in-flight command that settles for a replaced goal cannot enter the successor goal's feedback. These fields appear after the stable instructions, capabilities and retained goal, preserving their reusable prompt prefix. They do not constitute an independent task-success evaluator.

The model returns exactly `{request_id,snapshot_id,control_id,payload}`, or `{request_id,snapshot_id,done:true}`. Duplicate JSON keys, nonfinite values, extra fields, mismatched fences, unknown controls, unmet prerequisites and schema-invalid commands reject. Available control metadata and prerequisites are checked again after inference. A replaced goal fences unsent actions. Movement commands with `lease_ms` are bounded to one second. A completed EOS dispatch means the adapter command completed its boundary; it does not prove a physical task was achieved. Rejection, failure or uncertain transport ends the session without replay. `done:true` reports `model_done` with `verified_success:false`; exhausting the bound reports `iteration_limit`.

After image-bearing inference admission, `status.last_model_image` records the request ID, dimensions, encoding, decoded byte count, JPEG SHA-256 and source sample metadata. This bounded diagnostic identifies the exact admitted request image without retaining or logging its base64 body; it does not assert that the provider inspected every pixel or verified task completion.

Explicit session Stop is final for this node within its Run, including while idle or before the first action: every later Start rejects, so reordered HTTP delivery cannot restart control. A new Run creates a fresh admission fence. Session Stop cancels local inference and invokes EOS `stop_dispatcher` for each dispatcher touched by the session, after any released command settles. Replies remain visible as `physical_stop`; rejection, failed Stop or uncertain transport remains `stop_error`. A stopped dispatcher cannot resume through another session Start; start a new Run. Group related robot parts in one dispatcher for one bounded Stop exchange. A direct library host without a dispatcher Stop binding may supply an exact neutral `stop_payload` fallback, whose failure also remains visible. Stop cannot retract an already accepted command. Whole-run Stop remains the final owner lifecycle boundary. Owner exchanges have a timeout bounded by half the configured node Stop timeout, capped at two seconds.

## `ei.bridge.command.dispatch_event@v0.2`

`ei.bridge.command.dispatch_event@v0.2` sends the command’s `event_id` over the authored port.

This SDK bridge consumes `text` (the model answer), `context` (the armed prompt) and `intent` (goal replacement), all using the same `text_message@v0.1` contract. Its `snapshot` input uses `robot_snapshot@v0.1`; `stop` uses `model_control@v0.2`. It never runs inference or calls the private EOS command API. Output `command` uses `robot_command@v0.2` over the admitted EI→EOS Unix channel to `eos.interface.ingress.command_event@v0.2`; `feedback` uses the same shared text type locally.

The answer must contain exactly `{request_id,snapshot_id,control_id,payload}` or `{request_id,snapshot_id,done:true}`. The bridge resolves hardware and Dispatcher identities from the admitted snapshot, validates the exact control schema and prerequisites, rejects duplicate/nonfinite JSON and consumed request IDs, and publishes a typed envelope. EOS ingress submits through the reusable SDK Dispatcher capability; Dispatcher remains final authority. A new intent clears the armed context. Stop closes bridge admission and publishes scoped Dispatcher Stop envelopes; it cannot retract a previously admitted action.

Settings are `max_snapshot_age_ms=60000` (1–60000; includes elapsed inference time), `max_lease_ms=1000` (1–60000), `retained_commands=256` (1–4096), and `max_feedback_bytes=8192` (512–16000 encoded bytes), plus generic SDK execution limits. Missing/stale required parts reject; unsupported parts remain absent. Invalid answers produce bounded rejection feedback and no command. EOS receipts are retained at the ingress and read by the context session through its explicit receipt binding; polling never executes the command again.

**Periodic direct decisions.** The RoboCasa demo enables `allow_wait` (default `false`). The model returns `{control_id,payload}`, `{wait:true}`, or `{done:true}`. The bridge takes the request ID from the authored message envelope and the snapshot ID from the armed prompt. If an answer supplies either identity, it must match. Wait produces correlated feedback without publishing a command.

**Simulator movement lease.** `derive_command_lease` defaults to `false`. The demo enables it on context and bridge. For direct controls with qualified simulator motion metadata and a required `lease_ms` schema field, the model-facing schema omits the lease. Model decisions must omit it. The bridge derives the lease from the control's `motion.step_seconds`, rounded up to whole milliseconds (50 ms for the demo), and checks it against the full command schema and configured lease bound. EOS applies its normal admission and simulator step checks. The RoboCasa demo selects the base twist port for sustained driving. The model may supply a lease. If omitted, the hardware uses its default hold of up to 1000 ms. The model chooses the body-frame velocity and can send zero to stop. A decision arriving after expiry starts a new interval of movement.

Before command publication, the bridge emits `kind:submitted` text containing request ID, control ID and exact payload. This is pending action evidence, not a completed receipt. Oversized payload or control identity fields are explicitly omitted with a SHA-256 value under the configured feedback budget; the actual typed command remains unchanged.

With `target_control=false` (default), the bridge admits direct typed commands. With `target_control=true`, `text` accepts only bounded target answers or `done:true`, rather than raw hardware payloads. The target uses the current request/snapshot fences and an admitted control with explicit motion metadata. [Context target execution][doc:nodes.ei.cognition.context.bounded-target-execution] defines the supported target kinds and feedback lifecycle. Use matching settings on both nodes. The RoboCasa demo uses the default direct command mode.

The additional `motion` input uses the shared text carrier for sequenced context-generated execution steps. It admits only steps for the armed target and current goal, rejects reordered or repeated identities, and requires an empty step payload. The bridge translates the armed model target and matching measured snapshot into a raw command, then validates it against the current capability schema and prerequisites before publication. Model `text` cannot use this path to bypass target admission. EOS receives the existing typed hardware command envelope and retains final admission authority. Goal replacement clears unsent steps; an already admitted command still settles. Stop closes both target and step admission.

## Configuration reference

**`ei.bridge.command.dispatch_event@v0.2`**

<!-- ei-node:ei.bridge.command.dispatch_event@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `target_control` | boolean | `false` | false | — |
| `derive_command_lease` | boolean | `false` | false | — |
| `allow_wait` | boolean | `false` | false | — |
| `max_snapshot_age_ms` | integer | `60000` | false | 1..60000 |
| `max_lease_ms` | integer | `1000` | false | 1..60000 |
| `max_feedback_bytes` | integer | `8192` | false | 512..16000 |
| `retained_commands` | integer | `256` | false | 1..4096 |

<!-- ei-node:ei.bridge.command.dispatch_event@v0.2:settings:end -->

**`ei.bridge.command.robot@v0.2`**

<!-- ei-node:ei.bridge.command.robot@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `address` | string | `"127.0.0.1"` | false | — |
| `port` | integer | `8080` | false | 1..65535 |
| `model` | string | — | false | — |
| `timeout_seconds` | number | `60.0` | false | 0.1..300 |
| `max_tokens` | integer | `1024` | false | 1..8192 |
| `temperature` | number | `0.3` | false | 0..2 |
| `enable_thinking` | boolean | `false` | false | — |
| `connect_timeout_seconds` | number | `2.0` | false | 0.1..30 |
| `stop_timeout_seconds` | number | `3.0` | false | 0.1..30 |
| `retained_results` | integer | `16` | false | 1..256 |
| `max_request_bytes` | integer | `4194304` | false | 1024..8388608 |
| `max_image_bytes` | integer | `2097152` | false | 1..4194304 |
| `max_response_bytes` | integer | `1048576` | false | 1024..8388608 |
| `max_result_bytes` | integer | `65536` | false | 1024..65536 |
| `max_sessions` | integer | `256` | false | 1..4096 |
| `max_iterations` | integer | `8` | false | 1..100 |
| `observation_timeout_seconds` | number | `5.0` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.bridge.command.robot@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../bridge.md>
[doc:nodes.ei.bridge.command:zh]: <../../../../../docs_cn/specs/node/ei/bridge/command_cn.md>
[doc:nodes.ei.cognition.context]: <../cognition/context.md>
[doc:nodes.ei.cognition.context.bounded-target-execution]: <../cognition/context/robot.md#doc-nodes-ei-cognition-context-bounded-target-execution>
[doc:nodes.ei.cognition.model]: <../cognition/model.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
