# CLI configuration and local files

Choose the correct configuration file, launch mode and local data directory.

## Installation and configuration details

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

**Install a product from source:** With the same prerequisites, Cargo is found on `PATH` or at `${CARGO_HOME:-$HOME/.cargo}/bin/cargo`:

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
| Standalone EI operator WebSocket | `127.0.0.1:17001` | `[server].host` and `[server].port` in `ei.toml` |
| External EOS gRPC endpoint for standalone EI in live mode | `127.0.0.1:17002` | `[modes.live.gateway]` in `ei.toml` must match the external server |

The TUI connects to IsOS. Managed EI and EOS use local Unix sockets. The software demo needs only the IsOS TCP listener. Fleet mode needs an endpoint per external EOS instance. Model-driven workflows may connect to a separate model service, such as the MuJoCo demo’s llama endpoint on `18011`. For live UI development, reserve a separate port for hot reload, for example `ISOSUI_PORT=17003 isos serve --ui-live`.

To run a second manager, use a separate IsOS home and put the following in an ignored file such as `config/custom/isos.toml`. From the source checkout, select it with `ISOS_CONFIG="$PWD/config/custom/isos.toml"`. The bundled workbench follows the API port. For an explicit split listener, set `[server].ui_port` or `ISOSUI_PORT` to a distinct port. IsOS listener ports must be in `1024..65535`.

```toml
[server]
http_port = 17100
```

### Launch selection and shared settings

**Choose a runtime:** A successful `install_dev.sh` records source build readiness under ignored `data/isos/`. The source launcher uses it to select the development build when no mode is set. Without a prepared build or explicit mode, the source launcher selects product mode. Source launch and install scripts read the optional repository-root `.env` without shell expansion. Explicit process variables, including empty values, take precedence.

```sh
# Optional local .env entry after preparing a source development build:
ISOS_MODE=dev
# For one command, an explicit export overrides .env:
ISOS_MODE=product ./isos web
```

Installed launchers inherit the process environment and do not discover a working-directory `.env`. An explicit `ISOS_MODE` takes precedence over `[launch] mode` in the selected IsOS TOML. In a source checkout, `ISOS_CONFIG` can select that file. `isos init --mode` updates that field while preserving other settings and comments. No separate launch file is used.

**Choose an installation:** Edit `[install]` directly in the [usable IsOS configuration](../../../config/isos.toml). All default entries are commented reference notes. Leave them commented to use built-in defaults; uncomment only an intentional override. No example-file copy is needed. The installer stages a product without changing the checkout's launch mode.

```toml
# config/isos.toml
[install]
prefix = "~/.local/isos" # --prefix overrides ISOS_INSTALL_ROOT, then this value
release_repository = "Island-Team/isos-aether" # ISOS_RELEASE_REPOSITORY overrides this
channel = "stable" # ISOS_RELEASE_CHANNEL overrides this
# ISOS_INSTALL_CONFIG selects another update/upgrade TOML file.
```

**Choose the client:** Uncomment `[ui]` and `[connection]` settings in [ui.toml](../../../config/ui.toml). Installed clients read `share/isos/config/ui.toml`. `ISOSUI_CONFIG` selects an absolute UI override; an explicitly supplied shared `ISOS_CONFIG` remains compatible.

```toml
# config/ui.toml
[ui]
default_interface = "web" # web or tui client preference
locale = "en" # en or cn

[connection]
startup_timeout_ms = 30000 # CLI startup wait; 1000–60000 ms
poll_interval_ms = 2000 # TUI refresh; 500–10000 ms
```

IsOS validates these settings and serves non-secret values at `/api/isos/v1/system/ui-config`. `/isosui-runtime.json` supplies the Web API origin, including a changed `ISOS_HTTP_PORT`.

<a id="configuration"></a><a id="doc-isos-cli-settings"></a>

## Configure IsOS

**Five runtime files:** `config/` contains only the following TOML files. Installed releases keep the same names under `share/isos/config/`. Operational defaults are commented references backed by code; uncomment only intentional overrides. Prompt and resource declarations remain active data.

| File | Owner and purpose |
| --- | --- |
| [isos.toml](../../../config/isos.toml) | Manager, installation/update and launch selection |
| [ui.toml](../../../config/ui.toml) | Web/TUI preferences and connection settings |
| [ei.toml](../../../config/ei.toml) | EI operational settings, model bindings and modes |
| [prompt.toml](../../../config/prompt.toml) | Authored prompt templates and budgets |
| [eos.toml](../../../config/eos.toml) | EOS contract/resource roots used by EI/SDK clients; actuator settings remain in verified graphs/packages |

Build manifests remain with their packages; version metadata lives in `contract/version-support.toml`.

**Development overrides:** Leave settings at their defaults unless the machine needs a different value. Put persistent changes in local TOML. Source-specific variable overrides can use ignored `.env`; [`.env.example`](../../../.env.example) shows mode, port and locale examples. Do not repeat all TOML values in `.env`. The precedence is explicit process environment → source `.env` → uncommented TOML overrides → built-in defaults.

**Private overrides:** Keep private settings under ignored `config/custom/`, or outside the checkout, and select the absolute file with `ISOS_CONFIG`. Missing fields use built-in defaults. `ISOS_INSTALL_CONFIG` and `ISOSUI_CONFIG` override the shared selector for their respective consumers; field-specific environment values win, and installer `--prefix` has highest prefix precedence. Selectors require existing absolute files; malformed sources and unknown sections reject. Each consumer validates its owned sections of the shared file.

Retired local launch/install/UI files were archived before removal. Explicit `ISOS_INSTALL_CONFIG` and `ISOSUI_CONFIG` still accept private files outside the canonical five. Never put credentials, private endpoints or machine paths into the tracked portable file. Source bundles include the commented references and authored prompt/resource data, and exclude ignored private overrides. Local graph drafts stay ignored; keep the two shared demo graphs portable. EOS settings remain node/package configuration. [EI first use][doc:ei.first-use] owns EI overlays and credentials.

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

**Log destinations and retention:** Default `logging.replace = true` writes producer file pairs directly in `data/log/`. Disabling replacement creates `data/log/<UTC-launch-time>/` and points `data/log/latest` to that folder. New manager launches coordinate this once; owner reattachment, active/unknown runs and ordinary CLI reads retain the selected directory. Standalone owner tools append safely. The owner diagnostic file is `eos-<instance>.log` for an instance-scoped EOS owner and `eos.log` for standalone EOS; EI uses `ei.log`. Durable command journals and receipts are not diagnostic logs and are never replaced by this policy.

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

For `generated_invalid_default` during Apply, set the EI factory path to the checkout’s `config` directory, rebuild IsOS and restart the manager.

Configuration errors identify the file, line or field. Correct the TOML or its environment override before starting. If `ISOS_CONFIG` names a missing file, create the file or unset the variable.

**Inspect a setup failure:** Start `isos serve` in another terminal, then run:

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

**Isolate package versions:** Profiles select one version per package over a shared store; see [profile operations][doc:packages.profiles] for paths and uninstall.

```sh
isos --version # Also: -v or -V; reports the product version.
isos profile create demo --graph /absolute/demo.nodes.json
isos --profile demo pkg install --graph /absolute/demo.nodes.json
# Keep --profile demo for validation, Apply and Run.
```

## Inference examples

Make a local copy of [`demo-mujoco`](../../../config/graph-pool/demo-mujoco.nodes.json) and configure its simulator. For object inference, add the declared [inference node][doc:nodes.eos.inference] and bind it to a compatible camera output or [pool resource][doc:sdk.eos.pools]. Create a local file using the [provider configuration guide][doc:design.eos.providers], and set `EOS_PROVIDERS_CONFIG` before launching the manager. Keep provider endpoints and credentials in local settings. Check and Apply the saved graph, then Run and inspect camera and provider health. Reapply after changing provider configuration.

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

After an interrupted migration, inspect `.migration-pending` and remove it before retrying. Verify the migrated records and paths with the owners running before retiring old files.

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
  - [Debug nodes from the CLI](debug.md)
  - [EI first use](ei.md)
  - [EOS first use](eos.md)
  - [MuJoCo vision model demo](mujoco.md)
  - [IsOS package manager](packages.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../../specs/core/eos/providers.md>
[doc:ei.first-use]: <ei.md>
[doc:isos.commands]: <../cli.md>
[doc:nodes.eos.inference]: <../../specs/node/eos/inference.md>
[doc:packages.profiles]: <packages.md#doc-packages-profiles>
[doc:project]: <../../../README.md>
[doc:release]: <../../release.md>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk.md>
[doc:sdk.foundation]: <../../api/node/foundation.md>
[doc:testing]: <../../testing.md>
<!-- doc-links:end -->
