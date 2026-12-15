# Transfer

[中文][doc:node.ei-system.transfer:zh] | [EI I/O][doc:nodes.ei.bridge] | [`model_monitor`](../../../../../ei/node/system/transfer/model_monitor.py)

EI transfer nodes carry operator activation and inference information across owner boundaries. [Trigger][doc:node.ei-bridge.input] sends button events to the EOS demo skill. The built-in `ei.system.transfer.model_monitor@v0.2` retains EI inference results and request information for Workbench.

## Ports

Connect both in-process inputs to one model. The transfer emits Unix socket events using `ei/model-result-to-isos/1` and `ei/model-info-to-isos/1`. Reads return an empty snapshot until both records agree on request ID, run ID, revision and status.

**`result`** on `model_monitor`, input, required connection, `model_result@v0.2`\
Receives the complete model result.

**`info`** on `model_monitor`, input, required connection, `model_result@v0.2`\
Receives the corresponding inference status and available metrics.

**`result`** on `model_monitor`, output, optional connection, `model_result@v0.2`\
Publishes the latest result to the IsOS model monitor.

**`info`** on `model_monitor`, output, optional connection, `model_result@v0.2`\
Publishes the latest inference information to the IsOS model monitor.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`result`** on `model_monitor`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`** on `model_monitor`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

**`result`** on `model_monitor`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
text: "Ready."
finish_reason: "stop"
```

**`info`** on `model_monitor`, `model_result@v0.2`. [Shared cognition datatype contract][doc:types.cognition]

```textproto
request_id: "request-1"
run_id: "run-1"
revision: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
status: "completed"
model: "local-model"
finish_reason: "stop"
```

## Limits and safety

Stop fences reads and event delivery for the ended run.

**`result` and `info` inputs on `model_monitor`**. Each accepts the canonical model result payload and its encoded byte bound. The transfer retains one latest payload per port.

**`result` and `info` outputs on `model_monitor`**. Reads project only the active run.

### Settings

**`ei.system.transfer.model_monitor@v0.2`**

<!-- ei-node:ei.system.transfer.model_monitor@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.model_monitor@v0.2:settings:end -->

## Links and verification

Compare the snapshot correlation rules in the implementation with the Workbench inputs. [IsOS model][doc:node.isos-ui.model]

## Mission context pin

`ei.system.transfer.pin@v0.2` forwards current `mission_event@v0.1` records to [Memory][doc:node.ei-mission.memory]. Connect Environment, Plan and Execute's `current` outputs to the Pin's in-process `current` input. The Pin publishes each record unchanged on its `current` output. Memory owns durable history. Workbench uses its [passage pins][doc:node.isos-system.transfer] to display cross-plane connections. Stop closes Pin's forwarding path.

**`ei.system.transfer.pin@v0.2`**

<!-- ei-node:ei.system.transfer.pin@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |

<!-- ei-node:ei.system.transfer.pin@v0.2:settings:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <transfer/trigger.md>
[doc:node.ei-mission.memory]: <../mission/memory.md>
[doc:node.ei-system.transfer:zh]: <../../../../../docs_cn/specs/node/ei/system/transfer_cn.md>
[doc:node.isos-system.transfer]: <../../isos/system/transfer.md>
[doc:node.isos-ui.model]: <../../isos/ui/model.md>
[doc:nodes.ei.bridge]: <../composition.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:types.cognition]: <../../../../api/type/cognition.md>
<!-- doc-links:end -->
