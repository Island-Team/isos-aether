<a id="eos-hardware"></a>

# Hardware adapter selection and sampling

[中文][doc:design.eos.hardware:zh] · [Hardware resources and command admission][doc:design.eos]

[Hardware contract][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] · [Dispatcher][doc:design.eos.dispatcher]

## Ownership and data flow

IsOS owns saved graph revisions, verified package resources, and Apply. The saved `0.2.1` graph has separate `isos`, `ei`, and `eos` cores and identifies each EOS instance explicitly. EOS reads its owner-local `0.2.1` projection and constructs the declared `eos.hardware.mock.arm@v0.2` adapter once per worker run. Package camera observation uses the registered camera type declared by its verified package. The registered type sets placement, settings, ports, capabilities, and lifecycle; the instance provides identity and values. EOS owns live status and health, and Dispatcher owns command admission and safety.

The Rust hardware layer carries typed camera, base, and manipulator samples and commands. Built-in and package adapters enter through their declared implementation and the same admission boundary. IsOS verifies selected package bytes and resources; EOS validates the adapter, owns its live health, and closes Dispatcher admission before confirming Stop. A package service endpoint is private to the selected run and cannot become a second command route.

## Admission and failure

EOS validates node placement, adapter family, settings, graph references, typed edges, health timing, frame IDs, movement modes, and limits before readiness. A malformed or stale sample degrades only its node. A backend cannot create a second actuator route. Every movement passes through Dispatcher with the active revision, binding, typed payload, deadline, and durable command ID.

Stop closes movement admission, requests stop for admitted actuators, records confirmed or unknown outcomes, then terminates and reaps any selected service child. A lost adapter or child degrades dependent nodes and withholds movement. Physical adapters must enforce their own write-boundary stop and watchdog behavior; mock tests do not replace hardware qualification.

## Backend selection

The current Rust runtime admits the CXX mock hardware adapter, a verified v1 package camera observer, and selected v2 package service devices with Dispatcher mediated commands and run-bound Stop proof. IsOS installs or links an exact `v0.2.x` package, selects its process and camera nodes in graph format `0.2.1`, and verifies the executable, resources, and shared library. EOS reads the applied graph, supervises the package process as its direct child, and runs the declared camera adapter through its private observation route. Package base, manipulator, gripper, and torso commands require a verified v2 service handoff, Dispatcher admission, and physical Stop proof before readiness.

The v2 native worker handles Dispatcher command acknowledgement outside the graph route plan. Once the owner admits a command, the worker invokes only the targeted actuator callback and returns exactly one validated `command_result` to the owner. Graph outputs and observation callbacks cannot use this reserved port; this keeps acknowledgement from becoming a second actuator or graph route.

The registered node type controls placement, capabilities, settings, ports, and lifecycle. The instance supplies identity and selected values. IsOS checks exact package pins and typed edges before Apply; EOS validates adapter settings and health before readiness. Dispatcher admits every actuator command and owns safety and Stop. See the [package observer contract][doc:interfaces.server.eos.package-observer-runtime] for Run, observation, and Stop. Package-specific setup belongs in that package repository.

The current demo graph uses the registered EOS mock arm adapter and [activation contract][doc:interfaces.server.eos.eos-demo-arm-activation]. Its six-joint state is per worker run; Dispatcher admits the skill-generated standard absolute target before any update.

The owner binds a read-only `ArmObserver` instance to the graph's zero-input hardware-layer source path and passes that path to the worker. The owner sampler reads through this instance and publishes a [typed arm observation][doc:interfaces.server.eos.eos-mock-arm-observation] to the independent [hardware status pool][doc:nodes.eos.hardware.hardware-status-pool]. Status reads require no graph return route.

The worker samples at 100 Hz by default and immediately after each admitted movement. The graph may override the 10 ms sample interval and 50 ms freshness timeout through the mock arm’s Advanced settings. Each observation carries the observer path, run fence, monotonic sample time, sequence, graph-ordered joint names, and state. The owner exposes the latest sample through a read-only private route; a stale or invalid sample blocks new movement until a valid sample restores readiness.

## Asynchronous demo execution and monitoring

The EOS worker synchronously records each command reservation in a run-named journal before returning an acceptance receipt. One executor processes accepted commands in order; result lookup uses the event ID to retrieve progress or a terminal result. Repeated event IDs never cause another movement. Stop closes admission and joins the executor; unconfirmed results after worker loss remain uncertain and are not replayed automatically. The arm sampler independently maintains the latest observation and sequence, so multiple readers consume that snapshot without driving sampling. See the [arm control contract][doc:interfaces.server.eos.eos-demo-arm-activation] for fields.

<a id="reader-preflight-design"></a>

## Reader preflight design

EOS advertises the graph version, registered node types, and features accepted by each selected binary. IsOS uses those exact observations to decide whether a saved deployment can run. The profile tool, runtime, and config server derive built-in type IDs from the same registry. Package-contributed types enter only through verified sidecars passed to setup; a binary probe does not claim that a package is installed.

For Validate and Apply, IsOS fixes the saved graph revision, verifies package pins and selected binaries, derives required features from graph nodes and edges, and invokes each binary directly. It checks exact identity, type IDs, and required features before owner rendering or process changes. Run and Restart check the immutable generation and selected binary hashes again. Apply selects a new generation.

The owner waits at most two seconds for a complete native-worker Stop proof, bounded to 512 bytes. It assembles fragmented reads and distinguishes a negative proof from an unavailable, malformed, oversized, or timed-out response. Child exit or termination alone cannot replace successful proof.

**Typed package commands:** Build projects Protobuf types into the existing SDK descriptor registry. Apply resolves selected control aliases through actual Dispatcher parts and freezes their package/type bindings. Run verifies the owner feature and resolves the same immutable inputs before worker startup. Runtime copies the declared JSON into the existing admitted adapter callback and combines fixed descriptions with observation eligibility. Core supplies generic resolution; the snapshot node owns projection and EI owns task bookkeeping. See the [owning command contract][doc:sdk.eos.hardware.protobuf-commands].

**Declared status sampling:** For a service-backed native v2 actuator with an IsOS `1.1` command input, owner startup enables periodic observation when at least one declared in-process observation output is the direct source of a matching status pool. The cadence comes from the node's applied `observation.max_rate_hz`, capped at 1000 Hz. A pool whose source is only an ingest writer does not satisfy this startup condition. Bind the status pool directly to the declared hardware output when using this sampling path; health readiness alone does not prove that a downstream snapshot has samples. Validate an advancing source cursor after Run.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware resources and command admission][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EOS hardware adapters](adapters.md)
  - [Command admission and dispatch](dispatcher.md)
  - [Gateway transport and request isolation](gateway.md)
  - [Hardware worker readiness and shutdown](hardware-runtime.md)
  - [EOS direct-call node library](library.md)
  - [Hardware node discovery and construction](node-host.md)
  - [EOS node and skill SDK](node-sdk.md)
  - [EOS pool resources and export nodes](pool-sdk.md)
  - [Observation storage, leases and freshness](pools.md)
  - [Inference requests and cancellation](providers.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.dispatcher]: <dispatcher.md>
[doc:design.eos.hardware:zh]: <../../../../docs_cn/specs/core/eos/hardware_cn.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:interfaces.server.eos.package-observer-runtime]: <../../../api/server/eos.md#doc-interfaces-server-eos-package-observer-runtime>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../node/eos/hardware/mock.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.hardware.hardware-status-pool]: <../../node/eos/hardware/status.md#doc-nodes-eos-hardware-hardware-status-pool>
[doc:project]: <../../../../README.md>
[doc:sdk.eos.hardware.protobuf-commands]: <adapters.md#doc-sdk-eos-hardware-protobuf-commands>
<!-- doc-links:end -->
