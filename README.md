<a id="islandos--isos"></a>

# IsOS

**An open-source operating platform for embodied systems:**

[![Source version](https://img.shields.io/badge/source-0.2.3-175c79)](Cargo.toml) [![Release status](https://img.shields.io/badge/status-release%20qualification-e8a33d)][doc:versions.current-version-identities] [![Graph format](https://img.shields.io/badge/graph-0.2.1-467b65)][doc:versions.current-version-identities] [![License](https://img.shields.io/badge/license-Apache--2.0-465a75)](LICENSE)

[中文][doc:project:zh] · [Documentation][doc:docs]

<p align="center"><img src="docs/assets/island-team-hero.png" width="720" alt="IslandOS connecting sensing, intelligence, guarded execution, and a robot arm"></p>

## What IsOS is

**IsOS = Island OS**, an embodied-systems platform developed by **Island Team** since **July 6, 2026**. The **IsOS manager** is its deployment component, alongside EI and EOS:

```mermaid
flowchart LR
  UI[CLI / Web / TUI] --> M[IsOS manager: graphs, packages, Apply and runs]
  M --> EI[EI: Embodied Intelligence, models and cognition]
  M --> EOS[EOS: Embodied OS, hardware and runtime]
  EI -->|Admitted commands| EOS
  EOS --> H[Robot or simulator]
  H -->|Samples| EOS
  EOS -->|Observations| EI
```

EOS stands alongside traditional ROS, focusing on low-level planning and runtime processes; EI focuses on high-level neural models. [Architecture][doc:system.overview] defines the admitted execution paths.

<a id="current-focus"></a><a id="current-foundation"></a>

## What we are working on

Our current focus is fast deployment and adaptation across scenes and robots. Check [node availability][doc:nodes] for the building blocks currently supported.

> **Status:** Source `0.2.3` is undergoing release qualification; graph format is `0.2.1`. [Version identities][doc:versions.current-version-identities] evolve independently.

## Get started

### Production mode: use a release

Download and verify a platform bundle and its `.sha256` file using the [release installation guide][doc:isos.production]. From the matching checkout:

```sh
./install.sh --bundle /absolute/path/isos-release.tar.gz --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos doctor
isos web
```

The bundle includes the manager, EI, EOS and clients. Use a qualified published release; see [installation and upgrades][doc:isos.installation].

### Development mode: run from source

Prepare the [source prerequisites][doc:isos.development], then run at the repository root:

```sh
./install_dev.sh
./isos doctor
./isos web
```

> **Note:** In development, use `./isos` for the commands below. Rebuild changed components before restarting the manager.

### Open, configure and run

The default [demo graph](config/graph-pool/demo.nodes.json) requires the [MuJoCo simulator source package](https://github.com/Island-Team/isos-mujoco-sim):

```sh
isos pkg install --source /absolute/path/to/isos-mujoco-sim --version source --allow-source-build
```

Review the installation plan, then configure RoboCasa assets, Python and the external model endpoint through [demo setup][doc:isos.first-use.vision-model-robot-graph]. Node, adapter and requirements references use `source`.

**Workbench:** `Home: readiness` → `Graph: configure, check, save, Apply` → `Run` → `Monitor` → `Stop`. Follow [first use][doc:isos.first-deployment] for exact revisions and the package-free mock option.

```sh
DEMO_GRAPH=/absolute/path/to/saved/demo.nodes.json # Set the saved graph path in the selected home.
isos pkg install --graph "$DEMO_GRAPH"
isos config validate "$DEMO_GRAPH"
DEMO_REVISION="$(sha256sum "$DEMO_GRAPH" | cut -d ' ' -f 1)"
isos config apply "$DEMO_GRAPH" --revision "$DEMO_REVISION"
isos run
isos status --json
isos logs --current
isos deployment stop
```

Apply uses the saved file's SHA-256. Opening the UI does not start workers. Use `isos tui` for the terminal client and `isos stop` for emergency shutdown; see [CLI options][doc:isos.cli].

> **Tip:** If package preparation or Apply fails, check [graph requirements][doc:sdk.node.requirements] and use the same home or [profile][doc:packages.profiles] throughout.

## Connect your own hardware

Choose an EOS adapter package, install and configure it, then connect its declared observation/command ports in Graph. Validate, Apply, Run and inspect health and Stop results. Follow [package configuration][doc:packages.configure-and-compose] and [EOS first use][doc:eos.first-use].

For a new device, implement an [EOS adapter][doc:sdk.eos.hardware] with explicit units, limits and Stop behavior. EOS Dispatcher admits every actuator command; matching ports alone do not authorize movement.

## Build your own planning and reflex behavior

**EI planning:** Build task selection, model reasoning and execution bookkeeping through [node authoring][doc:sdk.ei.authoring] and [Cognition/Mission libraries][doc:sdk.ei.library].

**EOS reflexes:** Turn observations into bounded action decisions with [software nodes][doc:sdk.eos.start-with-one-file] and [brokered Rust skills][doc:sdk.eos.rust-skill-executable-contract].

> **Note:** The built-in [Mission planner][doc:nodes.ei.mission.eimissiondecisionplannerv02] lacks verified model-package wiring and rejects graph selection. Custom behavior still requires admitted routes and Stop handling.

## Understand and extend

[Architecture][doc:system.overview] → [Runtime design][doc:design] · [SDK][doc:sdk] · [Server interfaces][doc:interfaces.servers] · [Built-ins][doc:nodes] · [Examples][doc:examples]. Use the [documentation map][doc:docs] for source locations and deeper reading.

## Contributing

Follow [contributing][doc:contributing] and [documentation conventions][doc:conventions.documentation-structure-and-writing]; keep English and Chinese guides aligned.

<!-- doc-links:start -->
[doc:contributing]: <docs/contributing.md>
[doc:conventions.documentation-structure-and-writing]: <docs/conventions.v2.0.1.md#doc-conventions-documentation-structure-and-writing>
[doc:design]: <docs/core/README.md>
[doc:docs]: <docs/README.md>
[doc:eos.first-use]: <docs/start/eos.md>
[doc:examples]: <examples/README.md>
[doc:interfaces.servers]: <docs/api/server.md>
[doc:isos.cli]: <docs/start/isos.md#doc-isos-cli>
[doc:isos.development]: <docs/start/isos.md#doc-isos-development>
[doc:isos.first-deployment]: <docs/start/isos.md#doc-isos-first-deployment>
[doc:isos.first-use.vision-model-robot-graph]: <docs/start/isos.md#doc-isos-first-use-vision-model-robot-graph>
[doc:isos.installation]: <docs/start/isos.md#doc-isos-installation>
[doc:isos.production]: <docs/start/isos.md#doc-isos-production>
[doc:nodes]: <docs/node/README.md>
[doc:nodes.ei.mission.eimissiondecisionplannerv02]: <docs/node/ei/mission.md#doc-nodes-ei-mission-eimissiondecisionplannerv02>
[doc:packages.configure-and-compose]: <docs/package.md#doc-packages-configure-and-compose>
[doc:packages.profiles]: <docs/package.md#doc-packages-profiles>
[doc:project:zh]: <README_cn.md>
[doc:sdk]: <docs/api/sdk.md>
[doc:sdk.ei.authoring]: <docs/api/sdk/ei/authoring.md>
[doc:sdk.ei.library]: <docs/api/sdk/ei/library.md>
[doc:sdk.eos.hardware]: <docs/api/sdk/eos/hardware.md>
[doc:sdk.eos.rust-skill-executable-contract]: <docs/api/sdk/eos.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.eos.start-with-one-file]: <docs/api/sdk/eos.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.node.requirements]: <docs/api/sdk/node.md#doc-sdk-node-requirements>
[doc:system.overview]: <docs/architecture.md>
[doc:versions.current-version-identities]: <docs/changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
