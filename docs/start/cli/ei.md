# EI first use

[中文][doc:ei.first-use:zh] | [IsOS first use][doc:isos.first-use] > EI first use

EI owns cognition and execution state. In a managed deployment, IsOS starts EI with the read-only configuration produced by Apply. This guide covers preparing EI and diagnosing its connection to an external EOS endpoint. Standalone diagnostics grant neither run nor actuator authority. See the [deployment walkthrough][doc:isos.first-use], [development checks][doc:contributing], and [authoring SDK][doc:sdk] for those workflows.

<a id="ei-preparation-and-diagnostics"></a>

## Managed Agent startup

[Install a verified release][doc:isos.production] to use its bundled EI runtime, or [build from source][doc:isos.development] for development. Configure the model, Robot Context and Bridge nodes in the graph; inspect the effective node settings. Check, Apply and Run through IsOS following [first deployment][doc:isos.first-use]. Use EOS Mock for development; EI does not embed a simulator.

The standalone Agent pipeline, disconnected northbound API and ready-empty launch are retired. `ei/bin/ei --mode live` now rejects and directs operators to IsOS. The manager uses the private EI owner to create and connect verified nodes; `--managed --health-only` is only its supervised liveness child. No automatic model, mission queue or memory loop starts from legacy `ei.toml` pipeline settings. Configure actual Agent behavior on the graph nodes.

Use IsOS status and logs to inspect the exact Run and graph revision. Stop through `isos deployment stop` and wait for owner confirmation and direct-child exit. Configuration preparation and reader inspection remain available through `ei-config` and `ei --capabilities`; neither grants actuator authority. Keep credentials in private configuration and out of graph diagnostics.

**Web task channel.** The existing robot text panel can queue ordinary goals and answer parameter questions when the selected Context has single-request task mode enabled. Configure the node and graph bindings in the [robot Context interface][doc:nodes.ei.cognition.context], validate, Apply and start a fresh Run. Send a goal, then Start; use Answer current question for a clarification and Send goal for independent queued work. Status distinguishes planning, execution, effect verification and unsupported tasks. A completed plan's checked effects are not independent proof of overall goal success. Without model/device readiness, the channel can report failures but cannot demonstrate physical execution.

While the task session is active, Send goal queues independent work; do not press Start again for each queued goal. If the queue has drained and the session is idle, send a goal and Start processing again. A blocked execution or Stop closes admission until a new deployment Run; an explicit input-budget preparation rejection does not permanently close admission. Stop control is terminal, not pause. The task format supports bounded waiting and retains matching command receipts; physical effects remain unverified unless effect verification is explicitly enabled. See the [Context lifecycle and limits][doc:nodes.ei.cognition.context] and [Web interaction][doc:design.isos.ui.webui]. The [shipped simulator graph][doc:start.graph-pool] enables task processing and effect verification.

**Task context budget:** Connect Context `request` to model `request`, select an explicit model alias and `model_input/1`. Task input has no independent token cap: input plus reserved output must fit the 128K-token client window, preserving complete capabilities and necessary observations. There is no extra per-task transmission-byte cap; shared carrier/SDK bounds remain. Existing graphs need Check, Apply and a new Run. See the [model node][doc:nodes.ei.cognition.model] for exact settings, counting-service requirements and diagnostics, and [robot Context][doc:nodes.ei.cognition.context] for compact text and continuous tasks.

<a id="ei-command-reference"></a>

## EI commands

`ei/bin/ei` (installed as `ei`) has no subcommands. It accepts `--etc <directory>`, `--island-config <file>`, `--mode <preset>`, `--state-root <directory>`, `--cache-root <directory>`, `--log-root <directory>`, `--run-root <directory>` and `--tmp-root <directory>`. These select configuration and durable, cache, diagnostic, process-lifetime and scratch roots. `--log-level DEBUG|INFO|WARNING|ERROR` overrides configured logging; `--use-proxy` preserves environment proxy settings. `--no-tui` is accepted for pass-through. IsOS supplies `--managed` and, when appropriate, `--health-only` (managed runtime without pipeline/dataflow). `--help` lists all options.

`ei/bin/ei-config` (installed as `ei-config`) accepts the following operations; `--json` is accepted for each, and JSON is the only output format:

| Invocation | Purpose |
| --- | --- |
| `ei-config describe` | Describe component version and required contracts. |
| `ei-config defaults` | Return default managed values. |
| `ei-config profiles` | Describe the available setup profile. |
| `ei-config render`; `ei-config validate` | Read values from stdin and render configuration or validate values. |
| `ei-config setup` | Read the bounded managed setup request from stdin and return the setup reply. |
| `ei-config owner --socket <absolute-path>` | Serve the persistent private owner socket. |

One-shot setup operations return data without writing files or starting runtime services. Managed requests and owner lifecycle follow the [EI server contract][doc:interfaces.server.ei.ei-setup-exchange]. For package-author commands `python -m ei.lib.node inspect <module>`, `python -m ei.lib.node export <module> --output <directory> [--update]` and `python -m ei.lib.node worker <module> --node <type-id>`, follow the [SDK authoring guide][doc:sdk.ei.authoring.node-authoring]; selecting a module imports trusted executable Python.

## Managed readiness and Stop

Validate and Apply the graph through IsOS, start the manager, then start the deployment. `isos status --json` should report EI `running` for the current run; compare run identity and graph revision. Preserve the event ID when exercising the activation demo. Query that same ID after an uncertain result rather than retrying with a new identity. Use `isos deployment stop` and wait for owner confirmation of the matching run and direct-child exit. `isos stop` is the separate workspace emergency-stop path. Keep diagnostics and run identity when Stop remains unconfirmed; inspect status before recovery.

## Basic HTTP model inference

1. Start the external model service and configure the inference node in the graph.
2. Validate and Apply the graph, then start the deployment.
3. Use the current run receipt to send a request, then poll for the result or cancel it.
4. Stop the deployment through IsOS.

Start an external llama.cpp HTTP service with the desired model and image projector when images are needed. In the EI graph, add `ei.cognition.model.infer@v0.2` under `cognition/model`, set `address` and `port` to that service, and optionally set `model` to an exact runtime alias. If omitted, inference discovers exactly one loaded model; zero or multiple candidates fail. The preserved mock control example connects the inference node to its context compiler and translator; it contacts the service only for an explicit inference request. No model identity or weights are supplied by this repository. Validate and Apply through IsOS, then Run. See [node settings][doc:nodes.ei.cognition.model] for budgets and supported modalities.

Use the current owner run receipt for [node-input][doc:interfaces.server.ei.model-inference-owner-exchange]. Send this `data` value to the selected node:

```json
{
  "port": "request",
  "payload": {
    "request_id": "infer-1",
    "messages": [{"role": "user", "content": "What is 17 + 8 - 6?"}]
  }
}
```

Poll the same request until settlement; replace `poll` with `cancel` to cancel:

```json
{
  "port": "poll",
  "payload": {
    "request_id": "infer-1"
  }
}
```

Requests are explicit; this service does not connect the planner automatically. Stop the deployment through IsOS. A source-only live verification command is in [contributing][doc:contributing.verify-the-changed-boundary].

On Linux the owner also creates a private `.bridge` sibling socket for EI–EOS input. Keep its parent directory private and allow the selected owners to share the same UID. Lifecycle commands continue to use the owner socket. After a transport timeout, inspect the same run and event identity before recovery; the [owner exchange][doc:interfaces.server.ei.persistent-owner-control-socket] bounds incomplete clients and does not replay uncertain requests. See [CPU bridge support and compatibility][doc:sdk.infra] for limits and legacy-owner fallback.

<a id="doc-ei-first-use-part-context-and-semantic-actions"></a>

## Part context and semantic actions

Use the context chain in the [context test fixture](../../../tests/fixtures/graph/mock-control.nodes.json); it shares the same graph as the activation and monitoring paths. Configure the part/source identity, inference endpoint and exact translator binding before validation and Apply. Deliver fresh `part_status@v0.1` to the part node `status`, and an operator `text_message@v0.1` to compiler `goal`, through the current private owner node-input boundary. Send compiler `compile` a new `{request_id}`; its request goes to inference and arms the translator. Poll the inference node with that same ID until settlement. A valid completed semantic action emits one primitive proposal, observable through owner output. This context branch does not submit it to EOS or move MuJoCo hardware; the fixture’s activation path is separate. Stop through IsOS; restart requires fresh context and explicit requests. See [context][doc:nodes.ei.cognition.context] and [translation][doc:nodes.ei.bridge.command] for schemas, limits and rejection behavior.

When connecting EI-local SDK event ports, select matching payload/protocol/carrier declarations and validate through IsOS; no node-pair route entry is needed for the advertised generic publication capability. Outputs broadcast to every connected input, and multiple producers share the destination input's FIFO queue. Configure each instance's `settings.execution` queue budgets and publication timeout before Apply; see [execution settings][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. A slow consumer applies backpressure. Reapply after changing settings or connections, then Run and confirm Stop. Cross-core and package-worker boundaries retain their documented route restrictions.

For single-file node authoring, generated schemas and runnable examples, see the [EI SDK cookbook][doc:sdk.ei.authoring.node-authoring].

The [robot graph design][doc:design.isos.robot] explains how to connect context, inference, command translation, and the EOS Dispatcher.

<!-- doc-links:start -->
[doc:contributing]: <../../contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos.robot]: <../../specs/core/isos/robot.md>
[doc:design.isos.ui.webui]: <../../specs/core/isos/workbench.md>
[doc:ei.first-use:zh]: <../../../docs_cn/start/cli/ei_cn.md>
[doc:interfaces.server.ei.ei-setup-exchange]: <../../api/server/ei.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <../../api/server/ei.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:interfaces.server.ei.persistent-owner-control-socket]: <../../api/server/ei.md#doc-interfaces-server-ei-persistent-owner-control-socket>
[doc:isos.development]: <../../start.md#doc-isos-development>
[doc:isos.first-use]: <../../start.md>
[doc:isos.production]: <../../start.md#doc-isos-production>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model.md>
[doc:sdk]: <../../api/node/authoring.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.authoring.node-authoring]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.infra]: <../../api/node/infra.md>
[doc:start.graph-pool]: <../../../config/graph-pool/README.md>
<!-- doc-links:end -->
