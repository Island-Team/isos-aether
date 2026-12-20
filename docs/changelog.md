# Repository changelog

[中文][doc:versions:zh] | [System architecture][doc:system.overview] > Repository changelog

The changelog records dated repository changes and links each change to the guide that owns its deployment or compatibility details. Start with the current version identities when comparing a checkout with an installed release.

<a id="version-identities"></a><a id="doc-versions-current-version-identities"></a>

## Current version identities

See the [root README][doc:versions.current-version-identities] for current version and compatibility information.

The build-bundled [`contract/version-support.toml`](../contract/version-support.toml) records selected identities and is checked against the build. Runtime readers and verified package requirements add exact type/capability checks. [Contributing][doc:contributing.version-and-contract-changes] owns when to change a version; [SDK][doc:sdk.compatibility] owns author requirements and migration usage; [server][doc:interfaces.servers.versions-and-compatibility] owns integration checks. Version history does not authorize a package or runtime route.

## 2026-12-21

**Unified graph pool.** Workspace starter and saved development graph files share `data/graph-pool/`. The manager selects a separate pool from the active home in other installation modes. Legacy pools migrate without changing graph or layout revisions and reject conflicting filenames. See [configuration and local files][doc:start.cli.configuration].

**Private node settings.** The [private settings profile contract][doc:sdk.node.private-settings] provides local scalar settings through a stable graph profile name, shared SDK validation and a generic manager/Workbench editor. EI model inference nodes declare their private fields and resolve effective settings at startup. Previously saved model credential bindings retain compatibility; new demos use the shared profile contract.

## 2026-12-13

**System 2 migration.** The [MuJoCo graph][doc:design.isos.robot] separates observation, context assembly, inference, history, speech and command execution. Replace saved session graphs using the [graph pool guide][doc:start.graph-pool]. Move prompt configuration to `prompt.md`. Clients now use the [text endpoint][doc:interfaces.server.isos.text-input] and independent Monitor chat endpoints. The editor displays subscription, publication, action and service ports.

**EOS inference.** Removed the EOS language node and its dedicated payloads. EOS continues to host vision and audio service nodes. Use [EI model nodes][doc:nodes.ei.cognition.model] for vision-language inference.

## 2026-12-12

**Foundation contract cutover.** EI and EOS C++ scaffolds can generate package payloads from plain Protobuf and discover their exports from graph ports. Reviewed package locks pin the payloads and public port profiles. The command graph uses the event-ID payloads, and EI Build exports operator schemas from its typed models. See [package authoring][doc:sdk.package.scaffolds] and the [release catalog][doc:sdk.package.package-release-contract].

## 2026-12-11

The next product candidate is `0.2.2`, one patch after the published `v0.2.1` source beta. Saved graph format `0.2.2` declares one robot and retains instance-qualified EOS node paths. Package and wire contracts have independent version histories. Guided package authoring moves to TOML v1, and editable configuration uses the selected data root. See [package authoring][doc:sdk.package.scaffolds] and [configuration][doc:start.cli.configuration].

**Unified registry qualification.** The Linux x86_64 source build and the installed `0.2.2` candidate produced identical catalog references and contributions from the same TOML and Protobuf fixture. Both archives passed `pkg verify`. Source and installed Mock UI runs and the installed external EI Python run reached confirmed Stop. Installed qualification hid the checkout and used loopback only. The installed Rust SDK passed offline authoring with an initially empty Cargo home.

Rust crates now live in `crates/` under `island-` (shared platform), `isos-` (manager), and `eos-` (hardware owner) names. Update Cargo package selectors and Rust SDK imports to the names in the [source map][doc:system.overview]. Use the executable names documented in [first use][doc:isos.first-use].

**Client contract cutover.** The Web client and TUI use the current contract in each client model family. Older source snapshots are retired. The retired projections are removed and their schema IDs are reserved against reuse. The Web client reads unified preferences and server-saved graph layout. Preferences or geometry saved only by older browsers fall back to the current defaults.

## 2026-12-10

**Documentation conventions v2.0.3.** Put the overview and key takeaway directly under the title. Consolidate the API, runtime, and first-use overviews, and link to module details from the prose. See the [writing conventions][doc:conventions.documentation-structure-and-writing].

EI Agent runs through the IsOS saved graph, Check, Apply and Run, with nodes hosted by the EI owner. Remove the standalone Agent composition and StageRuntime; standalone `ei --mode live` no longer starts a northbound pipeline. Retain reusable Mission, memory and operation algorithms as explicit libraries without automatic startup. Task failure and recovery policy remains owned by the current node interface. See [runtime supervision][doc:design.ei.runtime.runtime] and [EI first use][doc:ei.first-use].

## 2026-12-09

The IsOS API and bundled workbench share loopback port `17000` by default. Standalone EI listens on `17001` and its live profile expects an external EOS gRPC endpoint on `17002`. Existing explicit port overrides remain supported. See [default ports][doc:isos.cli.default-ports].

The default `demo` graph runs without EOS instances or a simulator. Existing saved deployments retain their graph selection. Source setup can run without a `.env` file; optional variables and selected TOML files override the shipped defaults. See [first use][doc:isos.first-use].

## 2026-12-08

Robot task mode retains one user goal across observation–action turns: one command per model turn, then a matching receipt and newer snapshot feed the next decision. Bounded waiting, clarification and model completion are supported; compound goals no longer require separate user submissions. Physical effects and overall goal success remain unverified by default, with explicit effect verification retained. Payload validation, Dispatcher admission, unknown-outcome fencing, no replay and terminal Stop remain in force. See [current graph][doc:design.isos.robot].

Shared EOS action, body and world payload schemas are generated from typed Proto fields and structured constraints. The 40 embedded handwritten JSON Schema strings are removed; canonical schema identities and validation rules are unchanged. Generated payload JSON and its manifest are removed from Git and prepared explicitly during Build; installed bundles retain them. Missing or changed generated resources prevent source packaging, including `--no-build` installation. Generated artifact bytes and the aggregate contract digest change, so EI and EOS must use matching builds. See [shared contract validation][doc:contracts.unified-contract-validation].

The [Proto payload lifecycle][doc:sdk.node.protobuf] distinguishes Build, configuration and Check, Apply, Run and Runtime. Schema generation occurs during Build; initialization loads fixed descriptors and each call supplies validated JSON data. [EOS first use][doc:eos.first-use] describes updating the selected package and deployment.

## 2026-12-07

Private source registration records the verified package UUID with the checkout. An explicit move compares the previous path before replacing the binding, and Sync rejects a registered checkout that builds a different lineage. See [package operations][doc:packages].

IsOS can scaffold Rust, Python, and C++ packages and generate Rust, Python, and C++ type bindings for closed JSON records with nested records and homogeneous arrays. The CLI and Web install exact signed Center releases with source-bound approval. Saved graphs can bind the verified package closure and restore packages from its selected Center. A product-mode mock deployment test exercises Check, Apply, Run, and confirmed Stop. See package operations, the [package SDK][doc:sdk.package], and [graph requirements][doc:sdk.node.requirements].

## 2026-12-06

IsOS validates package configuration in the Web editor and supports explicit checks in Web and CLI. Graph Apply verifies the selected configuration, and Run verifies the admitted inputs. The package CLI can scaffold a Rust worker, build an archive, and register a private checkout. Home can discover releases through the official Center, and the CLI can inspect verified index snapshots from configured sources. See package operations and package contracts.

## 2026-12-04

IsOS reports live EI and EOS setup and runtime launch status in the Graph header. Setup identity loads independently of deployment readiness, which refreshes when the saved configuration changes or the operator requests a reload. The workbench combines browser and core logs, remembers floating panel geometry per robot, and reserves one line for severity-colored notices. See the [Web workbench][doc:design.isos.ui.webui] and [log design][doc:design.isos.logger].

Built-in and external nodes can emit attributed diagnostics through their owner SDKs. Owners report lifecycle and health transitions, and recover eligible work within their delivery and Stop limits. The EI command bridge translates bounded model targets into typed EOS commands from measured state. EOS keeps final admission authority. See node authoring and the [command bridge][doc:nodes.ei.bridge.command].

## 2026-12-03

IsOS admits one EOS instance per deployment. Multi-EOS placement and wiring are reserved in the deployment topology. EOS package ports can reference exact datatypes from verified dependencies, and the workbench suggests `arm-0`, `arm-1`, and subsequent IDs for manipulator nodes. See [IsOS runtime][doc:design.isos.runtime], [datatype registration][doc:sdk.node.unified-datatype-registration], and the graph editor.

The SDK node overview now links to focused declaration, datatype, registry, and saved-instance references. See the node overview and [first-use guide][doc:isos.first-deployment].

**Card inputs:** The node card shows a small set of settings inferred from the node type's own declarations: settings with a `selector` fill the primary slot and allowlisted `string`/`endpoint` settings fill the environment slot, at most three each, in declaration order. The card and the inspector edit the same graph draft, so an edit in either place is reflected in the other. No contract, Rust or Python change. Verification: UI typecheck, the new card-field tests, the existing card tests and the local bundle build.

## 2026-12-01

Bare `isos` starts the manager and opens the Web workbench. The manager starts the EI and EOS setup services automatically. Use `isos status` to inspect the deployment and `isos status --json` in scripts. Named graph commands check and apply saved revisions, and `isos deployment start` starts an applied graph without keeping the terminal attached. First deployment

## 2026-11-30

**Application settings:** The Web client keeps theme, accent, interface language, default page and last page in one `isosui:preferences:v1` record behind a Settings page, so a first launch opens the node graph (2D) and later launches follow the stored choice. The page also reports the TUI entry as under development while `isos tui` stays available. Legacy `island-theme` and `island-accent` keys migrate on first read. Verification: UI typecheck, the new preference and settings tests, and the local, hosted and TUI builds in `ui/`.

## 2026-11-27

**Shared foundation:** `isos-foundation` owns common time, diagnostics, bounded I/O and CPU transport primitives, with a native Python binding. The clock-alignment library preserves domain/epoch identities and remains separate from simulator runtime wiring. `isos-infra` is reserved for ML infrastructure; EOS directory moves are a separate refactor. Source version remains `0.2.3`; see the [foundation interface][doc:sdk.foundation].

## 2026-11-26

**Documentation conventions 2.0.2:** Put every JSON example array on one line. See the writing conventions.

**Documentation conventions 2.0.1:** Clarified prose, diagrams, copyable examples, semantic notes, lists, small tables and troubleshooting tips. Applied the guidance across bilingual reader guides; see writing conventions.

**Source development and package graphs:** Graphs can select `source` from an explicitly registered local directory, including uncommitted files. Package manifest `0.2.3` adds complete graph contributions and exact dependencies; installation resolves the closure and requests approval with download and disk estimates. See [package operations][doc:packages.profiles].

**Released graph baseline:** The public `v0.2.1` product tag records saved graph `0.2.0` in `config/version-support.toml`. This change advances that saved contract to `0.2.1`; the current source/product remains `0.2.3`. Earlier `0.3.0`/`0.3.1` entries below describe development history, not the released graph baseline. Owner-local profile `0.2.1` is a separate, nested representation; equal version text does not make it the saved flat graph format.

**Graph requirements and launch profiles:** Saved graph `0.2.1` records the IsOS compatibility range and a generated exact-package summary. Isolated launch profiles select one version per package ID over a shared side-by-side store. Graph installation and protected exact-version uninstall are available through the package CLI; [SDK requirements][doc:sdk.node.requirements] define saved fields and migration. Source/product `0.2.3`, owner-local projections and wire versions remain independent.

## 2026-11-24

**Graph layout files:** The Web editor saves node coordinates and port mirroring beside each graph in web-ui-&lt;name&gt;.json, restores them across browsers, and rejects stale layout writes independently of executable graph revisions. The bundled demo includes a complete layout. See the [layout API][doc:interfaces.server.isos.get-apiisosv1graph-poolnamelayout].

**Retired adapter header:** Removed the unused root include/aether/adapter_v1.h header from the earlier EOS adapter loader. Current native plugin interfaces remain under [contract/node][doc:sdk.native].

## 2026-11-23

<a id="2026-11-23-temporary-ci-removal"></a>

**Temporary CI removal:** Automatic push/PR formatting and contract CI is removed for now. Run the documented checks locally; the manually triggered release workflow remains available. See [development checks][doc:contributing.verify-the-changed-boundary].

<a id="2026-11-23-dispatcher-graph-command-path"></a>

**Dispatcher graph command path:** The robot demo now connects EOS ingress `command` to Dispatcher `request`; ingress only forwards the cross-core command envelope. Dispatcher admits the selected hardware command and publishes its own actual `receipt` to EI. The editor retains these static ports alongside the hardware-derived part ports, and binding edits preserve the request edge. Existing API-only and typed-part graphs retain their optional request input. See [node contracts][doc:nodes.eos.dispatcher] and verification. No simulator package is published by this change.

<a id="2026-11-23-explicit-inference-and-pool-ingest-graph"></a>

**Explicit inference and pool-ingest graph:** The canonical robot demo now shows context → llama-specific inference → EI command translation → typed EI/EOS ingress → SDK Dispatcher admission. Text ports share `text_message@v0.1`; images keep a separate image port. Seven existing ingest writers make hardware-to-pool publication explicit, retaining exact producer types and clocks. The default graph has 25 nodes; changing robot hardware does not require a new inference or translation node. The SDK adds an owner-granted, deferred Dispatcher capability whose receipt records the actual admission outcome. See the current graph and verification. These source changes do not publish the simulator candidate.

<a id="2026-11-23-canonical-robot-demo-migration"></a>

**Canonical robot demo migration:** At this point in the release history the default graph and first-use entry points switched to a simulator-backed robot-control graph. Existing saved deployments retained their graph selections.

<a id="2026-11-23-configurable-full-resolution-robot-camera-paths"></a>

**Configurable full-resolution robot camera paths:** MuJoCo camera nodes default to adjustable 1280×720; the robot graph keeps all agent vision pools, selects one for model inference and exposes only the independent free camera to Vision. EI reads bounded JPEGs through the existing fenced binary media lane, with separate configurable direct-inference budgets. The generic node inspector exposes resource/pool/hardware limits, default/override provenance, contract ceilings and complete editable configuration. See [composition][doc:design.isos.robot] and verification. Camera movement controls remain a target; the 0.2.8 candidate remains unpublished.

## 2026-11-22

<a id="2026-11-22-compact-robot-model-control-graph"></a>

**Compact robot model-control graph:** The source now provides heterogeneous combined EOS status snapshots and image exports, a generic bounded EI observe/infer/control session, and run-fenced operator text with explicit Start/Stop. Direct and Thinking modes share the existing inference setting; command receipts enter the changing context suffix. The Vision page has a borderless fixed canvas, single-view fit, drag/resize, Fill window and Fullscreen. The MuJoCo 0.2.8 candidate migrates to current node/package interfaces and discovers supported full-body RoboCasa parts. Stop retains package services until the corresponding EOS owner proves stopping. See the [design][doc:design.isos.robot], Vision target and verification. Spectator controls and debug CLI are documented targets. This is a source change and qualified local candidate, not a package publication.

<a id="2026-11-22--isos-node-sdk-unreleased"></a>

**IsOS node SDK (unreleased):** IsOS and EOS now share owner-neutral Rust declaration, validation and local-host infrastructure. Typed IsOS button and Vision leaves preserve their public catalog and qualified routes. The IsOS facade adds a bounded external worker with run fencing, settings, validated input/read and retryable Stop. The 15-node SDK demo adds an independent package node to the existing 14-node mock demo; the default demo remains package-free. See [authoring][doc:sdk.isos] and verification. This source change does not publish a package or add generic graph transport.

<a id="2026-11-22--current-source-alignment-unreleased"></a>

**Current source alignment (unreleased):** Development scripts honor current owner paths and custom Cargo targets; removed sandbox/safety default links no longer break installation. The default repository demo uses built-in mock control and EI cognition/Mission nodes; package camera examples remain separate. IsOS preserves canonical EI forwarder sources through EOS projections and distinguishes domain version settings from package pins. Server route references and the bilingual SDK reading path are aligned; superseded direct-only fragments are consolidated. Human-readable operational logs are primary at INFO and above, JSONL remains the debugging companion, and persisted UI diagnostics share the selected root data tree. See verification and the [log contract][doc:interfaces.server.isos.local-core-log-contract].

<a id="2026-11-22-ei-graph-publication-infrastructure"></a>

**EI graph publication infrastructure:** Executable EI SDK definitions now advertise `publication_router_v1` for compatible local event connections without node-pair route registration. Outputs broadcast isolated values to every consumer; each input merges publishers into one bounded FIFO. User-configurable execution settings control queue count/bytes, publication deadlines, task limits and Stop timeouts. Graph-bound inputs preserve FIFO even through the older input API; generation fences interrupt blocked admissions. Existing payload IDs and graph formats are unchanged. Shared admission fixtures let a future Rust EOS implementation reuse the contract; current EOS and external workers retain their existing routing. See [publication multiplicity][doc:sdk.node.publication-multiplicity] and [execution settings][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. This is a source change, not a package release.

<a id="2026-11-22-eos-node-sdk-and-source-ownership"></a>

**EOS node SDK and source ownership:** EOS source now follows `eos/node/<layer>/<group>/<node>.rs`, with generic authoring under `eos/lib/node/` and owner/profile/broker services under `eos/core/`. The single-file Rust SDK derives settings/payload schemas, ports and runtime factories, supports trusted compiled discovery and native software export, and generates compatible synchronous software routes. Existing node, datatype, graph, ABI and executable identities remain stable. Pool storage, grants, history/media limits and Stop accounting retain their existing owner. See [authoring][doc:sdk.eos], [runtime][doc:design.eos.sdk] and verification. Generic software hosts reject unsupported pool dependencies and startup publication; direct-only handlers remain gated. This is a source change, not a published package release.

<a id="2026-11-22-ei-single-file-node-sdk"></a>

**EI single-file node SDK:** Shipped node declarations and their specific behavior now follow `ei/node/<layer>/<group>/<node>.py`, with node-prefixed helpers and group/layer reuse files. Context adapters, inference state and semantic translation are colocated with their nodes; reusable clients, builders, scheduling and owner services remain in Core. SDK examples are complete Markdown code blocks in `ei/examples/{README.md,README_cn.md}`. This source relocation preserves type IDs, wire schemas and protocols.

## 2026-11-21

<a id="2026-11-21-mission-layer-and-one-demo-graph"></a>

**Mission layer and one demo graph:** EI now separates model/context Cognition, task/planning/memory Mission, and observation/exchange Bridge. Public Mission queue, planner and direct-memory IDs move to `ei.mission.*`; activation forwarding moves to `ei.bridge.output.forwarder@v0.2`. Old IDs have no aliases. Migrate node paths, selected types and input references together. The context/inference/translation chain and idle implemented Mission queue now live in `config/graph-pool/demo.nodes.json`; the separate EI context example is removed. Automatic Mission execution and EOS/MuJoCo proposal delivery remain unimplemented. Source `0.2.3` and graph `0.3.1` are unchanged. See the [node migration](changelog.md#ei-node-migration).

<a id="2026-11-21-ei-part-context-and-semantic-proposals"></a>

**EI part context and semantic proposals:** Source change, not a published release. Removed public perception-admission, intent-context, arm-state and old context-builder graph types. New reusable part context, explicit context compiler and semantic-action translator use the uniform built-in lifecycle and root `@v0.1` text/status/section/action contracts. Starter activation now connects input directly to forwarder. Local single/many routes validate exact payload, carrier and protocol and reject cycles. Stop closes both explicit node-input and activation admission even when quiescence remains unconfirmed.

<a id="2026-11-21-shared-cpu-owner-transport"></a>

**shared CPU owner transport:** Centralized built-in payload schemas, EI operator model checks, UI client types and CPU transport definitions under root `contract/`. Added pinned manifest validation, shared fixtures and conflict rejection. CPU bridge session metadata is now version 2 with a mandatory matching global contract digest; AIB1 framing remains version 1. EI and EOS require coordinated rebuilds. GPU/CUDA remains future work.

<a id="2026-11-21-ei-cognition-and-bridge-ownership"></a>

**EI Cognition and Bridge ownership:** EI now has two domain layers, Cognition and Bridge, with System runtime support. Existing observation, planner, Mission, context, memory, recall and coordination algorithms are preserved under these owners. EOS clients move to `ei/core/bridge/eos`, operator handlers and wire models to `ei/core/bridge/operator`, and perception to `ei/core/bridge/observations`. Registered built-ins and saved graph references migrate consistently; removed IO/Evidence/Governance identities are rejected rather than aliased. Source `0.2.3`, graph `0.3.1` and EOS contracts remain unchanged.

<a id="2026-11-21-binary-image-pool-execution"></a>

**binary image pool execution:** Added opt-in `isos_node_v3` for EOS camera/software image plugins, with raw image bytes separated from bounded metadata. Native consumers use independent bounded callback lanes, latest/newer pool resources and private copies; released copy allocations can be reused within existing grants. Legacy v1/v2 and JSON snapshots remain compatible, with conversion paid at their boundary. Apply rejects unsupported binary history, direct processing edges and movement authority. Source-epoch fencing rejects results after source failure/restart; Stop discards late output and keeps live callback code loaded until it returns.

<a id="2026-11-21-generic-pool-writer"></a>

**generic pool writer:** Added `eos.pool.ingest.writer@v0.2`: one graph source determines its exact data contract, with no hardware settings. Status resources accept registered observation/state types while legacy arm readers retain their exact contracts. EOS executes ingestion in its Rust host; the graph card creates bounded destination pool declarations and preserves existing retention settings. Source receive age, source-loss invalidation and Stop fencing extend through writer chains.

<a id="2026-11-21-ei-cognition-and-execution-cleanup"></a>

**EI cognition and execution cleanup:** EI removes its safety gate, physical watchdog, emergency latch/reset, rate policy, safety sentinel and safety CLI. Planner, coordinator and operator invocations use the shared execution interface for mission scope, capability visibility and durable operation bookkeeping; Link retains wire-contract validation and EOS result reconciliation. Backend health and Mission progress monitoring remain. EOS source, interfaces and safety behavior are unchanged.

<a id="2026-11-21-independent-hardware-part-nodes"></a>

**independent hardware part nodes:** Added `eos.dispatcher.parts.part@v0.2`, one hardware binding per node, backed by the existing Rust Dispatcher admission module. New starter graphs use an individual Arm part; existing multi-part nodes remain supported. Node cards expose binding, input mode, and per-joint direction controls using the same saved draft as the inspector. Binding edits preserve unchanged edge priority and rate settings. Ownership, selected EOS scope, command typing, and scoped Stop remain enforced.

## 2026-11-20

<a id="2026-11-20-versioned-node-configuration-extensions"></a>

**versioned node configuration extensions:** Registered types now admit bounded, versioned node extensions, initially text/multiline editor metadata and Unicode string-length constraints. IsOS, EI, EOS, and the Web editor share acceptance/rejection vectors; defaults and instance overrides are validated, unsupported required extensions reject, and opaque optional presentation metadata is preserved. Extension-bearing packages require manifest schema `0.2.2`, so older managers reject them before ignoring extension fields, and explicitly require owner capability `node-extensions-v1`; existing exact pins and declarations without extensions retain their behavior. Graph `0.3.1`, source `0.2.3`, and native ABIs remain unchanged. See [node extensions][doc:sdk.node.versioned-node-extensions].

<a id="2026-11-20-documentation-system-consolidation"></a>

**documentation system consolidation:** Consolidated system architecture, package operations and three first-use guides. The main SDK now introduces the complete package-author journey and links exact package, node, ABI and per-core interfaces. Server integration has one overview and three modules. Shared payloads live under API types; the node catalog contains repository-supplied built-in nodes only. Detailed runtime mechanisms remain under core. English/Chinese paths, source links, fixtures and navigation move together. This is a documentation change with no product or wire version bump.

## 2026-11-19

<a id="2026-11-19-graph-inference-and-bounded-resource-pools"></a>

**graph inference and bounded resource pools:** Source changes `78601af05` and `9e6e1da0a` introduced graph inference nodes and unified EOS resource pools with bounded node access. Registration, direct-library support and executable routing remain distinct; pool exports and inference retain their declared availability and limits. Existing package pins are not implicitly upgraded. See current [built-in EOS nodes][doc:nodes.eos] and [resource SDK][doc:sdk.eos.pools].

<a id="2026-11-19-standard-mock-arm-control"></a>

**standard mock-arm control:** The mock arm now accepts the shared `joint_position_command@v0.2` on `command`, through the unified parts Dispatcher. The demo skill emits named absolute targets. The former mock delta payload, delta port, and dedicated delta Dispatcher registration were removed; saved callers must migrate to the standard contract. The public demo graph and node port examples follow this interface. The mock performs instantaneous position assignment and rejects unsupported speed-limit settings.

<a id="doc-versions-retired-dispatcher-docs"></a><a id="retired-dispatcher-docs"></a><a id="2026-11-19-remove-redundant-eos-arm-return-nodes"></a>

**remove redundant EOS arm return nodes:** Removed the legacy IsOS arm-monitor graph node, arm Dispatcher monitor, isolated command binding, mock `arm_output`, demo status skill, arm-status egress, and their unused binding descriptor and runtime handlers. Hardware and Dispatcher retain command validation; the observer and status pool own current read-only status. `dispatcher/arm.md` was deleted. The mixed example now reads the status pool without a return chain. Saved graphs using the removed types must migrate; the explicitly labeled 0.3.0 conversion fixture remains historical test input.

<a id="2026-11-19-retired-dispatcher-node-documentation"></a>

**retired Dispatcher node documentation:** Older `isos.eos_dispatcher.primitive_base@v0.2`, `primitive_manipulator@v0.2`, and `control@v0.2` designs used separate primitive bindings and implicit shared admission. The former `eos.dispatcher.arm.delta@v0.2` carried only the mock-arm delta. Their historical documentation has been removed from the current node catalog, along with historical `isos.eos_*` hardware design sections. Git history retains the original material.

## 2026-11-18

<a id="2026-11-18-robot-bound-saved-graph-031"></a>

**robot-bound saved graph `0.3.1`:** Source change `a2829f3f7` migrated the starter and graph pool to multi-EOS saved format. The graph declares `robots` and `eos_instances`; EOS node paths gain an instance segment. Explicit conversion rewrites references and selected legacy Dispatcher bindings while preserving exact package pins. Owner-local profile `0.2.1` remains a separate identity. See graph migration and the IsOS conversion endpoint.

## 2026-11-11

<a id="2026-11-11-source-version-023-and-custom-node-registry"></a>

**source version `0.2.3` and custom node registry:** Source change `3ec3e9191` set workspace version `0.2.3` and added the custom node registry/owner execution boundary. Verified package contributions, explicit implementations and owner route claims govern extension admission. Subsequent changes extend this source line without making all descriptors executable or promising a stable general SDK across source versions. The current product qualification process remains in the release guide.

## Earlier releases

<a id="isosui-delivery"></a>

**IsosUI delivery:** Delivered graph editing, typed control/result follow-up, current-run logs and shared Web/TUI clients. Current interaction and limitations are defined in the client guide.

<a id="v021-source-beta-candidate"></a>

**v0.2.1 source beta candidate:** The 2026-11-10 candidate note proposed a source-only beta at source version `0.2.1`, graph format `0.2.0`, and no prebuilt installer. It required checks on the exact public snapshot and made no claim that they had passed. At that point, a stable third-party node SDK and cross-platform support were outside the candidate scope. See the current [release guide][doc:release] and [interfaces][doc:sdk] for supported behavior.

<a id="ei-node-migration"></a>

**EI node migration:** `ei.cognition.perception.admission@v0.2`, `ei.cognition.intent.context@v0.2`, `ei.cognition.state.arm_status@v0.2` and `ei.cognition.context.builder@v0.2` are removed from the public catalog. New context graphs use `ei.cognition.context.part@v0.2` and `ei.cognition.context.compiler@v0.2`; the activation demo connects input directly to forwarder. Removed IDs have no aliases. Rewrite the graph, validate and Apply a new revision.

The former `ei.cognition.missions.queue@v0.2`, `ei.cognition.decision.planner@v0.2`, and `ei.cognition.memory.{recall,remember}@v0.2` identities move to `ei.mission.queue.priority@v0.2`, `ei.mission.decision.planner@v0.2`, and `ei.mission.memory.{recall,remember}@v0.2`. Activation forwarding moves from `ei.cognition.intent.forwarder@v0.2` to `ei.bridge.output.forwarder@v0.2`. Migrate node paths and input references with the selected types; old IDs are rejected without aliases.

<!-- doc-links:start -->
[doc:contracts.unified-contract-validation]: <api/type/descriptors.md#doc-contracts-unified-contract-validation>
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:contributing.version-and-contract-changes]: <contributing.md#doc-contributing-version-and-contract-changes>
[doc:conventions.documentation-structure-and-writing]: <conventions.v2.0.3.md#doc-conventions-documentation-structure-and-writing>
[doc:design.ei.runtime.runtime]: <specs/core/ei/supervision.md>
[doc:design.eos.sdk]: <specs/core/eos/node-host.md>
[doc:design.isos.logger]: <specs/core/isos/logs.md>
[doc:design.isos.robot]: <specs/core/isos/robot.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment.md>
[doc:design.isos.ui.webui]: <specs/core/isos/workbench.md>
[doc:ei.first-use]: <start/ei.md>
[doc:eos.first-use]: <start/eos.md>
[doc:interfaces.server.isos.get-apiisosv1graph-poolnamelayout]: <api/server/isos.md#doc-interfaces-server-isos-get-apiisosv1graph-poolnamelayout>
[doc:interfaces.server.isos.local-core-log-contract]: <api/server/isos.md#doc-interfaces-server-isos-local-core-log-contract>
[doc:interfaces.server.isos.text-input]: <api/server/isos.md#doc-interfaces-server-isos-text-input>
[doc:interfaces.servers.versions-and-compatibility]: <api.md#doc-interfaces-servers-versions-and-compatibility>
[doc:isos.cli.default-ports]: <start/configuration.md#doc-isos-cli-default-ports>
[doc:isos.first-deployment]: <start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <start.md>
[doc:nodes.ei.bridge.command]: <specs/node/ei/mission/command.md>
[doc:nodes.ei.cognition.model]: <specs/node/ei/cognition/model.md>
[doc:nodes.eos]: <architecture.md#doc-specs-nodes-eos>
[doc:nodes.eos.dispatcher]: <specs/node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:packages]: <start/packages.md>
[doc:packages.profiles]: <start/packages.md#doc-packages-profiles>
[doc:release]: <release.md>
[doc:sdk]: <api/node/authoring.md>
[doc:sdk.compatibility]: <api/node/authoring.md#doc-sdk-compatibility>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos]: <specs/core/eos/node-sdk.md>
[doc:sdk.eos.pools]: <specs/core/eos/pool-sdk.md>
[doc:sdk.foundation]: <api/node/foundation.md>
[doc:sdk.isos]: <specs/core/isos/node-sdk.md>
[doc:sdk.native]: <api/node/native.md>
[doc:sdk.node.private-settings]: <api/node/declaration.md#doc-sdk-node-private-settings>
[doc:sdk.node.protobuf]: <api/node/protobuf.md>
[doc:sdk.node.publication-multiplicity]: <api/node/data-and-connections.md#doc-sdk-node-publication-multiplicity>
[doc:sdk.node.requirements]: <api/node/saved-instances.md#doc-sdk-node-requirements>
[doc:sdk.node.unified-datatype-registration]: <api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.node.versioned-node-extensions]: <api/node/declaration.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package]: <api.md#doc-api-packages>
[doc:sdk.package.package-release-contract]: <api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.scaffolds]: <api/package/scaffolds.md>
[doc:start.cli.configuration]: <start/configuration.md>
[doc:start.graph-pool]: <../data/graph-pool/README.md>
[doc:system.overview]: <architecture.md>
[doc:versions.current-version-identities]: <../README.md#doc-versions-current-version-identities>
[doc:versions:zh]: <../docs_cn/changelog_cn.md>
<!-- doc-links:end -->
