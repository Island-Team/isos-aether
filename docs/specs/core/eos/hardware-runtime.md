<a id="eos-runtime"></a>

# Hardware worker readiness and shutdown

## Process and worker lifetime

The process owns admission, command history, node health, and shutdown for its mock nodes. The unified profile supplies identity, location, capabilities, limits, and adapter selection. The dispatcher is the sole command route; the socket handler does not call adapters directly. An invalid profile, unsupported adapter, incomplete admission, unavailable journal, or socket bind error fails startup without a READY announcement. A signal or shutdown request stops admitted actuators and removes the socket.

`aether-runtime` is the private Rust worker started by the persistent EOS owner. It accepts one validated node profile, constructs only selected adapters, opens a durable command journal, and binds its owner-only control socket after readiness checks. Dispatcher remains the sole command route.

Local foundation invocation fields are documented in the [SDK][doc:interfaces.server.eos.startup-and-local-control-fields].

<a id="verified-package-handoff"></a>

**Verified package handoff:** The saved graph selects a verified release by exact package pin and stable resource identities. IsOS verifies selected content before Apply and again before Run or Restart. IsOS supervises v2 package services as direct children; EOS receives node-bound private service handoffs and reports their readiness and Stop. EOS continues to supervise workers selected through the legacy process handoff. See [service supervision][doc:design.isos.runtime].

For the older package-contributed topology, a node type must match its `isos.eos_process.<name>@v0.2` placement and exact package pin. Hardware nodes refer to the selected adapter package through their own settings. See the [IsOS release contract][doc:sdk.package.package-release-contract] and [verification contract][doc:sdk.package.verified-package-admission].

<a id="doc-design-eos-runtime-eos-runtime-foundation"></a><a id="eos-runtime-foundation"></a>

**EOS runtime foundation:** This page explains Rust process supervision, readiness and shutdown. The [EOS server contract][doc:interfaces.server.eos] owns invocation, control and gRPC fields; the routine-shutdown design below labels remaining work.

<a id="boundaries-and-failure-rules"></a>

**Boundaries and failure rules:**

**Authority:** A node type owns schema and placement. A node instance owns identity and settings. Typed graph edges declare data flow; the dispatcher alone admits actuator commands and writes durable results.

**Supervision:** IsOS starts EOS, which starts its selected verified workers and waits for their private readiness proof before reporting EOS readiness. If a required worker fails, EOS stops; IsOS can restart the EOS component according to its bounded policy.

**Recovery:** EOS acquires the journal before binding its control socket. On restart it may unlink a stale socket only when the path is a Unix socket and no live peer accepts a connection. An uncertain released command is never automatically replayed.

**Stop:** EOS sends stop to all admitted actuators on graceful shutdown. A measured physical controller stop bound remains necessary before hardware deployment.

**Transport:** The HTTP bridge and read-only config server bind loopback. The bridge has no adapter access; it forwards bounded requests to EOS.

<a id="rust-eos-services"></a>

**Rust EOS services:** The persistent EOS owner supervises its runtime worker. IsOS supplies a verified graph projection and selected package handoffs; EOS constructs declared adapters, admits commands through Dispatcher, and reports health and Stop for the active run.

Invocation and private control fields are defined in the [SDK][doc:interfaces.server.eos.runtime-service-invocation].

**Node diagnostics and recovery.** On a successful Run the owner records admission for each selected node. A confirmed Stop records retirement. The native worker records start, callback and health transitions, and Stop for hosted SDK nodes, pool implementations, inference workers and native package nodes. The mock worker records arm and observer lifecycle and arm sampling transitions. The owner records a lost verified package service against its bound node. Catalog-only definitions produce no runtime records.

Node diagnostics share the owner-selected rotating EOS JSONL file. Records include the run ID, the EOS instance, and a node pointer in the owner projection. The worker checks hosted node status once per second and emits records on state changes. Native v1 and v2 status comes from the existing owner health probes and callback results. A bounded background queue keeps file writes out of node callbacks. Saturation or storage failure may lose diagnostics, and the writer records an aggregate loss when storage is available. The native worker accepts a bounded number of pending socket requests and expires incomplete requests without delaying other requests.

Observation source failures mark their data unavailable. The worker schedules a fresh observation with exponential backoff from 100 ms to 2 s, constrained by the configured source interval. A successful observation clears the backoff. Recoverable software and inference failures can accept later inputs while sibling routes continue where the delivery contract allows it. Actuator commands with an uncertain outcome remain fenced. In-process native callbacks that hang or terminate the process still require worker containment and a new admitted Run.

When an admitted native v2 service-backed manipulator provides its joint observation to a status pool, the owner projects a periodic read-only Observe schedule derived from the declared hardware observation rate, capped at 1 kHz. That schedule can coexist with incoming graph edges. Explicit observations and Dispatcher command admission still use their existing paths.

To verify persistence and isolation, run `cargo build -p eos-node-sdk --example single_file_native` followed by `cargo test -p aether-runtime --test sdk_node --test inference_graph`. The package test exercises developer messages and lifecycle records in the EOS JSONL file and checks that an incomplete native-worker request leaves Stop responsive. The inference test covers provider failure and later recovery.

<a id="rust-skill-workers"></a>

**Rust skill workers:** The runtime loads only IsOS-selected, verified native Rust `.skill` executables. It stages verified bytes privately and starts a fresh confined `aether-runtime --skill-worker` child for inspection or invocation. The worker receives a private protocol socket and staged executable descriptor, then applies resource limits, Landlock, and seccomp. Primitive calls return through the host broker and Dispatcher; the worker has no direct adapter handle. EOS owns cancellation, bounded reap, and live execution status. See the [Rust skill contract][doc:sdk.eos.rust-skill-executable-contract].

## Built-in demo skill

[EOS architecture][doc:design.eos] · [Arm control][doc:interfaces.server.eos.eos-demo-arm-activation]

The current EOS worker executes one built-in demo skill: an admitted button activation makes the skill compute a small internal change and emit a standard absolute joint-position target defined by the shared manipulator contract. The skill is in the worker binary; it does not load a package-provided Rust skill. Its output has only one actuator route, through the arm dispatcher to the mock adapter. General skill hosting remains outside the current graph.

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
  - [Hardware adapter selection and sampling](hardware.md)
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
[doc:design.isos.runtime]: <../isos/deployment.md>
[doc:interfaces.server.eos]: <../../../api/server/eos.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.runtime-service-invocation]: <../../../api/server/eos.md#doc-interfaces-server-eos-runtime-service-invocation>
[doc:interfaces.server.eos.startup-and-local-control-fields]: <../../../api/server/eos.md#doc-interfaces-server-eos-startup-and-local-control-fields>
[doc:project]: <../../../../README.md>
[doc:sdk.eos.rust-skill-executable-contract]: <node-sdk.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.package.package-release-contract]: <../../../api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../../../api/server/package-admission.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
