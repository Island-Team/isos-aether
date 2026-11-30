# IsOS first use

[中文][doc:isos.first-use:zh]

Start at the [repository README][doc:project]: install → open IsOS → configure devices → Apply → Run.

<a id="installation"></a><a id="doc-isos-installation"></a>

## Install and upgrade IsOS

<a id="doc-isos-production"></a>

### Production mode: released product

Download the host-architecture bundle and adjacent `.sha256` from the configured release repository. Use the matching checkout's root installer; bundle installation needs system `python3.12` and `sha256sum`.

```sh
# In the download directory; replace the checksum filename.
CHECKSUM_FILE="REPLACE_WITH_DOWNLOADED_ARCHIVE.tar.gz.sha256"
sha256sum -c "$CHECKSUM_FILE"
./install.sh --bundle /absolute/archive.tar.gz --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos  # Or: isos web / isos tui
```

The installer checks the internal manifest and host architecture before switching `current`; corrupt bundles leave the installation unchanged. Configure the first deployment below before connecting hardware.

**`isos update`:** List available releases; change no files.

**`isos upgrade [version]`:** Download the platform bundle and checksum from the configured GitHub repository, verify and stage through the same installer.

Restart existing servers and deployments explicitly to use new executables.

<a id="doc-isos-development"></a>

### Development mode: run from source

Use a complete checkout with Rust Cargo, system `python3.12`, uv, Node 22 and npm 10:

```sh
./install_dev.sh
./isos  # Later: ./isos <command> [arguments]; ./isos.sh is equivalent.
```

`install_dev.sh` builds Rust, synchronizes EI dependencies, builds UI and selects local dev mode. It writes ignored launch/build outputs. Installed packages retain their verified files on disk; this script does not rebuild external source packages. No system installation is created.

```sh
# install_dev.sh selects this checkout's programs:
#   IsOS manager: target/debug/isos
#   EOS workers:  target/debug/aether-*
#   EI runtime:   ei/bin
#   UI assets:    ui/dist/local
# Configuration: checkout files; override with ISOS_CONFIG / ISOSUI_CONFIG.
# Data: checkout data/ from any working directory; override with ISOS_HOME.
```

Rebuild changed components before restarting the manager. Repeated builds use incremental Cargo and `uv sync`; Web/TUI outputs are reused when UI source, lockfile, build scripts, source commit, tool versions and API origin match. Changed UI inputs rebuild local Web/TUI only. `install.sh` also reuses matching npm dependencies/UI outputs but still builds Rust and EI. Its `--no-build` stages existing product outputs: build and check them for the intended source first.

> **Tip:** IPC unavailable or the wrong HTTP manager? Stop the other manager's deployment before terminating its status PID, or choose unused `ISOS_HTTP_PORT` / `ISOSUI_PORT`.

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

**Install a product from source:** With the same prerequisites, Cargo is found on `PATH` or at `${CARGO_HOME:-$HOME/.cargo}/bin/cargo`:

```sh
./install.sh --prefix "$HOME/.local/isos"
# Equivalent delegation: isos install /absolute/source-checkout
```

The installer builds Rust, EI's platform recipe and Web/TUI, stages the manager, EOS programs, EI files/wheel/dependencies and clients under `releases/`, verifies `MANIFEST.sha256`, then atomically switches `current`. Run needs no Python package build. Add `bin/isos`'s directory to `PATH`; restart existing servers/deployments explicitly. Root CMake is a development convenience with no product install target.

### Launch selection and shared settings

**Choose a runtime:** Product mode is the default. A successful `install_dev.sh` writes only `ISOS_MODE=dev` to ignored repository-root `.env`; other settings continue to use the committed TOML defaults. Source `isos.sh`, `install.sh` and `install_dev.sh` load this file without shell expansion. Explicit process variables, including empty values, take precedence.

```sh
# Optional local .env entry after preparing a source development build:
ISOS_MODE=dev
# For one command, an explicit export overrides .env:
ISOS_MODE=product ./isos web
```

Installed launchers inherit the process environment and do not discover a working-directory `.env`. When no mode override is supplied, `[launch] mode` in the selected home’s `config/isos.toml` selects the runtime. `isos init --mode` updates that field while preserving other settings and comments. No separate launch file is used.

**Choose an installation:** Edit `[install]` directly in the [usable IsOS configuration](../../config/isos.toml). All default entries are commented reference notes. Leave them commented to use built-in defaults; uncomment only an intentional override. No example-file copy is needed. The installer stages a product without changing the checkout's launch mode.

```toml
# config/isos.toml
[install]
prefix = "~/.local/isos" # --prefix overrides ISOS_INSTALL_ROOT, then this value
release_repository = "Island-Team/isos-aether" # ISOS_RELEASE_REPOSITORY overrides this
channel = "stable" # ISOS_RELEASE_CHANNEL overrides this
# ISOS_INSTALL_CONFIG selects another update/upgrade TOML file.
```

**Choose the client:** Uncomment `[ui]` and `[connection]` settings in [ui.toml](../../config/ui.toml). Installed clients read `share/isos/config/ui.toml`. `ISOSUI_CONFIG` selects an absolute UI override; an explicitly supplied shared `ISOS_CONFIG` remains compatible.

```toml
# config/isos.toml
[ui]
default_interface = "web" # web or tui: what bare `isos` opens
locale = "en" # en or cn

[connection]
startup_timeout_ms = 30000 # CLI startup wait; 1000–60000 ms
poll_interval_ms = 2000 # TUI refresh; 500–10000 ms
```

IsOS validates these settings and serves non-secret values at `/api/isos/v1/system/ui-config`. `/isosui-runtime.json` supplies the Web API origin, including a changed `ISOS_HTTP_PORT`.

<a id="configuration"></a>

## Configure IsOS

**Five runtime files:** `config/` contains only the following TOML files. Installed releases keep the same names under `share/isos/config/`. Operational defaults are commented references backed by code; uncomment only intentional overrides. Prompt and resource declarations remain active data.

| File | Owner and purpose |
| --- | --- |
| [isos.toml](../../config/isos.toml) | Manager, installation/update and launch selection |
| [ui.toml](../../config/ui.toml) | Web/TUI preferences and connection settings |
| [ei.toml](../../config/ei.toml) | EI operational settings, model bindings and modes |
| [prompt.toml](../../config/prompt.toml) | Authored prompt templates and budgets |
| [eos.toml](../../config/eos.toml) | EOS contract/resource roots used by EI/SDK clients; actuator settings remain in verified graphs/packages |

Build manifests remain with their packages; version metadata lives in `contract/version-support.toml`.

**Development overrides:** Leave settings at their defaults unless the machine needs a different value. Source-only changes belong in ignored `.env`; [`.env.example`](../../.env.example) shows mode, port and locale examples. Do not repeat all TOML values in `.env`. The precedence is explicit process environment → source `.env` → uncommented TOML overrides → built-in defaults.

**Private overrides:** Keep private settings under ignored `config/custom/`, or outside the checkout, and select the absolute file with `ISOS_CONFIG`. Missing fields use built-in defaults. `ISOS_INSTALL_CONFIG` and `ISOSUI_CONFIG` override the shared selector for their respective consumers; field-specific environment values win, and installer `--prefix` has highest prefix precedence. Selectors require existing absolute files; malformed sources and unknown sections reject. Each consumer validates its owned sections of the shared file.

Retired local launch/install/UI files were archived before removal. Explicit `ISOS_INSTALL_CONFIG` and `ISOSUI_CONFIG` still accept private files outside the canonical five. Never put credentials, private endpoints or machine paths into the tracked portable file. Source bundles include the commented references and authored prompt/resource data, and exclude ignored private overrides. Local graph drafts stay ignored; keep the shared demo/layout portable. EOS settings remain node/package configuration. [EI first use][doc:ei.first-use] owns EI overlays and credentials.

**Set persistent options:** Most settings need no entry. Uncomment the matching table and key in the reference, or select a private file containing only the difference. For example:

```toml
# Only this intentional override is active; all other settings remain built in.
[logging]
replace = false # Keep one folder per manager launch.
level = "info"
detail = "standard"
flow_interval_ms = 1000
```

The reference owns the full setting list, units, bounds and examples. Restore a default by commenting out or removing its override; do not copy all documented defaults into `.env` or a private TOML.

**Log destinations and retention:** Default `logging.replace = true` writes producer file pairs directly in `data/log/`. Disabling replacement creates `data/log/<UTC-launch-time>/` and points `data/log/latest` to that folder. New manager launches coordinate this once; owner reattachment, active/unknown runs and ordinary CLI reads retain the selected directory. Standalone owner tools append safely. The owner diagnostic file is `eos-<instance>.log` for a multi-EOS owner and `eos.log` for standalone EOS; EI uses `ei.log`. Durable command journals and receipts are not diagnostic logs and are never replaced by this policy.

| `[logging]` setting | Default | Bounds and meaning |
| --- | --- | --- |
| `level`, `detail`, `flow_interval_ms` | `info`, `standard`, `1000` | Severity/detail and per-stream interval follow the [shared policy][doc:sdk.foundation]. |
| `replace` | `true` | Boolean; flat replacement or timestamped launch folders. |
| `max_bytes`, `backups` | `8388608`, `5` | Per-file rotation trigger, 65536–100000000 bytes; 1–10 rotated files. |
| `keep_launches` | `20` | 1–1000 archived launches, including the current folder when archived. |
| `max_total_bytes` | `1073741824` | 65536–1099511627776 bytes across managed archives; the active launch is never pruned. |
| `default_source` | `all` | CLI source selection, not a writer filter. |

The corresponding overrides are `ISOS_LOG_LEVEL`, `ISOS_LOG_DETAIL`, `ISOS_LOG_FLOW_INTERVAL_MS`, `ISOS_LOG_REPLACE`, `ISOS_LOG_MAX_BYTES`, `ISOS_LOG_BACKUPS`, `ISOS_LOG_KEEP_LAUNCHES`, `ISOS_LOG_MAX_TOTAL_BYTES` and `ISOS_LOG_DEFAULT_SOURCE`. IsOS passes concrete `ISOS_LOG_DIR` and producer stems to children. An explicitly injected absolute `ISOS_LOG_DIR` selects an existing caller-managed session and does not initiate replacement or another archive. Stored text has no color codes; `isos logs` colors severity on terminals, respecting `NO_COLOR`.

**Keep owner configuration separate:** EI settings live in `config/ei.toml`; generated deployment graphs in `config/deployments/` are ignored local state. EOS settings are graph nodes, rendered into a verified projection at Apply; `eos.toml` declares resources rather than overriding node or Dispatcher policy. Apply verifies EI program/settings bytes and gives EI its isolated projection.

**Select local overrides:** Use absolute paths. Installed launchers otherwise use their bundled configuration. Relative TOML paths follow the shipped configuration layout; the retired `~/.config/isos/active.env` is not read.

```sh
# Replace these paths before running; keep the same environment for one manager.
export ISOS_CONFIG=/absolute/path/to/isos.toml
export ISOSUI_CONFIG=/absolute/path/to/isosui.toml
# Optional: interpreter used by both EI programs.
# export EI_PYTHON=/absolute/path/to/python
```

**Choose storage:** Use one home for configuration, status and diagnostics. [Data layout](#mutable-data-layout) owns cleanup and migration.

```sh
export ISOS_HOME=/absolute/path/to/isolated-isos-home # Portable home
# config/; data/<owner>/; data/isos/run/
# IsOS records/logs: data/isos/state/, data/log/
# EOS journal/socket: data/eos/state/journal/, data/eos/run/
# EI state: data/ei/state/

# Without ISOS_HOME, user mode uses:
# ~/.config/isos; ${XDG_DATA_HOME:-~/.local/share}/island/<owner>
# ${XDG_RUNTIME_DIR:-/run/user/<uid>}/island/isos
# System mode: ISLAND_MODE=system selects /etc/island/isos,
# /var/lib/island/<owner> and /run/island/<owner>.
```

> **Tip:** `generated_invalid_default` at Apply means the EI factory path is wrong. In a source checkout it must resolve to `config`; correct it, rebuild IsOS and restart the manager.

> **Tip:** A configuration error names its file/line or field. Fix the TOML or overriding environment; create a missing `ISOS_CONFIG` file or unset that variable. Invalid overrides fail before startup.

**Inspect a setup failure:** Start `isos serve` in another terminal, then run:

```sh
isos doctor
curl -fsS http://127.0.0.1:16000/api/isos/v1/graph
isos logs all --level debug --lines 200
# IsOS events: data/log/isos.jsonl
# EI events: data/log/ei.jsonl
# Both use trace/debug/info/warn/error.
# Command failures include the command and bounded error code;
# a missing IsOS core also records its safe validation reason.
```

**Isolate package versions:** Profiles select one version per package over a shared store; see [profile operations][doc:packages.profiles] for paths and uninstall.

```sh
isos --version # Also: -v or -V; reports the product version.
isos profile create demo --graph /absolute/demo.nodes.json
isos --profile demo pkg install --graph /absolute/demo.nodes.json
# Keep --profile demo for validation, Apply and Run.
```

<a id="first-use"></a><a id="doc-isos-first-deployment"></a>

## Validate, Apply and Run

Prepare the [robot example](#model-controlled-robot-example) before validating the default demo. For a package-free first run, initialize a separate fresh home with `isos config init --template mock`. Existing graph files are never overwritten by a template change.

```sh
export ISOS_HOME=/absolute/path/to/isolated-isos-home
isos config init
# Install and configure the MuJoCo source package before validation; see robot setup below.
isos config validate "$ISOS_HOME/config/graph-pool/demo.nodes.json"
DEMO_REVISION="$(sha256sum "$ISOS_HOME/config/graph-pool/demo.nodes.json" | cut -d ' ' -f 1)"
isos config apply "$ISOS_HOME/config/graph-pool/demo.nodes.json" --revision "$DEMO_REVISION"
isos serve
```

Use the same environment in another terminal. `serve` stays in the foreground. After `isos start` reports owner readiness, open Monitor, type a goal, select **Send goal**, then **Start**. Inspect the session status and camera, and use `isos deployment stop` when finished.

```sh
isos start
isos status --json
# In Monitor, Send goal and Start; inspect results before stopping.
isos deployment stop
isos status --json
```

This isolated home uses the selected installation and defaults; for a source environment, run `install_dev.sh` above and use `./isos` in place of `isos`. Keep home, ports and overrides identical for commands addressing one manager.

## Inference examples

Choose the [camera/provider example](../../examples/inference.nodes.json) or its [pool-backed variant](../../examples/pooled-inference.nodes.json). Install and configure the exact camera package through the [package guide][doc:packages], then create a private provider file following [provider configuration][doc:design.eos.providers]. Export EOS_PROVIDERS_CONFIG before launching the manager and its EOS owner; keep endpoints and credentials outside the graph.

Copy the selected example into the home graph pool, validate and Apply its exact revision, then Run. Inspect the camera and provider health, and use deployment Stop when finished. A changed provider configuration needs another Apply. [Inference nodes][doc:nodes.eos.inference] define the supported capabilities; [pool resources][doc:sdk.eos.pools] define the additional resource bindings.

<a id="doc-isos-cli"></a>

## IsOS CLI

Use the [first deployment](#first-use) sequence for execution and `isos --help` / `<subcommand> --help` for exact options. Commands address the selected home and manager.

| Task | Commands | Owning detail |
| --- | --- | --- |
| Check the product version | `isos -v`, `isos --version` | [Version identities][doc:versions.current-version-identities] |
| Select an isolated profile | `isos profile create <name> --graph <file>`, `isos --profile <name> pkg install --graph <file>` | [Launch profiles][doc:packages.profiles] |
| Prepare a home | `isos config init [--template demo\|mock]`, `isos config validate`, `isos config apply <pool-file> --revision <sha256>` | [Configuration](#first-use) and [graph API][doc:interfaces.server.isos.graph-api-v1] |
| Open the control plane | `isos`, `isos web`, `isos tui`, `isos serve`, `isos serve --no-ui` | [Server launch][doc:design.isos.runtime] |
| Run a deployment | `isos run`, `isos run --no-ui`, `isos start`, `isos status --json`, `isos deployment stop` | [Server and owner lifecycle][doc:design.isos.runtime] and [runtime API][doc:interfaces.server.isos.runtime-api-v1] |
| Exercise the package-free demo | `isos demo activate <event-id>`, `isos demo result <event-id>`, `isos demo monitor` | [Browser event contract][doc:interfaces.server.isos] |
| Inspect evidence | `isos logs --current`, `isos doctor` | [Logging][doc:design.isos.logger] and [configuration](#first-use) |
| Manage packages | `isos pkg install`, `isos pkg link`, `isos pkg update`, `isos pkg upgrade` | [Packages][doc:design.isos.pkg] and [package contract][doc:sdk.package] |
| Update the product | `isos update`, `isos upgrade` | [Installation and upgrades][doc:isos.installation] |
| Emergency shutdown | `isos stop` | [Dependent Stop][doc:interfaces.server.isos.dependent-stop-contract] |

Apply requires the graph-pool file's exact current revision. Lifecycle:

```mermaid
stateDiagram-v2
  [*] --> Idle: serve / control plane and idle EI + EOS
  Idle --> Running: run / start deployment workers
  Running --> Idle: deployment stop / retain owner services
  Idle --> Shutdown: isos stop / emergency path
  Running --> Shutdown: isos stop / emergency path
```

`serve` does not start deployment workers; `isos stop` is the separate emergency shutdown path.

### Complete command index

This index covers every current parser command, including internal entrypoints. `<...>` marks a required value, `[...]` an optional argument and `...` repetition; semicolons separate invocations. Global `--profile <name>` selects a profile; `--deployment <name>` selects a deployment (default `default`, also set by `ISOS_DEPLOYMENT`). `packages` is an alias for `pkg`.

**Help and completion:** Bare `isos` initializes and opens the configured workbench. Use `isos --help` (also `-h`), `isos help [command]` or `isos <command> --help` for help. `isos --version`, `isos -v` and `isos -V` print the version. The hidden `isos --generate-completion <shell>` emits completion scripts for bash, elvish, fish, powershell or zsh; help, version and completion do not initialize a home.

**Launch and lifecycle:**

| Invocation | Purpose |
| --- | --- |
| `isos init [--mode dev\|product]` | Initialize the home and launch mode without starting processes. |
| `isos web`; `isos tui`; `isos open` | Open the browser or terminal workbench, or the local configuration page. |
| `isos serve [--ui-live \| --no-ui]` | Serve the UI/API in the foreground; live UI and API-only modes conflict. |
| `isos run [--no-ui]`; `isos start`; `isos restart` | Run, start enabled nodes, or stop and start the saved deployment. |
| `isos status [--json]`; `isos deployment status` | Inspect deployment status; the latter scopes the query to the applied deployment. |
| `isos deployment stop` | Stop the applied deployment through its owners. |
| `isos stop [--code-stdin]` | Emergency workspace shutdown; optionally read the configured stop code from stdin. |
| `isos physical-stop check`; `isos physical-stop stop` | Inspect process candidates, or request owner-controlled shutdown and inspect remaining candidates. |
| `isos physical-stop recover --run-id <id> --attest-safe` | Record operator-reviewed safety for an interrupted historical Stop; this does not signal processes or prove safety itself. |
| `isos doctor`; `isos logs [source] [--lines <n>] [--level <level>] [--format <format>] [--follow] [--current]` | Check readiness or read unified logs. Source defaults to all (ISOS_LOG_DEFAULT_SOURCE overrides); defaults: 100 lines, info, log. Levels: trace/debug/info/warn/error; formats: log/jsonl/json. |
| `isos install <source>`; `isos update`; `isos upgrade [version]` | Install from a source checkout, list product releases, or install a verified product release. |
| `isos auth login`; `isos auth logout`; `isos auth whoami` | Sign in, revoke/remove the local session, or inspect the Island-port account. |
| `isos daemon` | Internal owner-only manager API on a Unix socket; normally launched by IsOS. |

**Profiles, graphs and diagnostics:**

| Invocation | Purpose |
| --- | --- |
| `isos profile create <name> [--path <absolute-home>] [--store <absolute-store>] [--graph <file>]`; `isos profile list`; `isos profile show <name>` | Create an isolated launch target, list profiles, or inspect one. |
| `isos config init [--template demo\|mock] [--output <path>]` | Initialize a graph; demo is the default and existing files are preserved. |
| `isos config show`; `isos config validate <file>`; `isos config apply <file> [--revision <sha256>]` | Inspect, validate, or Apply the saved graph; use its exact SHA-256 for revision-checked Apply. |
| `isos demo activate <event-id>`; `isos demo result <event-id>`; `isos demo monitor` | Submit a demo activation, query the same event, or read the arm observation. |
| `isos node list [--owner isos\|ei\|eos] [--json]`; `isos node info <node> [--json]` | Inspect graph nodes and owner availability through the selected server. |
| `isos node echo <node> <port> [--once \| --count <n>] [--timeout <seconds>] [--rate <hz>]`; `isos echo <node> <port> [options]` | Read passive output snapshots; shortcut has the same options. Count is positive; timeout defaults to 30 s (1–3600), rate to 5 Hz (1–20). |
| `isos node pub <node> <port> --file <json-file-or->`; `isos pub <node> <port> --file <json-file-or->` | Publish one admitted debug input; - reads stdin. See the debug guide below for bounds and authorization. |

**Package commands:**

| Invocation | Purpose |
| --- | --- |
| `isos pkg search [query]`; `isos pkg info <id> [--version <version>]`; `isos pkg list [--json]`; `isos pkg node-sets` | Discover packages and inspect installed receipts or node sets; info defaults to latest. |
| `isos pkg requirements --graph <file>`; `isos pkg sync [--graph <file>] [--approve-download <digest>]... [--approve-plan <digest>]` | Refresh saved requirements, or prepare exact pins; omitted sync graph uses the deployment binding. |
| `isos pkg install [<id>] [install-options]`; `isos pkg install --graph <file> [--approve-download <digest>]... [--approve-plan <digest>]` | Install one package or all exact graph requirements; shared install options are listed below. |
| `isos pkg update`; `isos pkg upgrade [id] [--approve-download <digest>]` | Discover installed-package upgrades or install upgrades; download approval requires an ID. |
| `isos pkg configure <pin> [--service <instance>]`; `isos pkg config show <pin>`; `isos pkg config validate <pin> <file>`; `isos pkg config import <pin> <file> --revision <revision>` | Edit, inspect, validate or revision-check an import of deployment-local package configuration. |
| `isos pkg link <id> <version> <path> [--manifest <file>]`; `isos pkg verify <manifest> <asset>` | Link an explicit payload or verify a manifest/archive pair. |
| `isos pkg graphs <id> <version>`; `isos pkg install-graph <id> <version> <graph-id> --name <name> [--approve-plan <digest>]` | List package graphs or prepare dependencies and import a new draft without Apply or Run. |
| `isos pkg preview-set <id> <version> <set-id> <graph> [--values <file>]` | Print a node-set composition preview without saving or applying it. |
| `isos pkg check --source <path> --version <version> --output <directory> [--graph <file>]... [--package-config <file>]` | Build and verify an isolated candidate; runtime replay is still required for qualification. |
| `isos pkg release --checked <directory>`; `isos pkg upload <manifest> <asset>`; `isos pkg publish --manifest <file>` | Release qualified assets, upload a draft GitHub release for review, or submit an uploaded manifest to Island-port. |
| `isos pkg uninstall <id> <version>`; `isos pkg remove <id> <version>` | Remove an exact release after reference checks; remove is an alias. |

**Skills, backends and services:**

| Invocation | Purpose |
| --- | --- |
| `isos skills list [--json]`; `isos skills info <node>`; `isos skills status <node> [--json]`; `isos skills install [<id>] [install-options]`; `isos skills remove <id> <version>` | Inspect skill nodes and install or remove skill packages. |
| `isos backends list [--json]`; `isos backends info <node>`; `isos backends status <node> [--json]`; `isos backends install [<id>] [install-options]`; `isos backends remove <id> <version>` | Inspect backend nodes and install or remove backend packages. |
| `isos services list`; `isos services validate`; `isos services status [id]` | List configured services, validate all specifications, or inspect status. |
| `isos services start <id>`; `isos services stop <id>`; `isos services restart <id>`; `isos services logs <id> [--lines <n>]` | Control an individual service or read its logs (default: 100 lines). |
| `isos services adapter models <repo> <alias>` | Print the managed command for the models provider adapter. |
| `isos services install [<id>] [install-options]`; `isos services remove <id> <version>` | Install or remove a service package through the shared package workflow. |

**Shared install options:** `pkg install`, `skills install`, `backends install` and `services install` accept `--version <version>` (default `latest`), `--manifest <file>`, `--asset <file>`, `--source <path>`, `--allow-source-build`, `--allow-unapproved`, `--reinstall`, repeatable `--approve-download <digest>`, `--approve-plan <digest>` and `--graph <file>`. Graph mode cannot be combined with a single-package ID, version, manifest, asset, source, allow-source-build, allow-unapproved or reinstall; reinstall conflicts with source. Approval digests must come from the actual preview. Exact pins, configuration, reference protection and release qualification follow the [package operator guide][doc:packages] and [package contract][doc:sdk.package]; command availability does not establish node runtime capability.

<a id="clients"></a>

## Web and terminal clients

**Web:** After the server is ready, open /en/isos or /cn/isos. On Home, inspect setup and owner readiness. In Graph, open a pool file, configure nodes, check, save and Apply, then Run. Unsaved changes remain a draft. Use [package configuration][doc:packages.configure-and-compose] for exact pins and service settings.

**Terminal:** Run `isos tui`; the built client also accepts --origin and --locale en|cn. Keys 1–4 select Home, EOS, EI and Logs; f refreshes. Press r twice to Run or s twice to Stop, x to cancel confirmation and q to quit the client. Quitting leaves the manager running.

**Monitor:** Open Monitor after Run. Select the configured camera, inspect model output and current-run logs, and use the visible deployment Stop action when finished. Virtual camera controls, graph editing and panel behavior are defined once in the [client guide][doc:design.isos.ui.webui]. Graph bindings are in the [built-in UI reference][doc:nodes.isos.ui.monitor].

**Operation tracking:** Copy an operation correlation ID from its diagnostic record into the current-log API or Web correlation filter. New [foundation IDs][doc:sdk.foundation] include indexed ancestry; selecting a canonical parent includes its descendant records, while legacy identities remain exact matches. Preserve the selected run and source filters. A matching trace never substitutes for the actual EOS command receipt.

**Logs and recovery:** Open current-run logs or use `isos logs --current`; start at the first ready or failure event. Compare status and receipts for the same run before retrying. A command timeout is uncertain, and a Stop click is pending until IsOS returns its outcome. Use `isos doctor` for local setup failures. [Log selection][doc:interfaces.server.isos.logcursors] and [Stop outcomes][doc:interfaces.server.isos.dependent-stop-contract] define the exact rules.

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

Folders are created only when needed. A directory named `cache` is always rebuildable; never put saved graphs, owner memory, or user files there. Repository test evidence lives under ignored `data/test/<run-id>/`; developer tool caches live under `data/cache/tools/`. Retire obsolete logs and test runs using the [evidence cleanup procedure][doc:testing], preserving saved state and private configuration.

**Migration from an older data layout:** Stop all owners and back up first. Select one command from the installation root:

**`var/lib/<owner>/` or old `ISOS_HOME/data/`:** `python3 scripts/migrate_var_data.py .` → role folders

**Former XDG default:** `python3 scripts/migrate_var_data.py --xdg "$XDG_DATA_HOME"` with the actual root (usually `~/.local/share`); `<root>/isos/` → `<root>/island/isos/`, managed EI state → `<root>/island/ei/`

**Standard system roots:** Confirm `/var/lib/island/<owner>/` and `/var/log/island/<owner>/`, then `python3 scripts/migrate_var_data.py --system /` with write permission. Owner files → role folders; logs → `log/`.

The utility checks symlinks/special files, copies durable files through temporary destinations, verifies SHA-256 and publishes. Identical destinations are accepted on retry; differing contents stop migration. Old files stay intact. Caches, sockets and temporary files are not copied; old portable `var/log/` stays in place. System migration leaves `/var/cache/island` and `/run/island` unchanged. Custom roots need an operator-reviewed copy using the same mapping.

> **Tip:** Interrupted migration may leave `.migration-pending`; inspect and remove it before retrying. Start owners and verify saved records, user files and new paths before retiring any old files.

<a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a>

## Vision model robot graph

The canonical [demo graph](../../config/graph-pool/demo.nodes.json) follows the [robot design][doc:design.isos.robot]:

```mermaid
flowchart LR
  Inputs[Full-body status + selected agent image pool + retained text] --> Context[ei.cognition.context.robot@v0.2]
  Context --> Model[ei.cognition.model.llama@v0.2]
  Model --> Dispatch[ei.bridge.command.dispatch@v0.2]
  Dispatch --> Ingress[eos.interface.ingress.command@v0.2]
```

CLI initialization, the missing-file draft and **Load current node demo** use this graph; package-free mock is separate.

**Install the simulator source:** The demo requires `island/mujoco-sim`. Prepare its local [source checkout](https://github.com/Island-Team/isos-mujoco-sim) according to that package's prerequisites, then install it in the same IsOS home or profile used by the demo:

```sh
isos pkg install --source /absolute/path/to/isos-mujoco-sim --version source --allow-source-build
```

Review and approve the displayed dependency/build plan. The saved demo uses `version:"source"` on every MuJoCo node and adapter reference, and `source` in `requirements.packages`; the manager resolves those selectors to the verified numeric source build without changing the saved graph. Follow [package configuration][doc:packages.configure-and-compose] to configure the installed RoboCasa service's assets, Python interpreter, robot and task. The committed demo uses `PandaOmron`; its hardware manifest digest must match the configured robot.

**Compose for another robot:** Generate discovery with the package's `tools/robot_graph.py`, then:

```sh
ei/.venv/bin/python scripts/robot_graph.py FRAGMENT.json --model-port 18011 --output GRAPH.nodes.json
# If discovery emitted numeric references for a registered source checkout,
# set every MuJoCo node/adapter package version to source, then refresh:
isos pkg requirements --graph GRAPH.nodes.json
```

Review and save to the selected home graph pool, then validate and Apply its exact revision.

**llama inference:** External vision-capable llama.cpp address/port and optional model alias. Direct mode defaults to `enable_thinking=false`; use `true` only with provider support. Reasoning output is never an actuator command.

**Cameras:** Adjustable 1280×720 defaults, capture frequency and JPEG quality. Agent views stay in separate pools; one selected view reaches the model via a fenced binary JPEG lane.

**Model camera selection:** Rebind the image-interface resource or compose with `--model-camera DEVICE_ID`. Only the independent free camera connects to UI Monitor.

**Bounds / tuning:** Source payload, pool/resource and model image/request bounds reject oversize; no silent resizing. The compositor preserves settings: tune in the inspector, Apply and restart Run.

Run the validated/applied graph and wait for actual owner/hardware readiness. In Monitor or the text node, **Send goal** retains intent; **Start** begins a finite session. Inspect session state and commands; these do not verify task success.

**Stop control:** Cancel the session and close touched Dispatcher admission; a new Run is required to restart that stopped controller.

**Stop deployment:** Monitor toolbar, including fullscreen; returns the complete physical Stop outcome.

**`iteration_limit`:** Configured action budget exhausted; another explicit Start is required.

**Completed EOS receipt:** Adapter command completed, not proof of goal success.

> **Tip:** No useful movement? Compare session state, model answer and correlated EOS receipt. Check `control_id`, payload units and scaling: a valid small arm delta may be barely visible and does not close a gripper. Disabling Thinking reduces reasoning work, not action-selection errors.

**Refresh a saved demo:** Track both `config/graph-pool/demo.nodes.json` and `config/graph-pool/web-ui-demo.json` (positions) in Git.

With no remembered pool selection, Graph opens disk `demo` from the selected home. **Load current node demo** reloads both disk files; **Save file** writes them back using their revisions.

Pull and reopen shared files; graph/layout changes need no manager/browser rebuild. Commit both files and resolve conflicts before loading. Malformed/conflicted files error rather than substitute the compiled template.

**A separate `ISOS_HOME` owns its pool:** copy both shared files explicitly. The compiled graph supplies a draft only when the demo is absent; `isos config init` preserves existing files.

After saving, review hardware/package settings, refresh package configuration, validate and Apply the exact new revision.

> **Tip:** A package error leaves Graph visible read-only and retries catalog reads every five seconds while the view is visible. If only a numeric source build is installed but this demo selects `source`, use the synchronization command below to build the explicit source slot. Configure that slot through `isos pkg configure island/mujoco-sim@source`; configuration belongs to the selected pin. After rebuilding EOS, restart idle owners too, then Apply before Run.

For an existing registered source checkout:

```sh
isos pkg sync --graph /absolute/path/to/demo.nodes.json
```

Old manifests may lack current ports even at the same package version. Rebuild development binaries, restart the manager **and idle owners** after source upgrades, then validate and Apply the saved revision. Surviving owners may retain old binaries; these operations do not start simulation.

> **Tip:** Compare saved package configuration with the current descriptor. RoboCasa requires explicit `robot` matching discovery (`PandaOmron` in the committed demo); newly required fields do not inherit descriptor defaults. Import repaired configuration with its revision, refresh catalog choices and Apply again.

For measured relative-target execution and supported limits, see the [context reference][doc:nodes.ei.cognition.context.bounded-target-execution].

<a id="doc-isos-first-use-debug-graph-nodes"></a>

## Debug graph nodes

Start the IsOS server with `isos serve --no-ui`, then Apply and Run the desired graph through the normal workbench/runtime controls. Diagnostics use that server and do not start workers themselves. Inspect nodes and their declared output ports:

```sh
isos node list --owner ei
isos node list --json
isos node info ei/bridge/input/debug --json
isos node echo ei/bridge/input/debug activation --once --timeout 10
isos echo eos/primary/hardware/mock/arm_observer observation --count 5 --rate 5
```

`echo` emits JSON Lines for changed latest publications; media is summarized and skipped samples reported. [Debug contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] owns runtime retention and availability.

```sh
# Read one changed sample; --count N is the mutually exclusive alternative.
# Finite reads fail if the requested sample count is not reached.
isos node echo ei/bridge/input/debug activation --once --timeout 10
# --timeout: total polling seconds; default 30, range 1–3600.
# An in-flight owner request may take up to the 12-second HTTP timeout.
# --rate: polling Hz; default 5, range 1–20.
```

Ctrl-C detaches without stopping deployment. Owner failure, Stop or run/revision change ends reading.

**Test an isolated input:** Add its registered port to the software node's [debug_inputs][doc:sdk.node.debug-input-admission], then Save, Apply and Run. The example uses `ei.bridge.input.trigger@v0.2` at `ei/bridge/input/debug`, with no output wired to hardware. Save this fresh event to `payload.json`:

```json
{
  "event_id": "debug-1",
  "kind": "activate"
}
```

```sh
isos node pub ei/bridge/input/debug activation --file payload.json
cat payload.json | isos pub ei/bridge/input/debug activation --file -
```

Each command sends one message; the two examples are alternative invocations. Publication is never automatically retried. A successful reply reports input acceptance, not task or actuator completion. Direct hardware/Dispatcher publication and undeclared debug inputs reject. Restore the graph's empty/absent debug allowlist after testing and Apply/Run again.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]

**Read next:**

- [EI first use][doc:ei.first-use]
- [EOS first use][doc:eos.first-use]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: start</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EI first use](ei.md)
  - [EOS first use](eos.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../core/eos/providers.md>
[doc:design.isos.logger]: <../core/isos/logger.md>
[doc:design.isos.pkg]: <../core/isos/pkg.md>
[doc:design.isos.robot]: <../core/isos/robot.md>
[doc:design.isos.runtime]: <../core/isos/runtime.md>
[doc:design.isos.ui.webui]: <../core/isos/ui/webui.md>
[doc:ei.first-use]: <ei.md>
[doc:eos.first-use]: <eos.md>
[doc:interfaces.server.isos]: <../api/server/isos.md>
[doc:interfaces.server.isos.dependent-stop-contract]: <../api/server/isos.md#doc-interfaces-server-isos-dependent-stop-contract>
[doc:interfaces.server.isos.graph-api-v1]: <../api/server/isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.logcursors]: <../api/server/isos.md#doc-interfaces-server-isos-logcursors>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:interfaces.server.isos.runtime-api-v1]: <../api/server/isos.md#doc-interfaces-server-isos-runtime-api-v1>
[doc:isos.first-use:zh]: <../../docs_cn/start/isos_cn.md>
[doc:isos.installation]: <isos.md#doc-isos-installation>
[doc:nodes.ei.cognition.context.bounded-target-execution]: <../node/ei/cognition/context.md#doc-nodes-ei-cognition-context-bounded-target-execution>
[doc:nodes.eos.inference]: <../node/eos/inference.md>
[doc:nodes.isos.ui.monitor]: <../node/isos/ui/monitor.md>
[doc:packages]: <../package.md>
[doc:packages.configure-and-compose]: <../package.md#doc-packages-configure-and-compose>
[doc:packages.profiles]: <../package.md#doc-packages-profiles>
[doc:project]: <../../README.md>
[doc:sdk.eos.pools]: <../api/sdk/eos/pools.md>
[doc:sdk.foundation]: <../api/sdk/foundation.md>
[doc:sdk.node.debug-input-admission]: <../api/sdk/node.md#doc-sdk-node-debug-input-admission>
[doc:sdk.package]: <../api/sdk/package.md>
[doc:testing]: <../testing.md>
[doc:versions.current-version-identities]: <../changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
