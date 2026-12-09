<a id="ei-single-file-sdk-runtime"></a>

# Python node discovery and local routing

[EI SDK][doc:sdk.ei.authoring] · [Authoring API][doc:sdk.ei.authoring.node-authoring] · [中文][doc:design.ei.runtime.sdk:zh]

The public `ei.lib.node` package compiles an authored Python node into the existing node catalog and runs it through EI ownership. The [single-file example][doc:ei.examples.singlefilepy] contains its payload types, settings, setup declarations and behavior in one source file. All 11 executable built-ins use this path in `ei.node`; the seven gated or direct-only entries use the same compiler and retain their execution rejection codes. Public identities, settings, exact routes and owner-input restrictions are preserved. Graph declarations, settings, direct adapters and node-specific inference/translation behavior live under `ei/node/<layer>/<group>/`. Reusable context builders, model clients, EOS clients, Mission services and owner composition stay in Core; the generic SDK owns graph lifecycle.

## Setup, build and publication

`@node` runs a resource-free setup probe. Setup declares inputs, outputs, timers and optional exact local routes. The compiler validates settings representability, handler signatures, duplicate identities and conflicting payload descriptors. Typed `Payload` models generate JSON Schema; `Settings` models generate settings schema and catalog fields. Compiled validators and canonical descriptors are cached before message dispatch. Runtime reconstruction repeats setup and rejects a different declaration.

**Datatype registry:** `ei/lib/node/datatype.py` owns descriptor composition and offline schema-reference admission for declarations, package export and the System catalog. It uses the declared `jsonschema[format-nongpl]` dependency for schema dialects and format checks; typed adapters and owner semantic validation remain separate. The [shared datatype contract][doc:sdk.node.unified-datatype-registration] owns public descriptor and collision rules.

Installed modules under `ei.node` are trusted built-in discovery inputs. Discovery imports their decorated classes without opening runtime resources. It does not scan arbitrary working directories. Importing Python executes its module code, so setup purity and module trust remain author responsibilities. Package verification and Apply continue to control deployment.

## Graph publication routing

The shared [edge contract][doc:sdk.node.graph-edges] defines `publication_router_v1` admission. Its shared fixture under `contract/node/publication-router-v1.fixture.json` is intended for both Python and Rust readers. The EI SDK compiler advertises this implemented capability on executable local definitions; unavailable graph definitions do not advertise it. IsOS checks endpoint compatibility at Apply; EI validates its projection and builds output-to-input bindings without looking up node-pair routes for this path. Legacy exact routes remain available for cross-core and other explicitly supported hosts. No EOS generic router is claimed by this implementation.

Binding chooses a single-target path or fan-out and creates one logical FIFO backlog per destination input, shared by all producers. Every target validates/owns its value independently, so one handler cannot mutate another consumer's value. Handlers receive only payloads. Source bookkeeping supports run fences and diagnostics, rather than requiring applications to inspect publisher identity. The graph does not add a join or source-aware handoff when several producers share an input. This FIFO path implements neither priority scheduling nor delivery rate caps; Apply rejects those controls, while minimum-rate preferences remain advisory.

The owner compiles graph inputs with `Runtime.bind_input()` before startup. Graph bindings call `Runtime.admit()` rather than recursively invoking handlers; subsequent explicit `Runtime.input()` calls on those bound ports use the same FIFO admission. Capacity and byte bounds come from the destination instance's validated execution settings; a source publication uses its configured deadline across admission waits. Full queues wait with cancellation and generation fencing. Fan-out apportions the remaining publication budget to each remaining target, and a rejected target does not skip later targets. Successful admission does not wait for callback completion. Already admitted targets are not repeated when a subsequent target blocks or fails. Slow consumers can delay their producer, and a partial fan-out is neither rolled back nor automatically retried. Stop wakes waiting admission and cancels pending work. The existing owner activation receipt path separately waits for its established output evidence; queue admission alone is not an EOS acceptance receipt.

EI adds no hardware-status pool: EOS owns observation retention, and these queues are transient node delivery. **Target design — not implemented:** asynchronous external-worker publications, complete service/action protocols and explicit feedback boundaries remain later work for EI. The shared contract/fixture allows a Rust EOS implementation to adopt the same compatibility and multiplicity rules after implementing its own admission, queues and Stop proof.

## Ownership and concurrency

Construction prepares a node without calling `on_start`. The EI owner constructs every node and binds graph routes before starting SDK nodes. Startup publications are buffered until the graph is ready, bounded by each source instance's `execution.queue_capacity` and `execution.queue_bytes`; publication admission uses its configured timeout. A generation fence rejects emissions from a previous run. It closes publication admission before Stop; active admission/callback work must quiesce, while pending queue entries are cancelled rather than guaranteed delivery.

Each node has one serial callback lane. Graph delivery uses the FIFO admission path above. For explicit local `Runtime.input()` calls on unbound standalone inputs only, `direct` input runs synchronously on the caller and preserves downstream rejection. `queue` admits into a bounded per-input backlog and rejects overflow. `latest` replaces that input's pending value. Both background policies share one worker. They report admission rather than completion; a later callback failure makes readiness false. Timer callbacks use the same serial lane and coalesce while pending. Rates describe scheduling intent, not guaranteed throughput.

The effective task limit bounds `spawn` work: `execution.task_limit` overrides the decorator when set, otherwise the declaration is preserved. Task callbacks receive a cancellation event and own their I/O cleanup. Tasks may publish through the validated output handle; authors must synchronize any mutable state shared with the callback lane. Handlers and lifecycle hooks are synchronous. An asynchronous function or returned awaitable is rejected. Use cooperative tasks for blocking I/O.

`Reject` signals a recoverable domain refusal. Schema failures and queue overflow also reject admission. Other callback exceptions record a failure, fence subsequent work and cancel owned tasks. Diagnostics record the exception type and reviewed identities without logging raw payloads. Output history retained by the owner is bounded. Direct fan-out remains sequential: an earlier consumer can have accepted a value before a later consumer rejects it; this is not an atomic transaction.

## Stop and clock domains

Stop first closes node admission, cancels tasks, clears pending work and runs `on_stop` to interrupt owned I/O. It joins callbacks, scheduler, worker and tasks within the configured deadline. A deadline or cleanup failure produces an unconfirmed Stop; the owner retains references and returns failure instead of proving quiescence. An author must make external I/O cancellable and must not leave unmanaged threads behind. A later explicit Stop retries a completed failed cleanup hook; hooks must tolerate partially released resources. Live or successful hooks are not repeated. Stop timeout can be a bounded positive constant or the name of a numeric settings field constrained to (0, 60] seconds; a non-null `execution.stop_timeout_s` takes precedence. Inference retains its one HTTP service worker; the SDK Stop hook interrupts and joins it using the configured timeout. Backend request failure remains a retained result rather than failing the graph node. Recoverable input errors use `Reject`; publication or unexpected callback failures close readiness.

Injected clocks preserve the source/local measurement domain. Lifecycle deadlines use host monotonic time so a paused simulation clock cannot prevent cancellation. Do not subtract timestamps from unrelated domains.

The external `ei.owner.stage.v1` worker adapter supports direct synchronous exchanges. It rejects timers, queued/latest inputs, spawned tasks and startup publications because that protocol has no unsolicited output lane. It also rejects owner-only inputs because package node metadata cannot preserve their graph-admission restriction. Local SDK runtime capabilities do not imply support on every worker carrier. EI-to-EOS commands remain subject to configured routes and EOS dispatcher admission.

## Discovery and composition

[Runtime][doc:design.ei.runtime.runtime] · [中文][doc:design.ei.runtime.sdk:zh] · [Built-in SDK][doc:sdk.ei.authoring.compiled-definitions] · [Library SDK][doc:sdk.ei.library.foundation]

System recursively discovers decorated classes only from the trusted installed `ei.node` package once at startup. The SDK compiles their resource-free setup into `NodeDefinition` metadata. Definitions are sorted and validated before a read-only inventory is published; an invalid descriptor prevents a partial inventory. Setup catalog, placement lookup, settings admission, graph availability, bridge/route/schema claims and runtime construction consume this same inventory. Package contributions still enter only through IsOS-verified package stores and retain their ABI/worker protocol.

Each Run validates the immutable graph projection, constructs selected instances with the current run/revision and effective settings, and checks readiness. Availability codes preserve planner and direct-only rejection. The owner callback preserves existing output routing; metadata does not synthesize new edges. Startup rollback and Stop retain existing cleanup and unconfirmed-stop behavior. Discovery never probes a backend and does not load native libraries or model weights.

## Local delivery and activation

**Scope:** The stage composition below is a reusable process-local StageRuntime, not the current authored Mission-to-EOS graph. Its value and direct-call contracts belong to the [worker SDK][doc:sdk.ei.worker].

<a id="stage-composition-and-runtime-values"></a>

**Stage composition and runtime values:** Discovery → evidence admission → context → mission selection → proposal → execution bookkeeping → Link → EOS forms the control loop. EOS results return to evidence and mission state; monitoring reports backend health and degradation. [Worker and stage reference][doc:sdk.ei.worker] owns shared values, catalog, and ports; each node page owns its runtime defaults.

<a id="admission-error-and-compatibility-behavior"></a>

**Admission, error, and compatibility behavior:**

**Normal:** A complete discovery generation makes link ready; evidence moves through perception and context; a selected mission produces a proposal; the execution interface resolves and validates an exact primitive before Link submits it; EOS terminal result returns as evidence. **Empty:** no mission or optional observation leaves stages idle without inventing data. **Malformed, duplicate, stale:** reject at the owning stage with stable event code, node ID, and correlation ID. **Unavailable and partial:** required discovery blocks readiness, optional model/memory sources degrade. **Timeout and cancellation:** preserve pending or failed state until terminal EOS evidence; never infer physical completion. **Restart:** load checkpoints, create a new run ID, rediscover EOS, and reconcile unresolved operations without replay.

The source-edge scheduler may prioritize and cap evidence delivery. Overflow of a bounded observation or context queue is counted and logged; terminal result events are never silently discarded. Execution uses the current registry and retains durable operation identity. EI no longer has a safety stage or emergency bypass.

<a id="activation-data-pass-mvp"></a>

**Activation data pass MVP:** The IsOS-triggered demo path enters EI at the private owner `/v1/activate` route. The owner evaluates the declared input → intent nodes in order against the selected graph and run. These stages carry the activation envelope unchanged; no EI stage chooses joint values. The existing managed worker continues to provide process readiness and lifecycle. The owner forwards only while that worker is live and the EOS owner socket for this Run is available. EOS then owns command admission and mock arm motion. The owner socket serializes Activate and Stop, so Stop closes new event admission before reaping the worker. An uncertain EOS transport outcome is surfaced to IsOS and is never retried by EI.

The saved graph remains intent → EOS. The [IsOS projection adapter][doc:interfaces.server.isos.ei-to-eos-projection-compatibility] preserves compatibility with the unchanged EOS reader through a guarded source label; it does not execute an EI safety stage.

<a id="arm-status-observations"></a>

**Arm-status observations:** EI arm-status node types can process explicitly delivered typed observations through local graph edges. The owner no longer polls EOS or serves `/v1/monitor`; the current demo reads the EOS status pool through IsOS. Missing stage inputs do not form edges and receive no values. The owner still checks the complete activation path before forwarding to EOS.

The target main chain is a logical cognition loop, not an implemented cyclic authored graph. Current local stage composition is a DAG; feedback requires explicit state/event ownership and bounded Mission iterations. Global neural model management, tools, learned EI skills, belief and independent evaluation remain source placeholders, not graph nodes.

<a id="registered-context-chain"></a>

**Registered context chain:** The registered graph path is part status → part context → context compiler → model inference → semantic-action translator → primitive proposal. Compile and inference poll are explicit owner inputs; telemetry updates alone do not trigger model calls. The compiler request also arms the translator, binding result acceptance to the selected request/context identity. Mission execution and EOS submission are not connected by this path. The process-local composition described above retains its separate internal observation store and stage schemas. Removed public admission, intent-context and arm-state nodes are not required by the new graph chain.

**Debug snapshots:** The System owner's `node_debug.py` registers the selected runtime ports before start, captures one bounded immutable snapshot per output from the normal publication callback and assigns a per-port sequence under its own short lock. Reads never call a node callback. Media/large payloads retain summaries. Debug publication requires the instance allowlist and uses ordinary typed runtime input admission. Lifecycle fencing and worker liveness are checked before access; IsOS rechecks the run after delivery. [The server contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] owns exact fields and errors.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Context, inference and mission execution][doc:design.ei]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [External discovery and observation admission](bridge.md)
  - [Context and prompt assembly](context.md)
  - [Decision: from Mission meaning to primitive execution](decision.md)
  - [Model clients and inference lifecycle](inference.md)
  - [EI library interfaces](library.md)
  - [Memory and recall](memory.md)
  - [Mission scheduling and lifecycle](mission-queue.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [Mission runtime supervision and recovery](supervision.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:design.ei.runtime.sdk:zh]: <../../../../docs_cn/specs/core/ei/node-host_cn.md>
[doc:ei.examples.singlefilepy]: <../../../../ei/examples/README.md#doc-ei-examples-singlefilepy>
[doc:interfaces.server.isos.ei-to-eos-projection-compatibility]: <../../../api/server/isos.md#doc-interfaces-server-isos-ei-to-eos-projection-compatibility>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../../api/server/isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:project]: <../../../../README.md>
[doc:sdk.ei.authoring]: <node-sdk.md>
[doc:sdk.ei.authoring.compiled-definitions]: <node-sdk.md#doc-sdk-ei-authoring-compiled-definitions>
[doc:sdk.ei.authoring.node-authoring]: <node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library.foundation]: <library.md#doc-sdk-ei-library-foundation>
[doc:sdk.ei.worker]: <worker.md>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.unified-datatype-registration]: <../../../api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
<!-- doc-links:end -->
