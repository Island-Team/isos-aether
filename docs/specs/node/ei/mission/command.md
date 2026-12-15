# Command

[中文][doc:nodes.ei.bridge.command:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] | [`execute`](../../../../../ei/node/mission/command/execute/__init__.py), [`translator`](../../../../../ei/node/mission/command/translator/__init__.py)

The built-in Execute node admits one plan for a goal and sends its steps to EOS Dispatcher in order. The standalone Translator converts a matched strict inference result into one primitive proposal.

<a id="bridge-command-translation"></a>

## Ports

Translator ports use in-process events. Execute receives its status snapshot and submits steps through run-fenced Unix socket events. Execute reads matching receipts through EOS without a reverse graph edge.

**`result`** on `execute`, input, required connection, `model_result@v0.2`\
Receives a complete plan from the model or Parse.

**`snapshot`** on `execute`, input, required connection, `robot_snapshot@v0.1`\
Reads the same status snapshot source as Environment’s observation path.

**`request`** on `translator`, input, required connection, `model_request@v0.2`\
Arms the request identity and starts a monotonic deadline.

**`result`** on `translator`, input, required connection, `model_result@v0.2`\
Receives the semantic-action result matching the armed request.

**`step`** on `execute`, output, required connection, `robot_step@v0.1`\
Submits one step of disjoint hardware actions to the admitted Dispatcher.

**`proposal`** on `translator`, output, optional connection, `primitive_proposal@v0.2`\
Emits one validated primitive proposal for downstream admission.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`result`** on `execute`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "protocol=\"robot_task/3\"\nrequest_id=\"request-1\"\nsnapshot_id=\"snapshot-1\"\nkind=\"plan\"\nobservation=\"At rest.\"\nmessage=\"Maintain position.\"\nsteps=[{actions=[{control_id=\"lift\",payload={lift=0.0,lease_ms=50}}]}]"
finish_reason: "stop"
```

**`snapshot`** on `execute`, `robot_snapshot@v0.1`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
snapshot_id: "snapshot-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
robot_id: "robot"
members: []
diagnostics: []
capabilities {

}
```

**`request`** on `translator`, `model_request@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
messages {
  role: "user"
  content: "Observe the workspace."
}
```

**`result`** on `translator`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "{\"action_id\":\"action-1\",\"request_id\":\"request-1\",\"context_id\":\"request-1\",\"target\":\"arm\",\"primitive\":\"observe\",\"version\":\"1\",\"arguments\":{}}"
finish_reason: "stop"
```

**`step`** on `execute`, EOS `robot_step@v0.1`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
protocol: "robot_step/1"
step_id: "step-1"
dispatcher: "eos/dispatcher/parts/lift"
actions {
  op: "command"
  event_id: "action-1"
  dispatcher: "eos/dispatcher/parts/lift"
  part_port: "command"
  node: "eos/hardware/torso/lift"
  port: "command"
  payload {
    lift: 0.0
    lease_ms: 50
  }
}
```

**`proposal`** on `translator`, `primitive_proposal@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
backend: "mock"
device: "arm"
primitive: "observe"
version: "1"
target_id: "arm"
arguments {

}
expires_at: "2026-12-15T09:00:01+08:00"
```

## Limits and safety

Local Stop closes admission and fences further publication. Execute cancels pending waits. EOS owns physical Stop confirmation.

### ei.mission.command.execute@v0.2

Execute accepts a completed `robot_task/3` plan. It takes the original goal and frozen snapshot from `system2_state_v1` once and checks the run, revision, request and snapshot identities. It rejects a new plan while another plan is active.

Bind `snapshot` to the same EOS status snapshot as Environment’s Observations, and connect `step` to `eos.dispatcher.parts.control_remote@v0.2.step` on that EOS instance. Execute validates the entire plan, payloads and leases before sending any step. It checks fresh observations before each step. Each batch addresses one Dispatcher, and no two actions in a step may use the same hardware node or Dispatcher part output.

Execute reads `step_receipt` through EOS `/v1/observe`, correlates the step and action identities and records the current plan and step as execution progresses. With `task_verify_effects` enabled by default, all action checks must pass on one fresh observation snapshot before advancing. Receipt-only mode accepts a single step per goal. Failure, cancellation or an uncertain outcome stops the plan. Execute never replays actions. EOS owns physical Stop confirmation.

### ei.mission.command.translator@v0.2

This implemented EI-owned software node translates strict model output into one explicitly configured primitive proposal. It belongs at `ei/mission/command/<id>`. It performs no network I/O, capability discovery, planning or actuator submission. EOS Dispatcher admission remains mandatory for movement; there is currently no executable built-in translator-to-gateway route.

The declaration is [`translator/__init__.py`](../../../../../ei/node/mission/command/translator/__init__.py) and includes the node settings. `translator/runtime.py` owns deterministic translation.

```mermaid
flowchart LR
    C[Context compiler] -->|request| T[Translator]
    C -->|request| M[Model inference]
    M -->|result| T
```

The [context compiler][doc:nodes.ei.cognition.context] fans its request out to the translator and [model inference][doc:nodes.ei.cognition.model]. Inference sends its result to the translator.

The translator's `request` input arms one current inference request and starts a local monotonic deadline. A `running` snapshot emits nothing, including during request fanout before arming. Other results require the armed request, current run and applied revision. Explicit inputs drive publication; there is no timer or fixed output rate. Readiness means local admission is open.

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

### Settings

**`ei.mission.command.execute@v0.2`**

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

**`ei.mission.command.translator@v0.2`**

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

## Links and verification

Verify ingress and receipt handling against the [EOS server contract][doc:interfaces.server.eos]. The [Model reference][doc:nodes.ei.cognition.model] owns Parse and the decision format.

<!-- doc-links:start -->
[doc:interfaces.server.eos]: <../../../../api/server/eos.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:nodes.ei.bridge.command:zh]: <../../../../../docs_cn/specs/node/ei/mission/command_cn.md>
[doc:nodes.ei.cognition.context]: <../cognition/context.md>
[doc:nodes.ei.cognition.model]: <../cognition/model.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
