<a id="core-runtime-mechanisms"></a>

# Runtime specifications

The runtime specifications explain how IsOS, EI, and EOS execute a graph.

<a id="specification-modules"></a>

Each core owns reusable runtime mechanisms. Its built-in nodes expose concrete behavior that a graph can select and connect.

**Core modules.** Use the [owner guides][doc:design.core] to trace deployment, cognition and task execution, or hardware and command admission through the runtime.

**Built-in nodes.** Use the [node catalog][doc:nodes] to find shipped components by core, layer, and group. Each node reference covers ports, settings, availability, and Stop behavior.

See [architecture][doc:system.overview] for cross-core data flow and [API][doc:interfaces] for the shared contracts.

<a id="doc-specs-core"></a><a id="core-modules"></a>

## Core modules

The first part of a node type ID is its core namespace, which identifies the execution owner. Each owner guide maps its runtime mechanisms and authoring interfaces to the module pages.

- **[Island OS (IsOS) manager][doc:design.isos].** (`isos`) verifies packages and turns saved graphs into supervised deployments.
- **[Embodied Intelligence (EI)][doc:design.ei].** (`ei`) turns observations and operator goals into context, plans, and action requests.
- **[Embodied OS (EOS)][doc:design.eos].** (`eos`) connects graphs to devices and simulators, retains observations, and admits actuator commands.

<a id="doc-specs-nodes"></a><a id="built-in-nodes"></a>

## Built-in nodes

A built-in node is a graph component supplied with IsOS. Choose a capability below, then check the node’s availability, inputs and outputs, settings and Stop behavior before connecting it. Each catalog names the component that hosts its nodes.

- [Workbench controls and monitors][doc:nodes.isos] cover operator activation, text goals, camera views and model results.
- [Cognition and task execution][doc:nodes.ei] cover context assembly, model inference, task selection and translating results into command proposals.
- [Hardware, observations and command dispatch][doc:nodes.eos] cover mock hardware, resource pools, sensor processing and actuator admission.

To place a node in a graph, read how a [saved instance selects its type and inputs][doc:sdk.node.saved-node-instance]. The [shared payload reference][doc:types] defines the data carried by ports. Check the supported route in the node reference before you [validate and run the graph][doc:isos.first-use]. To contribute a new implementation, start with [package and node authoring][doc:sdk].

<a id="doc-specs-nodes-isos"></a><a id="workbench-controls-and-monitors"></a>

### IsOS nodes

<a id="isos-built-in-nodes"></a>

The IsOS manager hosts the graph nodes that connect an operator’s workbench to a deployment. Choose a reference by what the operator needs to send or see.

<a id="node-layers"></a>

**[UI][doc:node.isos-ui].** [Operator inputs][doc:nodes.isos.ui.input] send activations and retain text goals. [Monitors and camera control][doc:nodes.isos.ui.monitor] display camera streams and model results and control a virtual camera.

Commands to physical actuators pass through [EOS Dispatcher admission][doc:nodes.eos.dispatcher].

<a id="doc-specs-nodes-ei"></a><a id="cognition-and-task-execution"></a>

### EI nodes

<a id="ei-built-in-nodes"></a><a id="readme--bridge"></a><a id="readme--cognition"></a><a id="readme--mission"></a>

EI hosts the nodes that receive observations and goals, prepare model context, and process tasks. The feature references use the registered layer names Bridge, Cognition and Mission.

<a id="node-layers-1"></a>

**[Bridge][doc:nodes.ei.bridge].** Receives activations and arm status, monitors health, and forwards results. Its [translator][doc:nodes.ei.bridge.command] turns model results into command proposals. EOS Dispatcher admits actuator commands.

**[Cognition][doc:node.ei-cognition].** Assembles observations and goals in [context nodes][doc:nodes.ei.cognition.context]. [Model nodes][doc:nodes.ei.cognition.model] run inference and report provider availability, including the llama and OpenAI-compatible interfaces.

**[Mission][doc:nodes.ei.mission].** Selects pending work by priority and reports planner availability.

For calls made directly from code, use the [Cognition and Mission library interfaces][doc:sdk.ei.library]. When updating an older graph, check [node replacements and migration history][doc:versions]. Removed IDs have no aliases.

<a id="doc-specs-nodes-eos"></a><a id="hardware-observations-and-command-dispatch"></a>

### EOS nodes

<a id="eos-built-in-nodes"></a>

EOS hosts the nodes that observe hardware and admit actuator commands. On the command path, an interface receives input, an optional skill prepares a target, and Dispatcher decides whether to pass a command to hardware.

<a id="node-layers-2"></a>

**[Interface][doc:nodes.eos.interface].** Receives commands and exports read-only camera and status data.

**[Skill][doc:nodes.eos.skill].** Prepares joint-position targets with the demo skill.

**[Dispatcher][doc:nodes.eos.dispatcher].** Checks actuator commands and dispatches admitted work through the parts and control nodes.

**[Hardware][doc:nodes.eos.hardware].** Observes the built-in mock arm and exposes its latest status.

**[Pool][doc:nodes.eos.pool].** Ingests samples and exports read-only resources.

**[Inference][doc:nodes.eos.inference].** Processes vision, audio and language requests with a configured provider.

For package-supplied cameras, bases, manipulators, grippers, torsos and gimbals, see [hardware adapter contributions][doc:sdk.eos.hardware].

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [API](api.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.3.md)
  - [Unified IsOS release](release.md)
  - [IsOS first use](start.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <specs.md#doc-specs-core>
[doc:design.ei]: <specs/core/ei.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:interfaces]: <api.md>
[doc:isos.first-use]: <start.md>
[doc:node.ei-cognition]: <specs/node/ei/cognition.md>
[doc:node.isos-ui]: <specs/node/isos/ui.md>
[doc:nodes]: <specs.md#doc-specs-nodes>
[doc:nodes.ei]: <specs.md#doc-specs-nodes-ei>
[doc:nodes.ei.bridge]: <specs/node/ei/bridge.md>
[doc:nodes.ei.bridge.command]: <specs/node/ei/bridge/command.md>
[doc:nodes.ei.cognition.context]: <specs/node/ei/cognition/context.md>
[doc:nodes.ei.cognition.model]: <specs/node/ei/cognition/model.md>
[doc:nodes.ei.mission]: <specs/node/ei/mission.md>
[doc:nodes.eos]: <specs.md#doc-specs-nodes-eos>
[doc:nodes.eos.dispatcher]: <specs/node/eos/dispatcher.md>
[doc:nodes.eos.hardware]: <specs/node/eos/hardware.md>
[doc:nodes.eos.inference]: <specs/node/eos/inference.md>
[doc:nodes.eos.interface]: <specs/node/eos/interface.md>
[doc:nodes.eos.pool]: <specs/node/eos/pool.md>
[doc:nodes.eos.skill]: <specs/node/eos/skill.md>
[doc:nodes.isos]: <specs.md#doc-specs-nodes-isos>
[doc:nodes.isos.ui.input]: <specs/node/isos/ui/button.md>
[doc:nodes.isos.ui.monitor]: <specs/node/isos/ui/monitor.md>
[doc:sdk]: <api/node/authoring.md>
[doc:sdk.ei.library]: <specs/core/ei/library.md>
[doc:sdk.eos.hardware]: <specs/core/eos/adapters.md>
[doc:sdk.node.saved-node-instance]: <api/node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:system.overview]: <architecture.md>
[doc:types]: <api.md#doc-api-datatypes>
[doc:versions]: <changelog.md>
<!-- doc-links:end -->
