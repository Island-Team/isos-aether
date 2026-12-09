<a id="islandos--isos"></a>

# IsOS

**An open-source operating platform for embodied systems:**

[![Source version](https://img.shields.io/badge/source-0.2.3-175c79)](Cargo.toml) [![Release status](https://img.shields.io/badge/status-release%20qualification-e8a33d)][doc:versions.current-version-identities] [![Graph format](https://img.shields.io/badge/graph-0.2.1-467b65)][doc:versions.current-version-identities] [![License](https://img.shields.io/badge/license-Apache--2.0-465a75)](LICENSE)

[中文][doc:project:zh] · [Documentation][doc:docs]

<p align="center"><img src="docs/assets/island-team-hero.png" width="720" alt="IslandOS connecting sensing, intelligence, guarded execution, and a robot arm"></p>

## What IsOS is

**IsOS (Island OS)** is an open-source platform for building embodied AI harnesses. It helps teams quickly turn ideas into deployments that can be adapted across robots, models, and operating environments. **Island Team** has developed IsOS since **July 6, 2026**. The **IsOS manager** prepares and supervises deployments. **EI** (Embodied Intelligence) is primarily Python and handles slower, compute-heavy model inference and task planning (System 2). **EOS** (Embodied OS) is primarily Rust and handles low-latency observations, lightweight device skills, and actuator control (System 1), including command admission.

### Graphs, nodes, and names

A **graph** is a saved deployment definition. It selects node instances, their settings, and the connections between their ports. A **node type** declares reusable behavior and its interface. A **node** is one instance of that type in a graph, with its own identity and settings. A **port** is a named input or output on a node, with a declared datatype. A graph connection names the source node and output and the destination node and input. [Node authoring overview][doc:sdk.node]

A node type ID has the form `<core>.<layer>.<group>.<type>@<version>`. For example, `isos.ui.button.trigger@v0.2` breaks down as follows.

| Part | Example | What it means |
| --- | --- | --- |
| **Core** | `isos` | The execution owner. `isos` is the manager-side core, `ei` owns cognition and execution workflow, and `eos` owns hardware integration and admitted actuation. |
| **Layer** | `ui` | A functional area within a core, such as the IsOS user interface, EI cognition, or EOS hardware. |
| **Group** | `button` | A family of related node types within that layer. |
| **Type and version** | `trigger@v0.2` | The local type name and the version of its interface. |

In the example graph, `isos/ui/button/trigger` is the instance path, and its `activation` output emits `button_activation@v0.2`. Type IDs use dots and instance paths use slashes. Graphs with named EOS instances include the instance key in the path, as in `eos/primary/hardware/mock/arm`. [Namespace rules and examples][doc:sdk.node.namespaces]

### Setup and initialization

Source developers first build the product to generate executables and built-in registration artifacts. An installed release already ships those artifacts. The deployment steps start with graph configuration.

1. **Prepare.** Choose or create a graph, install its exact packages, configure the required services, and save the graph.
2. **Check.** Validate the saved graph and record its exact revision. If Check fails, fix the reported issues, save, and check again.
3. **Apply.** Admit the checked revision and prepare a read-only deployment configuration for the owners. Editing the saved graph requires another Check.
4. **Run.** Recheck the applied inputs, assign a run ID, and launch the configured owners and package services. Successful startup enters runtime.

```mermaid
flowchart LR
  P["Choose graph, install packages, and save configuration"] --> C{"Check: saved revision valid?"}
  C -->|"Fix and retry"| P
  C -->|"Pass"| A["Apply: prepare the admitted deployment"]
  A -->|"Applied"| L["Run: recheck and launch"]
  L -->|"Startup succeeds"| R["Runtime"]
```

The CLI commands are `isos graph check <name>`, `isos graph apply <name>`, and `isos deployment start`. For packages with a configuration checker, `isos pkg config check <pin>` checks those settings separately. Follow [first deployment][doc:isos.first-deployment] for the walkthrough.

### Runtime

EI consumes observations on configured routes and can send command requests back to EOS. EOS checks those requests through its Dispatcher before they reach a robot or simulator. The IsOS manager tracks the run and coordinates Stop. [System architecture][doc:system.overview]

```mermaid
flowchart LR
  M["IsOS manager"] -->|"Run and Stop"| EI["EI: context and decisions"]
  M -->|"Run and Stop"| EOS["EOS: observations and Dispatcher"]
  H["Robot or simulator"] -->|"Samples"| EOS
  EOS -->|"Observations"| EI
  EI -->|"Command requests"| EOS
  EOS -->|"Admitted commands"| H
```

<a id="current-focus"></a><a id="current-foundation"></a>

## Versions

IsOS versions its artifacts and interfaces independently. When checking compatibility, verify the installed product, saved graph format, selected packages, and interfaces in use.

| Version identity | Example | What it identifies |
| --- | --- | --- |
| Product and source | `0.2.3` | The unified version for the manager, EI, EOS, and clients. The current source is undergoing release qualification. |
| Saved graph format | `0.2.1` | The structure of the deployment graph on disk. |
| Package release and manifest | `{id,version}`, manifest schema `0.2.4` | An exact pin selects the release. The manifest schema defines how to read its metadata. |
| Node, payload, and runtime interfaces | Node type `@v0.2`, IsOS HTTP `0.1.0` | Node types, payloads, protocols, and native ABIs carry their own interface versions. |

A graph revision identifies the exact saved bytes, and a source commit identifies the exact source used for a build. See [current version identities][doc:versions.current-version-identities] and [SDK compatibility rules][doc:sdk.compatibility].

## Get started

Start with `demo` to run IsOS without a hardware or simulator setup.

1. Install IsOS [from a release](#setup-from-release) or [from source](#setup-from-source).
2. [Run the demo](#run-the-demo).
3. For a simulated robot, [install MuJoCo and its IsOS package](#setup-simulator), then open `demo-mujoco`.

<a id="setup-from-release"></a>

### Production mode: use a release

Install and verify a platform bundle following the [release installation guide][doc:isos.production]. Then start IsOS.

```sh
export PATH="$HOME/.local/isos/bin:$PATH"
isos doctor
isos
```

The workbench and API share `127.0.0.1:17000`.

The bundle includes the manager, EI, EOS and clients. Use a qualified published release; see [installation and upgrades][doc:isos.installation].

<a id="setup-from-source"></a>

### Development mode: run from source

Prepare the [source prerequisites][doc:isos.development], then run at the repository root:

```sh
./install_dev.sh
./isos doctor
./isos
```

> **Note:** In development, use `./isos` for the commands below. Rebuild changed components before restarting the manager.

<a id="run-the-demo"></a>

### Configure and run the demo

**Workbench:** `Home: readiness` → `Graph: configure, check, save, Apply` → `Run` → `Monitor` → `Stop`. Follow [first use][doc:isos.first-deployment] for setup and exact revisions.

```bash
isos graph check demo && isos graph apply demo
isos deployment start
isos status
isos logs --current
isos deployment stop
```

The quick start uses the shipped settings with no `.env` required. See [first use][doc:isos.first-use] for configuration overrides.

Run `isos` to open the Web workbench, `isos tui` for the terminal client, or `isos stop` for emergency workspace shutdown. [CLI commands][doc:isos.cli]

<a id="setup-simulator"></a>

### Install the MuJoCo package

Install **MuJoCo 3.3.1** and a compatible `island/mujoco-sim` IsOS package. Follow [simulator setup][doc:isos.first-use.vision-model-robot-graph] for the release and source installation paths. Open `demo-mujoco` when its package is available, then save, Check and Apply the graph.

## Connect your own hardware

Choose an EOS adapter package, install and configure it, then connect its declared observation/command ports in Graph. Validate, Apply, Run and inspect health and Stop results. Follow [package configuration][doc:packages.configure-and-compose] and [EOS first use][doc:eos.first-use].

For a new device, implement an [EOS adapter][doc:sdk.eos.hardware] with explicit units, limits and Stop behavior. EOS Dispatcher admits every actuator command; matching ports alone do not authorize movement.

## Build your own planning and reflex behavior

**EI planning:** Build task selection, model reasoning and execution bookkeeping through [node authoring][doc:sdk.ei.authoring] and [Cognition/Mission libraries][doc:sdk.ei.library].

**EOS reflexes:** Turn observations into bounded action decisions with [software nodes][doc:sdk.eos.start-with-one-file] and [brokered Rust skills][doc:sdk.eos.rust-skill-executable-contract].

> **Note:** The built-in [Mission planner][doc:nodes.ei.mission.eimissiondecisionplannerv02] lacks verified model-package wiring and rejects graph selection. Custom behavior still requires admitted routes and Stop handling.

## Understand and extend

[Architecture][doc:system.overview] · [Operation guides][doc:isos.first-use] · [Public interfaces][doc:interfaces] · [Runtime specifications][doc:design] · [Examples][doc:examples]. Use the [documentation map][doc:docs] for source locations and deeper reading.

## Contributing

Follow [contributing][doc:contributing] and [documentation conventions][doc:conventions.documentation-structure-and-writing]; keep English and Chinese guides aligned.

<!-- doc-links:start -->
[doc:contributing]: <docs/contributing.md>
[doc:conventions.documentation-structure-and-writing]: <docs/conventions.v2.0.2.md#doc-conventions-documentation-structure-and-writing>
[doc:design]: <docs/specs.md>
[doc:docs]: <docs/README.md>
[doc:eos.first-use]: <docs/start/cli/eos.md>
[doc:examples]: <examples/README.md>
[doc:interfaces]: <docs/api.md>
[doc:isos.cli]: <docs/start/cli/commands.md#doc-isos-cli>
[doc:isos.development]: <docs/start.md#doc-isos-development>
[doc:isos.first-deployment]: <docs/start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <docs/start.md>
[doc:isos.first-use.vision-model-robot-graph]: <docs/start/cli/mujoco.md#doc-isos-first-use-vision-model-robot-graph>
[doc:isos.installation]: <docs/start.md#doc-isos-installation>
[doc:isos.production]: <docs/start.md#doc-isos-production>
[doc:nodes.ei.mission.eimissiondecisionplannerv02]: <docs/specs/node/ei/mission/decision.md#doc-nodes-ei-mission-eimissiondecisionplannerv02>
[doc:packages.configure-and-compose]: <docs/start/cli/packages.md#doc-packages-configure-and-compose>
[doc:project:zh]: <README_cn.md>
[doc:sdk.compatibility]: <docs/api/node/authoring.md#doc-sdk-compatibility>
[doc:sdk.ei.authoring]: <docs/specs/core/ei/node-sdk.md>
[doc:sdk.ei.library]: <docs/specs/core/ei/library.md>
[doc:sdk.eos.hardware]: <docs/specs/core/eos/adapters.md>
[doc:sdk.eos.rust-skill-executable-contract]: <docs/specs/core/eos/node-sdk.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.eos.start-with-one-file]: <docs/specs/core/eos/node-sdk.md#doc-sdk-eos-start-with-one-file>
[doc:sdk.node]: <docs/api/node.md>
[doc:sdk.node.namespaces]: <docs/api/node/declaration.md#doc-sdk-node-namespaces>
[doc:system.overview]: <docs/architecture.md>
[doc:versions.current-version-identities]: <docs/changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
