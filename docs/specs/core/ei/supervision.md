<a id="ei-runtime-design"></a>

# Mission runtime supervision and recovery

[中文][doc:design.ei.runtime.runtime:zh]

## EGI Agent terminology

**EGI** means **Embodied General Intelligence**. **EGI Agent** is the EI runtime in this repository. It hosts configured models and coordinates perception, context, planning, memory, missions, primitive execution, and recovery.

```mermaid
flowchart LR
  model["Configured model"] --> ei["EI runtime"] --> eos["EOS capability and safety gate"] --> action["Device action"]
```

EI owns cognition and execution bookkeeping. EOS owns device integration, final command admission, and physical safety. IsOS owns the saved graph and supervised process lifecycle. Public commands and configuration use the `ei` package and paths described in the [EI overview][doc:design.ei].

EI has three domains: Cognition (`core/cognition`), Mission (`core/mission`) and Bridge (`core/bridge`). System (`core/system`) provides composition and lifecycle support. Model inference and context preparation belong to Cognition; task workflow, planning and memory belong to Mission; external transport and bounded observation retention belong to Bridge.

## Runtime composition and module boundaries

For the target graph hierarchy and per-kind operator behavior, start at the node catalog. This page records the **current Python module implementation** and its algorithm, without redefining stage payload contracts.

```mermaid
flowchart LR
  eos["EOS resources"] --> link["Link: validate transport data"]
  link --> perception["Perception: admit and retain evidence"]
  perception --> context["Context: render bounded model state"]
  memory[("Memory")] <--> context
  context --> decision["Decision: mission and plan progression"]
  missions[("Mission table")] <--> decision
  decision --> execution["Execution: resolve and track operations"]
  execution --> link
  link --> eos
  health["Backend health"] --> perception
  supervisor["Supervisor"] --> link
  supervisor --> perception
  supervisor --> decision
```

## Ownership map

| Module | Owns | Does not own | Focused reference |
|---|---|---|---|
| `core/bridge/eos` | EOS channels, validated discovery generations, resource and call transport | planning or action policy | [Link][doc:design.ei.runtime.bridge.discovery-and-registry] |
| `core/bridge/observations` | admission queue, bounded observation history, current replaceable evidence | source truth or prompt wording | [Perception][doc:design.ei.runtime.bridge.observation-admission] |
| `core/cognition/context` | deterministic prompt sections and total dynamic-message budget | observation storage or model invocation | [Context][doc:design.ei.cognition.context] |
| `core/bridge/eos/primitives.py` | resolved primitive catalog and planner-visible signatures | transport or native-skill execution | [Registry][doc:design.ei.runtime.bridge.discovery-and-registry] |
| `core/mission/queue` | mission admission, priority, documents, checkpoints and lifecycle | plan inference or primitive execution | [Missions][doc:design.ei.mission.missions] |
| `core/mission/decision` | model lanes, semantic plans, step progression and results | primitive authority | [Decision][doc:design.ei.mission.decision] |
| `core/mission/decision` | optional profile DAG market, device bidders and zone leases | capability invention or execution bypass | [Coordination][doc:design.ei.mission.decision] |
| `core/bridge/operations/execution.py` | exact invocation resolution, argument validation and operation bookkeeping | physical safety policy | [Execution][doc:design.ei.runtime.bridge.operation-identity-and-reconciliation] |
| `core/mission/memory` | working, episodic and reviewed reference records, plus vector recall when available | mission authority | [Memory][doc:design.ei.mission.memory] |
| `core/system/supervisor` | task start, readiness, restart observation and stop signaling | domain state | [Supervisor](supervision.md#supervisor) |
| `core/system/composition.py` | construct collaborators, register entries, close resources | subsystem algorithms | this page |

`core/system/` also holds EI's launch, setup, owner control, node registry, native node lifecycle, and local stage delivery implementations. The root keeps only the launch and setup command entrypoints; `reader_features.py` stays there so capability probing does not import the runtime.

Core package initializers explicitly export services. Single-module boundaries use ordinary files: `core/system/builtins.py` owns built-in discovery and construction, while `core/mission/{evaluation,skills,state,tools}.py` retain explicitly unavailable factories until their implementations exist. Their Python import paths are unchanged. Context publication and persisted section ordering are split between `core/cognition/context/{runtime,order}.py`; Mission queue and serial decision implementations are `core/mission/queue/queue.py` and `core/mission/decision/decision.py`. Pure plan edits/dependency admission live in `decision/plan.py`, and reusable model-facing rendering lives in `decision/context.py`. The common unavailable-factory helper is `core/_planned.py`. These are reusable owner/operator services, not built-in node declarations.

The future manager, tools, learned EI skills, general state builder and evaluator have unavailable factories under `core/cognition/model` and `core/mission/{tools,skills,state,evaluation}`. They raise `NotImplementedError`, are absent from the node catalog and never serve as fallback executors. Existing model-provider protocols and bindings stay in use until the manager is implemented.

## End-to-end data lifecycle

1. Composition resolves configuration and shared schemas, creates one client per stable backend alias, and builds stores beneath the resolved state/cache roots.
2. Link performs mandatory discovery. A complete validated generation replaces the prior backend snapshot; partial discovery is never published.
3. EOS resources and operator hearing become attributed `ObservationRecord`s. Event observations queue in order; replaceable state coalesces by identity.
4. Context reads snapshots and renders configured sections under one budget. Rendering may round or summarize values, but never mutates typed source state.
5. A bounded mission table selects one ordinary mission, or coordination admits multiple profile jobs when explicitly enabled. Model output remains a proposal.
6. Every workload invocation names a backend and device, resolves against the current registry, passes caller visibility and argument-shape checks, and only then reaches link. EOS acknowledgement is recorded as evidence.
7. Results return through perception, update plan/mission state, checkpoint working memory, and inform the next decision boundary. Concluded plans enter episodic memory; only an operator promotion enters reference memory.
8. A separately supervised backend-health task refreshes discovery and status and reports connectivity degradation; it does not enforce physical bounds or engage an emergency latch.

## Lifecycle and degradation

`launch()` composes only configured subsystems, starts them through the supervisor, waits for readiness, serves health while running, then signals one shared stop event and closes non-supervised resources. Optional skill/model discovery, vector recall, docs retrieval, proposer and coordination may degrade without changing the primitive authority chain. A required backend discovery, schema, configuration or storage failure is surfaced rather than replaced with invented data.

Empty observations render as absent sections; an empty mission table waits; unknown targets and malformed model actions fail closed. Oversized collections are bounded with explicit omission counts. Duplicates are either idempotently ignored by identity or rejected where uniqueness is contractual. Timeouts and cancellation never synthesize success. Restarted supervised tasks receive a new readiness event, while durable mission and memory recovery follow their focused documents. Raster-map contracts are reserved types only: there is no map source, storage, prompt section or northbound producer in the current runtime.

## Architectural invariants

**Routing identity:** Stable backend aliases are routing identities; EOS UUIDs detect process generations and are not operator targets.

**State ownership:** Bridge projects state and submits typed requests; it does not own core state.

**Storage:** Mutable data is written below resolved `data/` roles, never source, config or shared-resource roots.

**Dependencies:** The dependency contracts in `pyproject.toml` keep core logic behind injected protocols rather than provider SDKs or northbound handlers.

## Internal protocols and handoff

<a id="architecture"></a>

**Architecture:**

```mermaid
flowchart LR
  Seams --> Consumers["Injected core consumers"]
  Backend["Backend session"] --> Handoff["BackendSessionHandoff"]
  Handoff --> Consumers
  Notify["WaitSet"] --> Consumers
```

<a id="owned-modules"></a>

**Owned modules:** `core/system/backend_handoff.py` defines `BackendSessionHandoff`, the process-local handoff of admitted missions, an active plan, and bounded observation state across a backend rebind. `core/bridge/execution_types.py` defines `ActionInvocation`, `StepContext`, and `ExecutionResult`, which carry one requested action through execution validation and bookkeeping to an optional backend acknowledgement.

`core/cognition/model_types.py` defines the `DecisionModel` protocol consumed by planning without coupling core code to one provider. `core/mission/recall.py` defines the `RecallIndex` protocol used by memory with either the optional vector index or another implementation. `lib/notify.py` defines `WaitSet`, a small broadcast notification primitive used by replaceable stores. `core/bridge/skill_types.py` holds the leaf skill protocol values. These placements remove the former `internal` package while preserving leaf foundation dependencies.

<a id="data-flow"></a>

**Data flow:** A producer constructs an internal value from already validated domain data and passes it across an injected protocol. An action invocation preserves the primitive name, stable robot and device target, arguments, and intent; step context adds mission origin and execution context; the executor returns a result that distinguishes admission, refusal, backend acknowledgement, and egress failure.

Before backend-owned clients, watchers, and registries are replaced, composition deep-copies admitted missions, the active plan, and bounded observation state into the handoff. The next session consumes isolated copies and clears the pending values; its monotonically increasing revision identifies a new capture. Model and recall calls return their protocol results to decision or memory owners, which decide persistence and operator projection. `WaitSet.notify_all` wakes current waiters after a store version changes; consumers always reread owner state after waking.

<a id="conditions"></a>

**Conditions:** Normal calls preserve typed values without adding policy. Empty optional targets and acknowledgements remain explicit: a validated result may carry a backend rejection acknowledgement, while a validated result without an acknowledgement represents egress failure and must not be treated as success.

Malformed data should have been rejected at the owning boundary; protocol implementations may still raise their documented provider, storage, or transport failures. Missing implementations disable the dependent feature through composition rather than a hidden fallback. `WaitSet.wait` returns `False` on timeout and `True` on notification; callers must tolerate a wake followed by unchanged or replaced state.

Restart creates new protocol implementations and a new backend handoff; no object in this package is durable. Cancellation and shutdown are controlled by the owning subsystem. Recall implementations must close their resources, model implementations must release provider resources when applicable, and waiters must be allowed to exit through their owner's stop condition.

<a id="related-documentation"></a>

**Related documentation:** See [module map](supervision.md) for dependency direction, [link design][doc:design.ei.runtime.bridge.discovery-and-registry] for backend sessions, [decision design][doc:design.ei.mission.decision] for model and action consumers, [execution design][doc:design.ei.runtime.bridge.operation-identity-and-reconciliation] for execution results, and [memory design][doc:design.ei.mission.memory] for recall implementations.

## Source foundations and current model adapter

`core/cognition/model/binding.py` owns the existing configured model adapter and `core/cognition/model/client.py` owns its provider client. Provider DTOs and `DecisionModel` live in `core/cognition/model_types.py`; `RecallIndex` lives in `core/mission/recall.py`. The planned manager factory is still unavailable: moving the working adapter does not implement global model scheduling or weight lifecycle.

Reusable context, provider exchange and prompt records live in the owning `core/cognition/` modules; node-owned context settings/adapters and inference request/control/result values live under `node/cognition/{context,model}/`; Mission, Plan and recall values live in `core/mission/{records,plans,recall}.py`; observation/perception and backend/lifecycle values live in their owning `core/bridge/` modules. `core/bridge/eos/primitives.py` owns the discovered primitive registry, and `core/bridge/skill_types.py` owns EOS skill protocol values. Action execution and durable operation records belong together under `core/bridge/operations/{execution,ledger}.py`. System imports and wires these owners rather than storing their domain models or algorithms.

`lib/observability/logging.py`, `events.py` and `policy.py` compose the [shared foundation][doc:sdk.foundation] with EI context, reviewed event emission and event-field policy. Domain modules use these leaf foundations; they do not maintain competing sinks or event envelopes. Existing on-wire event meanings remain governed by the [event interface][doc:interfaces.server.ei.ei-local-diagnostics].

<a id="doc-design-ei-runtime-runtime-local-clock-foundation"></a>

## Local clock foundation

`lib/clock.py` is an EI compatibility facade over the [shared native clock contract][doc:sdk.foundation]. It retains injected application/test clocks while the default system clock and UTC formatter use the shared implementation.

Use UTC for local event timestamps, persisted chronology and receipt attribution. Use monotonic readings for local durations, deadlines, elapsed time, cooldown and duplicate-suppression windows. Monotonic values belong to one declared clock domain and ID; they are not portable UTC timestamps, and unrelated domains, host boots or simulator epochs cannot be compared or converted into UTC by subtraction. Tests may inject independent wall and monotonic clocks to prove that a wall-clock adjustment does not change a local interval.

Observability logging and `EventSink` accept `clock=`; duplicate suppression measures monotonic time. Perception admission accepts an injected clock for local receipt time while retaining source metadata. Isolated direct nodes accept `clock=` for local deadlines/rate windows and default UTC, retaining their existing `now=` test seam. The owner-local node runtime uses the same foundation for its deadlines and timestamps.

Planner execution durations use the injected monotonic clock. Its local running-Mission start is nonpersisted; the UTC start remains display/history metadata. Stall monitoring compares that local start with locally admitted result age, so a source timestamp from another domain or a wall-clock jump cannot fabricate a stall.

The periodic direct robot context uses local monotonic request start times to set the earliest next request. It waits for the active decision and any resulting command to settle before selecting the next evidence bundle. If settlement takes longer than the interval, the next request can start immediately and the schedule resumes from that start time. There is no queue of missed ticks.

Bridge preserves EOS sample timestamps, source clocks and provenance unchanged. Never subtract an EOS/source monotonic reading from the EI monotonic clock or infer a cross-host mapping. The shared alignment library does not automatically introduce a runtime synchronization service or change existing sample wire contracts; source-time freshness still follows its owning contract.

## Configuration, logging, and recovery

EI resolves its configuration root from `--etc` or `EI_ETC` before constructing runtime modules. A missing root aborts startup. `ei.toml` contains model bindings, mode overrides and prompt data; legacy split model/mode/profile overrides remain supported. `prompt.toml` is the model-prompt source. `missions.toml` can define a strict whitelist of canonical named missions and protected plans; `[decision] load_mission_templates` defaults to `false`. IsOS selects component launch paths and passes the managed EI configuration root as `EI_ETC`; EI reads its declared shared resource roots to locate EOS contracts and schemas.

The dotenv reader treats a missing file as an empty overlay, ignores comments, blank lines, and malformed assignments, and preserves existing process variables. It reports only variable names loaded and never evaluates shell syntax. Secrets stay in environment lookup and are absent from structured config output.

## Logging and state

One sanitized event flows to the local core JSONL file and, for standalone runs, the configured console. Unknown logging keys fail validation. Before any sink sees an event, recursive sanitization redacts secret-bearing keys and URLs, excludes primitive arguments, arbitrary results, prompts, transcripts, provider payloads, images, and audio, and bounds nested data. Correlation and lifecycle context is scoped to a request or execution.

In a source checkout the single core file is `data/ei/log/<deployment>/ei.jsonl` (`local` for standalone runs). Each JSON line contains timestamp, level, source, message, and optional event code, run ID, correlation ID, and sanitized fields. The source is an EI node ID or `ei.owner_service.py@aether-v0.2.3` for system code. IsOS reads this file directly. The local file captures `DEBUG` and higher by default; the console normally starts at `WARNING` and shows startup and shutdown at `INFO`. `--log-level` and `[logging]` change verbosity.

The model client accepts text and supported images, converts images to MIME data URLs, and emits chat-completions requests. Non-stream replies require a usable choice; streaming consumes valid SSE deltas and closes the response. HTTP, URL, timeout, decode, malformed JSON, empty-choice, and interrupted-stream failures become `ModelClientError` with bounded details. Missing usage fields never alter returned text.

<a id="doc-design-ei-runtime-runtime-event-mapping-and-durable-recovery"></a>

## Event mapping and durable recovery

The [owner event interface][doc:interfaces.server.ei.ei-local-diagnostics] defines the external record; the [JSONL fixture][doc:ei.tests.fixtures.jsonl-events] shows representative records.

<a id="mapping-and-ordering"></a>

**Mapping and ordering:** An owner-local 256-key monotonic table suppresses only repeated noncritical diagnostics for up to 60 seconds and reports a bounded count. Startup, ready, state changes, first warning/failure, unknown outcome, terminal and Stop failures bypass suppression. The current `_RepeatSuppressor` has a 4,096-entry local-file policy; the closed lifecycle emitter keeps its separate typed-field and suppression rules. On table eviction and shutdown, flush safe counts without blocking stop. A shared write failure increments a bounded owner counter; that failure does not change EOS actuation state.

<a id="durable-operation-recovery"></a>

**Durable operation recovery:** `OperationLedger` atomically reserves an ID before EOS Submit and retains pending entries after uncertain transport outcomes. Recovery queries `GetOperation` with the same ID and settles only a matching terminal receipt. `operations-history.json` and each per-ID index precede the operation payload, so missing checkpoints are detected. Reservations preserve EOS robot identity and graph revision; terminal state cannot be rewritten. Managed startup preserves incomplete Mission state before restoration. EI has no latch files or reset authorization.

## Supervision and external endpoints

`core/system/owner_service.py` owns lifecycle HTTP dispatch and owner state. `owner_logs.py` owns bounded diagnostic reads/appends, `owner_bridge.py` owns the independent data listener, and `owner_transport.py` owns private Unix HTTP exchange. Activation and receipt-path policy live in `node/bridge/input/trigger_owner.py`; System delegates with the current state and transport/logging callbacks. Core contains no concrete built-in type IDs, and this split preserves the existing run fences, receipt checks and Stop boundary.

EI connects only to explicitly configured external EOS endpoints. It does not launch an embedded device playground, expose a sandbox media proxy or switch to simulated hardware after connection failure. For development, run EOS with its mock hardware and select that EOS endpoint; unit tests may continue to inject doubles without creating a production runtime route. Endpoint selection and recovery belong to Bridge configuration, while physical adapters and their lifecycle remain EOS-owned.

A missing endpoint or failed required discovery keeps the backend unavailable and blocks execution; a stale snapshot is never promoted to fresh state. Bridge monitoring reports connectivity and progress. EI startup, readiness and shutdown remain responsible for its own model clients, stores, operator listener and supervised tasks. The [first-use guide][doc:ei.first-use] owns configuration and commands, and the [Bridge design][doc:design.ei.runtime.bridge] owns exchanges and operation reconciliation.

<a id="supervisor"></a>

**Supervisor:**

<a id="registration-and-state"></a>

**Registration and state:** A `SubsystemSpec` contains a unique name and an async entry callable receiving `(ready, stop)`. The entry initializes, sets `ready`, then normally runs until `stop`. `_Runtime` stores the task, fresh readiness event, state, first-ready time, cumulative restarts/failures and last error. Duplicate names in the input list collapse in the internal mapping; composition must therefore guarantee name uniqueness.

<a id="start-and-readiness"></a>

**Start and readiness:** There is an intentional race boundary: a task can set readiness and exit before the next watchdog pass; readiness may briefly succeed, but `is_healthy()` also requires every task to be alive. Health snapshots preserve registration order, report zero uptime until first ready, clamp negative uptime to zero, and include restart count and the last exception representation.

<a id="failure-and-restart-process"></a>

**Failure and restart process:** Restarts are processed sequentially inside the watchdog. A backoff for one task delays detection/restart of other completed tasks. There is no maximum restart count, dependency cascade, jitter, state checkpointing, or separate optional failure class. Domain loops must make their own initialization atomic and recover their own durable state.

<a id="stop-and-edge-conditions"></a>

**Stop and edge conditions:** The persistent EI owner supervises the health-only worker and selected EI nodes. It does not start an arm-monitor polling thread. The [owner exchange contract][doc:interfaces.server.ei.ei-setup-exchange] defines the current lifecycle and node-input routes. Focused boundary verification: `uv run --project ei --extra dev pytest ei/tests/ei/test_owner_service.py -q`.

`stop()` marks every runtime `STOPPING`, sets the shared event, cancels the watchdog, and gathers all subsystem tasks with `return_exceptions=true`. It has no internal graceful timeout and does not cancel entries itself, so every entry must observe `stop`; a non-cooperative entry can block shutdown. Exceptions during this gather are consumed, after which shutdown is logged. A concurrent watchdog backoff observes the stop event before respawning.

Calling `start()` or `stop()` repeatedly is not guarded by an explicit lifecycle state; composition calls each once. The supervisor itself does not enforce the desired provider-before-consumer startup or dependent-before-provider shutdown order. Those safety properties arise from composition, readiness-aware entries, the shared stop protocol, and explicit resource closure in `core.launch`.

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
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.context]: <context.md>
[doc:design.ei.mission.decision]: <decision.md>
[doc:design.ei.mission.memory]: <memory.md>
[doc:design.ei.mission.missions]: <mission-queue.md>
[doc:design.ei.runtime.bridge]: <bridge.md>
[doc:design.ei.runtime.bridge.discovery-and-registry]: <bridge.md#doc-design-ei-runtime-bridge-discovery-and-registry>
[doc:design.ei.runtime.bridge.observation-admission]: <bridge.md#doc-design-ei-runtime-bridge-observation-admission>
[doc:design.ei.runtime.bridge.operation-identity-and-reconciliation]: <bridge.md#doc-design-ei-runtime-bridge-operation-identity-and-reconciliation>
[doc:design.ei.runtime.runtime:zh]: <../../../../docs_cn/specs/core/ei/supervision_cn.md>
[doc:ei.first-use]: <../../../start/cli/ei.md>
[doc:ei.tests.fixtures.jsonl-events]: <../../../../ei/tests/fixtures/jsonl_events/README.md>
[doc:interfaces.server.ei.ei-local-diagnostics]: <../../../api/server/ei.md#doc-interfaces-server-ei-ei-local-diagnostics>
[doc:interfaces.server.ei.ei-setup-exchange]: <../../../api/server/ei.md#doc-interfaces-server-ei-ei-setup-exchange>
[doc:project]: <../../../../README.md>
[doc:sdk.foundation]: <../../../api/node/foundation.md>
<!-- doc-links:end -->
