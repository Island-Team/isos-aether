# IsOS runtime design

[Core overview][doc:design.isos] · [Target architecture][doc:system.overview.isos] · [Server contract][doc:interfaces.server.isos]

## Admission and state ownership

The application layer parses local requests, the domain layer decides graph and package admission, and the runtime layer serializes mutations and owns live processes. Transport handlers map typed errors once. Shared interface values are exchanged records, never another authoritative state store.

The manager's independent socket reader bounds incomplete connections and queues complete requests for serialized dispatch. Reception continues while an earlier domain operation runs; queue waiting does not consume an intake deadline. Shutdown drops the reader and queued connections before returning. The [manager transport contract][doc:interfaces.server.isos.manager-ipc-v1] owns capacity and deadline values.

The graph pool is the only editable graph store. A deployment binding selects a named pool entry. Under a graph lock, Apply checks the exact saved-byte revision, verifies packages and registered types, validates both owners' routes, emits owner configuration, then changes the binding. Changing saved bytes leaves generated state pending Apply. A missing or malformed binding fails rather than selecting another graph. The graph is read-only to EI and EOS.

Run rechecks the saved graph, available owner identities, source-installed packages, generated inputs and selected owner capabilities. A final owner check occurs before a run receipt or package-service launch. The supervisor creates the run identity and binds it to the applied revision. Rechecking catches changes after Apply, at the cost of filesystem and catalog work; Run uses verified installed package files without rebuilding source packages. IsOS does not yet compile every admission decision into the single portable plan described in the [target architecture][doc:system.overview.isos].

**Preflight:** Run performs full graph preparation once, then verifies the saved revision and rendered snapshot. Multi-instance setup uses two independent lanes: EOS instances are checked in stable instance order while EI validation runs alongside them; rendering uses the same division. Results are combined in stable owner order before graph admission. The verified V2 generation already checks current launch paths and file digests, so Run does not repeat that generation selection through a separate launch-input check; legacy snapshots retain their separate validation. The rendered comparison captures package, default and EI-chain inventory once per request and reuses it while retaining saved binary-digest and snapshot-file checks. Package configuration and external host requirements selected by every EOS instance participate in the Apply fingerprint; missing requirements reject Apply and changed inputs require another Apply. Owner startup, the durable run receipt and Stop ordering remain serialized by the lifecycle boundary.

**Graph check preparation:** Each Check, Apply or Run request resolves and verifies its selected package dependency closure once. Catalog, owner validation and rendering reuse those verified stores within the request; each EOS projection receives only its selected catalog closure. Profile selections and conflicts with active or applied deployments are still checked, including their separately resolved package closures. Preparation retains owner capability checks and render-time rejection. The verified results are discarded when the request completes, so a later request checks changed package bytes again.

**Initial setup recovery:** When an owner service fails before becoming ready, the manager retries initial setup every five seconds with at most one launch attempt in flight per owner and clears the old issue on success. A stale socket concurrently removed by its exiting process counts as cleaned up. Failure after an owner has connected does not trigger automatic restart: run identity, Stop evidence and explicit recovery still govern it. Setup retries never replay Run or execution commands.

## Control and observation dataflow

The current button chain is UI activation → EI input and cognition → EOS ingress and skill → EOS Dispatcher → mock arm. An accepted event has a durable identity and an eventual result; a duplicate event does not repeat movement. IsOS verifies the graph route but does not make EOS actuator decisions.

The mock observer feeds EOS's local status pool. IsOS reads a selected fresh snapshot for display; no EI return chain is required. Vision follows camera → EOS transfer → IsOS monitor. Observation routes use run/revision fences and bounded delivery, while the actuator's local safety observation remains independent of a slow UI. Port schemas, rates and settings belong to the [node contracts][doc:nodes.isos].

## Startup, readiness and reconnect

The server starts owner attachment asynchronously and exposes its local listeners without waiting for owner catalog setup. A missing UI bundle leaves API and manager available. Quick owner health and identity checks are separate from expensive catalog and graph-readiness evaluation. A listener being available does not establish deployment readiness.

Identical selected-catalog reads for the same graph and IsOS paths share one unfinished verification instead of occupying separate catalog slots. Completion removes the shared read; successful results and failures are not retained as a cache. A later read rechecks packages and owner state, and command admission performs its own verification. Cancelling one HTTP consumer does not cancel work still serving another consumer. The [runtime log interface][doc:interfaces.server.isos] defines stage timing records for diagnosing Run preparation, service startup and owner startup separately.

CLI reuse checks service identity and API origin against the private manager. Development reuse additionally compares the running executable's path and digest. An orphaned active socket blocks launching a replacement manager. A startup timeout means readiness was not observed; it does not prove child death.

EI and EOS owner services can survive IsOS exit. The manager persists the run receipt, probes surviving owners and reattaches only on matching run identity. A conflicting or forgotten owner run leaves the deployment degraded and blocks admission. Deployment status checks owners and selected children concurrently, then presents their results in stable order. Cached executable identity avoids repeated whole-binary hashing during status reads.

**Clock ownership:** Shared time and simulator clock alignment are library mechanisms defined by the [foundation contract][doc:sdk.foundation]. Runtime deadlines, watchdogs and Stop use host monotonic time; pausing a simulation cannot suspend them. Observation source timestamps retain their original clock domain and identity. An alignment estimate does not alter the host clock, qualify a graph route or create a new runtime clock source.

## Stop and failure limits

Stop closes admission, requests owner shutdown, records owner proof, and reaps IsOS-owned children. Unknown owner proof or a still-live recorded child stays unknown and blocks a fresh Run. Restart preserves Stop-first ordering. A command result, an HTTP disconnect or a startup timeout cannot substitute for Stop evidence. The manager never signals an unrelated reused PID. Package services and their receipts remain available when their corresponding attempted EOS owner has not confirmed Stop; a partial multi-instance Stop reaps only services belonging to confirmed owners. A later Stop retries unconfirmed owners against the same run fence. Services started during preparation but never handed to an owner can still be reaped during startup rollback. Legacy deployments apply the same rule to the single `eos` owner.

Live owner routes are explicit supported implementations; matching port types alone cannot create a general transport. Linux private Unix sockets are the current process boundary. Platform-independent launch, equivalent Stop semantics, general external-node bridges and one compiled run plan remain target work.

## Direct-child supervision

[Core overview][doc:design.isos] · [Service definition contract][doc:sdk.isos]

Independent services live outside the graph and start only on an explicit manager operation. Manager shutdown stops them. Package services instead follow the selected deployment lifecycle.

### Selected package services

The `0.2.1` release schema can declare package runtime services for EOS hardware nodes. Apply reads only selected `adapter.package` and `adapter.settings.service_instance` pairs, validates their deployment-local package configuration, and records its exact digest in the immutable generated manifest. Run and Restart compare that digest before launching. IsOS deduplicates selected nodes by package ID, version, and service instance, starts each verified entrypoint as a direct child in its own session, and records a run-fenced receipt before reporting readiness. EOS receives a node-path keyed private socket handoff. Legacy `0.2.0` process nodes continue through their existing lifecycle.

In graph `0.2.1`, each EOS instance has a distinct service receipt, socket and child namespace. Service configuration is still read from the deployment’s exact package pin, the same namespace validated and fingerprinted at Apply; an instance namespace does not select a separate configuration template.

Stop requests owner shutdown before terminating package services. A missing owner proof or unexpected package child exit remains unknown. The service receipt contains PID start time and run identity so a restarted manager cannot signal a reused PID or apply a stale Stop. This path currently supports Linux Unix sockets; other platform loaders remain future work.

Before a new Run, IsOS drains and clears a previous run's package-service receipt only when every recorded child is confirmed dead by PID and start time. A still-live child keeps the receipt and blocks the new Run. A failed start cleans up only a receipt belonging to that candidate run.

Selected service stdout and stderr are written to private mode `0600` files, then ingested as bounded, control-character-sanitized IsOS `package_service_output` events with the receipt's run ID, exact package pin, instance, stream, and generation. Status and Stop drain new bytes; a manager restart can continue from receipt offsets without breaking the child's output descriptors. An Apply generation also fingerprints declared external file requirements, including local native libraries, so changed bytes block Run before service launch.

Package service Unix sockets use a short Linux runtime path under `/tmp/isos-package-<uid>/`. IsOS creates and verifies this owner-private mode `0700` directory, hashes the deployment runtime path, run ID, and exact service pin into the socket basename, and records the resulting path only in the run receipt and EOS handoff. The socket and `.stop` companion are removed on Stop. This keeps Unix socket addresses within the kernel limit even when `ISOS_HOME` or qualification paths are long. A focused long-path test covers the address bound and private directory mode.

<a id="managed-component-node"></a>

**Managed component node:** The registered process type places an IsOS-managed component under `isos/process/component`. Its type declaration determines allowed capabilities, settings, ports, and lifecycle; an instance supplies stable identity, dependencies, exact package pin, and declared setting values. IsOS resolves only a verified entrypoint and supervises only its own direct child. A package-contributed process for another core is handed to that owner. No arbitrary graph command or package-ID-specific launcher is accepted.

Readiness is owner-verified. Failed readiness or unknown stop cannot become a successful run.

**Node debugging:** The CLI uses the IsOS HTTP server for graph-selected list/info and run-fenced echo/pub. IsOS performs graph/type checks, resolves the EOS instance and rechecks identity after owner delivery. The owner runtime owns passive latest-output reads and typed software input admission; the applied instance carries the explicit debug input allowlist. No tap invokes capture, changes graph routing or survives Stop. See the [public debug contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] and [operating commands][doc:isos.first-use.debug-graph-nodes].

Owner health probes run concurrently in stable owner order with bounded per-probe timeouts, so unavailable instances share one timeout window rather than delaying each other. EOS setup identity uses each graph-selected instance socket instead of the legacy single-owner socket.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS manager design][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [IsOS manager design](README.md)
  - [Log aggregation design](logger.md)
  - [Package admission design](pkg.md)
  - [Model control of simulated robots](robot.md)
  - [IsOS node SDK runtime](sdk.md)
- Subfolders:
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <README.md>
[doc:interfaces.server.isos]: <../../api/server/isos.md>
[doc:interfaces.server.isos.manager-ipc-v1]: <../../api/server/isos.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:isos.first-use.debug-graph-nodes]: <../../start/isos.md#doc-isos-first-use-debug-graph-nodes>
[doc:nodes.isos]: <../../node/isos/README.md>
[doc:project]: <../../../README.md>
[doc:sdk.foundation]: <../../api/sdk/foundation.md>
[doc:sdk.isos]: <../../api/sdk/isos.md>
[doc:system.overview.isos]: <../../architecture.md#doc-system-overview-isos>
<!-- doc-links:end -->
