# Cognition output

[中文][doc:node.ei-cognition.output:zh] | [EI cognition nodes][doc:node.ei-cognition] > Cognition output

`ei.cognition.output.translator@v0.2` converts an explicit semantic-action inference result into a typed primitive proposal.

| Port | Direction | Datatype | Use |
| --- | --- | --- | --- |
| `request` | Input | `model_request@v0.2` | Arm an inference identity and its deadline. |
| `result` | Input | `model_result@v0.2` | Receive the matching semantic-action result. |
| `proposal` | Output | `primitive_proposal@v0.2` | Publish the typed proposal for downstream admission. |

## Translator

This implemented EI-owned software node translates strict model output into one explicitly configured primitive proposal. It belongs at `ei/cognition/output/<id>`. It performs no network I/O, capability discovery, planning or actuator submission. EOS Dispatcher admission remains mandatory for movement; there is currently no executable built-in translator-to-gateway route.

The declaration is [`translator/__init__.py`](../../../../../ei/node/cognition/output/translator/__init__.py) and includes the node settings. `translator/runtime.py` owns deterministic translation.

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

The proposal uses the existing `primitive_proposal@v0.2` shape: configured backend, device, primitive, version and `target_id`; validated arguments; and a timezone-aware UTC `expires_at`. It is a local proposal requiring downstream execution bookkeeping and EOS admission, not an executable hardware command.

### Stop

Stop closes admission and clears the active request under the node lock. It performs no blocking I/O. Inputs after Stop reject and readiness becomes false. Previously emitted proposals require downstream lifecycle handling; this local Stop does not constitute physical EOS Stop.

## Settings

<!-- ei-node:ei.cognition.output.translator@v0.2:settings:start -->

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

<!-- ei-node:ei.cognition.output.translator@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-cognition]: <../cognition.md>
[doc:node.ei-cognition.output:zh]: <../../../../../docs_cn/specs/node/ei/cognition/output_cn.md>
[doc:nodes.ei.cognition.context]: <context.md>
[doc:nodes.ei.cognition.model]: <model.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
