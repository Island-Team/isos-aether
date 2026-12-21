# EI first use

[中文][doc:ei.first-use:zh] | [IsOS first use][doc:isos.first-use] > EI first use

EI owns cognition and execution state. In a managed deployment, IsOS starts EI with the read-only configuration produced by Apply. This guide covers preparing EI and diagnosing its connection to an external EOS endpoint. Standalone diagnostics grant neither run nor actuator authority. See the deployment walkthrough, [development checks][doc:contributing], and [authoring SDK][doc:sdk] for those workflows.

<a id="ei-preparation-and-diagnostics"></a>

## Managed Agent startup

[Install a verified release][doc:isos.production] to use its bundled EI runtime, or build from source for development. Configure the graph’s model, Context and Bridge nodes and inspect their effective settings. Check, Apply and Run through IsOS following first deployment. Use the software demo for a first run. For hardware workflows, configure the external EOS endpoint in the selected profile.

**Development interpreter.** On Linux, `./install_dev.sh --python` uses the system `python3` on `PATH` by default. Select an installed CPython 3.10–3.14 with `./install_dev.sh --python --python-path /absolute/path/to/python`. An explicit path takes precedence over the existing EI_PYTHON and EI_PYTHON_VERSION build overrides. The installer probes the Mission sandbox before changing the environment and records the verified binding in `ei/.venv/isos-mission-python.json`. Stop before rebuilding the environment. Run `./isos doctor` in development mode to repeat the probe. Rebuild with the same option if the binding changes. The selected interpreter is also recorded in `data/isos/system-platform.json` and reported by `./isos doctor`. EI Python package workers support CPython 3.10–3.14 and use the selected EI environment. Bundles and package checkers declare their respective Python requirements.

**Troubleshoot `Mission Python sandbox unavailable`.** Run `./isos doctor` in the checkout that started the Workbench. Check the interpreter and standard library paths. `Mission sandbox: OK` confirms that an isolated process executed `display(21)`. The probe reports to stderr and the manager writes JSON to stdout. On failure, check the interpreter, `/usr/bin/bwrap`, user namespaces and libseccomp. For `Python binding changed`, confirm Stop, repeat the binding command above and check again. Keep isolation enabled.

**Doctor passes but Apply still reports an unavailable sandbox.** `./isos doctor` starts a fresh process. Workbench can reuse an EI service started before an update. Save drafts, confirm the deployment has stopped and check the checkout and EI process start time. If it still runs old code, shut down the workbench and its idle EI service cleanly. Refresh the node library with `./isos build`, reopen with `./isos web`, reload the saved graph and verify its ports before repeating Apply.

**Verify simulation.** After the probe passes, check the saved `demo-mujoco` graph, simulator package configuration and model endpoint. The probe does not contact the model or start simulation. Use `./isos apply demo-mujoco` to validate and prepare the saved graph without launching it. Workbench Launch saves and applies the current draft before starting the deployment.

The bundled EI runtime reads its factory settings from the shared `share/isos/config/` directory. Install the complete verified bundle so this directory includes `ei.toml` and the EOS resource map `eos.toml`.

The standalone Agent pipeline, disconnected northbound API and ready-empty launch are retired. `ei/bin/ei --mode live` now rejects and directs operators to IsOS. The manager uses the private EI owner to create and connect verified nodes; `--managed --health-only` is only its supervised liveness child. No automatic model, mission queue or memory loop starts from legacy `ei.toml` pipeline settings. Configure actual Agent behavior on the graph nodes.

Use IsOS status and logs to inspect the exact Run and graph revision. Stop through `isos deployment stop` and wait for owner confirmation and direct-child exit. Configuration preparation and reader inspection remain available through `ei-config` and `ei --capabilities`; neither grants actuator authority. Keep credentials in private configuration and out of graph diagnostics.

**Optional skill references.** Place reviewed [skill documents][doc:sdk.ei.library.memory-stores-recall] under `config/skills/<name>/SKILL.md` in the active IsOS home. Keep credentials and private data out of these files. Selected text can reach the model provider and request previews. In the saved graph enable `skills_enabled` on [Environment][doc:nodes.ei.cognition.context] before Check and Apply. After Launch, send an order matching a skill name and check the request for `Candidate Skills`. Only a subsequent model load request can add `Active Skills` to the next prompt. The demo leaves this off.

**Run a Mission.** Select `demo-mujoco`, configure the simulator service and model, then Check and Apply. Prepare `config/mission.md` in the active IsOS home if the robot should pursue a particular goal. A fresh Mission configuration starts empty. The shipped template sets Environment’s `autonomous_turns` to `false`. Send a task in Chat after Launch. Saved graphs that omit this setting default to `true` and can start tasks once Memory and fresh observations are available. Use [Monitor][doc:design.isos.ui.webui] to watch the run and send instructions. The [Mission][doc:node.ei-mission.decision] can replace the live goal through Memory during a Run. Edit `prompt.md`, then Apply and Launch again to update the system instructions.

[Speak][doc:node.ei-bridge.output] displays string outputs from Chat turns. For movement results, inspect [Execute][doc:nodes.ei.bridge.command] and the matching Dispatcher receipt. [Memory][doc:node.ei-mission.memory] supplies the current goal, plan and recent results to each later turn. Use `isos deployment stop` and check owner confirmation when finished.

**Task context budget.** Connect Environment `request` to model `request`, choose an explicit model alias and use `model_input/1`. Llama checks the input and output reservation against its configured context window. For model inference, save the named [private settings profile][doc:sdk.node.private-settings] selected by the graph, or use its declared nonsecret public settings. The provider checks the model context. Mission and graph transport retain their datatype bounds. See the [model node][doc:nodes.ei.cognition.model] and [Mission Python execution][doc:design.ei.mission.decision] for settings and diagnostics.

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

On Linux the owner also creates a private `.bridge` sibling socket for EI–EOS input. Keep its parent directory private and allow the selected owners to share the same UID. Lifecycle commands continue to use the owner socket. After a transport timeout, inspect the same run and event identity before recovery; the owner exchange bounds incomplete clients and does not replay uncertain requests. See [CPU bridge support and compatibility][doc:sdk.infra] for limits and legacy-owner fallback.

<a id="doc-ei-first-use-part-context-and-semantic-actions"></a>

## Part context and semantic actions

Use the context chain in the [context test fixture](../../tests/fixtures/graph/mock-control.nodes.json); it shares the same graph as the activation and monitoring paths. Configure the part/source identity, inference endpoint and exact translator binding before validation and Apply. Deliver fresh `part_status@v0.1` to the part node `status`, and an operator `text_message@v0.1` to compiler `goal`, through the current private owner node-input boundary. Send compiler `compile` a new `{request_id}`; its request goes to inference and arms the translator. Poll the inference node with that same ID until settlement. A valid completed semantic action emits one primitive proposal, observable through owner output. This context branch does not submit it to EOS or move MuJoCo hardware; the fixture’s activation path is separate. Stop through IsOS; restart requires fresh context and explicit requests. See context and [translation][doc:node.ei-cognition.output] for schemas, limits and rejection behavior.

When connecting EI-local SDK event ports, select matching payload/protocol/carrier declarations and validate through IsOS; no node-pair route entry is needed for the advertised generic publication capability. Outputs broadcast to every connected input, and multiple producers share the destination input's FIFO queue. Configure each instance's `settings.execution` queue budgets and publication timeout before Apply; see [execution settings][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. A slow consumer applies backpressure. Reapply after changing settings or connections, then Run and confirm Stop. Cross-core and package-worker boundaries retain their documented route restrictions.

For single-file node authoring, generated schemas and runnable examples, see the EI SDK cookbook.

The [robot graph design][doc:design.isos.robot] explains how to connect context, inference, command translation, and the EOS Dispatcher.

<!-- doc-links:start -->
[doc:contributing]: <../contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei.mission.decision]: <../specs/core/ei/decision.md>
[doc:design.isos.robot]: <../specs/core/isos/robot.md>
[doc:design.isos.ui.webui]: <../specs/core/isos/workbench.md>
[doc:ei.first-use:zh]: <../../docs_cn/start/ei_cn.md>
[doc:interfaces.server.ei.ei-setup-exchange]: <../api/server/ei.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <../api/server/ei.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:isos.first-use]: <../start.md>
[doc:isos.production]: <../start.md#doc-isos-production>
[doc:node.ei-bridge.output]: <../specs/node/eos/hardware/speech.md>
[doc:node.ei-cognition.output]: <../specs/node/ei/cognition/output.md>
[doc:node.ei-mission.decision]: <../specs/node/ei/mission/decision.md>
[doc:node.ei-mission.memory]: <../specs/node/ei/mission/memory.md>
[doc:nodes.ei.bridge.command]: <../specs/node/ei/mission/command.md>
[doc:nodes.ei.cognition.context]: <../specs/node/ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <../specs/node/ei/cognition/model.md>
[doc:sdk]: <../api/node/authoring.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.authoring.node-authoring]: <../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library.memory-stores-recall]: <../specs/core/ei/library.md#doc-sdk-ei-library-memory-stores-recall>
[doc:sdk.infra]: <../api/node/infra.md>
[doc:sdk.node.private-settings]: <../api/node/declaration.md#doc-sdk-node-private-settings>
<!-- doc-links:end -->
