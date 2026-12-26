# IsOS command reference

[中文][doc:start.cli.commands:zh] | [IsOS first use][doc:isos.first-use] > IsOS command reference

The IsOS CLI controls the selected deployment through its manager. This reference groups commands by task, from starting the workbench to stopping a deployment, inspecting logs, and managing packages. For an end-to-end example, see the [CLI guide][doc:isos.commands].

<a id="doc-isos-cli"></a><a id="cli-current"></a><a id="command-reference"></a>

## Deployment lifecycle

Use the first deployment sequence for execution and `isos --help` / `<subcommand> --help` for exact options. Commands address the selected home and manager.

```mermaid
stateDiagram-v2
  direction LR
  [*] --> Idle: serve
  Idle --> Running: run
  Running --> Idle: deployment stop
  Idle --> Shutdown: isos stop
  Running --> Shutdown: isos stop
```

Apply requires the graph-pool file’s exact current revision.

`serve` starts the manager and leaves deployment workers idle. `run` starts the deployment workers. `deployment stop` stops them and retains owner services. The separate `./isos stop` emergency command requires a development binary under the checkout's `target` directory. Use `isos deployment stop` with an installed product, including when the checkout launcher selects product mode.

<a id="complete-command-index"></a>

## Command groups

`<...>` marks a required value, `[...]` an optional argument and `...` repetition. Global `--profile <name>` selects a profile; `--deployment <name>` selects a deployment (default `default`, also set by `ISOS_DEPLOYMENT`). `packages` is an alias for `pkg`.

Graph and deployment commands pass requests to Core and show the result. Workbench provides the interactive graph and configuration workflows. `pkg` also supports package authoring, local builds, and managed qualification.

**Help and completion.** Use `isos --help` (also `-h`), `isos help [command]` or `isos <command> --help` for help. `isos --version`, `isos -v` and `isos -V` print the version. The hidden `isos --generate-completion <shell>` emits completion scripts for bash, elvish, fish, powershell or zsh; help, version and completion do not initialize a home.

<a id="cli-runtime"></a>

### Launch and lifecycle

| Invocation | Purpose |
| --- | --- |
| `isos init [--mode dev\|product]` | Initialize the home and launch mode without starting processes. |
| `isos` | Start or reuse the manager and open the client selected by `ui.default_interface` (default `web`). |
| `isos web` | Open the browser workbench. |
| `isos tui` | Open the terminal workbench. |
| `isos open` | Open the local configuration page. |
| `isos serve [--ui-live \| --no-ui]` | Serve the UI/API in the foreground; live UI and API-only modes conflict. |
| `isos run [--no-ui]` | Start the deployment and stay attached. Use --no-ui for a headless foreground launch. |
| `isos start` | Ask the running manager to start enabled nodes and stay attached to the run. |
| `isos restart` | Ask the manager to stop and start the deployment and attach to the new run. |
| `isos status [--json]` | Show workspace status including manager identity and services. Use offline status when the manager is down. |
| `isos launch` | Start the applied deployment and return after the selected owners acknowledge Run. `isos deployment start` is an alias. |
| `isos deployment status` | Query the selected deployment through its manager. |
| `isos deployment stop` | Stop the applied deployment through its owners. |
| `isos stop [--code-stdin]` | Emergency workspace shutdown; optionally read the configured stop code from stdin. |
| `isos physical-stop check` | Inspect possible remaining processes. |
| `isos physical-stop stop` | Request owner-controlled shutdown and inspect remaining candidates. |
| `isos physical-stop recover --run-id <id> --attest-safe` | Record operator-reviewed safety for an interrupted historical Stop; this does not signal processes or prove safety itself. |
| `isos doctor` | Report manager connectivity and the presence of UI, EOS and EI files. In development mode, `./isos doctor` first runs the [Mission sandbox probe][doc:ei.first-use]. |
| `isos logs [source] [--lines <n>] [--level <level>] [--format <format>] [--follow] [--current]` | Read unified logs. Source defaults to all (ISOS_LOG_DEFAULT_SOURCE overrides); defaults: 100 lines, info, log. Levels: trace/debug/info/warn/error; formats: log/jsonl/json. |
| `isos install <source>` | Install the product from a source checkout. |
| `isos update` | List available IsOS product releases. |
| `isos upgrade [version]` | Install a verified IsOS product release. |
| `isos auth login` | Create the local Island-port session. |
| `isos auth logout` | Revoke and remove the local session. |
| `isos auth whoami` | Show the signed-in account. |
| `isos daemon` | Internal owner-only manager API on a Unix socket; normally launched by IsOS. |

<a id="cli-graphs"></a>

### Profiles, graphs and diagnostics

| Invocation | Purpose |
| --- | --- |
| `isos profile create <name> [--path <absolute-home>] [--store <absolute-store>] [--graph <file>]` | Create an isolated home and optionally bind a saved graph. |
| `isos profile list` | List known profiles. |
| `isos profile show <name>` | Show one profile’s home and store. |
| `isos graph new <name> [--template TEMPLATE]` | Create a pool file under a new name. The default is `demo`. Run the command with `--help` for available templates. |
| `isos build` | Review saved graph packages, approve missing releases in a terminal, and rebuild the node library. |
| `./isos build --all` | Use the development checkout’s [cached source build][doc:isos.development], then run the ordinary build for the selected deployment. |
| `isos apply <name>` | Validate and apply the current saved graph. Use `--file <file> --revision <sha256>` to submit and apply a draft in one operation. |
| `isos config init [--template TEMPLATE] [--output <path>]` | Initialize a graph. The default is `demo`, and existing files are preserved. |
| `isos config show` | Print the bound graph. |
| `isos demo activate <event-id>` | Submit one activation with a caller-chosen event ID. |
| `isos demo result <event-id>` | Look up that event’s outcome. |
| `isos demo monitor` | Read the current mock-arm observation. |
| `isos node list [--owner isos\|ei\|eos] [--json]` | List nodes, optionally filtered by owner. |
| `isos node info <node> [--json]` | Use the slash path to inspect the node type, definition, port types and runtime evidence. [Read the inspection fields][doc:sdk.node.inspection] |
| `isos node echo <node> <port> [--once \| --count <n>] [--timeout <seconds>] [--rate <hz>]` | Read passive output snapshots; shortcut has the same options. Count is positive; timeout defaults to 30 s (1–3600), rate to 5 Hz (1–20). |
| `isos echo <node> <port> [options]` | Alias for node echo. Uses the same reader and options. |
| `isos node pub <node> <port> --file <json-file-or->` | Publish one admitted debug input; - reads stdin. See the debug guide below for bounds and authorization. |
| `isos pub <node> <port> --file <json-file-or->` | Alias for node pub. Uses the same input admission and single-send rule. |
| `isos node call <node> <endpoint> --id <id> --file <json-file-or-> [--deadline-ms <ms>]` | Make one bounded service request and print its correlated result. |
| `isos node action send <node> <endpoint> --id <id> --file <json-file-or->` | Submit a typed goal and print its current status. |
| `isos node action status <node> <endpoint> --id <id>` | Read goal status, result and declared feedback. |
| `isos node action cancel <node> <endpoint> --id <id>` | Request cooperative cancellation. Use status to confirm the terminal outcome. |

Endpoint operations accept `--run-id` and `--revision` together. When using a saved goal across processes or deployment restarts, copy both values from the send receipt.

<a id="doc-isos-cli-packages"></a>

### Package commands

Use the catalog to discover releases and the local inventory to see what is installed. For a saved graph, prepare the required packages before graph validation. Replace the example path with the saved graph in your selected home.

```bash
# Discover and inspect
isos pkg search camera
isos pkg list --json

# Prepare the exact versions required by a saved graph
GRAPH="/absolute/path/to/package-backed.nodes.json"
isos pkg install --graph "$GRAPH"
```

Review the dependency plan and requested approvals. For a package that declares settings, edit its deployment-local TOML using the exact installed pin.

```bash
PIN=vendor/custom@1.2.3
isos pkg configure "$PIN"
isos pkg config show "$PIN"
```

The installed package descriptor supplies the TOML fields. After saving, validate and Apply the graph again. See [package configuration][doc:packages.configure-and-compose] for importing an edited file.

| Invocation | Purpose |
| --- | --- |
| `isos pkg search [query]` | Search the remote catalog by name or keyword. |
| `isos pkg info <id> [--version <version>]` | Inspect catalog metadata for a release. The default is latest. |
| `isos pkg list [--json]` | List receipts in the shared local store, including other installed versions. |
| `isos pkg node-sets` | List node sets contributed by installed releases. |
| `isos pkg index update <source> [--via <mirror>]` | Refresh the verified origin cache through the configured transport or an explicit mirror. |
| `isos pkg index import <source> <file>` | Verify a signed index response from disk and update the origin cache offline. |
| `isos pkg index search <source> [query]` | Browse one signed Center’s cached exact releases. |
| `isos pkg index info <source> <id> <version>` | Inspect an exact cached release, including by a signed alias. |
| `isos pkg index lineage <source> <id> <version>` | Verify an exact release’s signed lineage statement against the selected Center and cache. |
| `isos pkg index transfer <source> <uuid> <revision> [--statement <file>]` | Verify one exact publisher transfer using the configured Center key. |
| `isos pkg install <id> --version <version> --center <source> [--approve-plan <digest>]` | Select an exact release and dependency closure from a verified signed Center. |
| `isos pkg install <id>@<version> --center <source> --uuid-store [--approve-plan <digest>]` | Install the signed release and its dependencies by UUID and version. |
| `isos pkg identity list` | List verified receipts in UUID storage. |
| `isos pkg identity verify <uuid> <version>` | Verify and print the receipt for an exact UUID and version. |
| `isos pkg identity adopt <id> <version> --center <source> [--statement <file>] [--asset <file>] [--approve-plan <sha256>]` | Preview or approve adoption of an exact reviewed historical release into UUID storage. |
| `isos pkg identity authority <uuid>` | Inspect the verified UUID authority chain head and current Center. |
| `isos pkg index historical-proof <source> <id> <version> [--statement <file>] [--handoff]` | Verify the exact review proof and optionally export its binding and handoff digests. |
| `isos pkg identity historical-evidence <uuid> <version>` | Export handoff evidence from an installed historical archive offline. |
| `isos pkg index origin-proof <source> <uuid> <sequence>` | Fetch and verify an exact public handoff proof as JSON. |
| `isos pkg identity transfer <uuid> <proof> [--approve-plan <sha256>]` | Preview or record a dual-signed authority handoff from a local proof. |
| `isos pkg identity transfer <uuid> --from-center <source> --sequence <sequence> [--approve-plan <sha256>]` | Fetch the exact proof from a configured Center and preview or approve the same handoff. |
| `isos pkg identity remove <uuid> <version>` | Remove an unreferenced UUID archive while retaining its signed Center binding. |
| `isos pkg bind-lineage --graph <file> [--uuid-store --center <source>] [--revision <sha256>]` | Preview verified package bindings and optionally select a signed UUID closure. Supply the exact saved revision to write them. |
| `isos pkg bind-lineage --graph <file> --from-draft <draft> --uuid-store --center <source> [--revision <sha256> --draft-revision <sha256>]` | Preview a UUID graph upgrade from a separate draft. Supply both exact revisions to replace the saved graph. |
| `isos pkg config check <pin> [<file>] [--graph-revision <sha256>]` | Check saved or draft values. An exact saved graph revision selects the package’s deployment scope. |
| `isos pkg config history <pin>` | Print recent explicit Check outcomes as JSON for the exact named or UUID slot in this deployment. |
| `isos pkg new <id> [--interface <interface>]` | Create an external service layout by default or generate the selected owner SDK sample. |
| `isos pkg build --source <dir> --output <dir>` | Build targets and export a verified release layout. |
| `isos proto generate --source <dir> [--export <symbol>] [--write-lock\|--check]` | Generate package schemas or review the Protobuf lock. |
| `isos pkg prepare-checker-runtime [--python <path>] [--output <dir>]` | Prepare a package checker runtime from trusted local CPython 3.10–3.14 on glibc Linux. |
| `isos pkg prepare-checker-runtime --kit <archive> --sha256 <digest> [--output <dir>]` | Import a checksum-pinned checker runtime kit offline on Linux x86_64 or aarch64. |
| `isos pkg dep add <id-or-uuid> --version <version> --center <source>` | Record an exact signed dependency in the source manifest. |
| `isos pkg bindings <descriptor> --output <dir> [--check]` | Generate or compare package-owned Rust, Python, and C++ bindings for a supported closed JSON record. |
| `isos pkg requirements --graph <file>` | Refresh the requirements summary in the specified saved graph after editing package references. |
| `isos --profile <name> pkg select <id@version>...` | Replace profile selections with verified named pins and their dependencies without a graph. |
| `isos pkg install <id@version> --source <absolute-dir> --offline` | Build and install from local source and already verified dependencies with networking disabled. |
| `isos pkg sync [--graph <file>] [--approve-plan <digest>]` | Prepare the graph’s exact pins. Omitting the file selects the deployment binding. |
| `isos pkg add-path <checkout> [--rebind-from <previous-absolute-path>]` | Build and register a private source slot, or explicitly move a lineaged checkout. |
| `isos pkg install [<id>] [install-options]` | Verify and install one selected package using the shared install options. |
| `isos pkg install --graph <file> [--approve-plan <digest>]` | Use the same exact-pin preparation as pkg sync with this graph file. |
| `isos pkg update` | Refresh the upgrade list for locally installed packages. |
| `isos pkg upgrade [id] [--approve-plan <digest>]` | Install releases selected from the last update through the package installer. Plan approval requires an ID. |
| `isos pkg init <pin> [--service <instance>] [--values <file>]` | Report local prerequisites and validate the configuration used to satisfy them. |
| `isos pkg configure <pin> [--service <instance>]` | Edit TOML for one installed pin in this deployment and save against its original revision. |
| `isos pkg config show <pin>` | Print the pin’s current package TOML. |
| `isos pkg config validate <pin> <file>` | Check a TOML file against the installed descriptor. |
| `isos pkg config import <pin> <file> --revision <revision>` | Save validated TOML only if the expected revision still matches. |
| `isos pkg link <id> <version> <path> [--manifest <file>]` | Register a local payload directory and record its fingerprint. |
| `isos pkg verify <manifest> <asset>` | Verify the supplied manifest and archive together. |
| `isos pkg graphs <id> <version>` | List complete graphs from an installed release. |
| `isos pkg install-graph <id> <version> <graph-id> --name <name> [--approve-plan <digest>]` | Prepare dependencies and save a new named graph draft. |
| `isos pkg preview-set <id> <version> <set-id> <graph> [--values <file>]` | Print a node-set composition preview without saving or applying it. |
| `isos pkg check --source <path> --version <version> --output <directory> [--graph <file>]... [--package-config <file>] [--center <source>]` | Build and verify an isolated candidate; runtime replay is still required for qualification. |
| `isos pkg release --checked <directory>` | Publish the exact assets from a qualified check directory. |
| `isos pkg uninstall <id> <version>` | Remove an exact release after checking references. |
| `isos pkg remove <id> <version>` | Alias for pkg uninstall with identical reference checks. |

**Install options.** Single-package installers share `--version` (default `latest`), `--manifest`, `--asset`, `--allow-unapproved`, `--reinstall`, and `--approve-plan`. Use digests from the actual preview.

Use `pkg install` for graph preparation, local builds and signed Center installation. For a configured signed source, give `--center <source>` and an exact package pin. Graph preparation takes `--graph` and optional approval digests. An explicit `--source` checkout authorizes its build. Repair with `--reinstall` requires an exact release. The skill, backend and service installers reject graph preparation and local builds. See the [package operator guide][doc:packages] for pins, conflicts and approval rules.

<a id="cli-extensions"></a>

### Skills, backends and services

| Invocation | Purpose |
| --- | --- |
| `isos skills list [--json]` | List configured nodes of this kind. |
| `isos skills info <node>` | Inspect the selected node of this kind. |
| `isos skills status <node> [--json]` | Read the selected node’s status. |
| `isos skills install [<id>] [install-options]` | Request a package install with this kind selector. |
| `isos skills remove <id> <version>` | Check the installed kind, then uninstall the exact release. |
| `isos backends list [--json]` | List configured nodes of this kind. |
| `isos backends info <node>` | Inspect the selected node of this kind. |
| `isos backends status <node> [--json]` | Read the selected node’s status. |
| `isos backends install [<id>] [install-options]` | Request a package install with this kind selector. |
| `isos backends remove <id> <version>` | Check the installed kind, then uninstall the exact release. |
| `isos services list` | List configured services. |
| `isos services validate` | Validate the configured service specifications. |
| `isos services status [id]` | Read status for one service or all configured services. |
| `isos services start <id>` | Start the selected service through the manager. |
| `isos services stop <id>` | Stop the selected service through the manager. |
| `isos services restart <id>` | Restart the selected service through the manager. |
| `isos services logs <id> [--lines <n>]` | Read the selected service’s logs. Defaults to 100 lines. |
| `isos services adapter models <repo> <alias>` | Print the managed command for the models provider adapter. |
| `isos services install [<id>] [install-options]` | Request a package install with this kind selector. |
| `isos services remove <id> <version>` | Check the installed kind, then uninstall the exact release. |

<!-- doc-links:start -->
[doc:ei.first-use]: <ei.md>
[doc:isos.commands]: <../start.md#doc-start-cli>
[doc:isos.development]: <../start.md#doc-isos-development>
[doc:isos.first-use]: <../start.md>
[doc:packages]: <packages.md>
[doc:packages.configure-and-compose]: <packages.md#doc-packages-configure-and-compose>
[doc:sdk.node.inspection]: <../api/node/registry-and-inspection.md#doc-sdk-node-inspection>
[doc:start.cli.commands:zh]: <../../docs_cn/start/commands_cn.md>
<!-- doc-links:end -->
