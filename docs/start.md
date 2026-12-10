# IsOS first use

[中文][doc:isos.first-use:zh] | [IsOS][doc:project] > IsOS first use

The bundled software demo verifies that the IsOS manager can apply a saved graph, start its owners, and stop the deployment. Begin with a verified release bundle or a complete source checkout.

<a id="first-use-workflow"></a>

The demo uses the bundled programs and default settings. It needs no external package, simulator, or model service. The GUI, CLI, and TUI operate the same manager.

**Set up IsOS.** [Install a verified release bundle][doc:isos.production] for regular use, or [build from source][doc:isos.development] for development.

**First deployment.** [Check and Apply the bundled graph][doc:isos.first-deployment], run it, inspect its status, and Stop.

For other graph choices, see the [graph pool guide][doc:start.graph-pool].

**GUI.** Edit and run the graph or inspect the deployment in the [browser Workbench][doc:start.gui].

**CLI.** Use [shell commands][doc:isos.commands] for deployment control, status, and logs.

**TUI.** Monitor the deployment and use runtime controls in the [interactive terminal][doc:start.tui].

<a id="installation"></a><a id="doc-isos-installation"></a>

## Install and upgrade IsOS

Install a verified bundle for regular use, or build from a complete checkout for development.

<a id="doc-isos-production"></a><a id="production-mode-released-product"></a>

### Install a release

Download the host-architecture bundle and adjacent `.sha256` from the configured release repository. The default is [IsOS GitHub Releases](https://github.com/Island-Team/isos-aether/releases). Verify the archive in the download directory, then extract its installer and supporting scripts. Bundle installation needs system `python3.12` and `sha256sum`.

```sh
# Replace this filename with the archive you downloaded.
ARCHIVE="$PWD/REPLACE_WITH_DOWNLOADED_ARCHIVE.tar.gz"
INSTALLER_DIR=$(mktemp -d)
sha256sum -c "${ARCHIVE##*/}.sha256" &&
  tar -xzf "$ARCHIVE" -C "$INSTALLER_DIR" share/isos/install.sh share/isos/scripts &&
  bash "$INSTALLER_DIR/share/isos/install.sh" --bundle "$ARCHIVE" --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos --version
```

The installer checks the internal manifest and host architecture before switching `current`; corrupt bundles leave the installation unchanged. Configure the first deployment before connecting hardware.

The release also includes the [package authoring SDK][doc:sdk.package]. With a local Rust toolchain, an author can scaffold and build a package offline from the shipped Cargo dependencies.

**`isos update`.** List available releases without modifying local files.

**`isos upgrade [version]`.** Download the platform bundle and checksum from the configured GitHub repository, verify and stage through the same installer.

Restart existing servers and deployments explicitly to use new executables.

<a id="doc-isos-development"></a><a id="development-mode-run-from-source"></a>

### Build from source

Use a complete checkout with Rust Cargo, system `python3.12`, uv, Node 22 and npm 10:

```sh
./install_dev.sh
./isos --version
```

`install_dev.sh` builds Rust, synchronizes EI dependencies, builds UI and selects local dev mode. It writes ignored launch/build outputs. Installed packages retain their verified files on disk; this script does not rebuild external source packages. No system installation is created.

<a id="first-use"></a><a id="doc-isos-first-deployment"></a><a id="run-the-software-demo"></a>

## Apply and launch the software demo

The bundled `demo` graph is ready to check after building or installing IsOS. Use `./isos` in place of `isos` when running from the source checkout.

```sh
# Check the saved revision, then Apply and launch only if both steps succeed.
isos graph check demo &&
  isos graph apply demo &&
  isos deployment start

# Inspect and stop the running deployment.
isos status
isos deployment stop
```

In the Workbench, open the saved `demo` graph, run Check, select Apply, then select Run. Use Monitor to inspect the active deployment and Stop to end it.

Use the [deployment ID][doc:design.isos.runtime.deployment-id] in `run_id` to identify the run and the graph revision to identify the exact saved graph. When a bound file goes missing, startup looks for a unique file with the recorded revision. For older bindings it can use a single known applied revision. If there is no unique match, select a graph in the workbench.

<a id="doc-isos-cli"></a><a id="clients"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="doc-isos-first-use-debug-graph-nodes"></a><a id="mutable-data-layout"></a><a id="configuration"></a>

## Optional settings

IsOS starts with its bundled defaults. The comments in [IsOS settings](../config/isos.toml), [EI settings](../config/ei.toml), [EOS resources](../config/eos.toml) and [UI settings](../config/ui.toml) document the available overrides and their path bases. Copy the relevant TOML to a local file and use the selector named in its comments. For source development, the optional ignored `.env` can set selectors and override supported settings. Exported variables take precedence over `.env`. Selected TOML values override bundled defaults. The API and bundled workbench share `127.0.0.1:17000`. See [default ports and overrides][doc:isos.cli.default-ports] and [the environment example](../.env.example) for supported variable names.

<a id="more-ways-to-use-isos"></a>

## Clients and packages

See the [CLI guide][doc:isos.commands] for command groups, settings, clients and recovery, or [node debugging][doc:isos.first-use.debug-graph-nodes] for observing ports.

Use Home’s **Discover packages** to install another signed release and select its exact configuration. Follow the [package operations guide][doc:packages] to bind a UUID release to a graph.

<a id="doc-start-gui"></a><a id="gui-guide"></a>

## GUI

The Workbench is the browser client for preparing, running and observing an IsOS deployment. The bundled demo works with the default settings after you install IsOS.

1. Start the manager and wait for readiness. Open `/en/isos` or `/cn/isos`, then inspect setup and owner readiness in Home.
2. In Graph, open a pool file, configure its nodes, Check, and save. Unsaved changes remain a draft. Use [package configuration][doc:packages.configure-and-compose] for exact package pins and service settings.
3. Apply the saved graph and Run.
4. Inspect the run in [Monitor](#monitor-a-run), then Stop.

<a id="doc-start-gui-monitor"></a>

### Monitor a run

Open Monitor after Run to view the active deployment’s logs. When the graph provides camera or model outputs, select the configured camera or inspect the model output in Monitor. Use the deployment Stop control when finished. Panel and virtual camera controls are covered in the [Workbench guide][doc:design.isos.ui.webui].

<a id="doc-start-cli"></a><a id="isos-cli-guide"></a>

## CLI

Use the CLI to prepare a saved graph, manage its deployment, and inspect status and logs from the terminal.

**Run a graph.** Check and Apply the saved revision, then start and stop the deployment. [Run a saved graph](#run-a-saved-graph)

**Commands.** Look up options for the manager, graphs, and packages. [Command reference][doc:isos.cli]

**Configuration.** Choose a home, launch mode, and overrides. [Configuration and local state][doc:isos.cli.settings]

**Packages.** Install, bind, and configure exact releases. [Package operations][doc:packages]

**Debugging.** Inspect live ports and owner-approved operations. [Debug graph nodes][doc:isos.first-use.debug-graph-nodes]

<a id="cli-guided"></a>

Managed status and logs expose the [deployment ID][doc:design.isos.runtime.deployment-id] as `run_id`.

<a id="guided-commands"></a>

### Run a saved graph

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

Graph names resolve inside the selected home’s graph pool. Creation refuses an existing name and shows the existing path.

A successful Check records the full saved-file digest for that home, deployment and graph. Apply submits that digest through the revision-checked manager interface. A missing check, edited file or rejected dependency blocks Apply.

Deployment start brings up the manager if needed and reports the run ID and owner readiness. Use `isos status` to inspect an active run.

For browser monitoring, open `isos` after Apply and before `isos deployment start`. Starting the deployment from the terminal alone launches an API-only manager. To switch that manager to Web mode, stop the deployment and manager, then run `isos`.

**Output format.** Graph commands identify the deployment, pool file and saved revision. Deployment start reports the run ID and the owners that acknowledged Run. Use `isos status --json` for structured status and `isos logs --current --format jsonl` for one log record per line. Deployment Stop returns a JSON receipt with the terminal outcome; an unconfirmed Stop exits nonzero.

<a id="cli-clients"></a>

### Web and terminal clients

Use the [GUI][doc:start.gui] for the Workbench or the [TUI][doc:start.tui] for terminal monitoring and controls. The CLI can manage deployments and inspect their diagnostics directly.

**Operation tracking.** Copy an operation correlation ID from its diagnostic record into the current-log API or Web correlation filter. New [foundation IDs][doc:sdk.foundation] include indexed ancestry; selecting a canonical parent includes its descendant records, while legacy identities remain exact matches. Preserve the selected run and source filters. A matching trace never substitutes for the actual EOS command receipt.

**Logs and recovery.** Open current-run logs or use `isos logs --current`; start at the first ready or failure event. Compare status and receipts for the same run before retrying. A command timeout is uncertain, and a Stop click is pending until IsOS returns its outcome. Use `isos doctor` for local setup failures. [Log selection][doc:interfaces.server.isos.logcursors] and [Stop outcomes][doc:interfaces.server.isos.dependent-stop-contract] define the exact rules.

<a id="doc-start-tui"></a><a id="tui-guide"></a>

## TUI

The terminal client displays deployment and owner status. Run `isos tui` to open it. The built client also accepts `--origin` and `--locale en|cn`. Check and Apply the graph through the [CLI][doc:isos.commands].

<a id="doc-start-tui-controls"></a>

### Runtime controls

**Navigate.** Press `1`–`4` for Home, EOS, EI, and Logs, or `f` to refresh.

**Run and Stop.** Press `r` twice to Run or `s` twice to Stop. Press `x` to cancel confirmation.

**Quit.** Press `q` to exit the client. The manager keeps running.

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <api/server/isos.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.logcursors]: <api/server/isos.md#doc-interfaces-server-isos-logcursors>
[doc:isos.cli]: <start/cli/commands.md#doc-isos-cli>
[doc:isos.cli.default-ports]: <start/cli/configuration.md#doc-isos-cli-default-ports>
[doc:isos.cli.settings]: <start/cli/configuration.md#doc-isos-cli-settings>
[doc:isos.commands]: <#cli>
[doc:isos.development]: <#build-from-source>
[doc:isos.first-deployment]: <#apply-and-launch-the-software-demo>
[doc:isos.first-use.debug-graph-nodes]: <start/cli/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use:zh]: <../docs_cn/start_cn.md>
[doc:isos.production]: <#install-a-release>
[doc:packages]: <start/cli/packages.md>
[doc:packages.configure-and-compose]: <start/cli/packages.md#doc-packages-configure-and-compose>
[doc:project]: <../README.md>
[doc:sdk.foundation]: <api/node/foundation.md>
[doc:sdk.package]: <api.md#doc-api-packages>
[doc:start.graph-pool]: <../config/graph-pool/README.md>
[doc:start.gui]: <#gui>
[doc:start.tui]: <#tui>
<!-- doc-links:end -->
