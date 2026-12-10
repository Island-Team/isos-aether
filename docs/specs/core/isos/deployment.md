<a id="isos-runtime-design"></a>

# Graph admission and deployment lifecycle

The IsOS manager admits saved graph revisions and supervises the processes they select. Apply publishes owner inputs, Run rechecks and activates the selected revision, and Stop coordinates shutdown.

[Graph deployment and process supervision][doc:design.isos] · [Core architecture][doc:system.overview.isos] · [Server contract][doc:interfaces.server.isos]

<a id="doc-design-isos-init"></a><a id="isos-build-and-deployment-preparation"></a>

## Prepare a deployment

Build produces shared artifacts and catalogs. Apply publishes the exact inputs selected by the deployment, which Run checks before activation.

### Build and catalog preparation

Source builds produce executables and generated artifacts. The IsOS and EOS build scripts generate Rust module wiring and compiled built-in inventories from trusted declarations. EI currently compiles its built-in catalog from the trusted node package when the selected Python host initializes. External packages export their declarations during their own builds. The manager includes them in the selected catalog after installation and verification. See [IsOS discovery][doc:design.isos.sdk], [EOS discovery][doc:design.eos.sdk], and [EI discovery][doc:design.ei.runtime.sdk].

Build produces reusable artifacts and registration inputs. Prebuilt releases already ship the product artifacts. Apply binds the deployment’s exact package pins, graph settings, and host inputs to a generated revision.

### Check and Apply

The graph pool is the only editable graph store. A deployment binding selects a named pool entry. Under a graph lock, Apply checks the exact saved-byte revision, verifies packages and registered types, validates both owners' routes, emits owner configuration, then changes the binding. Changing saved bytes leaves generated state pending Apply. A missing or malformed binding fails rather than selecting another graph. The graph is read-only to EI and EOS.

**Graph check preparation.** Each Check, Apply or Run request resolves and verifies its selected package dependency closure once. Catalog, owner validation and rendering reuse those verified stores within the request; the EOS projection receives its selected catalog closure. Profile selections and conflicts with active or applied deployments are still checked, including their separately resolved package closures. Preparation retains owner capability checks and render-time rejection. The verified results are discarded when the request completes, so a later request checks changed package bytes again.

### Current setup services

The manager uses separate private EI and EOS setup interfaces to obtain catalogs and capabilities from the exact selected readers and request owner validation.

### Deployment handoff target

A unified setup entry point and one compiled run plan remain target work. The proposed handoff binds artifacts, node and datatype inventories, and capability declarations to the product or package build. Apply combines verified inventories, package selections, and saved settings into immutable owner configuration. Run rechecks the recorded revision and inputs, starts the selected services and owners in dependency order, and waits for readiness.

## Admission and state ownership

**EOS placement.** IsOS currently admits at most one EOS instance per deployment. A deployment with multiple EOS instances returns `multi_eos_not_implemented`.

**Planned.** Placement and wiring across EOS instances belong to the deployment topology above each owner’s node graph. Each EOS owner would continue to admit its own nodes and ports.

The application layer parses local requests, the domain layer decides graph and package admission, and the runtime layer serializes mutations and owns live processes. Transport handlers map typed errors once. Shared interface values are exchanged records, never another authoritative state store.

The manager's independent socket reader bounds incomplete connections and queues complete requests for serialized dispatch. Reception continues while an earlier domain operation runs; queue waiting does not consume an intake deadline. Shutdown drops the reader and queued connections before returning. The [manager transport contract][doc:interfaces.server.isos.manager-ipc-v1] owns capacity and deadline values.

Run rechecks the saved graph, available owner identities, source-installed packages, generated inputs and selected owner capabilities. A final owner check occurs before a run receipt or package-service launch. The supervisor creates the run identity and binds it to the applied revision. Rechecking catches changes after Apply, at the cost of filesystem and catalog work; Run uses verified installed package files without rebuilding source packages. IsOS does not yet compile every admission decision into the single portable plan described in the [deployment handoff target](#deployment-handoff-target).

<a id="doc-design-isos-runtime-deployment-id"></a>

New manager-issued deployment IDs use `rYYYYMMDDTHHMMSSmmmZ-id1_<32 lowercase hex digits>` in the existing `run_id` field. The UTC timestamp records allocation time for debugging. The random suffix distinguishes allocations within the same millisecond or after a clock adjustment. Owner admission still checks the active run and its bound graph revision.

**Core sessions.** IsOS allocates one shared-format `id1_…` identity for its participation and each selected owner before Run. The durable `core_sessions` map keys these identities by configured owner instance, such as `isos`, `ei`, or `eos-primary`. The map survives manager reattachment. A new run allocates fresh sessions. A session describes one runtime activation and does not change the identity of a robot or saved node.

**Upgrade.** Stop the running deployment before switching to a build that requires session-aware data exchanges. An owner from the previous lifecycle-only implementation cannot confirm the data fence. Lifecycle Stop still works with its recorded session. Restart with matching IsOS, EI, EOS, and contract resources to use owner data routes.

**Preflight.** Run performs full graph preparation once, then verifies the saved revision and rendered snapshot. EOS and EI setup run in independent lanes, and rendering uses the same division. Results are combined in stable owner order before graph admission. The verified V2 generation already checks current launch paths and file digests, so Run does not repeat that generation selection through a separate launch-input check; legacy snapshots retain their separate validation. The rendered comparison captures package, default and EI-chain inventory once per request and reuses it while retaining saved binary-digest and snapshot-file checks. Package configuration and external host requirements selected by the EOS instance participate in the Apply fingerprint; missing requirements reject Apply and changed inputs require another Apply. Owner startup, the durable run receipt and Stop ordering remain serialized by the lifecycle boundary. Before the startup receipt is written, Run rechecks both the bound pool path and the exact saved revision while holding the package store lock. A pending named-profile cutover fences Start and Restart before setup and again under the store lock. Stop and status remain available during [cutover recovery][doc:packages.configure-and-compose].

**Initial setup recovery.** The manager serializes owner launch requests and reuses a service that is already ready. If startup fails, the operator can retry after correcting the reported cause. A failed service stays down until another launch or deployment start requests it.

## Control and observation dataflow

The current button chain is UI activation → EI input and cognition → EOS ingress and skill → EOS Dispatcher → mock arm. An accepted event has a durable identity and an eventual result; a duplicate event does not repeat movement. IsOS verifies the graph route but does not make EOS actuator decisions.

The mock observer feeds EOS's local status pool. IsOS reads a selected fresh snapshot for display; no EI return chain is required. Vision follows camera → EOS transfer → IsOS monitor. Observation routes use run/revision fences and bounded delivery, while the actuator's local safety observation remains independent of a slow UI. Port schemas, rates and settings belong to the [node contracts][doc:nodes.isos].

<a id="doc-system-overview-time-trace"></a>

### Deployment and data trace

The table describes the target identity model. The final paragraph records the references used by the current runtime.

| Reference | Scope and meaning |
| --- | --- |
| Deployment | A manager-issued timestamped ID identifies one deployment attempt. The deployment record binds it to the graph format version, exact graph digest and package pins. |
| Node | Registered node type and persistent instance index within the graph. Removing a node leaves other indices intact. A running node is identified by its deployment and node reference. |
| Port | Node, direction, exact datatype and a stable slot. Keep the declared name for operator lookup. |
| Edge | Ordered pair of output and input port references. The deployed graph defines its transport and delivery policy. |
| Publication | Deployment, output port, producer epoch and sequence. The edge identifies delivery to a particular input. Fan-out retains the publication reference. |

A publication records its source time and clock domain. A producer epoch distinguishes sequence resets. Compare source times only when their clock identities and epochs allow it. Use local monotonic time for scheduling, latency and deadlines, and UTC for operator lookup. At a traced processing boundary, record the input publications actually used to produce an output. A periodic output can have no input references, and a joined output can reference several inputs of different ages.

The deployment and node are the two allocated platform identities in this target. Ports, edges and publications are scoped references. Node-local bookkeeping remains local unless a published record needs to expose a relationship. Existing graph paths, owner fences and request and command contracts remain valid during migration. Dispatcher continues to own durable admission, retry and Stop decisions.

Current rollout uses timestamped manager deployment IDs, authored node paths and declared port names in validated edge references, and retained publication origins on EOS pool reads. Persistent numeric graph indices, cross-owner publication references, and lineage for transformed outputs remain target work.

## Startup, readiness and reconnect

Starting the manager opens its local listeners and starts the idle EI and EOS setup services concurrently. EOS uses the bound graph’s supported instance, or the legacy EOS endpoint when no instance graph is available. The manager logs startup failures and keeps serving requests. Run starts the deployment workers and can request any setup service selected by the deployment. A missing UI bundle leaves API and manager available. Quick owner health and identity checks are separate from expensive catalog and graph-readiness evaluation. A listener being available does not establish deployment readiness.

Identical selected-catalog reads for the same graph and IsOS paths share one unfinished verification instead of occupying separate catalog slots. Completion removes the shared read; successful results and failures are not retained as a cache. A later read rechecks packages and owner state, and command admission performs its own verification. Cancelling one HTTP consumer does not cancel work still serving another consumer. The [runtime log interface][doc:interfaces.server.isos] defines stage timing records for diagnosing Run preparation, service startup and owner startup separately.

CLI reuse checks service identity and API origin against the private manager. Development reuse additionally compares the running executable's path and digest. An orphaned active socket blocks launching a replacement manager. A startup timeout means readiness was not observed; it does not prove child death.

EI and EOS owner services can survive IsOS exit. The manager persists the run receipt, probes surviving owners and reattaches only on matching run identity. A conflicting or forgotten owner run leaves the deployment degraded and blocks admission. Deployment status checks owners and selected children concurrently, then presents their results in stable order. Cached executable identity avoids repeated whole-binary hashing during status reads.

**Clock ownership.** Shared time and simulator clock alignment are library mechanisms defined by the [foundation contract][doc:sdk.foundation]. Runtime deadlines, watchdogs and Stop use host monotonic time; pausing a simulation cannot suspend them. Observation source timestamps retain their original clock domain and identity. An alignment estimate does not alter the host clock, qualify a graph route or create a new runtime clock source.

## Stop and failure limits

Stop closes admission, requests owner shutdown, records owner proof, and reaps IsOS-owned children. Unknown owner proof or a still-live recorded child stays unknown and blocks a fresh Run. Restart preserves Stop-first ordering. A command result, an HTTP disconnect or a startup timeout cannot substitute for Stop evidence. The manager never signals an unrelated reused PID. Package services and their receipts remain available when their corresponding attempted EOS owner has not confirmed Stop; a partial Stop for a retained multi-instance run reaps only services belonging to confirmed owners. A later Stop retries unconfirmed owners against the same run fence. Services started during preparation but never handed to an owner can still be reaped during startup rollback. Legacy deployments apply the same rule to the single `eos` owner.

Live owner routes are explicit supported implementations; matching port types alone cannot create a general transport. Linux private Unix sockets are the current process boundary. Platform-independent launch, equivalent Stop semantics, general external-node bridges and one compiled run plan remain target work.

## Direct-child supervision

[Graph deployment and process supervision][doc:design.isos] · [Service definition contract][doc:sdk.isos]

Independent services live outside the graph and start only on an explicit manager operation. Manager shutdown stops them. Package services instead follow the selected deployment lifecycle.

### Selected package services

The `0.2.1` release schema can declare package runtime services for EOS hardware nodes. Apply reads only selected `adapter.package` and `adapter.settings.service_instance` pairs, validates their deployment-local package configuration, and records its exact digest in the immutable generated manifest. Run and Restart compare that digest before launching. IsOS deduplicates selected nodes by package ID, version, and service instance, starts each verified entrypoint as a direct child in its own session, and records a run-fenced receipt before reporting readiness. EOS receives a node-path keyed private socket handoff. Legacy `0.2.0` process nodes continue through their existing lifecycle.

Apply validates each EOS instance’s selected service dependency plan. Run resolves the plan again from the verified releases and saved graph before startup. For each declared edge, IsOS starts the provider first, waits for generation-bound health, and checks it again before spawning the dependent and returning the owner handoff. Startup rollback and Stop use reverse launch order. The dependency declaration governs ordering and readiness. Services receive the usual private socket handoff.

When a selected package declares a checker, Apply can reuse a passing selection receipt for the same checker, parsed configuration values, verified package receipts, selected services and external inputs. Otherwise, Apply sends the saved configuration and sorted service selection to the checker. Rejection or execution failure blocks the new generation. Run and Restart verify the recorded inputs, including the raw saved TOML digest. The draft Check scope has its own outcomes.

In graph `0.2.1`, each EOS instance has a distinct service receipt, socket and child namespace. Service configuration is still read from the deployment’s exact package pin, the same namespace validated and fingerprinted at Apply; an instance namespace does not select a separate configuration template.

Stop requests owner shutdown before terminating package services. A missing owner proof or unexpected package child exit remains unknown. The service receipt contains PID start time and run identity so a restarted manager cannot signal a reused PID or apply a stale Stop. This path currently supports Linux Unix sockets; other platform loaders remain future work.

Before a new Run, IsOS drains and clears a previous run's package-service receipt only when every recorded child is confirmed dead by PID and start time. A still-live child keeps the receipt and blocks the new Run. A failed start cleans up only a receipt belonging to that candidate run.

Selected service stdout and stderr are written to private mode `0600` files, then ingested as bounded, control-character-sanitized IsOS `package_service_output` events with the receipt's run ID, exact package pin, instance, stream, and generation. Status and Stop drain new bytes; a manager restart can continue from receipt offsets without breaking the child's output descriptors. An Apply generation also fingerprints declared external file requirements, including local native libraries, so changed bytes block Run before service launch.

Package service Unix sockets use a short Linux runtime path under `/tmp/isos-package-<uid>/`. IsOS creates and verifies this owner-private mode `0700` directory, hashes the deployment runtime path, run ID, and exact service pin into the socket basename, and records the resulting path only in the run receipt and EOS handoff. The socket and `.stop` companion are removed on Stop. This keeps Unix socket addresses within the kernel limit even when `ISOS_HOME` or qualification paths are long. A focused long-path test covers the address bound and private directory mode.

<a id="managed-component-node"></a>

**Managed component node.** The registered process type places an IsOS-managed component under `isos/process/component`. Its type declaration determines allowed capabilities, settings, ports, and lifecycle; an instance supplies stable identity, dependencies, exact package pin, and declared setting values. IsOS resolves only a verified entrypoint and supervises only its own direct child. A package-contributed process for another core is handed to that owner. No arbitrary graph command or package-ID-specific launcher is accepted.

Readiness is owner-verified. Failed readiness or unknown stop cannot become a successful run.

**Node debugging.** The CLI uses the IsOS HTTP server for graph-selected list/info and run-fenced echo/pub. IsOS performs graph/type checks, resolves the EOS instance and rechecks identity after owner delivery. The owner runtime owns passive latest-output reads and typed software input admission; the applied instance carries the explicit debug input allowlist. No tap invokes capture, changes graph routing or survives Stop. See the [public debug contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] and [operating commands][doc:isos.first-use.debug-graph-nodes].

Owner health probes run concurrently in stable owner order with bounded per-probe timeouts, so unavailable instances share one timeout window rather than delaying each other. EOS setup identity uses each graph-selected instance socket instead of the legacy single-owner socket.

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Log aggregation design](logs.md)
  - [Built-in discovery and external worker hosting](node-host.md)
  - [IsOS node SDK and external workers](node-sdk.md)
  - [Package manager design](packages.md)
  - [Model control of simulated robots](robot.md)
  - [Workbench design](workbench.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei.runtime.sdk]: <../ei/node-host.md>
[doc:design.eos.sdk]: <../eos/node-host.md>
[doc:design.isos]: <../isos.md>
[doc:design.isos.sdk]: <node-host.md>
[doc:interfaces.server.isos]: <../../../api/server/isos.md>
[doc:interfaces.server.isos.manager-ipc-v1]: <../../../api/server/isos.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:isos.first-use.debug-graph-nodes]: <../../../start/cli/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:nodes.isos]: <../../../specs.md#doc-specs-nodes-isos>
[doc:packages.configure-and-compose]: <../../../start/cli/packages.md#doc-packages-configure-and-compose>
[doc:sdk.foundation]: <../../../api/node/foundation.md>
[doc:sdk.isos]: <node-sdk.md>
[doc:system.overview.isos]: <../../../architecture.md#doc-system-overview-isos>
<!-- doc-links:end -->
