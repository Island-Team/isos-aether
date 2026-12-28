<a id="islandos--isos"></a>

# IsOS

IsOS (Island OS) is an open-source platform for building embodied AI harnesses. A saved graph describes how models, device adapters, and operator controls work together as one deployment. A deployment has two phases. Initialization follows Build → Apply → Launch, and runtime begins when Launch confirms readiness.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/isos-lockup-dark.png"><img src="docs/assets/isos-lockup.png" width="480" alt="IsOS"></picture></p>

[![Source version](https://img.shields.io/badge/source-0.2.2-175c79)](Cargo.toml) [![Release status](https://img.shields.io/badge/status-release%20qualification-e8a33d)][doc:versions.current-version-identities] [![Graph format](https://img.shields.io/badge/graph-0.2.2-467b65)][doc:versions.current-version-identities] [![License](https://img.shields.io/badge/license-Apache--2.0-465a75)](LICENSE)

[中文][doc:project:zh] | [Documentation][doc:docs]

<a id="doc-project-deployment-lifecycle"></a><a id="initialization"></a>

## Deployment lifecycle

**Initialization.** Build makes the programs and required packages available, including from verified releases. Apply saves and validates the submitted graph, then prepares configuration from the built node library and verified packages. Launch starts the applied deployment and waits for the owners and any managed services to be ready.

<a id="runtime"></a>

**Runtime.** After Launch confirms readiness, the owners execute the graph and the manager tracks the run. Operators monitor status and logs and use Stop to end the deployment. [System architecture][doc:system.overview]

<a id="get-started"></a><a id="build-apply-and-launch"></a>

## Start

Follow the [deployment lifecycle][doc:project.deployment-lifecycle] with the bundled `demo` graph. It runs without hardware, a simulator, external packages, or a Package Center account. The [first deployment guide][doc:isos.first-deployment] covers the full walkthrough.

<a id="build"></a>

**Supported build profiles.** Ubuntu 22.04–26.10 on x86_64 and aarch64 with CPython 3.10–3.14. Published bundles require their exact qualified profile. macOS is a placeholder. See [release support][doc:release].

<a id="setup-from-release"></a><a id="production-mode-use-a-release"></a>

### Install from a release

For regular use, choose the bundle matching your system, architecture and Python version. Download, verify and install it following the [release installation guide][doc:isos.production], then check the installation from your terminal.

```sh
export PATH="$HOME/.local/isos/bin:$PATH"
isos doctor
```

<a id="setup-from-source"></a><a id="development-mode-run-from-source"></a>

### Install from source

For development, use a complete checkout and prepare the prerequisites in the [source build guide][doc:isos.development]. Run the following commands from the repository root.

```sh
./install_dev.sh
./isos doctor
```

Rebuild changed components before restarting the manager.

<a id="run-the-demo"></a><a id="configure-and-run-the-demo"></a>

### Apply and launch the demo

After installation, run the commands for your installation method. Build lists the exact packages for each graph, estimates extra disk space and installs missing releases after you type `y`. Repeat Build whenever saved graphs or their package requirements change. Workbench uses the package profile for the graph you open. [Package preparation][doc:packages]

**Release installation.**

```sh
isos build &&
  isos apply demo &&
  isos launch
```

**Source checkout.**

```sh
./isos build &&
  ./isos apply demo &&
  ./isos launch
```

Alternatively, open Workbench with `isos web` (`./isos web` from source). Select the draft, choose **Apply** to save and validate it, then choose **Launch**.

### Monitor and stop at runtime

In Workbench, open **Monitor** after readiness and select **Stop** when finished. From the terminal, inspect the deployment and its current logs. Use `./isos` in place of `isos` for the following commands from a source checkout.

```sh
isos status
isos logs --current
```

When finished, stop the deployment.

```sh
isos deployment stop
```

The quick start uses the shipped settings with no `.env` required. See first use for configuration overrides.

Run `isos tui` to monitor from the terminal client. In a development checkout, use `./isos stop` for emergency workspace shutdown. [CLI guide][doc:isos.commands]

## Components and graphs

<a id="what-isos-is"></a><a id="platform-components"></a>

**IsOS manager.** Prepares and supervises deployments.

**EI.** Embodied Intelligence is primarily Python and handles slower, compute-heavy model inference and task planning (System 2).

**EOS.** Embodied OS is primarily Rust and handles low-latency observations, lightweight device skills, and actuator control (System 1), including command admission.

<a id="graphs-nodes-and-names"></a>

A **graph** is a saved deployment definition. It selects node instances, their settings, and the connections between their ports. A **node type** declares reusable behavior and its interface. A **node** is one instance of that type in a graph, with its own identity and settings. A **port** is a named input or output on a node, with a declared datatype. A graph connection names the source node and output and the destination node and input. [Node authoring overview][doc:sdk.node]

A node type ID has the form `<core>.<layer>.<group>.<type>@<version>`. For example, `isos.ui.button.trigger@v0.2` breaks down as follows.

| Part | Example | What it means |
| --- | --- | --- |
| **Core** | `isos` | The execution owner. `isos` is the manager-side core, `ei` owns cognition and execution workflow, and `eos` owns hardware integration and admitted actuation. |
| **Layer** | `ui` | A functional area within a core, such as the IsOS user interface, EI cognition, or EOS hardware. |
| **Group** | `button` | A family of related node types within that layer. |
| **Type and version** | `trigger@v0.2` | The local type name and the version of its interface. |

In the example graph, `isos/ui/button/trigger` is the instance path, and its `activation` output emits `button_activation@v0.2`. Type IDs use dots and instance paths use slashes. Graphs with named EOS instances include the instance key in the path, as in `eos/primary/hardware/manipulator/arm`.

**Island Team** has developed IsOS since **July 6, 2026**.

<a id="current-focus"></a><a id="current-foundation"></a><a id="doc-versions-current-version-identities"></a>

## Versions

IsOS versions its artifacts and interfaces independently. When checking compatibility, verify the installed product, saved graph format, selected packages, and interfaces in use.

| Identity | Current source value | Authority and meaning |
| --- | --- | --- |
| Unified product/source | `0.2.2` | The Rust workspace, Python distributions, and UI share this product version. |
| Saved graph target | `0.2.2` | Flat nodes, one robot, declared EOS instances, and graph requirements. |
| Owner-local profile | `0.2.1` in current readers | IsOS projects each selected owner/instance into its accepted runtime representation. |
| Node type suffix | `@v0.2` | Full registered type identity; suffix equality alone does not prove execution support. |
| IsOS HTTP schema | `0.1.0` | Local client envelopes; distinct from schema-1 owner socket envelopes and schema-3 setup operations. |
| External package release | Exact `{id,version}` plus digests | Independent immutable release; installation does not change graph pins. |
| Native plugin ABI | Explicit `isos_node_v1` or `isos_node_v2` | Callback compatibility; use the ABI declared by the selected implementation. |
| Shared foundation ABI | `1` | Native Rust/Python foundation; independent of the node-plugin ABI, product version and graph format. |
| Payload and service protocol | Their exact registered ID/version | Schema/semantic and wire compatibility are owned independently. |
| Graph revision / source commit | SHA-256 saved-byte digest / Git commit | Concurrency and run fence / source provenance; neither is a semantic version. |

**Package compatibility.** The current manifest is `isos.package@v1` schema `0.2.4`. The official Package Center’s live catalog, signed index and checked publication require that schema. Use any rejection returned by the server to diagnose an exact release. Local verification and independent sources can still use exact pins with schemas `0.2.0` through `0.2.3` where the selected owner and contributions are supported. These older schemas do not qualify a release for the official Center.

**Signed index compatibility.** The manager requires signed v2 snapshots for all Package Center sources, including mirrors and offline imports. Retained verified v1 snapshots preserve signing trust. The first official v2 snapshot must advance beyond any retained verified v1 revision.

**Checked publication.** Use the next contiguous canonical `0.2.x` package version in the package repository, starting at `0.2.0`. The corresponding tag is `v0.2.x`, and the exact catalog pin must be unused. For current manifests, Check requires deployment-local package configuration when the manifest declares configuration or runtime services. For older inputs, schema `0.2.1` always requires it, schemas `0.2.2` and `0.2.3` follow the current rule, and schema `0.2.0` rejects it. The package release version is independent of the IsOS product version.

## Other

Use the same [initialization and runtime phases][doc:project.deployment-lifecycle] for a different graph, a real device, or custom behavior.

<a id="setup-simulator"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="vision-model-robot-graph"></a>

### Demo templates

The bundled software demo and external simulator integration graph are available in the graph pool. [`demo`](data/graph-pool/demo.nodes.json) is the default and runs without hardware or external packages. [`demo-mujoco`](data/graph-pool/demo-mujoco.nodes.json) integrates an externally installed MuJoCo package and service with OpenAI inference. [Graph settings and limits][doc:start.graph-pool]

**Build.** Make the simulator package available from the Package Center.

```sh
isos pkg install island/mujoco-sim
```

Use a catalog release or source checkout that supports IsOS 0.2.2 and exposes the graph’s contributed node and port declarations. To use the bundled graph with a compatible checkout, prepare its `source` pin using the [package operations guide][doc:packages]. Follow the [simulator deployment guide](https://github.com/Island-Team/isos-mujoco-sim/blob/HEAD/docs/start.mdx#managed-deployment) for assets and configuration.

**Apply and Launch.** If you install a numbered release, update every package pin in a local copy of the graph to that exact version before Apply. Launch the applied graph, then inspect the running deployment and confirm Stop as in the [first deployment guide][doc:isos.first-deployment].

### Connect your own hardware

During Build, install the EOS adapter package. Configure it and connect its observation and command ports before Apply. After Launch, inspect device health and confirm Stop.

For a new device, implement an EOS adapter with explicit units, limits and Stop behavior. EOS Dispatcher admits every actuator command; matching ports alone do not authorize movement.

### Build your own planning and reflex behavior

**EI planning:** Build task selection, model reasoning and execution bookkeeping with the tools introduced in the EI architecture guide.

**EOS reflexes:** Turn observations into bounded action decisions with software nodes and brokered Rust skills. See the EOS built-in node overview.

The MuJoCo graph runs [Mission][doc:nodes.ei.mission] once Memory and observations are ready. Set the live goal in `config/mission.md` and configure the selected model and simulator before Launch.

### Understand and extend

Read the [system architecture][doc:system.overview] for initialization and runtime ownership, the [first-use guide][doc:isos.first-use] to operate a deployment, or the [public API][doc:interfaces] to extend it.

### Contributing

Follow the [contributing guide][doc:contributing] and keep English and Chinese guides aligned.

<!-- doc-links:start -->
[doc:contributing]: <docs/contributing.mdx>
[doc:docs]: <docs/architecture.mdx#doc-documentation-map>
[doc:interfaces]: <docs/api.mdx>
[doc:isos.commands]: <docs/start.mdx#doc-start-cli>
[doc:isos.development]: <docs/start.mdx#doc-isos-development>
[doc:isos.first-deployment]: <docs/start.mdx#doc-isos-first-deployment>
[doc:isos.first-use]: <docs/start.mdx>
[doc:isos.production]: <docs/start.mdx#doc-isos-production>
[doc:nodes.ei.mission]: <docs/specs/node/ei/mission.mdx>
[doc:packages]: <docs/start/packages.mdx>
[doc:project.deployment-lifecycle]: <#deployment-lifecycle>
[doc:project:zh]: <README_cn.md>
[doc:release]: <docs/release.mdx>
[doc:sdk.node]: <docs/api.mdx#doc-api-nodes>
[doc:start.graph-pool]: <data/graph-pool/README.md>
[doc:system.overview]: <docs/architecture.mdx>
[doc:versions.current-version-identities]: <#versions>
<!-- doc-links:end -->
