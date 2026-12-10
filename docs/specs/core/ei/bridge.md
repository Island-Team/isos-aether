<a id="ei-bridge-design"></a>

**Runtime scope:** This page describes reusable domain mechanisms. The current graph owner and its explicit node composition are described in [runtime supervision][doc:design.ei.runtime.runtime]; the retired standalone Agent no longer starts these services automatically.

# External discovery and observation admission

Bridge owns external observation admission, EOS discovery and operation exchange, operator projections and backend health. Cognition and Mission consume validated domain values; System composes their services. Wire shapes belong to shared contracts and the server/SDK references.

[Context, inference and mission execution][doc:design.ei] · [Server contract][doc:interfaces.server.ei] · [EOS client SDK][doc:sdk.ei.library.eos-client-calls]

<a id="link"></a><a id="fleet"></a><a id="registry"></a><a id="doc-design-ei-runtime-bridge-discovery-and-registry"></a>

## Discovery and registry

Link owns one EOS client per configured stable robot alias. Initialization publishes a complete generation of runtime identity, devices, resources and versioned capabilities. Forced rediscovery replaces that alias atomically while preserving other aliases. Before initialization, discovery-dependent reads fail rather than returning authoritative empty data. Required discovery failure blocks execution; EI never starts an implicit simulator or replaces a failed endpoint. Closing a client invalidates its discovery and registered bindings before releasing the gRPC channel; reuse requires complete fresh discovery.

The registry joins discovered bindings with canonical action schemas. Only ready bindings enter executable lookup; degraded and unavailable bindings remain available for diagnostics. Unknown versions, malformed targets, missing required limits and duplicate compound identities fail admission. Resolution preserves robot alias, scope and device identity and rejects ambiguity. A canonical schema alone cannot invent a device or executable capability.

Operator visibility and planner visibility are separate filters. Operator-only primitives do not become model guidance. Native EOS skills have their own metadata catalog: unavailable discovery replaces stale claims with a degraded snapshot, malformed metadata rejects, and planner-hidden dependencies keep a skill out of planner guidance. Coordination selects ready candidates from the same current registry.

**Limits.** The first configured endpoint supplies the aggregate scene projection. Discovery does not establish zone or station reachability.

<a id="contracts"></a><a id="perception"></a><a id="doc-design-ei-runtime-bridge-observation-admission"></a>

## Observation admission

Link starts resource watches before the initial read, rereads after notifications and performs bounded periodic rereads to cover missed notifications. Camera capture is explicit. Only canonical-schema-valid typed snapshots reach admission. Contract loaders are read-only consumers of root contract resources; duplicate schema identities, invalid registries and typed/schema disagreements fail before state changes.

Admission bounds both queued work and per-kind history. Replaceable state coalesces by kind and source; an identity not yet admitted is rejected if its first entry would exceed capacity. Events such as hearing, faults and primitive results retain event semantics. Distribution exposes read-only projections without transferring queue ownership. Draining completes each dequeued item; shutdown cancels blocked waits and fabricates no final observation.

A disconnect retains the last typed snapshot without making it fresh. Source sequence, measurement clock and attribution survive admission. Empty history, absent devices, disabled sensors and an empty scene remain distinct. Model-facing semantic rendering and context omission rules belong to [context assembly][doc:design.ei.cognition.context], not the source snapshot. Raster maps have checked types but no implemented producer or admission path.

### Unified evidence windows

The internal `EvidenceSample` and versioned `EvidenceWindow` representation preserves modality, source and calibration provenance, frame, units, capture and arrival times, sequence, uncertainty, validity and a modality-checked payload. Numeric payloads retain their shape; floating values must fit the finite range of their declared dtype. Semantic events admit at most 64 attributes, with string values limited to 4,096 Unicode characters. Image and depth resources are content-addressed references, not fetched data.

`align_evidence` groups asynchronous samples around an explicit decision time within a bounded capture-time window. It excludes stale samples, rejects future or duplicate source identities, and represents a missing requested modality with `present=false` and empty samples. It does not interpolate, coerce modalities into a shared numeric shape, fetch resource bytes or perform learned fusion. This typed foundation does not replace the current EOS ingestion path or admit actuator commands.

<a id="execution"></a><a id="doc-design-ei-runtime-bridge-operation-identity-and-reconciliation"></a>

## Operation identity and reconciliation

ActionExecutor resolves an exact current capability and validates arguments before Link submits it. It checkpoints an owner-only operation identity before submission. Submission acceptance is pending; only a matching terminal EOS receipt settles the operation. Rejection, failure, cancellation, timeout and unknown outcome remain distinct from success.

Lost replies or watches trigger lookup of the original identity. Failed reconciliation preserves uncertainty and fences later writes; restart queries pending identities without resubmission. Explicit cancellation applies only to cancellable operations and waits up to five seconds for a terminal boundary. Link preserves EOS transport status and releases its channels on close. Mission owns Plan revisions and scheduling; Bridge owns the operation exchange and durable execution bookkeeping. EI does not add a physical safety gate or bypass EOS Dispatcher.

## Operator projections

Each replaceable store owns an immutable snapshot and increasing in-process version. A subscriber receives its current value, then only newer replacements. Empty stores publish no invented domain value; Stop ends waits without a final fabricated frame. Stable robot/device keys prevent similarly named devices from merging. Catalogs sort deterministically, preserve source attribution and distinguish an empty scene from no scene received.

Typed external handlers and serialization live under core/bridge/operator; domain records remain with Cognition, Mission and Bridge. Request validation precedes mutation. The server listener failing to bind fails startup. Client disconnect cancels stream waits. A valid negative EOS acknowledgement remains a result; transport or malformed acknowledgement remains an exchange failure. Dropping a follow-up observation under queue saturation cannot alter the acknowledgement already returned.

The Ink TUI consumes IsOS process/readiness/log projections and sends lifecycle requests through IsOS. It does not connect directly to EI operator streams or supervise EI children. Client presentation and reconciliation algorithms belong to the [workbench][doc:design.isos.ui.webui].

<a id="health"></a>

## Backend and progress monitoring

A supervised heartbeat probes backends sequentially, records one fault per threshold-crossing failure episode and forces complete rediscovery after failure. Recovery clears the counter and emits recovery evidence. For an active Mission, both locally measured result age and Mission age must reach the stall threshold before reporting a stall. Local monotonic durations—not EOS timestamps or wall-clock changes—drive this decision. A fresh result or completed Mission re-arms detection. Monitoring interrupts cognition once per episode and issues no physical Stop.

<a id="cpu-owner-data-lane"></a><a id="eos-ei-dataflow-results"></a><a id="doc-design-ei-runtime-bridge-cpu-owner-data-lane"></a>

## CPU owner data lane

System separates data-session mechanics, private Unix exchange and bounded logs. Concrete activation and receipt-path policy lives beside the trigger node; Core delegates with owner state and callbacks rather than embedding built-in IDs.

Linux owner adapters reuse persistent Unix streams and sealed immutable memfd snapshots through isos-foundation and isos_foundation.transport. The [infrastructure contract][doc:sdk.infra] owns framing, peer/run admission, descriptor rules, budgets and fallback. Each owner has a separate bounded data listener, so incomplete frames and idle clients do not occupy its lifecycle socket. Dispatch retains owner locking and serialized state mutation; an independent transport does not make domain execution parallel.

EI caches one outbound channel per owner path and run/revision. Concurrent first publishers share its pending handshake. A short cache lock protects replacement and eviction without covering socket I/O; Stop clears the cache and shuts down sockets to wake blocked handshakes and replies. A failure can evict only the same channel, never a later replacement.

Received mappings release before domain dispatch/acknowledgement. Connection and frame waits are bounded. Stop closes admission and all sessions; new runs use fresh identities. Uncertain exchange is never replayed through the legacy socket. Immutable snapshots avoid mutable reuse races but still incur allocation, copying, sealing and mapping. Current adapters parse JSON and expose no general raw tensor/image node port or GPU carrier.

**Qualification.** Real owner/process and local EOS-stub checks establish operation identity, reconciliation, fencing and Stop behavior; they do not establish physical motion or whole-deployment latency. Reproduction belongs to [development checks][doc:contributing.verify-the-changed-boundary]. General binary graph delivery and sustained installed-backend qualification remain roadmap work.

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Context and prompt assembly](context.md)
  - [Decision: from Mission meaning to primitive execution](decision.md)
  - [Model clients and inference lifecycle](inference.md)
  - [EI library interfaces](library.md)
  - [Memory and recall](memory.md)
  - [Mission scheduling and lifecycle](mission-queue.md)
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [EI Agent runtime supervision and recovery](supervision.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.context]: <context.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:design.isos.ui.webui]: <../isos/workbench.md>
[doc:interfaces.server.ei]: <../../../api/server/ei.md>
[doc:sdk.ei.library.eos-client-calls]: <library.md#doc-sdk-ei-library-eos-client-calls>
[doc:sdk.infra]: <../../../api/node/infra.md>
<!-- doc-links:end -->
