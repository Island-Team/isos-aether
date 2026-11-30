# EOS runtime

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

<a id="rust-skill-workers"></a>

**Rust skill workers:** The runtime loads only IsOS-selected, verified native Rust `.skill` executables. It stages verified bytes privately and starts a fresh confined `aether-runtime --skill-worker` child for inspection or invocation. The worker receives a private protocol socket and staged executable descriptor, then applies resource limits, Landlock, and seccomp. Primitive calls return through the host broker and Dispatcher; the worker has no direct adapter handle. EOS owns cancellation, bounded reap, and live execution status. See the [Rust skill contract][doc:sdk.eos.rust-skill-executable-contract].

## Built-in demo skill

[EOS architecture][doc:design.eos] · [Arm control][doc:interfaces.server.eos.eos-demo-arm-activation]

The current EOS worker executes one built-in demo skill: an admitted button activation makes the skill compute a small internal change and emit a standard absolute joint-position target defined by the shared manipulator contract. The skill is in the worker binary; it does not load a package-provided Rust skill. Its output has only one actuator route, through the arm dispatcher to the mock adapter. General skill hosting remains outside the current graph.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS runtime design][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS runtime design](README.md)
  - [EOS Dispatcher](dispatcher.md)
  - [EOS gateway](gateway.md)
  - [EOS hardware](hardware.md)
  - [EOS data pool runtime](pools.md)
  - [EOS inference providers](providers.md)
  - [EOS node SDK runtime](sdk.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <README.md>
[doc:design.isos.runtime]: <../isos/runtime.md>
[doc:interfaces.server.eos]: <../../api/server/eos.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.runtime-service-invocation]: <../../api/server/eos.md#doc-interfaces-server-eos-runtime-service-invocation>
[doc:interfaces.server.eos.startup-and-local-control-fields]: <../../api/server/eos.md#doc-interfaces-server-eos-startup-and-local-control-fields>
[doc:project]: <../../../README.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../../api/sdk/eos.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.package.package-release-contract]: <../../api/sdk/package.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../../api/sdk/package.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
