<a id="isos-runtime-design"></a>

# Graph admission and deployment lifecycle

[中文][doc:design.isos.runtime:zh] | [Graph deployment and process supervision][doc:design.isos] > Graph admission and deployment lifecycle

A saved graph becomes deployable after the IsOS manager checks its revision and admits it through Apply. Apply publishes the selected owner inputs. Run rechecks those inputs before starting the selected processes, and Stop coordinates their shutdown.

<a id="doc-design-isos-init"></a><a id="isos-build-and-deployment-preparation"></a>

## Prepare a deployment

Build produces shared artifacts and catalogs. Apply publishes the exact inputs selected by the deployment, which Run checks before activation.

### Build and catalog preparation

Source builds produce executables and generated artifacts. The IsOS and EOS build scripts generate Rust module wiring and compiled built-in inventories from trusted declarations. EI currently compiles its built-in catalog from the trusted node package when the selected Python host initializes. External packages export their declarations during their own builds. The manager includes them in the selected catalog after installation and verification. See [IsOS discovery][doc:design.isos.sdk], [EOS discovery][doc:design.eos.sdk], and [EI discovery][doc:design.ei.runtime.sdk].

<a id="doc-design-isos-runtime-config-layout"></a>

### Configuration file layout

The three cores share the node profile schema. A profile describes one saved node instance, including its type, settings, and input connections. The [node contract][doc:sdk.node.saved-instances] defines its fields. IsOS owns the saved graph and the generation it publishes for the owners. Product files, installed packages, and editable deployment inputs have separate roots.

| Files | Source checkout | Prebuilt user installation |
| --- | --- | --- |
| Shared node schemas and canonical datatype definitions | `contract/node/` and `contract/foundation/schemas/node/` at the repository root | `<release>/share/isos/contract/` with the same relative paths |
| Shipped service settings and starter graphs | `config/*.toml` and checked-in starters in `data/graph-pool/` | `<release>/share/isos/config/` for shipped settings, starter graphs embedded in the manager |
| Build outputs | Owner binaries and compiled Rust registries in `target/` by default, EI and UI outputs in their respective build trees | `<release>/libexec/` and owner resources under `<release>/share/isos/` |
| Saved graphs and Workbench layouts | `data/graph-pool/` | `${XDG_DATA_HOME:-~/.local/share}/island/graph-pool/` |
| Deployment bindings | `<config-root>/deployments/` | `<config-root>/deployments/` |
| Verified external packages | `<data-root>/state/packages/` | `<data-root>/state/packages/` |
| Saved package configuration | `<data-root>/state/package-config/<deployment>/` | `<data-root>/state/package-config/<deployment>/` |
| Generated owner configuration | `<data-root>/state/generated/<deployment>/` | `<data-root>/state/generated/<deployment>/` |

The default installed `<release>` is the release selected by `~/.local/isos/current`. `<data-root>` is `data/isos/` in a source checkout and `${XDG_DATA_HOME:-~/.local/share}/island/isos` for an installed user. Both use `<data-root>/config/` by default. The workspace graph pool supplies the checked-in starter graphs and saved development graphs. Named profiles keep their own saved graphs, package configuration, and generated state, and can share the verified store. See [launch and data roots][doc:start.cli.configuration] and [named profiles][doc:packages.profiles] for overrides and system paths.

#### Manager defaults

The manager uses loopback port 17000 for both its API and the bundled Workbench. Omit `server.ui_port` to share the listener. The default deployment is named `default`. The Stop timeout and EOS grace period are in milliseconds. The timeout accepts 5000–120000 ms, and EOS grace accepts 1000 ms through the timeout minus 3000 ms.

```toml
[server]
http_port = 17000

[deployment]
name = "default"
stop_timeout_ms = 30000
eos_stop_grace_ms = 20000
```

**Source build paths.** Relative `[paths]` entries resolve from `crates/isos-server/` in a source checkout. Leave `aether_bin_dir` unset when using a custom Cargo target so IsOS finds the owner binaries beside the manager. The installed launchers supply paths to the bundled binaries and resources. Set `ui_repo` only for explicit `isos serve --ui-live` development.

```toml
[paths]
aether_bin_dir = "../../target/debug"
ei_bin_dir = "../../ei/bin"
ei_defaults_dir = "../../config"
ei_factory_defaults_dir = "../../config"
ui_dist = "../../ui/dist/local"
```

**Installation and launch.** The installer and product update commands use these `[install]` defaults. If `[launch].mode` is absent, the source launcher chooses `dev` after a prepared source build and `product` otherwise.

```toml
[install]
prefix = "~/.local/isos"
release_repository = "Island-Team/isos-aether"
channel = "stable"
```

**Optional local inputs.** `[package_host_inputs]` starts empty. It maps uppercase environment identifiers to absolute host paths for verified packages that declare those inputs. If `[contracts].root` is omitted, the shared contract cache lives at `<data-root>/cache/contracts`. An explicit root must be absolute. The [logging design][doc:design.isos.logger] owns `[logging]`, and the [configuration guide][doc:start.cli.configuration] explains file selection and override precedence.

**Apply output.** IsOS publishes the files for the new generation, then records the generation selected for that graph revision in `selection.json`. The manager owns these private files. A deployment with EI and a named EOS instance uses the following paths.

```text
<data-root>/state/generated/<deployment>/
├── selection.json
└── v2/<revision>/<generation>/
    ├── manifest.json
    ├── core-setup/launch-inputs.json
    ├── ei/ei.toml
    └── eos-<instance>/graph.json
```

**External packages.** The manager stores verified `release.json`, `receipt.json`, and payload files in `<store>/<namespace>/<name>/<version>/` or `<store>/.identity-v1/<uuid>/<version>/`. The graph’s exact selection determines which slot it uses. A missing slot or failed verification blocks graph admission. Package node and datatype declarations and reusable `node_sets` enter through the [release contribution contract][doc:sdk.package.contributions]. A verified package can also supply graph templates for import. IsOS saves the imported graph in the regular graph pool and writes operator settings through the [package configuration interface][doc:sdk.package.configuration]. The same package archive works with a compatible source build or a prebuilt release. The installed user store sits outside the versioned product directory, so changing the active release preserves installed packages and saved configuration.

### Check and Apply

The graph pool is the only editable graph store. A deployment binding selects a named pool entry. Under a graph lock, Apply checks the exact saved-byte revision, verifies packages and registered types, validates both owners' routes, emits owner configuration, then changes the binding. Changing saved bytes leaves generated state pending Apply. A missing or malformed binding fails rather than selecting another graph. The graph is read-only to EI and EOS.

**Graph check preparation.** Each Check, Apply or Run request resolves and verifies its selected package dependency closure once. Catalog, owner validation and rendering reuse those verified stores within the request; the EOS projection receives its selected catalog closure. Profile selections and conflicts with active or applied deployments are still checked, including their separately resolved package closures. Preparation retains owner capability checks and render-time rejection. The verified results are discarded when the request completes, so a later request checks changed package bytes again.

### Current setup services

The manager uses separate private EI and EOS setup interfaces to obtain catalogs and capabilities from the exact selected readers and request owner validation.

<a id="doc-design-isos-runtime-package-node-setup"></a>

### Shared types and package node setup

IsOS resolves a contributed instance by its full `node_type` and exact `package` pin. The verified release declares that type in `node_contributions.node_types`. Each port selects an exact `data_type`. The `implementation` selects a native library and ABI or a worker interface and lifecycle adapter. These identities let the manager prepare the catalog and owner inputs from declarations. See the [package contributions][doc:sdk.package.contributions] and [node declarations][doc:sdk.node.declaration].

**Payload registration.** The Rust SDK in `crates/island-node-sdk/` and Python SDK in `ei/lib/node/` implement the same datatype registry contract. At setup, the selected catalog resolves ports against canonical descriptors shipped from `contract/` and descriptors from the graph’s verified package closure. Each ID resolves to one schema, codec, and byte bound. A package references canonical IDs and uses versioned IDs in its own namespace for new types. Registering a different descriptor under an existing ID fails. Authors can use the installed canonical bindings or generate Rust, Python, and C++ bindings for supported package-owned JSON shapes. A runtime consumer can validate a newly selected package type using its descriptor. See [datatype registration][doc:sdk.node.unified-datatype-registration] and [payload bindings][doc:sdk.package.bindings].

**Protobuf-derived types.** During a package build, `ei.lib.node.proto` writes the compiled descriptor set as `contracts.pb` and projects supported messages and constraints into `data_types.json` for `node_contributions.data_types`. Setup dynamically looks up the resulting descriptor by its exact datatype ID. Rust and Python validate bounded JSON payloads against its schema with the `json_v1` codec. Protobuf compilation and message reflection for this projection occur at build time. See [Protobuf package datatypes][doc:sdk.node.protobuf].

**Owner startup.** The manager verifies the selected packages and asks the owners to validate implementation support and routes. Apply records the verified inputs in the generation. Run rechecks them and starts the admitted implementations through their owning core.

| Execution owner | Package node hosting |
| --- | --- |
| EI | Loads Linux `isos_node_v1` plugins through Python `ctypes`, or starts a supervised `ei.owner.stage.v1` worker on its private Unix socket. |
| EOS | Loads `isos_node_v1` for software, `isos_node_v2` for service-bound hardware adapters, or `isos_node_v3` for pool-backed media. Dispatcher admits actuator commands before they reach the adapter. |

For a native node, the owning host verifies the declared package-relative library and digest, resolves the exported C symbol, and checks the ABI version, table size, and required callbacks. The plugin runs inside the owner process. The host creates an instance, keeps its opaque handle and callbacks for the run, and passes bounded data spans. It checks readiness and admitted routes before delivery. Stop requires the plugin to quiesce before the host destroys the handle. Service-bound actuator adapters must also return the required run-bound Stop proof. See the [native C ABI][doc:sdk.native], [EI worker contract][doc:sdk.ei.worker.package-contributed-ei-nodes], and [EOS package node contract][doc:interfaces.server.eos.eos-package-node-contributions].

**Inspect the selection.** The [catalog API][doc:interfaces.server.isos.catalog-http-api] lists registered types, their availability, and their package pins. For a saved instance, `isos node info <instance-path> --json` shows the selected `definition`, its `implementation`, port types and transport contracts, and the resolved `data_types`. For example, `isos_node_v1` identifies the native entry table, while `joint_state@v0.2` identifies the payload a port carries. The [inspection reference][doc:sdk.node.inspection] explains how to compare that selection with the running owner.

### Deployment handoff target

A unified setup entry point and a single compiled run plan remain target work. The proposed layout places reusable built-in node profiles in the repository at `contract/node/profiles/<core>/<layer>/<group>/<profile>.json`. Each profile selects an exact built-in node type and supplies reusable saved-node settings. The owning SDK declaration defines setting defaults and bounds. Host paths and secrets belong to local deployment inputs. Product builds validate the profiles against the declarations and shared schemas. The release ships them under `share/isos/contract/node/profiles/`.

The proposed build also exports a shared built-in inventory from the IsOS, EI, and EOS SDK declarations. In a source build it is staged at `target/isos/contract/node/builtins.json` under the default build directory. In a prebuilt release it is shipped at `share/isos/contract/node/builtins.json` and covered by the release’s integrity manifest. It describes node types, exact datatype references, reusable profiles, and supported capabilities, bound to the product build that supplies the owner implementations. A source build and a prebuilt installation expose the same inventory format to IsOS.

IsOS combines that inventory with declarations from the graph’s verified package closure and presents the selected catalog in the Workbench and API. An operator can use a template to create a saved instance, then edit its settings and connections in the graph pool. Check verifies the saved revision and selected capabilities. Apply publishes a read-only generation whose manifest binds the saved graph, build identity, package receipts, and owner inputs. At Run, IsOS rechecks the generation and hands each core its projection and verified package references. EI and EOS read and validate those inputs during setup, then start the admitted nodes. Each owner supervises its direct workers. EOS retains Dispatcher admission.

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

**Preflight.** Run performs full graph preparation once, then verifies the saved revision and rendered snapshot. EOS and EI setup run in independent lanes, and rendering uses the same division. Results are combined in stable owner order before graph admission. The verified V2 generation already checks current launch paths and file digests, so Run does not repeat that generation selection through a separate launch-input check; legacy snapshots retain their separate validation. The rendered comparison captures package, default and EI-chain inventory once per request and reuses it while retaining saved binary-digest and snapshot-file checks. Package configuration and external host requirements selected by the EOS instance participate in the Apply fingerprint; missing requirements reject Apply and changed inputs require another Apply. Owner startup, the durable run receipt and Stop ordering remain serialized by the lifecycle boundary. Before the startup receipt is written, Run rechecks both the bound pool path and the exact saved revision while holding the package store lock.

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

Starting the manager opens its local listeners and starts the idle EI setup service. If the bound graph selects one EOS instance, its idle setup service starts concurrently. The manager logs startup failures and keeps serving requests. Run starts the deployment workers and can request any setup service selected by the deployment. A missing UI bundle leaves API and manager available. Quick owner health and identity checks are separate from expensive catalog and graph-readiness evaluation. A listener being available does not establish deployment readiness.

Identical selected-catalog reads for the same graph and IsOS paths share one unfinished verification instead of occupying separate catalog slots. Completion removes the shared read; successful results and failures are not retained as a cache. A later read rechecks packages and owner state, and command admission performs its own verification. Cancelling one HTTP consumer does not cancel work still serving another consumer. The runtime log interface defines stage timing records for diagnosing Run preparation, service startup and owner startup separately.

CLI reuse checks service identity and API origin against the private manager. Development reuse additionally compares the running executable's path and digest. An orphaned active socket blocks launching a replacement manager. A startup timeout means readiness was not observed; it does not prove child death.

EI and EOS owner services can survive IsOS exit. The manager persists the run receipt, probes surviving owners and reattaches only on matching run identity. A conflicting or forgotten owner run leaves the deployment degraded and blocks admission. Deployment status checks owners and selected children concurrently, then presents their results in stable order. Cached executable identity avoids repeated whole-binary hashing during status reads.

**Clock ownership.** Shared time and simulator clock alignment are library mechanisms defined by the [foundation contract][doc:sdk.foundation]. Runtime deadlines, watchdogs and Stop use host monotonic time; pausing a simulation cannot suspend them. Observation source timestamps retain their original clock domain and identity. An alignment estimate does not alter the host clock, qualify a graph route or create a new runtime clock source.

## Stop and failure limits

Stop closes admission, requests owner shutdown, records owner proof, and reaps IsOS-owned children. Unknown owner proof or a still-live recorded child stays unknown and blocks a fresh Run. Restart preserves Stop-first ordering. A command result, an HTTP disconnect or a startup timeout cannot substitute for Stop evidence. The manager never signals an unrelated reused PID. Package services and their receipts remain available when their corresponding attempted EOS owner has not confirmed Stop; a partial Stop for a retained multi-instance run reaps only services belonging to confirmed owners. A later Stop retries unconfirmed owners against the same run fence. Services started during preparation but never handed to an owner can still be reaped during startup rollback. Legacy deployments apply the same rule to the single `eos` owner.

Live owner routes are explicit supported implementations; matching port types alone cannot create a general transport. Linux private Unix sockets are the current process boundary. Platform-independent launch, equivalent Stop semantics, general external-node bridges and one compiled run plan remain target work.

## Direct-child supervision

Independent services live outside the graph and start only on an explicit manager operation. Manager shutdown stops them. Package services instead follow the selected deployment lifecycle.

### Selected package services

The `0.2.1` release schema can declare package runtime services for EOS hardware nodes. Apply reads only selected `adapter.package` and `adapter.settings.service_instance` pairs, validates their deployment-local package configuration, and records its exact digest in the immutable generated manifest. Run and Restart compare that digest before launching. IsOS deduplicates selected nodes by package ID, version, and service instance, starts each verified entrypoint as a direct child in its own session, and records a run-fenced receipt before reporting readiness. EOS receives a node-path keyed private socket handoff. Legacy `0.2.0` process nodes continue through their existing lifecycle.

Apply validates each EOS instance’s selected service dependency plan. Run resolves the plan again from the verified releases and saved graph before startup. For each declared edge, IsOS starts the provider first, waits for generation-bound health, and checks it again before spawning the dependent and returning the owner handoff. Startup rollback and Stop use reverse launch order. Each service has a 60-second generation-bound readiness deadline. Stop cancels the readiness wait between probes and rolls back candidate services. The dependency declaration governs ordering and readiness. Services receive the usual private socket handoff.

When a selected package declares a checker, Apply can reuse a passing selection receipt for the same checker, parsed configuration values, verified package receipts, selected services and external inputs. Otherwise, Apply sends the saved configuration and sorted service selection to the checker. Rejection or execution failure blocks the new generation. Run and Restart verify the recorded inputs, including the raw saved TOML digest. The draft Check scope has its own outcomes.

In graph `0.2.1`, each EOS instance has a distinct service receipt, socket and child namespace. Service configuration is still read from the deployment’s exact package pin, the same namespace validated and fingerprinted at Apply; an instance namespace does not select a separate configuration template.

Stop requests owner shutdown before terminating package services. A missing owner proof or unexpected package child exit remains unknown. The service receipt contains PID start time and run identity so a restarted manager cannot signal a reused PID or apply a stale Stop. This path currently supports Linux Unix sockets; other platform loaders remain future work.

Before a new Run, IsOS drains and clears a previous run's package-service receipt only when every recorded child is confirmed dead by PID and start time. A still-live child keeps the receipt and blocks the new Run. A failed start cleans up only a receipt belonging to that candidate run.

**Demo lifecycle verification (2026-12-13).** Build with `cargo build --bin isos --bin aether-profile --bin aether-runtime` and run `isos serve --no-ui` in an isolated profile. Through the loopback API, save a layout and verify the graph revision stays unchanged, then Check, Apply, and Run the same revision. The software demo confirmed EI Stop. With the exact MuJoCo package and its configured simulator service, `demo-mujoco` delivered two advancing 1280×720 frames on the same Run and confirmed Stop for EI and EOS. A separate Stop during service startup rolled back the candidate before it admitted a Run. The demo binds the RoboCasa base’s `twist` input to the Dispatcher’s `mobile_base` part and exposes that same hardware service for debug calls.

Selected service stdout and stderr are written to private mode `0600` files, then ingested as bounded, control-character-sanitized IsOS `package_service_output` events with the receipt's run ID, exact package pin, instance, stream, and generation. Status and Stop drain new bytes; a manager restart can continue from receipt offsets without breaking the child's output descriptors. An Apply generation also fingerprints declared external file requirements, including local native libraries, so changed bytes block Run before service launch.

Package service Unix sockets use a short Linux runtime path under `/tmp/isos-package-<uid>/`. IsOS creates and verifies this owner-private mode `0700` directory, hashes the deployment runtime path, run ID, and exact service pin into the socket basename, and records the resulting path only in the run receipt and EOS handoff. The socket and `.stop` companion are removed on Stop. This keeps Unix socket addresses within the kernel limit even when `ISOS_HOME` or qualification paths are long. A focused long-path test covers the address bound and private directory mode.

<a id="managed-component-node"></a>

**Managed component node.** The registered process type places an IsOS-managed component under `isos/process/component`. Its type declaration determines allowed capabilities, settings, ports, and lifecycle; an instance supplies stable identity, dependencies, exact package pin, and declared setting values. IsOS resolves only a verified entrypoint and supervises only its own direct child. A package-contributed process for another core is handed to that owner. No arbitrary graph command or package-ID-specific launcher is accepted.

Readiness is owner-verified. Failed readiness or unknown stop cannot become a successful run.

**Node debugging.** The CLI uses the IsOS HTTP server for graph-selected list/info and run-fenced echo/pub. IsOS performs graph/type checks, resolves the EOS instance and rechecks identity after owner delivery. The owner runtime owns passive latest-output reads and typed software input admission; the applied instance carries the explicit debug input allowlist. No tap invokes capture, changes graph routing or survives Stop. See the public debug contract and [operating commands][doc:isos.first-use.debug-graph-nodes].

Owner health probes run concurrently in stable owner order with bounded per-probe timeouts, so unavailable instances share one timeout window rather than delaying each other. EOS setup identity uses each graph-selected instance socket instead of the legacy single-owner socket.

<!-- doc-links:start -->
[doc:design.ei.runtime.sdk]: <../ei/node-host.md>
[doc:design.eos.sdk]: <../eos/node-host.md>
[doc:design.isos]: <../isos.md>
[doc:design.isos.logger]: <logs.md>
[doc:design.isos.runtime:zh]: <../../../../docs_cn/specs/core/isos/deployment_cn.md>
[doc:design.isos.sdk]: <node-host.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.catalog-http-api]: <../../../api/server/isos.md#doc-interfaces-server-isos-catalog-http-api>
[doc:interfaces.server.isos.manager-ipc-v1]: <../../../api/server/isos.md#doc-interfaces-server-isos-manager-ipc-v1>
[doc:isos.first-use.debug-graph-nodes]: <../../../start/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:nodes.isos]: <../../../architecture.md#doc-specs-nodes-isos>
[doc:packages.profiles]: <../../../start/packages.md#doc-packages-profiles>
[doc:sdk.ei.worker.package-contributed-ei-nodes]: <../ei/worker.md#doc-sdk-ei-worker-package-contributed-ei-nodes>
[doc:sdk.foundation]: <../../../api/node/foundation.md>
[doc:sdk.native]: <../../../api/node/native.md>
[doc:sdk.node.declaration]: <../../../api/node/declaration.md>
[doc:sdk.node.inspection]: <../../../api/node/registry-and-inspection.md#doc-sdk-node-inspection>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf.md>
[doc:sdk.node.saved-instances]: <../../../api/node/saved-instances.md>
[doc:sdk.node.unified-datatype-registration]: <../../../api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package.bindings]: <../../../api/package/bindings.md>
[doc:sdk.package.configuration]: <../../../api/package/configuration.md>
[doc:sdk.package.contributions]: <../../../api/package/contributions.md>
[doc:start.cli.configuration]: <../../../start/configuration.md>
<!-- doc-links:end -->
