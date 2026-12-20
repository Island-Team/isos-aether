# CLI configuration and local files

[中文][doc:start.cli.configuration:zh] | [IsOS first use][doc:isos.first-use] > CLI configuration and local files

Launch mode determines where IsOS finds its executables and defaults. The selected home supplies deployment state and local data. This guide shows the paths for an installed release and a source checkout, and how to inspect or override them.

<a id="installation-and-configuration-details"></a>

## Launch modes

Follow the [release installation guide][doc:isos.production] to install a published bundle. The checkout paths below apply after building from source.

```sh
# install_dev.sh selects this checkout's programs:
#   IsOS manager: target/debug/isos
#   EOS workers:  target/debug/aether-*
#   EI runtime:   ei/bin
#   UI assets:    ui/dist/local
# Configuration: data/isos/config; override with ISOS_CONFIG / ISOSUI_CONFIG.
# Graphs and layouts: data/graph-pool/; select a separate home with ISOS_HOME.
# Data: checkout data/ from any working directory; override with ISOS_HOME.
```

Rebuild changed components before restarting the manager. Repeated builds use incremental Cargo and `uv sync`; Web/TUI outputs are reused when UI source, lockfile, build scripts, source commit, tool versions and API origin match. Changed UI inputs rebuild local Web/TUI only. `install.sh` also reuses matching npm dependencies/UI outputs but still builds Rust and EI. Its `--no-build` stages existing product outputs: build and check them for the intended source first. Source installation builds the reviewed OpenAPI with the system `protoc` compiler.

To switch from an installed manager to a checkout, stop the active deployment before terminating the manager PID. Give each manager a distinct API port and its own IsOS home.

```sh
# Outside the checkout: inspect, stop any active deployment, then terminate its PID.
(cd /tmp && ~/.local/isos/bin/isos status --json)
MANAGER_PID="REPLACE_WITH_STATUS_PID" # Copy the numeric PID from status.
kill -TERM "$MANAGER_PID"
# Back in the checkout:
./isos.sh web
./isos.sh status --json
./isos.sh logs all --level debug --lines 200
```

Durable events: `data/log/isos.jsonl`.

**Install a product from source.** With the same prerequisites, Cargo is found on `PATH` or at `${CARGO_HOME:-$HOME/.cargo}/bin/cargo`:

```sh
./install.sh --prefix "$HOME/.local/isos"
# Equivalent delegation: isos install /absolute/source-checkout
```

The installer builds Rust, EI's platform recipe and Web/TUI, stages the manager, EOS programs, EI files/wheel/dependencies and clients under `releases/`, verifies `MANIFEST.sha256`, then atomically switches `current`. Run needs no Python package build. Add `bin/isos`'s directory to `PATH`; restart existing servers/deployments explicitly. Root CMake is a development convenience with no product install target. Bundle export and publication belong in the [release guide][doc:release].

<a id="doc-isos-cli-default-ports"></a>

### Default ports

| Component | Loopback default | Where to change it |
| --- | --- | --- |
| IsOS HTTP API and bundled Web workbench | `127.0.0.1:17000` | `[server].http_port` in `isos.toml`, or `ISOS_HTTP_PORT` |
| External EOS gRPC | `127.0.0.1:17002` | EOS `grpc_port` and the selected EI profile’s gateway `grpc_port` |

The TUI connects to IsOS. Managed EI and EOS use local Unix sockets. The software demo needs only the IsOS TCP listener. Model-driven workflows may connect to a separate model service, using its configured endpoint. For live UI development, reserve a separate port for hot reload, for example `ISOSUI_PORT=17003 isos serve --ui-live`.

To run a second manager, use a separate IsOS home and put the following in an ignored file such as `config/custom/isos.toml`. From the source checkout, select it with `ISOS_CONFIG="$PWD/config/custom/isos.toml"`. The bundled workbench follows the API port. For an explicit split listener, set `[server].ui_port` or `ISOSUI_PORT` to a distinct port. IsOS listener ports must be in `1024..65535`.

```toml
[server]
http_port = 17100
```

### Launch selection and shared settings

**Choose a runtime.** A successful all-component `install_dev.sh` build records source build readiness under ignored `data/isos/`. The source launcher uses it to select the development build when no mode is set. Without a prepared build or explicit mode, the source launcher selects product mode. Source launch and install scripts read the optional repository-root `.env` without shell expansion. Explicit process variables, including empty values, take precedence.

```sh
# Optional local .env entry after preparing a source development build:
ISOS_MODE=dev
# For one command, an explicit export overrides .env:
ISOS_MODE=product ./isos web
```

Installed launchers inherit the process environment and do not discover a working-directory `.env`. An explicit `ISOS_MODE` takes precedence over `[launch] mode` in the selected IsOS TOML. In a source checkout, `ISOS_CONFIG` can select that file. `isos init --mode` updates that field while preserving other settings and comments. No separate launch file is used.

**Choose an installation.** Use the [manager defaults][doc:design.isos.runtime.config-layout] to write only the intended `[install]` overrides in `data/isos/config/isos.toml`. The installer stages the product and preserves the checkout’s launch mode. For the installation path, `--prefix` takes precedence over `ISOS_INSTALL_ROOT`, then `install.prefix`. Product updates accept `ISOS_RELEASE_REPOSITORY` and `ISOS_RELEASE_CHANNEL` as overrides.

**Choose the client.** Use the [client defaults][doc:design.isos.ui.webui.defaults] to write `[ui]` and `[connection]` overrides in the active configuration directory. Installed clients fall back to `share/isos/config/ui.toml`. An absolute `ISOSUI_CONFIG` selects the file for clients. If it is unset, clients can read `[ui]` and `[connection]` from the shared file selected by `ISOS_CONFIG`. The Web client reads its API origin from `/isosui-runtime.json`, including a changed `ISOS_HTTP_PORT`.

<a id="configuration"></a><a id="doc-isos-cli-settings"></a>

## Configure IsOS

**Five runtime files.** The runtime reads four TOML files and one Markdown prompt from `config/`. Installed releases keep the same names under `share/isos/config/`. Operational defaults are commented references backed by code; uncomment only intentional overrides. Prompt and resource declarations remain active data.

| File | Owner and purpose |
| --- | --- |
| [isos.toml][doc:design.isos.runtime.config-layout] | Manager, installation/update and launch selection |
| [ui.toml][doc:design.isos.ui.webui.defaults] | Web/TUI preferences and connection settings |
| [ei.toml][doc:sdk.ei.library.settings] | EI operational settings, model bindings and modes |
| [prompt.md][doc:design.ei.cognition.context] | Environment instructions, message order, model templates and budgets. Apply and relaunch to load edits. |
| [eos.toml][doc:sdk.eos.library.resource-map] | EOS contract/resource roots used by EI/SDK clients; actuator settings remain in verified graphs/packages |

Build manifests remain with their packages; version metadata lives in `contract/version-support.toml`.

**Development overrides.** Leave settings at their defaults unless the machine needs a different value. Put persistent changes in local TOML. Source-specific variable overrides can use ignored `.env`; [`.env.example`](../../.env.example) shows mode, port and locale examples. Do not repeat all TOML values in `.env`. The precedence is explicit process environment → source `.env` → uncommented TOML overrides → built-in defaults.

**Private overrides.** Keep private settings under ignored `config/custom/`, or outside the checkout, and select the absolute file with `ISOS_CONFIG`. Missing fields use built-in defaults. `ISOS_INSTALL_CONFIG` and `ISOSUI_CONFIG` override the shared selector for their respective consumers; field-specific environment values win, and installer `--prefix` has highest prefix precedence. Selectors require existing absolute files; malformed sources and unknown sections reject. Each consumer validates its owned sections of the shared file.

Retired local launch/install/UI files were archived before removal. Explicit `ISOS_INSTALL_CONFIG` and `ISOSUI_CONFIG` still accept private files outside the canonical five. Never put credentials, private endpoints or machine paths into the tracked portable file. Source bundles include the commented references and authored prompt/resource data, and exclude ignored private overrides. Saved graph and Workbench layout JSON are tracked together in the single workspace pool at `data/graph-pool/`. Keep private node values in the ignored named local files described by the [private settings profile contract][doc:sdk.node.private-settings]. EOS settings remain node/package configuration. [EI first use][doc:ei.first-use] owns EI overlays and credentials.

**Set persistent options.** Most settings need no entry. Uncomment the matching table and key in the reference, or select a private file containing only the difference. For example:

```toml
# Only this intentional override is active; all other settings remain built in.
[logging]
replace = false # Keep one folder per manager launch.
```

Restore a default by removing its override. See the [log design][doc:design.isos.logger] for the full logging configuration, bounds and retention behavior.

**Keep owner configuration separate.** Within the active configuration root, EI settings live in `ei.toml` and deployment bindings live in `deployments/`. Editable graphs and Workbench layouts live in the selected graph pool. Graphs at the former `deployments/<name>.nodes.json` path stay in place. To use a graph from that path, prepare it in the current format, save it in the pool and Apply its exact revision. EOS settings are graph nodes, rendered into a verified projection at Apply; `eos.toml` declares resources rather than overriding node or Dispatcher policy. Apply verifies EI program/settings bytes and gives EI its isolated projection.

**Select local overrides.** Use absolute paths. IsOS reads its manager and UI files from the selected configuration root and falls back to bundled defaults when the files are missing. In development mode, `./isos` resolves relative manager `[paths]` entries from `crates/isos-server` in the checkout containing the launcher.

```sh
# Replace these paths before running; keep the same environment for one manager.
export ISOS_CONFIG=/absolute/path/to/isos.toml
export ISOSUI_CONFIG=/absolute/path/to/ui.toml
# Optional: interpreter used by both EI programs.
# export EI_PYTHON=/absolute/path/to/python
```

**Choose storage.** Use one home for configuration, status and diagnostics. The workspace configuration root is `data/isos/config/`. An installed user home defaults to `${XDG_DATA_HOME:-~/.local/share}/island/isos/config/`. The graph pool is a separate directory selected with that home.

```sh
export ISOS_HOME=/absolute/path/to/isolated-isos-home # Portable home
# config/; data/<owner>/; data/isos/run/
# Graphs and layouts: data/graph-pool/
# IsOS records/logs: data/isos/state/, data/log/
# EOS journal/socket: data/eos/state/journal/, data/eos/run/
# EI state: data/ei/state/

# Without ISOS_HOME, user mode uses:
# ${XDG_DATA_HOME:-~/.local/share}/island/isos/config
# ${XDG_DATA_HOME:-~/.local/share}/island/<owner>
# Graphs and layouts: ${XDG_DATA_HOME:-~/.local/share}/island/graph-pool/
# ${XDG_RUNTIME_DIR:-/run/user/<uid>}/island/isos
# System mode: ISLAND_MODE=system selects /etc/island/isos,
# /var/lib/island/<owner> and /run/island/<owner>.
# Graphs and layouts: /var/lib/island/graph-pool/
```

Initialization migrates recognized graph and Workbench layout files from the legacy `<config-root>/graph-pool/` directory into the selected graph pool. Graph and layout bytes are preserved, so their revisions stay identical. Conflicting files with the same name reject initialization; unrelated files are left in place.

For `generated_invalid_default` during Apply, set the EI factory path to the checkout’s `config` directory, rebuild IsOS and restart the manager.

Configuration errors identify the file, line or field. Correct the TOML or its environment override before starting. If `ISOS_CONFIG` names a missing file, create the file or unset the variable.

**Inspect a setup failure.** Start `isos serve` in another terminal, then run:

```sh
isos doctor
curl -fsS http://127.0.0.1:17000/api/isos/v1/graph
isos logs all --level debug --lines 200
# IsOS events: data/log/isos.jsonl
# EI events: data/log/ei.jsonl
# Both use trace/debug/info/warn/error.
# Command failures include the command and bounded error code;
# a missing IsOS core also records its safe validation reason.
```

**Isolate package versions.** Profiles select one version per package and new profiles have separate package stores; see [profile operations][doc:packages.profiles] for paths and uninstall.

```sh
isos --version # Also: -v or -V; reports the product version.
isos profile create demo --graph /absolute/demo.nodes.json
isos --profile demo pkg install --graph /absolute/demo.nodes.json
# Keep --profile demo for validation, Apply and Run.
```

## Inference examples

For a graph with a camera, add an [EOS vision service node][doc:node.eos-inference.vision] and bind it to a compatible camera output or [pool resource][doc:sdk.eos.pools]. Create a local file using the [provider configuration guide][doc:design.eos.providers], and set `EOS_PROVIDERS_CONFIG` before launching the manager. Keep provider endpoints and credentials in local settings. Check and Apply the saved graph, then Run and inspect camera and provider health. Reapply after changing provider configuration.

For vision-language completion, configure the external model service and select an [EI model node][doc:nodes.ei.cognition.model].

## Mutable data layout

IsOS, EOS, and EI each own a separate mutable directory. Source and portable installations use `data/<owner>/`, where `<owner>` is `isos`, `eos`, or `ei`. System installations use `/var/lib/island/<owner>/`, share diagnostics under `/var/lib/island/log/`, and place boot-lifetime sockets and locks under `/run/island/<owner>/`. Configuration under `etc/` and shipped resources under `share/` are separate from mutable data.

| Folder | What belongs here | Operator action |
| --- | --- | --- |
| `state/` | Official durable records and owner memory | Back up; do not clear as a cache. |
| `user/` | User-supplied or user-created files outside official records | Back up; delete only by user choice. |
| `attachments/` | Files attached to records or runs | Preserve with the related records. |
| `cache/` | Downloads and derived data that can be rebuilt | Clear only while the owner is stopped. |
| `../log/` | Shared diagnostic root beside the owner directories | Retain according to the log policy. |
| `tmp/` | Short-lived work files | Clear after the owner stops. |
| `run/` | Live sockets, locks, and process files | The owner removes stale entries during startup. |

Folders are created only when needed. A directory named `cache` is always rebuildable; never put saved graphs, owner memory, or user files there. For source-development test runs, follow the [evidence retention procedure][doc:contributing.evidence-retention].

<!-- doc-links:start -->
[doc:contributing.evidence-retention]: <../contributing.md#doc-contributing-evidence-retention>
[doc:design.ei.cognition.context]: <../specs/core/ei/context.md>
[doc:design.eos.providers]: <../specs/core/eos/providers.md>
[doc:design.isos.logger]: <../specs/core/isos/logs.md>
[doc:design.isos.runtime.config-layout]: <../specs/core/isos/deployment.md#doc-design-isos-runtime-config-layout>
[doc:design.isos.ui.webui.defaults]: <../specs/core/isos/workbench.md#doc-design-isos-ui-defaults>
[doc:ei.first-use]: <ei.md>
[doc:isos.first-use]: <../start.md>
[doc:isos.production]: <../start.md#doc-isos-production>
[doc:node.eos-inference.vision]: <../specs/node/eos/inference/vision.md>
[doc:nodes.ei.cognition.model]: <../specs/node/ei/cognition/model.md>
[doc:packages.profiles]: <packages.md#doc-packages-profiles>
[doc:release]: <../release.md>
[doc:sdk.ei.library.settings]: <../specs/core/ei/library.md#doc-sdk-ei-library-settings>
[doc:sdk.eos.library.resource-map]: <../specs/core/eos/library.md#doc-sdk-eos-library-resource-map>
[doc:sdk.eos.pools]: <../specs/core/eos/pool-sdk.md>
[doc:sdk.node.private-settings]: <../api/node/declaration.md#doc-sdk-node-private-settings>
[doc:start.cli.configuration:zh]: <../../docs_cn/start/configuration_cn.md>
<!-- doc-links:end -->
