# IsOS CLI guide

[中文][doc:isos.commands:zh]

**Choose a task**

- [Run a saved graph](#cli-guided)
- [Command reference][doc:isos.cli]
- [Configuration and local state][doc:isos.cli.settings]
- [Package operations][doc:packages]
- [Prepare the MuJoCo demo][doc:isos.first-use.vision-model-robot-graph]
- [Debug graph nodes][doc:isos.first-use.debug-graph-nodes]

<a id="cli-guided"></a>

Managed status and logs expose the [deployment ID][doc:design.isos.runtime.deployment-id] as `run_id`.

## Guided commands

Run `isos` to start the IsOS manager and open the configured client (Web by default). EI and EOS stay stopped on a fresh launch. Use `isos status` to inspect the selected deployment, including an uninitialized home.

```bash
# Discover commands without opening a client.
isos --help
isos graph --help
isos deployment --help

# Prepare a saved graph in the selected home.
isos graph new first-run
isos graph check first-run
isos graph apply first-run

# Start the applied revision and return to the shell after readiness.
isos deployment start
isos status
isos logs --current
isos deployment stop
```

Graph names resolve inside the selected home’s graph pool. Creation refuses an existing name and shows the existing path. A successful check records the full saved-file digest for that home, deployment and graph. Apply submits that digest through the revision-checked manager interface. A missing check, edited file or rejected dependency blocks Apply. Start brings up the manager if needed and reports the run ID and owner readiness. Use `isos status` to inspect an active run. For browser monitoring, open `isos` after Apply and before `isos deployment start`. Starting the deployment from the terminal alone launches an API-only manager. To switch that manager to Web mode, stop the deployment and manager, then run `isos`.

**Output format.** Graph commands identify the deployment, pool file and saved revision. Deployment start reports the run ID and the owners that acknowledged Run. Use `isos status --json` for structured status and `isos logs --current --format jsonl` for one log record per line. Deployment Stop returns a JSON receipt with the terminal outcome; an unconfirmed Stop exits nonzero.

<a id="clients"></a>

## Web and terminal clients

Use the [GUI][doc:start.gui] for the Workbench or the [TUI][doc:start.tui] for terminal monitoring and controls. The CLI can manage deployments and inspect their diagnostics directly.

**Operation tracking:** Copy an operation correlation ID from its diagnostic record into the current-log API or Web correlation filter. New [foundation IDs][doc:sdk.foundation] include indexed ancestry; selecting a canonical parent includes its descendant records, while legacy identities remain exact matches. Preserve the selected run and source filters. A matching trace never substitutes for the actual EOS command receipt.

**Logs and recovery:** Open current-run logs or use `isos logs --current`; start at the first ready or failure event. Compare status and receipts for the same run before retrying. A command timeout is uncertain, and a Stop click is pending until IsOS returns its outcome. Use `isos doctor` for local setup failures. [Log selection][doc:interfaces.server.isos.logcursors] and [Stop outcomes][doc:interfaces.server.isos.dependent-stop-contract] define the exact rules.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS first use][doc:isos.first-use]

**Read next:**

- [IsOS package manager][doc:packages]
- [EI first use][doc:ei.first-use]
- [EOS first use][doc:eos.first-use]
- [IsOS command reference][doc:start.cli.commands]
- [CLI configuration and local files][doc:start.cli.configuration]
- [MuJoCo vision model demo][doc:start.cli.mujoco]
- [Debug nodes from the CLI][doc:start.cli.debug]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: start</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [GUI guide](gui.md)
  - [TUI guide](tui.md)
- Subfolders:
  - [cli/](cli/)
  - [gui/](gui/)
  - [tui/](tui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <../specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:ei.first-use]: <cli/ei.md>
[doc:eos.first-use]: <cli/eos.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <../api/server/isos.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.logcursors]: <../api/server/isos.md#doc-interfaces-server-isos-logcursors>
[doc:isos.cli]: <cli/commands.md#doc-isos-cli>
[doc:isos.cli.settings]: <cli/configuration.md#doc-isos-cli-settings>
[doc:isos.commands:zh]: <../../docs_cn/start/cli_cn.md>
[doc:isos.first-use]: <../start.md>
[doc:isos.first-use.debug-graph-nodes]: <cli/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use.vision-model-robot-graph]: <cli/mujoco.md#doc-isos-first-use-vision-model-robot-graph>
[doc:packages]: <cli/packages.md>
[doc:project]: <../../README.md>
[doc:sdk.foundation]: <../api/node/foundation.md>
[doc:start.cli.commands]: <cli/commands.md>
[doc:start.cli.configuration]: <cli/configuration.md>
[doc:start.cli.debug]: <cli/debug.md>
[doc:start.cli.mujoco]: <cli/mujoco.md>
[doc:start.gui]: <gui.md>
[doc:start.tui]: <tui.md>
<!-- doc-links:end -->
