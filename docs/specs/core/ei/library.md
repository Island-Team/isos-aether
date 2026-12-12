# EI library interfaces

[中文][doc:sdk.ei.library:zh] | [Context, inference and mission execution][doc:design.ei] > EI library interfaces

The reusable `ei.lib` interfaces support explicit Python callers. Each caller constructs and cleans up the services it uses. The graph owner leaves the retired pipeline and its model, memory, queue, and operation wiring idle.

<a id="doc-sdk-ei-library-foundation"></a><a id="foundation"></a>

`ei.lib` exposes EI-facing SDK, context and owner-adapter interfaces; cross-project mechanisms belong to the [shared foundation][doc:sdk.foundation]. It must not import `ei.core` or private extensions; import-linter enforces that boundary. Reusable domain values, protocol clients and interpretation live directly in their owning Core modules; graph-specific behavior lives under `ei/node/`. These Python interfaces are source-version scoped, not a separately versioned wire SDK. Node authoring and lifecycle support live in `ei.lib.node`, with public owner values in `ei.lib.node.types`. `ei.lib.contracts` combines generic source and payload readers; `ei.lib.contract_integrity` owns EI shared-resource checks. Reusable domain DTOs and validators stay with Core owners; node-specific settings, values and handlers live beside their declarations under `ei/node/`. Both remain separate from this public library.

For node composition, file placement and registration, follow the [authoring cookbook][doc:sdk.ei.authoring.node-authoring]. This page owns the foundation APIs and their usage boundaries.

Node authors can also import the existing HTTP, clock and diagnostic helpers from `ei.lib.node.services`: `HttpCall`, `HttpLimits`, `HttpResponse`, `HttpError`, `Clock`, `SYSTEM_CLOCK`, `utc_timestamp`, scoped correlation helpers and logging functions. These are direct aliases of the owning leaf modules below, with the same limits and resource ownership. They introduce no second transport or logging implementation. `Node.clock` and `Node.logger` provide injected local time and a node logger after runtime initialization; the application still configures log sinks once. See the single-file SDK for bounded `spawn` and Stop; each task must cancel and close its owned `HttpCall`.

<a id="doc-sdk-ei-library-settings"></a>

## Explicit EI configuration

The `ei.toml` reader resolves the following product presets for explicit Python callers. Loading them opens no listeners and starts no pipeline. Managed EI uses the verified deployment projection and its selected graph nodes. Separate module and mode TOML files override the corresponding values in the main file. See the [decision design][doc:design.ei.mission.decision] for the `[decision]` table.

```toml
default = "live"

[launch]
backend = true
memory = false

[server]
host = "127.0.0.1"
port = 17001
status_frequency_hz = 2.0

[perception]
capacity = 64
history_per_kind = 8

[memory]
vector_recall = true
docs_corpus = "."

[monitor]
heartbeat_interval_s = 5.0
failure_threshold = 3
stall_timeout_s = 150.0

[logging]
level = "INFO"
detail = "standard"
flow_interval_ms = 1000
max_bytes = 8388608
backups = 5
dedup = true
dedup_window_s = 30.0
dedup_capacity = 4096

[logging.console]
enabled = true
```

**Diagnostics.** Omitting `logging.console.level` inherits `logging.level`. Managed owner diagnostics receive their policy from IsOS.

**Model bindings.** The preset selects two local model lanes. An empty `api_key_env` supplies no credential. To enable credentials, set it to the name of a variable and put the secret in that variable.

```toml
[model]
name = "gemma4-fast"

[models]

[models.gemma4-fast]
endpoint = "http://127.0.0.1:18011/v1"
model = "Gemma4-26B"
api_key_env = ""
timeout_seconds = 120.0
connect_timeout_seconds = 2.0
max_request_bytes = 16777216
max_response_bytes = 16777216
max_line_bytes = 1048576
context_window_tokens = 262144
max_tokens = 512
send_max_tokens = true
send_temperature = true
reasoning_effort = "none"
reasoning_options = ["none"]

[models.gemma4-reasoning]
endpoint = "http://127.0.0.1:18011/v1"
model = "Gemma4-26B"
api_key_env = ""
timeout_seconds = 120.0
connect_timeout_seconds = 2.0
max_request_bytes = 16777216
max_response_bytes = 16777216
max_line_bytes = 1048576
context_window_tokens = 262144
max_tokens = 8192
send_max_tokens = true
send_temperature = true
reasoning_effort = "high"
reasoning_options = ["high"]
```

**External EOS profiles.** These presets describe explicitly selected gRPC endpoints and stable aliases for library callers. The live profile synthesizes the alias `default` from its gateway when the backend list is empty. The fleet profile uses the two listed endpoints. Managed EOS uses an owner Unix socket.

```toml
[modes]

[modes.live]
backends = []

[modes.live.gateway]
transport = "tcp"
host = "127.0.0.1"
grpc_port = 17002

[modes.live.admission]
parts_poll_frequency_hz = 10.0

[modes.live.primitives]
expose_operator = false

[modes.fleet]

[modes.fleet.gateway]
transport = "tcp"
host = "127.0.0.1"
grpc_port = 17002

[modes.fleet.admission]
parts_poll_frequency_hz = 10.0

[modes.fleet.primitives]
expose_operator = false

[[modes.fleet.backends]]
id = "robot-1"
gateway = { transport = "tcp", host = "127.0.0.1", grpc_port = 17013 }
name = "robot 1"

[[modes.fleet.backends]]
id = "robot-2"
gateway = { transport = "tcp", host = "127.0.0.1", grpc_port = 17023 }
name = "robot 2"
```

<a id="foundation-choose-a-foundation"></a><a id="choose-a-foundation"></a>

## Choose a foundation

Import the owning module explicitly; `ei.lib` itself does not re-export a generic HTTP client or SDK facade.

| Module | Use it for | Keep with the caller |
| --- | --- | --- |
| `ei.lib.http` | Bounded HTTP bytes, socket cancellation and deadlines | Status/JSON interpretation, authentication policy and retry decisions |
| `ei.lib.clock` | Compatibility facade for shared native clocks | Source clock identity and any established clock mapping |
| `ei.lib.observability.context` | Scoped run/correlation identities | Selecting the real run and operation identity |
| `ei.lib.observability.logging` | EI logger adapter over shared record handling | Process-wide sink initialization and choosing useful metadata |
| `ei.lib.observability.events` | Reviewed, typed EI lifecycle events | Owning the lifecycle transition and its evidence |
| `isos_foundation.transport` | CPU Unix framing and shared immutable buffers | Negotiation, admitted routes and owner/worker lifecycle |

<a id="foundation-run-the-library-example"></a><a id="run-the-library-example"></a>

## Run the library example

Copy the complete `library_usage.py` block from the [example README][doc:ei.examples.libraryusagepy] into ignored `data/test/sdk-examples/library_usage.py`. From the repository root, use the existing EI environment:

```bash
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/library_usage.py --log-dir data/test/sdk-library/log
PYTHONPATH=. ei/.venv/bin/python -m pytest tests/ei/ei/test_sdk_library_example.py -q
```

The runnable example starts an HTTP health service on a dynamically assigned loopback port, reads it with `HttpCall`, validates its JSON in `fetch_health`, and prints the parsed health, UTC timestamp, local elapsed nanoseconds and correlation context. It shuts down the listener, closes its socket and joins its serving thread on both success and exception. It starts no owner or graph node and needs no external endpoint or model. The [example tests](../../../../tests/ei/ei/test_sdk_library_example.py) verify clock injection, context restoration and cleanup after an HTTP response budget rejection.

`main()` configures logging once and logs only readiness and elapsed time. `fetch_health(endpoint, *, clock=SYSTEM_CLOCK, limits=HEALTH_LIMITS)` accepts its dependencies without reconfiguring logging. The example's two-second deadline and 1 KiB byte limits are explicit application choices; the table below describes transport defaults.

<a id="foundation-bounded-http-transport"></a><a id="bounded-http-transport"></a>

## Bounded HTTP transport

`ei.lib.http` exports `HttpLimits`, `DEFAULT_HTTP_LIMITS`, `HttpCall`, `HttpResponse` and `HttpError`. It implements HTTP/HTTPS with normal certificate verification, explicit bodies/headers and one caller-owned lifetime. There are no automatic retries, redirects, environment proxies, model selection, JSON parsing, authentication policy or status interpretation. Credentials may be supplied in headers but are never logged or included in transport error text.

| HttpLimits field | Type / unit | Default | Validation |
| --- | --- | --- | --- |
| `timeout_seconds` | number / s | `60` | Finite and positive; whole call deadline, including sequential exchanges. |
| `connect_timeout_seconds` | number / s | `2` | Finite and positive; capped by remaining call time. |
| `max_request_bytes` | integer / bytes | `16777216` | Positive; per encoded request body. |
| `max_response_bytes` | integer / bytes | `16777216` | Positive; cumulative per-response reads. |
| `max_line_bytes` | integer / bytes | `1048576` | Positive; bounds each line during iteration, also counted toward the response budget. |

`HttpCall(limits=DEFAULT_HTTP_LIMITS, *, clock=SYSTEM_CLOCK)` records one local monotonic deadline. Enter it once as a context manager before I/O. `open(url, *, method="GET", body=None, headers=None)` returns an `HttpResponse` with `status`, `headers`, bounded `read(size=-1)` and bounded byte-line iteration. A response context closes that response; the outer call context closes its watchdog and connection. Sequential `open` calls close the previous response and share the original deadline. Calls and response reads are sequential; only cancellation is designed for another thread.

```python
import json
from ei.lib.http import HttpCall, HttpLimits

limits = HttpLimits(timeout_seconds=10, max_response_bytes=65536)
with HttpCall(limits) as call:
  with call.open(endpoint + "/health") as response:
    if response.status != 200:
      raise RuntimeError("backend unavailable")
    health = json.loads(response.read())
```

`cancel(reason="cancelled")` interrupts the active socket; supported reasons are `cancelled` and `timeout`, with the first cause preserved in `reason`. Deadline expiry uses the same path. Cancellation during connection setup is rechecked before sending a request. Close and join the calling worker before claiming local quiescence; socket closure cannot prove remote computation stopped. Use IP literals when a bounded resolver lifetime is required: operating-system DNS resolution cannot be interrupted by socket shutdown. HTTPS handshake time is covered by the connect timeout; established socket I/O and slow responses are also bounded by the whole-call watchdog.

`HttpError.code` is one of `invalid_url`, `invalid_request`, `request_too_large`, `response_too_large`, `line_too_large`, `transport_unavailable`, `timeout`, `cancelled`, or lifecycle misuse (`call_not_started`, `call_already_used`, `call_closed`). Userinfo, unsupported schemes and URL fragments reject. Non-200 status remains an ordinary response for the protocol client to interpret. No error text contains the URL, header values or response body.

<a id="foundation-shared-model-clients"></a><a id="shared-model-clients"></a>

## Shared model clients

`ei.node.cognition.model.infer_client.LlamaClient` is the synchronous llama.cpp protocol adapter owned by the inference node; `LlamaClientError` is defined beside it. The generic asynchronous `VLMClient` remains in `ei.core.cognition.model.client`. Construct `LlamaClient` with explicit `endpoint`, optional `model`, `max_tokens`, `temperature` and `enable_thinking`, then call `complete(call, messages)` from an owned worker with an entered `HttpCall`. It returns `ModelResponse` with final content, exact model identity, finish reason and token usage. Without an alias it discovers exactly one loaded model; it rejects zero or ambiguous candidates. It never replaces final content with provider reasoning or executes tools. `LlamaClientError` reports bounded protocol error codes and optional backend HTTP status.

The asynchronous `VLMClient` retains its existing injected planner protocol and streaming support while using the same HTTP foundation. Its configuration now exposes `connect_timeout_seconds`, `max_request_bytes`, `max_response_bytes` and `max_line_bytes` alongside the existing request timeout. Cancellation interrupts and joins its local HTTP worker before returning. Node admission, request retention, polling and Stop stay in the inference node; generic HTTP transport belongs in `lib` and model semantics remain under Cognition/model.

<a id="foundation-inject-time-without-changing-source-time"></a><a id="inject-time-without-changing-source-time"></a>

## Inject time without changing source time

`ei.lib.clock` re-exports `Clock`, `SystemClock`, `SYSTEM_CLOCK` and `utc_timestamp` from the shared clock contract. Existing EI imports remain valid, but there is one native implementation rather than an EI-specific system clock. Injected test clocks remain supported.

Pass the same clock to a component and its owned HTTP calls. Measure local intervals by subtracting readings from its monotonic domain; format persisted event times with UTC. A test can provide an independently controlled clock to verify deadlines and timestamps without changing host time. A clock injection does not convert EOS simulation timestamps to host monotonic time. Retain the original source clock and timestamp; an ingress receipt timestamp can describe receipt freshness only. See the [clock foundation][doc:design.ei.runtime.runtime.local-clock-foundation].

<a id="foundation-correlate-diagnostics-at-the-owning-boundary"></a><a id="correlate-diagnostics-at-the-owning-boundary"></a>

## Correlate diagnostics at the owning boundary

`bind_correlation_id(correlation_id=None)` is a context manager yielding the supplied ID or a newly generated UUID hex string. `bind_log_context(**fields)` scopes `run_id`, `correlation_id`, `mission_id`, `step_id`, `backend`, `command_id` and `execution_id`; unknown field names raise `ValueError`, and `None` removes a field in that nested scope. `current_context()` returns an isolated snapshot. Scopes restore prior values even when work raises. These values are task-local; propagate the selected identities explicitly when starting independent threads or processes. Setting a diagnostic context never grants a run or command authority.

```python
from ei.lib.observability.context import bind_correlation_id, bind_log_context
from ei.lib.observability.logging import get_logger

logger = get_logger("ei.example.health")  # after application logging setup
with bind_log_context(backend="local"), bind_correlation_id("health-check"):
  logger.info("health_checked", ready=True, elapsed_ns=250000)
```

The application entry calls `configure_logging(log_dir, config, *, level=None, run_id=None, managed=False, clock=SYSTEM_CLOCK)` once, before obtaining loggers with `get_logger(name)`. Configuration is process-wide and later calls are no-ops. A managed caller supplies its validated run identity. Reusable nodes and libraries use the existing configuration rather than selecting new sinks. The EI adapter delegates common sanitization and formatting to the foundation; EI retains reviewed event policy and its stricter metadata exclusions. Prefer useful scalar metadata and do not rely on sanitization to make a raw response suitable for logging. `log_once(logger, level, event, *, key=None, **kwargs)` suppresses repeated diagnostics for that process/dedupe key, so it is unsuitable for counting individual requests.

Console severity inherits the resolved logging level unless `logging.console.level` is explicitly authored. Setting the main level to DEBUG therefore enables blue debug status without a second console override; explicitly setting a stricter console level still narrows display.

`EventSink(run_id, stream, *, clock=SYSTEM_CLOCK)` is a separate typed lifecycle writer. `emit(code, *, fields=None, node_path=None, correlation_id=None, admitted_nodes=None, now=None) -> bool` accepts only the reviewed event codes and field shapes in `ei.lib.observability.policy`; invalid candidates return `False`. A node path must be admitted to that sink. The owning runtime reports actual lifecycle transitions with this interface; an arbitrary HTTP client should use ordinary diagnostic logging instead of inventing lifecycle codes or announcing that EI is ready. `flush()` writes pending suppression summaries. Closing an HTTP call does not establish a successful lifecycle Stop event.

<a id="foundation-own-cancellation-and-stop"></a><a id="own-cancellation-and-stop"></a>

## Own cancellation and Stop

For a synchronous call, nested `HttpCall` and response contexts provide the complete local I/O lifetime. For work running in another thread, the owner must retain the active call and its worker handle. Admit and publish that handle under the same synchronization used to fence Stop, so a newly starting call cannot escape cancellation.

1. Fence new requests and set the worker's stop signal.
2. Call `active_call.cancel()` from the supervising thread when a call is active.
3. Let the I/O worker leave its response and call contexts, then join that worker with the component's finite Stop budget.
4. Claim local quiescence only after the worker has exited. If the join budget expires, retain an unconfirmed outcome and the handle for supervision.

A canceled local connection does not prove that a remote operation stopped. A retry requires the owning protocol's idempotency and outcome rules. The local HTTP server thread in the runnable example follows the same ownership rule: cleanup completes before the example returns.

<a id="foundation-use-the-cpu-infrastructure-at-its-actual-boundary"></a><a id="use-the-cpu-infrastructure-at-its-actual-boundary"></a>

## Use the CPU infrastructure at its actual boundary

`isos_foundation.transport` exports `Channel`, `Frame`, `Kind`, `ProtocolError`, `recv_frame` and `send_frame`; session metadata helpers live in `isos_foundation.transport.session`. Use the [shared CPU bridge contract][doc:sdk.infra] for framing, ownership, quotas and session negotiation, and the [EI bridge runtime][doc:design.ei.runtime.bridge.cpu-owner-data-lane] for its owner integration. A channel is a transport resource, not a node registry, a scheduler or an EOS hardware adapter.

The current CPU owner lane uses negotiated Linux Unix sockets and immutable shared buffers. Its node input integration carries JSON within admitted route and byte limits. Standalone framing support does not qualify arbitrary raw image/tensor graph inputs or a general package-to-built-in context edge. When a route is unavailable, report that boundary instead of treating a direct library call as successful graph delivery. Model semantics remain under Cognition, task ownership under Mission and external admission under Bridge.

<a id="domain-services"></a><a id="services-namespace-and-ownership-map"></a><a id="namespace-and-ownership-map"></a>

## Namespace and ownership map

| Location | What belongs here | Author guidance |
| --- | --- | --- |
| [`contract/`](../../../../contract) | Canonical shared public schemas, payload descriptors, ABI and transport definitions | Add reusable public payload definitions here; follow the owning [type][doc:types] and [node][doc:sdk.node] contracts rather than duplicating wire fields in Python guides. |
| [`ei/lib/node/`](../../../../ei/lib/node) | Public source-level node authoring, typed codecs, bounded runtime and metadata export | Start with `Node`, `Setup`, `Payload`, `Settings`, `@node` and local `start`; package worker mode supports direct synchronous delivery. |
| [`ei/node/`](../../../../ei/node) | Shipped graph declarations and node-owned behavior | Use `<layer>/<group>/<node>.py`, `<node>_<module>.py` helpers, and `<group>.py` / `<layer>.py` reuse; compose reusable Core services. |
| [`ei/lib/node/types.py`](../../../../ei/lib/node/types.py) | Public node definition, context and lifecycle values | `NodeDefinition`, `NodeContext` and lifecycle protocols support the compiled owner interface. |
| [`ei/lib/contracts.py`](../../../../ei/lib/contracts.py) | Generic readers for canonical contract sources and payload descriptors | Read root `contract/` through one public reader; definitions remain in canonical resources. |
| [`ei/lib/contract_integrity.py`](../../../../ei/lib/contract_integrity.py) | Reusable shared-resource integrity checks | Verify source resources without depending on EI domain DTOs. |
| [`ei/core/cognition/`](../../../../ei/core/cognition) | Reusable model clients, provider bindings and context builders | Keep robot I/O and task scheduling in their owning layers. |
| [`ei/core/mission/`](../../../../ei/core/mission) | Task lifecycle, planning, memory and execution coordination | Unavailable placeholders remain explicitly unavailable until implemented. |
| [`ei/core/bridge/`](../../../../ei/core/bridge) | External I/O, observations and execution exchange | Preserve source attribution and EOS actuator admission. |
| [`ei/core/system/`](../../../../ei/core/system) | Built-in descriptor discovery, factories, package registry, owner runtime and lifecycle composition | This is the source-level node integration boundary; node implementations supply behavior through the unified node interface. |
| [`ei/lib/`](../../../../ei/lib) | Public node authoring, contract readers and EI adapters over shared clock, logging and transport mechanisms | Use the [library guide](#foundation) for actual imports, ownership and limits; graph declarations and node behavior stay in `ei/node/`; reusable domain and owner services stay in Core. |

<a id="services-implemented-path-and-remaining-loop"></a><a id="implemented-path-and-remaining-loop"></a>

## Implemented path and remaining loop

The current source implements built-in discovery and lifecycle, part rendering, explicit context compilation, external model inference and deterministic semantic-command translation. The existing demo contains the part→compiler binding. Mission scheduling and direct memory interfaces have their own implemented scopes; planned tools, learned skills and evaluation are not made available by these SDK calls. See [node availability][doc:nodes.ei] for the owning status.

A complete authored EOS hardware→EI built-in context→model→Mission→Bridge→EOS actuator loop is still incomplete. The current pool export, cross-owner carrier claims and built-in ingress/egress runtime paths do not compose into that whole loop merely by declaring a bridge. The [runtime bridge guide][doc:design.ei.runtime.bridge.cpu-owner-data-lane] and [pool author contract][doc:sdk.eos.pools] describe their individual implemented boundaries. Keep a direct context example, a package owner smoke and a complete Apply/runtime qualification distinct when reporting evidence.

<a id="services-python-entry-points"></a><a id="python-entry-points"></a>

## Python entry points

`ei.node.cognition.context.part` and `.compiler` own their settings and direct `PartContextNode` / `ContextCompilerNode` adapters. `ei.node.cognition.model.infer` owns the HTTP node; `infer_types.py` owns its settings, `infer_runtime.py` owns admission and worker lifetime, and `model.py` shares inference request/control/result values within the group. `ei.node.bridge.command.translator`, `translator_types.py` and `translator_runtime.py` own declaration, settings and translation behavior. These graph-specific modules compose reusable Core clients and builders.

| Module | Calls and responsibility |
| --- | --- |
| `ei.lib.node` | `Node`, `Setup`, `Payload`, `Settings`, `Field`, `node`, `payload`, `shared_payload`, `Reject`, `start`; see single-file authoring. |
| `ei.node.node` | `validate_value`, `IsolatedNode`; direct invocation only, no graph execution route |
| `ei.core.mission.queue` | `MissionQueue`, `MissionStore`, document types and typed mutation errors |
| `ei.core.mission.memory` | `EpisodicStore`, `WorkingStore`, `ReferenceStore`, `LocalMemoryStore`, `RecallService`, lazy `SqliteVecIndex` |
| `ei.lib.config` | `load_launch_config`, `load_mode_config`, `load_model_bindings` |
| `ei.core.cognition.model_types` / `ei.core.mission.recall` | `DecisionModel`, `RecallIndex` provider protocols |

The current configured provider adapter and client are owned by `ei.core.cognition.model.binding` and `.client`. Model provider values live in `ei.core.cognition.model_types` and `ei.core.cognition.model_io`, and recall protocols live in `ei.core.mission.recall`; Bridge status and EOS skill values live in `ei.core.bridge.status` and `ei.core.bridge.skill_types`. Reusable Core Cognition, Mission and Bridge services must not import `ei.node`; import-linter enforces that boundary. Reusable domain DTOs are colocated with their Core owners. Node-owned settings, inference values and translation records live beside their declarations under `ei/node/`; canonical public schemas remain under root `contract/`. These moves do not implement the planned shared neural model manager. Clock and observability injection are internal foundations documented in the [runtime design][doc:design.ei.runtime.runtime.local-clock-foundation].

<a id="operation-recovery"></a><a id="services-owner-private-operation-recovery"></a><a id="owner-private-operation-recovery"></a>

## Owner-private operation recovery

`core/bridge/operations/execution.py` exposes `ActionExecutor`; `core/bridge/execution_types.py` defines `ActionInvocation`, `StepContext` and `ExecutionResult`. Planner, coordinator and operator calls share exact target resolution, primitive visibility, argument validation and operation bookkeeping. These are internal Python interfaces, without cross-source-version compatibility guarantees.

`OperationLedger` persists an operation reservation before EOS Submit. `operations-history.json` records a monotonic reservation count, and each operation has an index and checkpoint. Index sequences must be complete; missing or malformed records fail startup. Reservations bind the backend alias, EOS robot identity, graph revision, primitive, target and optional mission. A terminal checkpoint cannot be rewritten. Recovery queries `GetOperation` with the original operation ID and requires a matching terminal receipt. Unknown outcomes are retained and never automatically resubmitted. Managed startup preserves incomplete Mission checkpoints.

EI safety configuration, latch/reset state and reset authorization are removed. Old safety files do not grant execution permission and are not part of the current recovery contract.

The owner uses the neutral `runtime/runtime.lock` below the EI state root to exclude concurrent access to durable runtime state. Both pending primitive operations and native-skill execution checkpoints are reconciled at startup; an unresolved receipt blocks new execution rather than replaying a command.

<a id="cognition-missions-api"></a><a id="services-missionqueue--missionstore"></a><a id="missionqueue--missionstore"></a><a id="doc-sdk-ei-library-missionqueue-missionstore"></a>

## MissionQueue / MissionStore

Admission and lifecycle:

**Admit a mission.** `await submit(order, *, source, correlation_id=None, origin="operator", priority_band=MissionPriorityBand.NORMAL, urgency=0.5, value=0.5, est_cost_s=None, template=None)` -> `MissionRecord | None`. `None` means the pending table is full — the order is rejected, logged WARNING `mission_rejected`, and leaves no record. `origin="self"` changes the priority class only, never the execution path. A plain admission seeds an empty editable document; a selected `MissionTemplateConfig` instead uses its canonical Mission, records its ID/version, and seeds its protected initial Plan.

**Select pending work.** `await wait_pending(stop)` -> `MissionRecord | None` — blocks until something is pending, then **pops the table head** (it leaves `_pending` immediately); `None` once `stop` wins. The record's state stays `pending` until the caller runs `mark_running`.

**Start and finish.** `mark_running(record)` — sets `RUNNING` and stamps `started_at`; `finish(record, *, state, result=|error=)` closes with `SUCCEEDED` or `FAILED` (`ValueError` for any other state).

**Resume after preemption.** `resubmit(record)` -> `ResubmitOutcome` — returns a preempted mission to the table, incrementing `preempted_count`. Two rejection outcomes, both of which the caller (`decision_entry`) finishes as `FAILED` with the cause-specific error: `PREEMPTION_CAP` (past `max_preemptions`, error `"preempted too often"`) and `TABLE_FULL` (no room in the pending table, error `"preempted: mission table full"`). Neither rejection mutates the record — it keeps its `running` state until the caller finishes it.

**Check preemption.** `check_preemption(running)` -> `MissionRecord | None` — the pending mission the running one should yield to; `best_pending()` -> the refreshed head without removing it.

**Restore work.** `restore_checkpoints(checkpoints)` -> `dict[str, PlanRecord]` — converts durable non-terminal missions to pending work, preserves mission identity/document revisions, and returns their latest plans for the planner resume seam. It fails when the durable backlog exceeds configured capacity.

**Inspect a mission.** `get(mission_id)` -> `MissionRecord | None` — exact deep record snapshot by identity.

**Edit an order.** `update_order(mission_id, order, *, expected_revision)` -> `MissionRecord` — compare-and-swap edit for an ordinary, physically pending mission whose work has never started. It increments the document revision and atomically synchronizes `MissionRecord.order`, `MissionDocument.order`, and a safe draft pending plan title. Named templates and started work are rejected.

**Change priority.** `reprioritize(mission_id, priority_band, *, expected_revision)` -> `MissionRecord` — compare-and-swap band change for any mission physically in the pending table, including preempted work. It increments the document revision and synchronizes the record and document band.

**Cancel pending work.** `cancel(mission_id, *, expected_revision, reason="cancelled")` -> `MissionRecord` — compare-and-swap terminal cancellation for any physically pending mission. It removes the mission from scheduling only after its `CANCELLED` checkpoint is durable, records history, invokes the normal finished/archive callback, and notifies listeners. A cancelled checkpoint is never restored.

Mutation failures have stable domain types and `code` values: `MissionNotFoundError` (`mission_not_found`), `MissionConflictError` (`mission_revision_conflict`), `MissionNotPendingError` (`mission_not_pending`), `MissionProtectedError` (`mission_protected`), and `MissionStartedError` (`mission_started`). Validation not covered by a narrower type uses `MissionMutationError` (`mission_mutation_failed`). Persistence happens before live state, audit history, callbacks, or listener notification; a store failure leaves all of those unchanged.

Observables: `pending()` (snapshot of the pending table), `records()` (every admitted mission, oldest first, finished included), `history()` (the bounded lifecycle log), `self_pending_count()` (backs the proposer's `max_self_pending` cap), `add_listener(callback)` -> unsubscribe callable (sync callbacks fired on every successful table mutation — and every mission-document mutation — for the northbound stream), the `running_mission` property (the one `RUNNING` record, if any), and the `capacity` / `priority_config` properties.

Human INFO logging reports submission, selection, start, compact changed plan progress, finish, suspension, resubmission, and restore boundaries. `mission_progress` includes plan/document revisions, decision mode, step-state counts, current step, settled barrier count, and latest outcome, but is emitted only when its compact progress signature changes. DEBUG logging retains document mutation, raw plan synchronization, and step/action transitions. These events contain identifiers, states, revisions, indexes, counts, priority metadata, and booleans only; mission text, plans, primitive arguments, evidence, and result payloads remain outside logs.

Document surface (all methods return isolated deep copies; callers never see live state):

**Read a document.** `document(mission_id)` -> `MissionDocument | None` — the mission's current revision.

**Read planner steps.** `plan_steps(mission_id)` -> `list[PlanStep]` — the current root Plan projected back into planner API records; this is the initial-plan seam for template Missions.

**Checkpoint a plan.** `sync_plan(plan)` — replaces the Mission document's root Plan with the planner's latest statuses, results, evidence, dependencies, and protection metadata, then checkpoints and notifies listeners.

**Read revisions.** `revisions(mission_id)` -> `list[MissionRevision]` — every accepted revision, oldest first.

**Revise unstarted work.** `revise(document)` -> `MissionDocument` — accepts an edit of not-yet-started work: `validate_edit` runs first (`KeyError` for an unknown mission), the accepted document replaces the current one, a `MissionRevision` is appended, and listeners fire. Returns the accepted snapshot.

**Record an action outcome.** `complete_action(mission_id, step_index, action_index, *, result=None, reason=None)` -> `MissionDocument` — records one terminal action outcome (`FAILED` when a reason is present, else `DONE`); when the step's last action closes, the step aggregates (any failed action fails the step, its reason the step's) and, when every step is terminal, the document itself resolves to `SUCCEEDED` or `FAILED` with an aggregate result.

**Execute the next barrier.** `await execute_next(mission_id, executor)` -> `MissionDocument | None` — runs the next eligible barrier: `begin_step`, then all of the step's actions launched concurrently through `asyncio.gather`, each as `await executor(action_snapshot)`, then `complete_action` per outcome. `None` when no step is pending. The `executor` is the execution boundary — it receives an isolated `MissionAction` snapshot, a returned value becomes the action result, and an exception is recorded as the action's failure reason; every invocation is made anew, so accepting a revision never bypasses execution validation.

`MissionStore(root)` persists one `<mission-id>.mission.json` file per mission. `clear` removes all checkpoint history for a fresh launch; `save_mission` preserves the latest plan while writing lifecycle/document changes; `save_plan` stores planner progress and an execution phase; `load` reads one checkpoint; `load_active` strictly validates every file and returns pending/running records in submission order. Unknown schema versions, identity mismatches, malformed revision chains, invalid UTF-8, and filename mismatches raise `MissionStoreError` rather than silently discarding work. Writes and clearing use directory `fsync`; writes additionally use a same-directory temporary file, file `fsync`, and `os.replace`.

The package re-exports the queue, store, and document types for consumers.

`ei.core.mission.queue.queue` owns the implementation; `ei.core.mission.queue` keeps explicit exports. `ei.core.mission.decision.decision.decision_entry` owns the supervised serial loop, with pure plan editing/dependencies in `decision.plan` and model-facing rendering in `decision.context`. Context publication is `ei.core.cognition.context.runtime.context_entry`; persisted change-order counters live in `context.order`. These reusable owner/operator services remain in Core; synchronous inference protocol logic is node-owned in `ei.node.cognition.model.infer_client`.

Minimal call fragment — one operator admission and a hand-off:

```python
missions = MissionQueue(8)
record = await missions.submit("patrol the north dock", source="decision.proposer")
# record is None when the pending table is full.
head = missions.best_pending()
mission = await missions.wait_pending(stop)
# The record stays pending until the caller explicitly marks it running.
missions.mark_running(mission)
```

<a id="cognition-memory-api"></a><a id="services-memory-stores--recall"></a><a id="memory-stores--recall"></a><a id="doc-sdk-ei-library-memory-stores-recall"></a>

## Memory stores / recall

<a id="services-episodicstore-storepy"></a><a id="episodicstore-storepy"></a>

### EpisodicStore (store.py)

`EpisodicStore(path)` opens (creating if needed) one SQLite file. `append(ObservationRecord)` inserts keyed on the record id and returns `False` for duplicates, so re-draining an unchanged queue is idempotent. `count()` and `recent(limit)` (newest first, `(ts, kind, text)` rows) serve audit and recall. `save_plan(PlanRecord)` is idempotent the same way and also returns `False` on a closed store — a mission aborting during shutdown cannot crash the pipeline (the wave-1 shutdown race; the plan is recoverable from the working store on the next launch). `get_plan(plan_id)`, `list_plans(limit)` (newest first), and `search_plans(query, limit)` — case-insensitive substring match on the order text (`LIKE ? COLLATE NOCASE`) — are the plans read side, the baseline for optional vector recall. `close()` releases the file.

<a id="services-workingstore-workingpy"></a><a id="workingstore-workingpy"></a>

### WorkingStore (working.py)

`WorkingStore` keeps one replaceable plan row per running mission. The versioned Mission checkpoint remains authoritative for recovery.

<a id="services-referencestore-referencepy"></a><a id="referencestore-referencepy"></a>

### ReferenceStore (reference.py)

`ReferenceStore` retains the operator-reviewed subset of concluded plans, including the verdict and optional review note.

<a id="services-recallservice-recallpy"></a><a id="recallservice-recallpy"></a>

### RecallService (recall.py)

`RecallService(episodic, reference, index=None, docs=None)` is the planner's single recall entry point. `search_plans(order, limit)` merges keyword hits from both stores with vector hits from the optional `RecallIndex` (rehydrated through the stores' `get_plan`); reference hits — keyword or vector — always rank ahead of episodic ones, ids are deduped first-occurrence-wins, and the result is truncated to `limit`. The `index` property exposes the index in use or `None` (the degraded configuration). `search_docs(query, limit)` returns `(doc_id, excerpt)` pairs for corpus passages nearest the query (excerpt: ~200 chars starting up to 50 chars before the earliest query-token match, else the file head); without an index — or without a loaded corpus mapping — it answers `[]`. Together these degradations provide the no-sqlite-vec behavior: keyword recall only, docs retrieval off, no import broken.

`index_plan(record)` indexes a concluded plan's text for vector recall and is a no-op without an index. The text is the order plus one line per step: the step's action names joined by `"; "` (or `final` for a step that issued no actions), then the outcome — the same rendering the planner's recall digest uses.

Minimal example — the recall digest the planner folds into the user message (caps as described under [Design][doc:design.ei.mission.memory.design]):

```text
Prior similar plans:
- "dock the robot at the station" -> effective
  steps: base.velocity -> succeeded; final -> succeeded
  review note: worked in low light
Relevant docs:
```

<a id="services-docs-corpus-docspy"></a><a id="docs-corpus-docspy"></a>

### docs corpus (docs.py)

`load_docs_corpus(corpus_dir)` reads every `*.md`/`*.txt` (suffix case-insensitive) under the directory recursively into `{relative_posix_path: text}`; a missing directory logs `docs_corpus_missing` (only when a non-empty path was configured) and an empty or missing directory yields `{}` — docs RAG off, never a launch error. `index_docs_corpus(index, docs)` indexes the mapping into the vector index, returns the count, and logs `docs_corpus_indexed` for non-empty corpora. Explicit callers supply the corpus and index; the graph owner does not run these functions automatically.

<a id="services-memoryconsolidationentry-consolidatepy"></a><a id="memory_consolidation_entry-consolidatepy"></a>

### memory_consolidation_entry (consolidate.py)

`memory_consolidation_entry(queue, store, working, ready, stop, *, active_mission)` is the supervisor entry (subsystem `memory`). `ready` is set before the loop; the `finally` closes the episodic and working stores — the reference store has no loop of its own and closes in the caller after the supervisor stops.

<a id="optional-memory-api"></a><a id="services-sqlitevecindex--embedtext"></a><a id="sqlitevecindex--embed_text"></a><a id="doc-sdk-ei-library-sqlitevecindex-embedtext"></a>

## SqliteVecIndex / embed_text

`SqliteVecIndex(path, *, dim=256)` opens (creating if needed) the database and loads the sqlite-vec extension. The five Protocol methods:

**Index content.** `index_plan(plan_id, text)` / `index_document(doc_id, text)` — add or replace the entry's embedding of `text` under the string id.

**Find related content.** `search_plans(query, limit)` / `search_documents(query, limit)` — the `limit` ids nearest to `query`, best first; `[]` for `limit <= 0`.

**Release storage.** `close()` — release the connection (part of the `RecallIndex` Protocol).

`embed_text(text, dim=256)` is the deterministic embedder (exported for tests and reuse); `EMBEDDING_DIM = 256` the default dimensionality. The index database maps string IDs to integer rowids through `plans_ids` and `documents_ids`; `plans_vec` and `documents_vec` use `vec0(embedding float[dim])` virtual tables. The module raises `ImportError` on import when sqlite-vec is absent — the message names the `vec` extra and the degradation.

Minimal example — indexing and searching one plan row:

```python
index.index_plan("p-1", "dock the robot at the station")
# plans_ids maps "p-1" to a rowid used by plans_vec.
index.search_plans("dock at the station", 2)
index.close()
```

<a id="eos-client"></a><a id="services-eos-client-calls"></a><a id="eos-client-calls"></a><a id="doc-sdk-ei-library-eos-client-calls"></a>

## EOS client calls

<a id="services-interface-groups"></a><a id="interface-groups"></a>

### Interface groups

**[Body](#body).** Covers robot/device identity, state, health, binding scope, rediscovery, and status.

**[World](#world).** Covers typed world state, detection, speech, resource watches, and camera capture.

**[Primitives](#primitives).** Covers action versions, durable operation identity, terminal outcomes, explicit cancellation, and uncertain results.

**[Skills](#skills).** Covers descriptors and asynchronous execution through the dedicated skill service.

<a id="body"></a><a id="body-1"></a>

### Body

The robot descriptor carries `id`, `name`, `model`, `description`, operational `state`, `health`, emergency-stop state, optional power percentage, and robot-scoped primitive bindings. A robot-scoped binding, including `robot.stop` or `safety.estop`, is called with an empty device ID.

Each device descriptor carries `id`, `class`, `part`, `description`, `state`, `health`, and device-scoped primitive bindings. Backend names, driver versions, endpoints, raw telemetry, configuration internals, and media do not cross this boundary.

Discovery failures do not replace the last complete generation. Successful rediscovery removes vanished devices, resources, skills, and primitive targets together. The monitor uses `GetStatus.started_at` as the EOS process-generation identity and performs bounded rediscovery so changed health and bindings cannot remain stale.

<a id="world"></a><a id="world-1"></a>

### World

World, detection, and speech resource paths and versioned payloads are defined in the [EOS server exchange][doc:interfaces.server.eos.eos-grpc-and-owner-ipc]. The client distinguishes world state, which may fuse observations over time, from one detection result, which retains the producing device/model source and `source_sequence`. Detection attributes are schema-bounded semantic facts; raw tensors, masks, boxes, landmarks, embeddings, audio, and provider payloads remain inside EOS.

<a id="primitives"></a><a id="primitives-1"></a>

### Primitives

The capability is joined to Gateway discovery by robot ID, primitive, exact version, and device ID. Schemas describe valid arguments; they do not independently admit actions. Device-scoped calls require the exact discovered device, while runtime-scoped actions have an empty device ID.

**Related.** EOS operation handling, execution, and [mission recovery][doc:design.ei.mission.missions].

<a id="skills"></a><a id="skills-1"></a>

### Skills

The generated transport also contains asynchronous execution RPCs. This integration stage uses the service for catalog discovery only; governed execution is introduced separately.

<a id="services-native-host-calls"></a><a id="native-host-calls"></a>

## Native host calls

The Linux EI host consumes a `.so` exporting `isos_node_v1`, with `create`, `start`, `input`, `health`, `stop`, and `destroy`; the host supplies `emit` and `log` callbacks. This grants no general access to arbitrary core internals. The [shared C header](../../../../contract/node/isos_node_v1.h) owns layout and lifetime rules; [native ABI][doc:sdk.native] explains ownership, and the [stage and worker contract][doc:sdk.ei.authoring] defines the current host protocol. Concrete built-in ports and defaults belong to the [node catalog][doc:nodes.ei].

<a id="direct-only"></a><a id="cognition_isolated_library"></a><a id="cognition_isolated_library--isolated-ei-cognition-library"></a><a id="hosting-isolated-ei-cognition-nodes"></a><a id="isolated-ei-cognition-nodes"></a><a id="doc-sdk-ei-library-isolated-ei-cognition-nodes"></a>

## Isolated EI cognition nodes

EI registers six direct-call `@v0.2` cognition node types. They have no `port_routes`, bridge adapter, cross-core delivery, or authored graph execution route. `ei-config catalog` describes them; graph validation rejects instances with `isolated_node_only`. These direct-call types do not appear in the current starter. Direct callers resolve the trusted SDK declaration for the exact type. The declaration supplies the handler and port types. The direct host validates settings and typed input before invoking the handler.

| Node group | Type IDs | Payloads, settings, and behavior |
| --- | --- | --- |
| [Policy](#direct-policy) | `ei.cognition.policy.system1_python@v0.2`, `ei.cognition.policy.system1_native@v0.2`, `ei.cognition.policy.vla@v0.2` | Goal/proposal inputs and outputs, VLA image and robot-state references, model availability. |
| [World](#direct-predictor) | `ei.cognition.world.predictor@v0.2` | Candidate proposal input and shadow prediction output. |
| [Memory](#direct-memory) | `ei.mission.memory.remember@v0.2`, `ei.mission.memory.recall@v0.2` | Typed references and bounded cognitive store. |

The [shared cognition types][doc:types.cognition] define attribution fields and values used across those groups. The six earlier pipeline data IDs (`resource_bundle`, `observation_set`, `context_snapshot`, `selected_mission`, `primitive_proposal`, and `health_update`, each `@v0.2`) still have broad object schemas. Their current stage outputs use different legacy payload shapes, so strict descriptors cannot be registered until handlers and direct fixtures emit the same attributed, bounded wire values. They are not validated by the direct cognition validator.

Built-ins now use unified descriptor discovery and lazy factories; reusable transport interfaces are in the [foundation library SDK](#foundation). The owner no longer maintains a separate built-in construction conditional.

`ei.node.node.IsolatedNode` owns shared direct-host admission and lifecycle. Per-node handlers and declarations live under `ei/node/cognition/{policy,world}/` and `ei/node/mission/memory/`; policy group reuse is `policy/policy.py`, and memory group reuse is `memory/memory.py`. Native loading remains a generic owner service. No direct handler remains in `core/system/`.

<a id="hosting-verification"></a><a id="verification"></a>

## Verification

`tests/ei/ei/test_isolated.py` is a direct fixture unit test for schema admission, model availability, equivalent System 1 behavior, VLA output rejection, shadow prediction, memory policy, health, and Stop. `tests/ei/ei/test_isolated_native.py` compiles a fixture `isos_node_v1` library and checks native input/output and Stop through the EI host. Run `PYTHONPATH=ei ei/.venv/bin/python -m pytest tests/ei/ei/test_isolated.py tests/ei/ei/test_isolated_native.py -q` from the repository root. These tests use a fixed clock and no physical device or model weight.

<a id="direct-policy"></a><a id="direct-call-policies"></a><a id="doc-sdk-ei-library-direct-call-policies"></a>

## Direct-call policies

These direct-call nodes have no graph route. `ei-config catalog` describes them, but graph validation rejects an instance with `isolated_node_only`. They do not invoke an actuator.

| Node type | Input port and type | Output type | Availability |
| --- | --- | --- | --- |
| `ei.cognition.policy.system1_python@v0.2` | `input`: `grounded_goal@v0.2` | `motion_proposal@v0.2` | Verified model provider required. |
| `ei.cognition.policy.system1_native@v0.2` | `input`: `grounded_goal@v0.2` | `motion_proposal@v0.2` | Verified model provider required; the `isos_node_v1` native fixture exercises input, output, and Stop, but does not qualify an installed package or establish a latency bound. |
| `ei.cognition.policy.vla@v0.2` | `input`: `vla_input@v0.2` | `grounded_goal@v0.2` | Verified model provider required. |

The model nodes require `model_resource_id`, a nonempty resource selector of at most 128 characters. A provider can be injected only with a matching resource ID, exact resource file, and SHA-256 digest; bytes are checked at construction and each input. Without a provider, `health` returns `unavailable` with reason `missing_model`, and `input` rejects. Python and native System 1 types share input, output, and rejection fixtures. `deadline_ms` defaults to 1000 (1–30000); a reply after it rejects. `max_output_bytes` defaults to 65,536 (1–65,536). `max_rate_hz` defaults to 20 (positive finite rate up to 100 Hz). `max_input_age_ms` defaults to 5000 (1–60000); `frame_id` constrains the input coordinate frame. Unknown settings, wrong types, nonfinite values, stale or future source times, expired goals or proposals, and oversized payloads reject. `read` returns the last typed output without invoking work; `health` includes generation and source time; `stop` closes input and confirms local quiescence.

<a id="policy-vla-input-payload"></a><a id="vla-input-payload"></a>

### VLA input payload

`vla_input@v0.2` uses the shared attribution fields and requires `image`, `language`, and `robot_state` objects. `image` carries resource ID, SHA-256 digest, source time, frame, width and height of 1–8192 pixels, `jpeg` or `rgb8` encoding, and calibration ID. `language` carries `text` (1–4096 characters) and `language` (2–16 characters); the same two fields define `language_instruction@v0.2`. `robot_state` carries source time, frame, 1–64 unique joint names, equally many finite `position_rad` values within ±12.57, and model version. Image and robot times must each be fresh, and their frames must match the outer frame. Image bytes are not embedded: the direct validator checks reference metadata and digest syntax but does not fetch the bytes or verify their digest or calibration.

<a id="policy-vlainputv02-schema"></a><a id="vla_inputv02-schema"></a>

#### `vla_input@v0.2` schema

The authoritative executable descriptor is [`DATA_TYPES` in `node/node.py`](../../../../ei/node/node.py). The outer object also requires the shared attribution fields. Every field below is required; nested objects reject additional fields.

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `image.resource_id` | string / — | Image reference. | Required; 1–128 characters. |
| `image.digest` | string / — | Declared image SHA-256. | Required; 64 lowercase hexadecimal characters. |
| `image.source_time` | date-time string / UTC offset | Image capture time. | Required; fresh within `max_input_age_ms`, at most 1 s ahead. |
| `image.frame_id` | string / — | Image frame. | Required; 1–128 characters; equals outer `frame_id`. |
| `image.width_px`, `image.height_px` | integer / px | Image dimensions. | Required; each 1–8192. |
| `image.encoding` | string / — | Image encoding. | Required; `jpeg` or `rgb8`. |
| `image.calibration_id` | string / — | Declared calibration. | Required; 1–128 characters. |
| `language.text` | string / — | Instruction. | Required; 1–4096 characters. |
| `language.language` | string / — | Language identifier. | Required; 2–16 characters. |
| `robot_state.source_time` | date-time string / UTC offset | Joint sample time. | Required; fresh within `max_input_age_ms`, at most 1 s ahead. |
| `robot_state.frame_id` | string / — | Joint frame. | Required; 1–128 characters; equals outer `frame_id`. |
| `robot_state.joint_names` | array of strings / — | Joint order. | Required; 1–64 unique names, each 1–128 characters. |
| `robot_state.position_rad` | array of numbers / rad | Joint positions in matching order. | Required; same length as names, 1–64 finite values, each −12.57 to 12.57. |
| `robot_state.model_version` | string / — | Robot model version. | Required; 1–128 characters. |

This [fixture input](../../../../tests/ei/ei/test_isolated.py) is valid at the fixture time `2026-01-01T00:00:00+00:00`:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "image": {
    "resource_id": "camera-frame-4",
    "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "source_time": "2026-01-01T00:00:00+00:00",
    "frame_id": "base_link",
    "width_px": 640,
    "height_px": 480,
    "encoding": "jpeg",
    "calibration_id": "camera-cal-1"
  },
  "language": {
    "text": "point to cup",
    "language": "en"
  },
  "robot_state": {
    "source_time": "2026-01-01T00:00:00+00:00",
    "frame_id": "base_link",
    "joint_names": ["joint-1"],
    "position_rad": [0.1],
    "model_version": "robot-v1"
  }
}
```

`language_instruction@v0.2` is a separate attributed data type with the shared fields plus required `text` and `language` fields and the same bounds shown above.

The separate `language_instruction@v0.2` data type has this valid example at the fixture clock:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "text": "point to cup",
  "language": "en"
}
```

<a id="policy-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing"></a>

### Invocation carrier and timing

These types accept in-process direct calls only, with no declared graph carrier or cross-core route. `IsolatedNode.input` validates the input object and `read` returns the latest output; the native policy fixture receives serialized JSON through the `isos_node_v1` C ABI. Calls are event driven, without a publication timer; `max_rate_hz` defaults to 20 Hz, up to 100 Hz, and excess calls reject. Common defaults are `deadline_ms=1000`, `max_output_bytes=65536`, and `max_input_age_ms=5000`; absent `frame_id` does not impose an additional fixed frame. Type-specific requirements and limits are stated above.

<a id="direct-predictor"></a><a id="direct-call-prediction"></a><a id="doc-sdk-ei-library-direct-call-prediction"></a>

## Direct-call prediction

`ei.cognition.world.predictor@v0.2` accepts `candidate`: `motion_proposal@v0.2` and emits `prediction@v0.2`. It is a deterministic shadow baseline available for direct one-node invocation only; graph validation rejects it with `isolated_node_only`.

<a id="predictor-prediction-payload-and-behavior"></a><a id="prediction-payload-and-behavior"></a>

### Prediction payload and behavior

`prediction@v0.2` uses the shared attribution fields plus `target_id`, finite `predicted_value`, `unit:"rad"`, nonnegative `uncertainty_rad`, and `shadow_mode:true`. It never replaces measured EOS state or issues an actuator command. `shadow_mode` defaults to true and must stay true. `max_input_age_ms` defaults to 5000 (1–60000), and `frame_id` constrains the input frame. Unknown settings, wrong types, stale or future source times, expired proposals, nonfinite values, and payloads over 65,536 bytes reject. The port declaration is optional; a direct caller chooses the `candidate` port and value. `read` returns the last prediction without invoking work; `health` includes generation and source time; `stop` closes input.

For example, the predictor accepts this candidate:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "proposal_id": "proposal-1",
  "target_id": "arm-1",
  "resource_id": "joint-1",
  "horizon_ms": 100,
  "delta_rad": [0.1],
  "expires_at": "2026-01-01T00:00:02+00:00",
  "model_version": "fixture-v1"
}
```

It emits a shadow prediction with the same source identity:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "target_id": "arm-1",
  "predicted_value": 0.1,
  "unit": "rad",
  "uncertainty_rad": 0.25,
  "shadow_mode": true
}
```

<a id="predictor-predictionv02-schema"></a><a id="predictionv02-schema"></a>

#### `prediction@v0.2` schema

The executable descriptor is [`DATA_TYPES` in `node/node.py`](../../../../ei/node/node.py). The shared attribution fields and every field below are required; unknown fields reject.

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `target_id` | string / — | Predicted target. | Required; 1–128 characters. |
| `predicted_value` | number / rad | Predicted value. | Required; finite. |
| `unit` | string / — | Value unit. | Required; exactly `rad`. |
| `uncertainty_rad` | number / rad | Prediction uncertainty. | Required; finite and at least 0. |
| `shadow_mode` | boolean / — | Marks non-actuating prediction. | Required; exactly `true`. |

> **Tip:** The candidate and prediction examples use the fixed [test fixture](../../../../tests/ei/ei/test_isolated.py) time. Update timestamps and expiry before a live call to avoid stale-input rejection.

<a id="predictor-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-1"></a>
Invocation and timing follow the [common direct-call rules](#invocation-carrier-and-timing).

<a id="direct-memory"></a><a id="direct-call-memory"></a><a id="doc-sdk-ei-library-direct-call-memory"></a>

## Direct-call memory

| Node type | Input port | Output type | Availability |
| --- | --- | --- | --- |
| `ei.mission.memory.remember@v0.2` | `record`: `memory_reference@v0.2` | `memory_reference@v0.2` | Bounded injected cognitive store. |
| `ei.mission.memory.recall@v0.2` | `query`: `memory_reference@v0.2` | `memory_reference@v0.2` | Bounded injected cognitive store. |

Both nodes are direct-call only; graph validation rejects them with `isolated_node_only`. They do not issue actuator commands.

<a id="memory-memory-reference-payload-and-behavior"></a><a id="memory-reference-payload-and-behavior"></a>

### Memory reference payload and behavior

`memory_reference@v0.2` uses the shared attribution fields plus `record_id` and `policy_id` (each 1–128 characters) and lowercase SHA-256 `digest`. A query must match the stored policy ID. The store remains EI cognition state, separate from EOS physical datasets. `max_records` defaults to 32 (1–256). `max_input_age_ms` defaults to 5000 (1–60000); `frame_id` constrains the input frame. Unknown settings, wrong types, stale or future source times, and payloads over 65,536 bytes reject. `read` returns the last typed output without invoking work; `health` includes generation and source time; `stop` closes input and confirms local quiescence.

<a id="memory-memoryreferencev02-schema"></a><a id="memory_referencev02-schema"></a>

#### `memory_reference@v0.2` schema

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `record_id` | string / — | Record identity. | Required; 1–128 characters. |
| `policy_id` | string / — | Policy scope for recall. | Required; 1–128 characters; must match stored record for a query. |
| `digest` | string / — | Declared content SHA-256. | Required; exactly 64 lowercase hexadecimal characters. |

At the [fixture](../../../../tests/ei/ei/test_isolated.py) time `2026-01-01T00:00:00+00:00`, both `record` and matching `query` use:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "record_id": "m1",
  "policy_id": "public",
  "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<a id="memory-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-2"></a>
Invocation and timing follow the [common direct-call rules](#invocation-carrier-and-timing).

<!-- doc-links:start -->
[doc:design.ei]: <../ei.md>
[doc:design.ei.mission.decision]: <decision.md>
[doc:design.ei.mission.memory.design]: <memory.md#doc-design-ei-mission-memory-design>
[doc:design.ei.mission.missions]: <mission-queue.md>
[doc:design.ei.runtime.bridge.cpu-owner-data-lane]: <bridge.md#doc-design-ei-runtime-bridge-cpu-owner-data-lane>
[doc:design.ei.runtime.runtime.local-clock-foundation]: <supervision.md#doc-design-ei-runtime-runtime-local-clock-foundation>
[doc:ei.examples.libraryusagepy]: <../../../../ei/examples/README.md#doc-ei-examples-libraryusagepy>
[doc:interfaces.server.eos.eos-grpc-and-owner-ipc]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-grpc-and-owner-ipc>
[doc:nodes.ei]: <../../../architecture.md#doc-specs-nodes-ei>
[doc:sdk.ei.authoring]: <node-sdk.md>
[doc:sdk.ei.authoring.node-authoring]: <node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.ei.library:zh]: <../../../../docs_cn/specs/core/ei/library_cn.md>
[doc:sdk.eos.pools]: <../eos/pool-sdk.md>
[doc:sdk.foundation]: <../../../api/node/foundation.md>
[doc:sdk.infra]: <../../../api/node/infra.md>
[doc:sdk.native]: <../../../api/node/native.md>
[doc:sdk.node]: <../../../api.md#doc-api-nodes>
[doc:types]: <../../../api.md#doc-api-datatypes>
[doc:types.cognition]: <../../../api/type/cognition.md>
<!-- doc-links:end -->
