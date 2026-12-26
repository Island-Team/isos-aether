# IsOS first use

[中文][doc:isos.first-use:zh] | [IsOS][doc:project] > IsOS first use

The bundled software demo takes you through both phases of the [deployment lifecycle][doc:project.deployment-lifecycle]. Initialize it with Build, Apply, and Launch. At runtime, inspect the demo and confirm Stop.

<a id="first-use-workflow"></a>

The demo uses the bundled programs and default settings. It needs no external package, simulator, or model service. The GUI, CLI, and TUI operate the same manager.

**Build.** [Install a verified release bundle](#doc-isos-production) for regular use, or [build from source](#doc-isos-development) for development.

**Apply and Launch.** [Check and Apply the bundled graph](#doc-isos-first-deployment), then Launch the applied revision.

**Runtime.** Use the same walkthrough to inspect the run and confirm Stop.

For other graph choices, see the [graph pool guide][doc:start.graph-pool].

**GUI.** Edit and run the graph or inspect the deployment in the [browser Workbench](#doc-start-gui).

**CLI.** Use [shell commands](#doc-start-cli) for deployment control, status, and logs.

**TUI.** Monitor the deployment and use runtime controls in the [interactive terminal](#doc-start-tui).

<a id="installation"></a><a id="doc-isos-installation"></a>

## Install and upgrade IsOS

Install a verified bundle for regular use, or build from a complete checkout for development.

<a id="doc-isos-production"></a><a id="production-mode-released-product"></a>

### Install a release

Download the bundle matching your Ubuntu release, architecture, and selected CPython 3.10–3.14 version and adjacent `.sha256` from the configured release repository. The default is [IsOS GitHub Releases](https://github.com/Island-Team/isos-aether/releases). Verify the archive in the download directory, then extract its installer and supporting scripts. Bundle installation needs the matching CPython interpreter and `sha256sum`. Mission and package-check sandboxes require a non-setuid `/usr/bin/bwrap` with `--disable-userns` support.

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

The installer checks the internal manifest, host architecture, Ubuntu profile, and Python minor version before switching `current`. Specify `--python-path /absolute/path/to/python` to select a different installed interpreter. IsOS records the selected executable and system profile in `current/SYSTEM-PLATFORM.json`; `isos doctor` displays the profile. Corrupt or incompatible bundles leave the installation unchanged. Release filenames include `linux-ARCH-ubuntu-VERSION-python-MINOR`; the historical `linux-ARCH` filename identifies Ubuntu 24.04 with Python 3.12. Configure the first deployment before connecting hardware.

The release also includes the [package authoring SDK][doc:sdk.package]. With a local Rust toolchain, an author can scaffold and build a package offline from the shipped Cargo dependencies.

**`isos update`.** List available releases without modifying local files.

**`isos upgrade [version]`.** Download the matching system and Python bundle and checksum from the configured GitHub repository, verify and stage through the same installer.

Before switching to the graph 0.2.2 release, confirm Stop for every active deployment with the previous IsOS manager. If startup finds an active receipt from the previous format, use that manager to finish Stop.

Restart existing servers and deployments explicitly to use new executables.

<a id="doc-isos-development"></a><a id="development-mode-run-from-source"></a>

### Build from source

Use a complete checkout with Rust Cargo, CPython 3.10–3.14, `protoc`, uv, Node 22.15 or later in the Node 22 series, and npm 10. The system build profile supports Ubuntu 22.04 through 26.10 on x86_64 and aarch64. macOS is reserved as a placeholder. The Mission and package-check sandboxes require a root-managed, non-setuid `/usr/bin/bwrap` with `--disable-userns`; Ubuntu 22.04's original bubblewrap package needs an upgrade. Developer builds warn and continue when the sandbox is unavailable, recording its status in the system profile. Mission and package Check still enforce their sandbox requirements at runtime. Development-mode `isos doctor` reports a failed Mission sandbox probe and continues with system diagnostics. Source development records the profile in `data/isos/system-platform.json`. Subsequent developer builds reuse its interpreter unless `--python-path`, `EI_PYTHON` or `EI_PYTHON_VERSION` explicitly selects another. For a production bundle, run `./install.sh --python-path /absolute/path/to/python --bundle-output /absolute/path/to/archive.tar.gz` on the intended Ubuntu profile. The release workflow qualifies the five Python minors on Ubuntu 22.04, 24.04 and 26.04 per architecture.

```sh
./install_dev.sh
./isos --version
```

By default, `install_dev.sh` builds the Rust workspace and the Web and TUI, prepares the EI Python environment, and rebuilds installed `@source` packages from the selected home’s registered checkouts. Use the steps below to Apply and Launch a graph.

| Option | Effect |
| --- | --- |
| `--ui` | Build the Web and TUI clients. |
| `--rust` | Compile the Rust workspace, including embedded client contracts. |
| `--python` | Prepare the EI environment and build its native libraries. |
| `--python-path PATH` | Select an installed [EI development interpreter][doc:ei.first-use] by absolute path. Add `--python` to rebuild EI alone. Incompatible with `--build-only`. |
| `--packages` | Rebuild installed `@source` packages using an existing local IsOS build. |
| `--build-only` | Build with prepared npm and uv dependencies. Combine with component options to rebuild selected components. |

Combine component options to select several components. A successful all-component build marks the checkout ready for local development. Run `./install_dev.sh --help` to list the options.

**After editing source.** In development mode, `./isos build` only reviews graph packages and builds the node library. Use `./isos build --all` to also prepare EI and update the Rust workspace, local Web and TUI before building that library. Matching inputs and outputs reuse the cached builds. Reload the browser tab for Web changes. If the manager binary changed, confirm deployment Stop before restarting the manager. Registered `@source` packages have a separate rebuild step.

Use `ISOS_PROFILE=NAME ./install_dev.sh --packages` to rebuild packages for a named profile. Register a checkout explicitly before using this workflow and complete Stop before replacing package bytes. After rebuilding, run `isos build` and Apply the saved graph again. [Package source installation][doc:packages]

<a id="first-use"></a><a id="doc-isos-first-deployment"></a><a id="run-the-software-demo"></a>

## Apply and launch the software demo

Installation supplies the programs and the bundled `demo` graph. Build registers the node profiles. Apply validates and prepares the graph, then Launch starts the applied revision. Use `./isos` in place of `isos` when running from the source checkout.

```sh
# Build the node library, then Apply and launch the graph.
isos build &&
  isos apply demo &&
  isos launch

# Inspect and stop the running deployment.
isos status
isos deployment stop
```

In Workbench, open `demo` and select Launch. Workbench saves and validates the open draft through Apply before launching. CLI and Workbench use the same manager operations. Once Launch confirms readiness, use Monitor to inspect the runtime and Stop to end it.

Use the [deployment ID][doc:design.isos.runtime.deployment-id] in `run_id` to identify the run and the graph revision to identify the exact saved graph. When a bound file goes missing, startup looks for a unique file with the recorded revision. If there is no unique match, select a graph in the workbench.

<a id="doc-isos-cli"></a><a id="clients"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="doc-isos-first-use-debug-graph-nodes"></a><a id="mutable-data-layout"></a><a id="configuration"></a>

## Optional settings

IsOS starts with the bundled defaults. See the [configuration guide][doc:start.cli.configuration] for each file’s purpose and override selectors. In a source checkout, exported settings take precedence over the optional ignored `.env`, followed by selected TOML values and bundled defaults. The API and bundled Workbench share `127.0.0.1:17000`. See the [environment example](../.env.example) for supported variables.

<a id="more-ways-to-use-isos"></a>

## Clients and packages

See the [CLI guide](#doc-start-cli) for command groups, settings, clients and recovery, or [node debugging][doc:isos.first-use.debug-graph-nodes] for observing ports.

Use **Discover packages** in the **Deployment** panel to install another signed release and select its exact configuration. Follow the [package operations guide][doc:packages] to bind a UUID release to a graph.

<a id="doc-start-gui"></a><a id="gui-guide"></a>

## GUI

The Workbench is the browser client for preparing, running and observing an IsOS deployment. The bundled demo works with the default settings after you install IsOS.

1. Start the manager and wait for readiness. Open `/en/isos` or `/cn/isos`, then press **Tab** and select **Deployment** to inspect setup and owner readiness. Click outside the window to return to Graph.
2. Press **Tab** to open Control. In its sidebar, open a graph-pool file and use Node library to add nodes. Select a node to review its information, then edit its settings below. Changes remain a draft until Apply. Use Main, Memory, and Pool to organize larger graphs. [Canvas planes][doc:design.isos.ui.webui] explains how vias display cross-plane connections. Use [package configuration][doc:packages.configure-and-compose] for exact package pins and service settings.
3. Select Launch. If Apply reports errors, correct the highlighted fields and select Launch again.
4. Inspect the run in [Monitor](#monitor-a-run), then Stop.

<a id="doc-start-gui-monitor"></a>

### Monitor a run

After Run, use the Logs window on the Graph layer to view the active deployment’s logs. When the graph provides camera or model outputs, select the configured camera or inspect the model output in Monitor. Use the deployment Stop control when finished. Panel and virtual camera controls are covered in the [Workbench guide][doc:design.isos.ui.webui].

When the graph includes EI Memory, open **Mission** from **Windows** to review saved plans, actions and results during the run or after Stop.

In `demo-mujoco`, Monitor automatically combines the [two text nodes][doc:node.isos-ui.text] into Chat. Press Enter to send a message to Environment or Shift+Enter for a new line. Model replies arrive through the speech bridge. With one direction connected, Monitor shows only that direction.

<a id="doc-start-cli"></a><a id="isos-cli-guide"></a>

## CLI

Use the CLI to prepare a saved graph, manage its deployment, and inspect status and logs from the terminal.

**Run a graph.** Check and Apply the saved revision, then start and stop the deployment. [Run a saved graph](#run-a-saved-graph)

**Commands.** Look up options for the manager, graphs, and packages. [Command reference][doc:isos.cli]

**Configuration.** Choose a home, launch mode, and overrides. [Configuration and local state][doc:isos.cli.settings]

**Packages.** Install, bind, and configure exact releases. Package operations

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
isos apply first-run

# Start the applied revision and return to the shell after readiness.
isos launch
isos status
isos logs --current
isos deployment stop
```

Graph names resolve inside the selected home’s graph pool. Creation refuses an existing name and shows the existing path.

Apply validates the graph and package configuration, records the exact library and input identities, and prepares the deployment. With the local HTTP API running, the CLI uses the same Apply endpoint as Workbench. Otherwise, it runs the same operation locally. A conflicting saved revision or rejected input leaves the previous Apply available.

`isos launch` starts the manager if needed and sends the same revision-fenced Run request as Workbench. It reports the run ID and owner readiness. Use `isos status` to inspect an active run.

For browser monitoring, open `isos` before `isos launch`. Starting the deployment from the terminal alone launches an API-only manager. To switch that manager to Web mode, stop the deployment and manager, then run `isos`.

**Output format.** Graph commands identify the deployment, pool file and saved revision. Launch reports the run ID and the owners that acknowledged Run. Use `isos status --json` for structured status and `isos logs --current --format jsonl` for one log record per line. Deployment Stop returns a JSON receipt with the terminal outcome; an unconfirmed Stop exits nonzero.

<a id="cli-clients"></a>

### Web and terminal clients

Use the [GUI](#doc-start-gui) for the Workbench or the [TUI](#doc-start-tui) for terminal monitoring and controls. The CLI can manage deployments and inspect their diagnostics directly.

**Operation tracking.** Copy an operation correlation ID from its diagnostic record into the current-log API or Web correlation filter. [Foundation IDs][doc:sdk.foundation] include indexed ancestry. Selecting a canonical parent includes its descendant records. Preserve the selected run and source filters. A matching trace never substitutes for the actual EOS command receipt.

**Logs and recovery.** Open current-run logs or use `isos logs --current`; start at the first ready or failure event. Compare status and receipts for the same run before retrying. A command timeout is uncertain, and a Stop click is pending until IsOS returns its outcome. Use `isos doctor` for local setup failures. [Log selection][doc:interfaces.server.isos.logcursors] and [Stop outcomes][doc:interfaces.server.isos.dependent-stop-contract] define the exact rules.

<a id="doc-start-tui"></a><a id="tui-guide"></a>

## TUI

**Status.** The TUI is incomplete and covers basic monitoring and runtime controls. Use Workbench for interactive graph and package configuration.

The terminal client displays deployment and owner status. Run `isos tui` to open it. The built client also accepts `--origin` and `--locale en|cn`. Check and Apply the graph through the [CLI](#doc-start-cli).

<a id="doc-start-tui-controls"></a>

### Runtime controls

**Navigate.** Press `1`–`5` for Home, EOS, EI, Logs and the read-only text monitor, or `f` to refresh.

**Run and Stop.** Press `r` twice to Run or `s` twice to Stop. Press `x` to cancel confirmation.

**Quit.** Press `q` to exit the client. The manager keeps running.

## Component setup

- [EI first use][doc:ei.first-use]
- [EOS first use][doc:eos.first-use]

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:ei.first-use]: <start/ei.md>
[doc:eos.first-use]: <start/eos.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <api/server/isos.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.logcursors]: <api/server/isos.md#doc-interfaces-server-isos-logcursors>
[doc:isos.cli]: <start/commands.md#doc-isos-cli>
[doc:isos.cli.settings]: <start/configuration.md#doc-isos-cli-settings>
[doc:isos.first-use.debug-graph-nodes]: <start/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use:zh]: <../docs_cn/start_cn.md>
[doc:node.isos-ui.text]: <specs/node/isos/ui/text.md>
[doc:packages]: <start/packages.md>
[doc:packages.configure-and-compose]: <start/packages.md#doc-packages-configure-and-compose>
[doc:project]: <../README.md>
[doc:project.deployment-lifecycle]: <../README.md#doc-project-deployment-lifecycle>
[doc:sdk.foundation]: <api/node/foundation.md>
[doc:sdk.package]: <api.md#doc-api-packages>
[doc:start.cli.configuration]: <start/configuration.md>
[doc:start.graph-pool]: <../data/graph-pool/README.md>
<!-- doc-links:end -->
