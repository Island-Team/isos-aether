# EI first use

Prepare EI and diagnose its external EOS connection. Use [IsOS][doc:isos.first-use] for managed deployment, [Contributing][doc:contributing] for development checks and [SDK][doc:sdk] for authoring. EI reads the Apply projection without modifying it; standalone diagnostics grant no run or actuator authority.

## EI preparation and diagnostics

**Build from source:** Run from the repository root:

```sh
./install.sh # Build and install EI together with IsOS and EOS.
# For the EI wheel alone, use this instead:
# ./scripts/ei/platform/dispatch.sh build
```

**Resource configuration:** `config/eos.toml` declares shared resource roots only. [Resource-map notes](../../../config/eos.toml) show a copyable ignored custom-file example and explicit `--island-config` selection. IsOS manages component launch and readiness; configure EI logging in `ei.toml`.

**Configuration:** Operational defaults are built in. [ei.toml](../../../config/ei.toml) is the commented settings reference, [prompt.toml](../../../config/prompt.toml) contains active authored prompt data, and [eos.toml](../../../config/eos.toml) declares shared contract roots. No example copy is needed. Source settings and factory data share the repository `config/` root; installed releases use `share/isos/config/`. `EI_ETC`/`--etc` can select a private directory. Canonical `prompt.toml` overrides legacy combined/`prompts.toml` data within each source; local data overrides factory data. Arrays replace completely.

**Existing local files:** Legacy `models.toml` and `modes.toml` in the selected root remain supported and override corresponding combined settings; `profiles/<mode>.toml` overrides that mode last. Prefer `ei.toml` for new settings. Move old values into its matching tables and remove the old override when consolidating an existing deployment.

> **Note:** Keep API keys in ignored repository-root `.env` or exported variables; [`.env.example`](../../../.env.example) lists optional bindings. Existing process values win. Credentials do not belong in TOML or logs.

**Override only a difference:** No example copy is required. For a different EI listener, put only this table in the selected local `ei.toml`:

```toml
[server]
port = 17101
```

Other limits, model bindings and live/fleet settings remain built in. The commented reference shows their exact default values, model endpoint/credential-variable bindings and gateway/fleet recipes. Comment out or remove a setting to restore its default. Malformed explicit sources/values reject. Prompt changes instead use the [prompt note](../../../config/ei.toml), which explains complete array replacement. Source bundles contain references and authored data, excluding private local files and profiles.

IsOS selects the EI programs, sends a bounded setup request to `ei-config`, and supervises the runtime. The managed setup accepts only the isolated EI projection; setup health alone does not prove EI or EOS readiness. `--managed` is reserved for IsOS. The [EI setup][doc:interfaces.server.ei.ei-setup-exchange] and [runtime][doc:interfaces.server.ei.northbound-websocket-api] contracts own wire details.

EI connects to external EOS endpoints only. The default `live` profile selects the external listener at `127.0.0.1:17002`; to change it in a source checkout, add only the needed gateway override to an ignored local `ei.toml` selected through `EI_ETC`. An example gateway section is:

```toml
# config/ei.toml
[modes.live.gateway]
host = "127.0.0.1" # External EOS listener
grpc_port = 17102
```

> **Note:** Built-in live/fleet modes remain available when operational entries remain commented. Uncomment only the example settings you need. `live` expects EOS at `127.0.0.1:17002`; `fleet` expects external EOS instances at `127.0.0.1:16013` and `127.0.0.1:16023`. Start those listeners separately. The decision-model service at `127.0.0.1:18011/v1` is another prerequisite; configure its actual model and endpoint under `[models.<alias>]` in `ei.toml`. Example addresses do not launch services. Source bundles include shipped configuration and annotated examples; ignored local launch selections and copied profile overrides are excluded. Configure a separate installed root explicitly with `EI_ETC` or `--etc` when needed.

Start EOS using its [first-use guide][doc:eos.first-use], selecting EOS mock hardware for development when appropriate. Run standalone diagnostics from the repository root:

```sh
ei/bin/ei --mode live
# Other launcher options:
# ei/bin/ei --help
# ei/bin/ei-config --help
```

If EOS is absent, EI serves a degraded disconnected API and retries the configured endpoints; only complete discovery starts cognition. There is no embedded simulator, media child or fallback backend. `[launch] backend = false` is a separate ready-empty API configuration with model/device execution disabled. Legacy `--mode sandbox`, `[launch].sandbox` and `[sandbox]` are rejected; remove them from local configuration.

The primary readable EI log is `data/log/ei.log`; `ei.jsonl` holds severity-eligible structured diagnostics and sampled flow details. Managed runs use the concrete directory selected by the [IsOS launch policy][doc:isos.first-use]; standalone tools append safely to their selected root. Paths resolve under the root data tree even from a component directory. IsOS obtains operational records through the private owner log interface and retains a durable EI pool; lifecycle replies remain responsible for status and Stop. `ISOS_LOG_DIR`, `EI_LOG_STEM` and the resolved managed policy are supplied before owner startup. A bounded local check is:

```sh
timeout 8s ei/bin/ei --mode live # End this diagnostic after eight seconds.
tail -n 30 data/log/ei.log
```

> **Tip:** If EOS discovery is missing or partial, inspect EOS health and EI link diagnostics before retrying; EI needs a complete generation to admit commands.

Optional model, recall, or skill degradation does not change execution bookkeeping. Back up `data/ei/state/` and user files; clear cache or temporary files only after EI stops.

**Web task channel:** The existing robot text panel can queue ordinary goals and answer parameter questions when the selected Context has single-request task mode enabled. Configure the node and graph bindings in the [robot Context interface][doc:nodes.ei.cognition.context], validate, Apply and start a fresh Run. Send a goal, then Start; use Answer current question for a clarification and Send goal for independent queued work. Status distinguishes planning, execution, effect verification and unsupported tasks. A completed plan's checked effects are not independent proof of overall goal success. Without model/device readiness, the channel can report failures but cannot demonstrate physical execution.

While the task session is active, Send goal queues independent work; do not press Start again for each queued goal. If the queue has drained and the session is idle, send a goal and Start processing again. A blocked task or Stop closes admission until a new deployment Run. Stop control is terminal, not pause. The current task format has no timed-wait step, and a typed command still needs qualified completion evidence before automatic execution. See the [Context lifecycle and limits][doc:nodes.ei.cognition.context] and [Web interaction][doc:design.isos.ui.webui]. The shipped simulator graph keeps its existing mode until explicitly reconfigured.

## EI command reference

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

The current [robot demo](../../../config/graph-pool/demo-mujoco.nodes.json) connects separate context, inference, command translation and EOS Dispatcher nodes. Use [IsOS robot setup][doc:isos.first-use.vision-model-robot-graph] for configuration and operation.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS CLI guide][doc:isos.commands]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: start/cli</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [IsOS command reference](commands.md)
  - [CLI configuration and local files](configuration.md)
  - [Debug nodes from the CLI](debug.md)
  - [EOS first use](eos.md)
  - [MuJoCo vision model demo](mujoco.md)
  - [IsOS package manager](packages.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos.ui.webui]: <../../specs/core/isos/workbench.md>
[doc:eos.first-use]: <eos.md>
[doc:interfaces.server.ei.ei-setup-exchange]: <../../api/server/ei.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:interfaces.server.ei.model-inference-owner-exchange]: <../../api/server/ei.md#doc-interfaces-server-ei-model-inference-owner-exchange>
[doc:interfaces.server.ei.northbound-websocket-api]: <../../api/server/ei.md#doc-interfaces-server-ei-northbound-websocket-api>
[doc:interfaces.server.ei.persistent-owner-control-socket]: <../../api/server/ei.md#doc-interfaces-server-ei-persistent-owner-control-socket>
[doc:isos.commands]: <../cli.md>
[doc:isos.first-use]: <../../start.md>
[doc:isos.first-use.vision-model-robot-graph]: <mujoco.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.ei.bridge.command]: <../../specs/node/ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <../../specs/node/ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <../../specs/node/ei/cognition/model.md>
[doc:project]: <../../../README.md>
[doc:sdk]: <../../api/node/authoring.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.authoring.node-authoring]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.infra]: <../../api/node/infra.md>
<!-- doc-links:end -->
