# Link

[中文][doc:node.ei-bridge.link:zh] | [Receive and forward EI observations and events][doc:nodes.ei.bridge] | [`gateway`](../../../../../ei/node/cognition/link/gateway.py)

The built-in `ei.cognition.link.gateway@v0.2` forwards explicitly supplied EOS records through EI’s local Bridge.

<a id="bridge_link"></a><a id="bridge_link--bridge--link"></a><a id="bridge--link"></a><a id="bridge_link--gateway"></a><a id="gateway"></a><a id="bridge_link--eibridgelinkgatewayv02"></a><a id="eibridgelinkgatewayv02"></a>

## Ports

Ports use in-process events. The enclosing EI owner handles endpoint and proposal admission. The gateway forwards owner-injected resource, result and health records without polling EOS.

**`gateway`**, input, owner-injected, `gateway_endpoint@v0.2`\
Declares the endpoint configuration handled by the owner.

**`proposal`**, input, owner-injected, `primitive_proposal@v0.2`\
Declares the typed proposal handled by the owner.

**`discovery`**, output, optional connection, `discovery_result@v0.2`\
Declares discovery records. The local gateway handlers publish resource, result and health records.

**`resource`**, output, optional connection, `resource_bundle@v0.2`\
Forwards an admitted resource descriptor record.

**`result`**, output, optional connection, `operation_result@v0.2`\
Forwards admitted operation feedback.

**`health`**, output, optional connection, `health_update@v0.2`\
Forwards an admitted backend health update.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`gateway`**, `gateway_endpoint@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
alias: "robot1"
```

**`proposal`**, `primitive_proposal@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
action_id: "action-1"
```

**`discovery`**, `discovery_result@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
```

**`resource`**, `resource_bundle@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

**`result`**, `operation_result@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

**`health`**, `health_update@v0.2`. [payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

```textproto
owner: "eos"
run_id: "run-1"
source_time: "2026-12-15T09:00:00+08:00"
```

The owner applies its own domain checks to configuration and proposals. Forwarded EOS record examples use a fixed clock and run.

## Limits and safety

Stop closes input and clears retained health state.

**`gateway` and `proposal`**. Owner admission governs these values and any resulting capability or operation.

**`discovery`**. The local forwarding handlers do not perform discovery.

**`resource`, `result`, and `health`**. Each forwarded record must identify EOS as its owner and match the active run. The gateway rejects an absent, invalid or offset-free source time, timestamps more than 300 seconds old or more than one second ahead, and JSON exceeding 65,536 bytes.

### Settings

**`ei.cognition.link.gateway@v0.2`**

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.cognition.link.gateway@v0.2:settings:end -->

## Links and verification

Check owner call admission and validation against the [EI direct-call SDK][doc:sdk.ei.worker.direct-stage-calls].

<!-- doc-links:start -->
[doc:node.ei-bridge.link:zh]: <../../../../../docs_cn/specs/node/ei/cognition/link_cn.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.worker.direct-stage-calls]: <../../../core/ei/worker.md#doc-sdk-ei-worker-direct-stage-calls>
<!-- doc-links:end -->
