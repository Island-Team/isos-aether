<a id="bridge-command-translation"></a>

# Translate model answers and submit robot commands

[中文][doc:nodes.ei.bridge.command:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] > Translate model answers and submit robot commands

**Node declarations** [`parse`](../../../../../ei/node/cognition/model/parse.py), [`execute`](../../../../../ei/node/mission/command/execute/__init__.py), [`translator`](../../../../../ei/node/mission/command/translator/__init__.py)

Parse separates speech from executable plans. Execute checks each plan and submits commands to EOS. The standalone translator maps a matched inference result to a primitive proposal.

## ei.cognition.model.parse@v0.2

Parse receives results from one model and forwards events for the current Run and revision unchanged to Speak and the model monitor. Only a completed plan for an explicit request goes to Execute on `decision`. Observations, clarifications, empty plans and malformed replies cannot issue commands. Parse retains no state. Stop closes publication.

**Decision format.** The [prompt](../../../../../config/prompt.md) specifies the compact `robot_task/2` record. The [decision parser](../../../../../ei/node/cognition/model/decision.py) requires matching `request_id` and `snapshot_id` for execution. A reply contains an observation (1–2,048 characters), a message (1–1,024 characters) and a kind. Only `plan` contains 1–16 actions. Each action names a control, its typed payload and up to eight measured checks. A check selects a member and a JSON pointer and compares a value using `equals`, `near`, `at_least` or `at_most`. The remaining kinds `clarify`, `unsupported` and `done` carry no actions.

<!-- ei-node:ei.cognition.model.parse@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| Output | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / false |
| Output | `decision` | `model_result@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.cognition.model.parse@v0.2:ports:end -->

<!-- ei-node:ei.cognition.model.parse@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.model.parse@v0.2:settings:end -->

## ei.mission.command.execute@v0.2

Execute accepts a full plan from the model’s `decision` output or from Parse in existing graphs. It uses the owner’s `system2_state_v1` store to take the original user goal and frozen [Environment][doc:nodes.ei.cognition.context] snapshot once per request. It checks the Run, revision, request and snapshot identities. Idle observations and displayed text cannot issue commands. Execute rejects new plans while busy.

Connect `snapshot` to the same EOS status snapshot source as the observation pool. Connect `command` to the `request` port of one `eos.dispatcher.parts.control_remote@v0.2` on that EOS instance. Existing graphs can use the command ingress path. The snapshot controls must identify a single local Dispatcher. Execute checks controls, payloads, leases and prerequisites across the entire plan, then reads fresh observations before each action. It reads the Dispatcher receipt through EOS `/v1/observe` and accepts only the matching event ID. No reverse receipt edge is needed.

With `task_verify_effects` enabled by default, each successful receipt must be followed by changed measurements satisfying the action’s checks. Device-declared checks take precedence over model predicates. Disabling verification allows one action and records acceptance with an unverified effect. Later context can read the latest execution event from the Run store. A failed or uncertain submission or an unverified required effect blocks further commands for this Run. Commands are never replayed. Stop cancels waits and fences publication. EOS owns physical Stop confirmation.

<!-- ei-node:ei.mission.command.execute@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `result` | `model_result@v0.2` | event | `in_process` / `event` | one / true |
| Input | `snapshot` | `robot_snapshot@v0.1` | observation | `unix_socket` / `event` | one / true |
| Output | `command` | `robot_command@v0.2` | event | `unix_socket` / `event` | many / false |

<!-- ei-node:ei.mission.command.execute@v0.2:ports:end -->

<!-- ei-node:ei.mission.command.execute@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `task_verify_effects` | boolean | `true` | false | — |
| `task_verification_seconds` | number | `5` | false | 0.1..60 |
| `observation_timeout_seconds` | number | `5` | false | 0.1..60 |
| `max_snapshot_age_ms` | integer | `5000` | false | 1..60000 |
| `max_lease_ms` | integer | `1000` | false | 1..60000 |
| `retained_commands` | integer | `4096` | false | 1..4096 |
| `stop_timeout_seconds` | number | `3` | false | 0.1..30 |
| `feedback_timeout_seconds` | number | `90` | false | 0.1..600 |
| `poll_interval_seconds` | number | `0.05` | false | 0.01..1 |

<!-- ei-node:ei.mission.command.execute@v0.2:settings:end -->

## ei.mission.command.translator@v0.2

This implemented EI-owned software node translates strict model output into one explicitly configured primitive proposal. It belongs at `ei/mission/command/<id>`. It performs no network I/O, capability discovery, planning or actuator submission. EOS Dispatcher admission remains mandatory for movement; there is currently no executable built-in translator-to-gateway route.

The declaration is [`translator/__init__.py`](../../../../../ei/node/mission/command/translator/__init__.py) and includes the node settings. `translator/runtime.py` owns deterministic translation.

### Ports, carrier and availability

<!-- ei-node:ei.mission.command.translator@v0.2:ports:start -->

| Direction | Port | Data type | Class | Carrier / delivery | Cardinality / required |
| --- | --- | --- | --- | --- | --- |
| Input | `request` | `model_request@v0.2` | event | `in_process` / `event` | many / true |
| Input | `result` | `model_result@v0.2` | event | `in_process` / `event` | many / true |
| Output | `proposal` | `primitive_proposal@v0.2` | event | `in_process` / `event` | many / false |

<!-- ei-node:ei.mission.command.translator@v0.2:ports:end -->

```mermaid
flowchart LR
    C[Context compiler] -->|request| T[Translator]
    C -->|request| M[Model inference]
    M -->|result| T
```

The [context compiler][doc:nodes.ei.cognition.context] fans its request out to the translator and [model inference][doc:nodes.ei.cognition.model]. Inference sends its result to the translator.

The translator's `request` input arms one current inference request and starts a local monotonic deadline. A `running` snapshot emits nothing, including during request fanout before arming. Other results require the armed request, current run and applied revision. Explicit inputs drive publication; there is no timer or fixed output rate. Readiness means local admission is open.

### Settings

<!-- ei-node:ei.mission.command.translator@v0.2:settings:start -->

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

<!-- ei-node:ei.mission.command.translator@v0.2:settings:end -->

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

<!-- doc-links:start -->
[doc:nodes.ei.bridge]: <../composition.md>
[doc:nodes.ei.bridge.command:zh]: <../../../../../docs_cn/specs/node/ei/mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <../cognition/context.md>
[doc:nodes.ei.cognition.model]: <../cognition/model.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
