# EI node authoring and discovery

[中文][doc:sdk.ei.authoring:zh] | [Context, inference and mission execution][doc:design.ei] > EI node authoring and discovery

<a id="doc-sdk-ei-authoring-node-authoring"></a><a id="node-authoring"></a>

Define a Python node in one file with `ei.lib.node`. Keep the settings and decorated `Node` class together. Bind ports to an existing shared datatype when its payload fits. Define a new payload model only when the node needs a different wire contract. Declare ports and callbacks in `setup()` and use lifecycle hooks for runtime resources. The SDK compiles the declaration into the node IDL and supplies discovery and construction, so there is no separate `NODES` tuple, catalog builder, or runtime-factory string. All shipped built-ins use this compiler, including gated and direct-only entries that retain their execution restrictions.

This is the implemented source-version Python SDK, not a separate stable binary ABI or a deployment capability. A locally started node owns its resources but does not perform IsOS Apply or acquire EOS actuator authority. Independent distribution still uses the [package][doc:sdk.package] and [node][doc:sdk.node] contracts.

EI Build prepares Python Protobuf bindings in `data/generated/contracts/ei/python/` from the authored EOS wire sources. A source run reads those prepared files. The built platform wheel includes the bindings and can import them with the checkout hidden.

Use `ei.lib.node` for the SDK types used in declarations and composition. `Node` is the authoring base class, and `NodeLifecycle` is the host-facing protocol for input, readiness and Stop. `Emit`, `NodeContext` and `Runtime` are available from the same entry point.

1. [Run and inspect the single-file example](#run-and-inspect-one-file).
2. [Declare the node](#minimal-authoring-shape) and select the intended host.
3. [Verify behavior and Stop at that host boundary](#completion-checks).

<a id="run-and-inspect-one-file"></a><a id="run-and-inspect-one-file-1"></a>

## Run and inspect one file

Use the prepared Python 3.10–3.14 environment from [contributing][doc:contributing.verify-the-changed-boundary]. Copy the complete `single_file.py` code block from the [example README][doc:ei.examples.singlefilepy] into ignored `data/test/sdk-examples/single_file.py`, then run from the repository root:

```sh
PYTHONPATH=. ei/.venv/bin/python data/test/sdk-examples/single_file.py
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node inspect single_file
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node export single_file --output data/test/sdk-single-file/export
```

The single-file example is the runnable starting point. The [context example][doc:ei.examples.contextchainpy] also reads the existing demo's part/compiler declarations and unchanged section binding; it supplies attributed synthetic status, explicitly compiles a model request and stops the local nodes. Neither example executes inference, contacts EOS, or creates a saved graph. The library example demonstrates bounded HTTP, clocks and diagnostics separately.

`inspect` imports the explicitly selected trusted module and prints deterministic metadata without calling `on_start`. Module import and declaration code still execute Python, so keep them free of I/O. `export` writes a reviewable catalog, settings schema, node configuration, schemas for inline payloads and a hashed manifest to the requested local directory. It never writes root `contract/`. Repeating an identical export is a no-op; changing an existing SDK-managed export requires review and `--update`. Unmanaged entries and symlinked output paths reject. Export does not install or release a package, register a graph instance, or publish a shared contract.

Scaffold an independently packaged EI worker with the installed IsOS bundle and the selected CPython 3.10–3.14 interpreter. When running IsOS from source, prepare the EI environment in its checkout before building.

```sh
isos pkg new example/echo --interface ei.owner.stage.v1
isos pkg build --source echo --output echo/dist
```

Each target names a module stem. Build loads the matching root-level `<target>.py` through the EI SDK launcher, exports one decorated node, and creates a host archive with the verified release manifest. The default source manifest is portable across build hosts with a prepared SDK. Give each custom setting a nonempty description. Package workers expose author settings and use the SDK defaults for execution.

To choose a separate development environment, pass `--sdk-source /absolute/ei-env/bin/python` at scaffold time or set the target's `python` field to that absolute interpreter path. Use an interpreter with the EI SDK installed or available through its authoring environment. The explicit path remains in the source manifest. At deployment, the selected EI owner uses its own environment through the [package worker interface][doc:sdk.ei.worker.package-contributed-ei-nodes].

<a id="minimal-authoring-shape"></a><a id="minimal-authoring-shape-1"></a>

## Minimal authoring shape

```python
from ei.lib.node import Field, Node, Payload, Settings, Setup, node, start

class Config(Settings):
  gain: float = Field(default=2.0, ge=0.0, le=10.0)

class Reading(Payload):
  value: float

@node("ei.cognition.example.scale@v0.2")
class Scale(Node[Config]):
  def setup(self, setup: Setup) -> None:
    self.result = setup.output("result", Reading)
    setup.input("reading", Reading, self.receive)

  def receive(self, value: Reading) -> None:
    self.result.publish(Reading(value=value.value * self.settings.gain))

runtime = start(Scale, settings={"gain": 3.0}, emit=print)
try:
  runtime.input({"port": "reading", "payload": {"value": 0.5}})
finally:
  runtime.stop()
```

`Node[Config]` selects the settings model; `@node(..., settings=Config)` is an explicit equivalent. Do not define `__init__`; initialize runtime resources in `on_start`. `start()` returns an already started runtime, so use `try/finally` as above. A prepared `Runtime(...)` also supports `with runtime:` to start on entry and stop on exit.

The runtime injects validated `settings`, `context` (`instance`, `run_id`, `revision`), `clock` and `logger`. Settings/context/time access and publication are not available during discovery. `setup()` must produce the same static declarations during discovery and runtime construction; a changed shape rejects. Source timestamps remain source timestamps; local monotonic measurements are not EOS clock conversion.

**Node diagnostics.** Use `self.logger.info("node_calibrated", samples=16)`, `debug`, `warning` or `error` for compact operational state. `bind` adds scalar context. The managed EI owner assigns the run and node path and writes the records to its rotated diagnostic files. Use short lower-case event codes and compact scalar fields. Keep inputs, outputs, provider text, and secrets out of diagnostics. The runtime records startup, readiness, callback rejection or failure, recovery, and Stop. It coalesces repeated recoverable callback warnings and does not log every successful callback.

**Recoverable work.** Raise `Reject` to decline an input while keeping the node ready for a fresh input. Raise `Retry` from a spawned task only when its work is safe to repeat. The SDK retries the task up to three times at 100, 200, and 400 ms, and Stop or task cancellation interrupts the delay. A task that exhausts these attempts or raises an unexpected exception fails the node. Input and publication callbacks are never replayed after a rejection or an uncertain delivery.

<a id="public-authoring-api"></a><a id="public-authoring-api-1"></a>

## Public authoring API

| API | Implemented behavior |
| --- | --- |
| `Settings`, `Field` | Strict Pydantic settings and ordinary field constraints/defaults; settings admission and generated metadata use the same model. Unsupported catalog setting shapes reject. |
| `Payload` | Strict typed JSON-object payload; received callbacks get a validated model and publication is validated/encoded before the owner callback. |
| `@payload(id, max_bytes=65536)` | Optional explicit identity and encoded-byte bound for a local payload model. Without it, identity derives from the Python module and class. |
| `shared_payload(id)` | Reuse the exact canonical descriptor under root `contract/`; callback values are validated dictionaries. Do not redefine a canonical identity using a local model. |
| `@node(id, settings=None, documentation=None, stop_timeout=3, task_limit=4, ...)` | Compile class declarations; settings infer from `Node[Config]` when omitted. Identity determines layer/group placement. Stop timeout is a bounded cooperative deadline, expressed in seconds or as the name of a numeric settings field; task limit caps simultaneous owned tasks. Availability options are described below. |
| `setup.input(name, model_or_codec, handler, ...)` | Declare a synchronous bound method taking one typed value. Default unbound standalone delivery is direct; graph-bound inputs use FIFO admission. The remaining port options are below. |
| `setup.output(name, model_or_codec, ...)` | Return a `Publisher`; call `.publish(value)` or the publisher itself. Publication during setup or after Stop rejects. |
| `setup.endpoint(name, role, input, output, handler, *, feedback=None)` | Binds a service or action handler to the named input and result ports. Actions may name a feedback output. |
| `setup.timer(name, hz=..., callback=self.method)` | Declare a synchronous zero-argument callback, scheduled through the node's bounded serial worker. |
| `setup.route(output, target_type, input)` | Declare an exact outgoing route using a declared output's payload, contract and carrier. Cross-owner endpoints require `unix_socket`; same-owner routes require `in_process`. Existing owner admission still applies; ordinary compatible EI-local SDK publications need no exact route. |
| `setup.ingress(input, source_type, output)` | Declare an exact incoming route using a graph-connectable input's payload, contract and carrier; the same owner/carrier rules apply. |
| `setup.owner_input(name, model_or_codec, handler)` | Declare an owner-injected input omitted from the graph catalog. It cannot be an authored edge target. |
| `start(Class, settings=..., emit=..., run_id=..., revision=..., clock=...)` | Start a locally owned instance and return its runtime; it does not create deployment authority. |
| `runtime.input`, `ready`, `stop` | Existing owner lifecycle boundary; input uses `{port,payload}`. `failure` and `statistics` expose failure and bounded-work diagnostics. |

Port options include `delivery="direct"|"queue"|"latest"`, `capacity=1`, `required`, `cardinality="one"|"many"`, `data_class`, `description`, `transport="in_process"|"unix_socket"`, `owner_only=False` and an explicit `contract`. `owner_only=True` retains an input in the catalog but excludes authored graph connections; `setup.owner_input()` additionally hides the owner injection port from that catalog. These declarations do not authenticate arbitrary direct callers. Unix transport metadata publishes existing bridge claims and does not implement a new carrier. Direct callbacks execute synchronously and serialize with queued/timer callbacks; a slow callback delays that node. Queue capacity bounds pending values for that input; a full queue rejects. Latest replaces an already pending value for that input and does not cancel the active callback. Timers coalesce pending notifications instead of accumulating missed ticks. These direct-call queue policies do not change the exported graph carrier or confer a cross-owner route. Graph-bound delivery uses the separate FIFO admission settings below.

Without an explicit contract, ports derive their contract from payload identity and version, so differently named ports of the same type can match. Existing built-ins preserve their explicit contracts. The [runtime design][doc:design.ei.runtime.sdk] explains discovery, concurrency and owner fences.

Inline payloads are useful for private or independently packaged values. Add or change a public reusable identity through root [contract governance][doc:contracts], then reference it with `shared_payload`. The SDK prepares reusable validators at setup lifetime; it does not rewrite public schema catalogs while handling data.

The decorator accepts `graph_error=None`, `availability=None`, `package_required=None` and `implementation="external"`. A non-null `graph_error` produces a declaration without a runtime factory: graph admission, owner construction and local `start()` reject with that code. Availability and package flags describe existing gates and never supply a missing model. `implementation="built_in"` preserves direct-library catalog metadata and requires an explicit graph error. The seven restricted shipped entries use these options without enabling graph execution. A string `stop_timeout` must name a numeric settings field; the validated effective timeout must be finite, greater than zero and at most 60 seconds.

**Service and action handlers.** The EI owner runs each admitted operation as a supervised SDK task. Define a synchronous bound method `handler(self, value, context)` that returns the typed result. The SDK validates the input, result and optional `context.feedback(sample)` against their port codecs. The handler shares node state with other tasks and callbacks and must synchronize concurrent writes. Use `context.deadline` as a host-monotonic deadline. For cancellation, observe `context.cancel`, finish cleanup, then raise `ei.lib.node.Cancelled`. Stop signals the same token and waits for owned tasks within the configured Stop timeout.

The active run retains up to 1,024 operation IDs per node. A duplicate submission with the same endpoint, payload and deadline duration returns its retained operation. Conflicting reuse rejects. Up to 16 operations can run concurrently, subject to the node's effective task limit. Configure `debug_endpoints` on the saved instance and Apply before probing a service or action. The owner reports live operations for each ready node. Native and synchronous external-worker v1 hosts cannot execute these handlers. See the shared node interface for endpoint declarations and operation semantics.

## Declare private settings

Import `PrivateSettings` from `ei.lib.node` for a settings model that supports [private profiles][doc:sdk.node.private-settings]. Mark eligible scalar fields with `Field(json_schema_extra={"private": True})`; mark secrets with both `private` and `secret`. A Pydantic secret type such as `SecretStr` prevents accidental display when handling the effective value.

```python
from ei.lib.node import PrivateSettings
from pydantic import Field, SecretStr


class ServiceSettings(PrivateSettings):
  endpoint: str = Field(
    default="http://127.0.0.1:8080",
    json_schema_extra={"private": True},
  )
  token: SecretStr | None = Field(
    default=None,
    json_schema_extra={"private": True, "secret": True},
  )
```

The SDK compiles these annotations into the node's settings catalog. Graph validation checks the selector and the declared public settings. The Runtime resolves the selected private profile once before callbacks and validates the complete effective model, including its ordinary cross-field validators. Read effective fields through `self.settings`. Keep the original graph selection in the run context. Keep private values out of configuration inspection, diagnostics and authored artifacts; never publish a secret value. A declared output may carry a nonsecret effective value when its contract calls for it. A profile resolution or effective validation failure rejects startup with a bounded diagnostic. The shared [private profile contract][doc:sdk.node.private-settings] defines the store and file bounds.

<a id="execution-settings"></a><a id="graph-connections-and-execution-settings"></a><a id="doc-sdk-ei-authoring-graph-connections-and-execution-settings"></a>

## Graph connections and execution settings

**Applied graph and owner resources.** For managed built-ins, `NodeContext.path` identifies the current EI instance. Call `NodeContext.inputs_for(path)` with an EI instance path to inspect its applied input bindings. Nodes can use these bindings to validate connections. Publication goes through the declared ports and owner admission. Direct hosts can omit topology information.

To use an existing owner resource, add its ID to the node’s `owner_dependencies`. The owner exposes available paths in `NodeContext.resource_paths`, keyed first by dependency ID and then by path name. For `mission_memory_v1`, `config_file` locates the configured Mission file and `data_dir` locates deployment data when available. Nodes check for the paths they require at startup.

**Owner callbacks.** Trusted built-in declarations can supply callbacks in the class-level `owner_handlers` mapping. EI uses these callbacks for its fixed text-input, model-monitor, activation and result operations and for selecting the activation endpoint. Discovery rejects duplicate operation names and non-callable handlers. The owner retains its route and admission checks. Only shipped Python built-in declarations can supply these callbacks.

A new Mission node can declare its dependency and ports in its own module and reuse the shared `mission_event@v0.1` datatype through `event_codec()`. Each port still declares the protocol its peer must match. For example, Skill uses the same datatype for queries, requests and context, with a distinct protocol on each port.

For EI-local SDK `in_process` event endpoints, connect compatible ports in the graph without `setup.route()` or `setup.ingress()` declarations. Both types advertise `publication_router_v1`; exact payload, protocol, delivery and carrier compatibility still apply. Explicit routes remain necessary for supported legacy/cross-core boundaries. Payload and node versions are independent: `@v0.2` in a node ID is its current node-contract identity, not the package release or payload version.

One output broadcasts the same logical value to all connected inputs, with isolated values for consumers. One input merges all connected producers into one bounded FIFO queue when it declares `cardinality="many"` (the SDK input default); explicitly select `one` to restrict it. The callback receives the payload alone. Declare any application origin in the payload itself. The [shared edge contract][doc:sdk.node.graph-edges] owns ordering, partial fan-out and admission semantics. The generic FIFO path rejects nonzero edge priority and requested delivery rate caps at Apply; desired minimum rates remain advisory.

Every SDK settings model includes reserved `execution: ExecutionSettings`, also when an author supplies another Pydantic model. Users can configure these values per node instance; node code should not hardcode operational budgets. Optional task/Stop overrides preserve existing decorator declarations when omitted or null. Import `ExecutionSettings` and `InputExecutionSettings` from `ei.lib.node` when constructing them in Python. Overrides may name declared inputs only.

| Setting | Type / unit | Default and validation |
| --- | --- | --- |
| `execution.queue_capacity` | integer / pending values per input | `64`; 1–4096. Shared across that input's producers, excluding the active callback. Also bounds the source instance's staged startup publications. |
| `execution.queue_bytes` | integer / encoded JSON bytes per input | `4194304` (4 MiB); 1–1073741824. Limits the sum of pending payload bytes, and the source instance's staged startup publication bytes. A single value exceeding this bound rejects immediately. |
| `execution.publish_timeout_s` | number / seconds | `5.0`; finite, greater than zero and at most 60. Source-instance deadline for graph publication admission. |
| `execution.task_limit` | integer or null / simultaneous owned tasks | `null` preserves the decorator's `task_limit` (default 4); a value overrides it within 1–64. |
| `execution.stop_timeout_s` | number or null / seconds | `null` preserves the decorator's `stop_timeout` or its named settings field (default 3 seconds); a finite value greater than zero and at most 60 overrides it. |
| `execution.inputs` | object / input-name overrides | `{}`. Each declared input may override `capacity` and `max_bytes` with the same bounds above; absent/null fields inherit the node defaults. Unknown input names reject. |

For example, the instance settings below increase the queue shared by all producers of `reading` and adjust the source publication deadline:

```json
{
  "gain": 3.0,
  "execution": {
    "queue_capacity": 64,
    "queue_bytes": 4194304,
    "publish_timeout_s": 2.0,
    "inputs": {
      "reading": {
        "capacity": 128,
        "max_bytes": 8388608
      }
    }
  }
}
```

Graph delivery uses `Runtime.admit()` through owner bindings: queue admission is separate from handler execution. Full queues apply bounded backpressure, without silent drops; cancellation, failure and Stop interrupt waiting publications. A successful publication confirms all connected input queues accepted, not that callbacks finished. A later consumer failure does not undo earlier admissions, and the runtime does not resend already admitted consumers. Do not automatically retry an uncertain fan-out.

A node may declare the static method `validate_input_binding(settings, port, sources)`. EI Setup calls it for each declared input after validating settings and normalizing its sources, before starting any runtime. It receives effective settings with defaults and a list of source bindings. Keep the validator side-effect free and raise `ValueError` to reject a binding at the affected input path. Use the SDK function `input_sources(binding)` to decode the same binding format in node code.

Once the owner compiles an input binding with `Runtime.bind_input()`, even explicit `Runtime.input()` calls to that input use FIFO admission. Direct/queue/latest behavior is retained only for unbound standalone inputs. Its `setup.input(..., delivery=..., capacity=...)` options do not replace graph execution settings. Graph-bound deliveries always use the FIFO admission path, including ports whose direct-call delivery is `direct` or `latest`. EI does not create a second hardware-status pool: EOS remains the observation pool owner; these queues only deliver admitted node messages.

<a id="lifecycle-rejection-and-owned-work"></a><a id="lifecycle-rejection-and-owned-work-1"></a><a id="a-nodes-two-lifetimes"></a>

## Lifecycle, rejection and owned work

`on_start()` opens owned resources. Input handlers and timer callbacks are synchronous; coroutine handlers and asynchronous callback results reject. Use `self.spawn("name", callback)` for bounded long-running work; the callback receives a `threading.Event` and must cooperate with cancellation. The returned task handle supports `cancel()` and `finished`. Reusing an active name or exceeding `task_limit` rejects. Task errors are supervised and make readiness false. Spawned tasks run concurrently with node callbacks; the author must synchronize shared mutable domain state.

Raise `Reject` for a domain input the node can recover from, such as a replayed sequence or missing prerequisite. Direct delivery rethrows it; queued delivery records the rejection and continues later work. `Reject` during startup is fatal. Other callback exceptions record a failure, cancel owned work and close readiness. Schema rejection before callback execution does not run the handler. Diagnostics identify the failure type without logging arbitrary payload-bearing exception text.

`stop()` first fences new input/publication, cancels pending work and signals task cancellation. It invokes `on_stop()` so owned I/O can be interrupted, then waits within the Stop deadline for active callbacks, tasks and scheduler/worker threads to quiesce. If work or the Stop hook remains blocked, Stop raises an unconfirmed result; Python threads are not forcibly killed. `on_stop()` must safely handle partial startup. Successful cleanup is not repeated. A later explicit Stop retries a completed failed `on_stop()` hook; cleanup must tolerate partially released resources.  Successful Stop is idempotent; it does not prove a remote model or physical actuator stopped.

<a id="trusted-built-ins-and-package-workers"></a><a id="trusted-built-ins-and-package-workers-1"></a>

## Trusted built-ins and package workers

Place a simple shipped node declaration and algorithm in `ei/node/<layer>/<group>/<node>.py`. For a complex node, declare its interface in `<node>/__init__.py` and keep implementation modules in its `<node>/` directory. Reuse within a group belongs in `<group>/<group>.py`, and reuse across a layer in `<layer>/<layer>.py`. Discovery recursively imports the trusted installed `ei.node` package in deterministic order and compiles decorated classes into the owner-facing `NodeDefinition` inventory. This is the sole declaration source for shipped built-ins. Add the owning English/Chinese node documentation, test and demo binding where needed; no central factory conditional or manually written descriptor tuple is required. Imports and `setup()` must not open sockets, load models, or start work. Installed trusted modules are not arbitrary environment-path plugins or runtime hot-plug.

For a separately distributed direct synchronous node, an explicit package entrypoint can run:

```sh
PYTHONPATH=.:data/test/sdk-examples ei/.venv/bin/python -m ei.lib.node worker single_file --node ei.cognition.context.sdk_example@v0.2
```

The owner supplies the private worker socket and run identity. This command implements the existing [external-node lifecycle][doc:sdk.ei.worker.package-contributed-ei-nodes], not a new transport. The current worker protocol returns outputs with each input response and has no asynchronous push: worker mode rejects timers, queued/latest delivery, owner-only inputs (including hidden owner injection) and background `spawn`. Owner-only graph admission is a local-owner feature and cannot be preserved by the package worker catalog. Unavailable declarations reject before a worker socket is opened. Keep startup synchronous and do not emit unsolicited startup outputs. Built-in/local runtimes support those bounded features; package worker support has this narrower delivery scope. Package verification, exact port claims and IsOS admission remain separate from metadata export.

The full EOS hardware→EI built-in context→model→Mission→Bridge→EOS loop remains incomplete. A local SDK example does not bridge the known carrier and built-in ingress/egress gaps. Use the [current demo guidance][doc:ei.first-use], [runtime bridge guide][doc:design.ei.runtime.bridge] and owning [node references][doc:nodes.ei] for implemented paths and availability.

<a id="completion-checks"></a><a id="completion-checks-1"></a><a id="definitions-authoring-and-completion"></a><a id="authoring-and-completion"></a>

## Completion checks

Verify typed success, malformed/oversized input, recoverable rejection, unavailable dependencies, callback failure, bounded overload, task/timer cancellation and Stop at the intended host boundary. Tests under `tests/ei/ei/test_sdk_runtime.py` exercise the local runtime; worker and owner integration need their own real-boundary evidence. Run the relevant checks in [contributing][doc:contributing], then `ei/.venv/bin/python scripts/format.py --scope ei` and its `--check` form. Generated tables/navigation come from compiled metadata; do not edit those blocks by hand.

<a id="doc-sdk-ei-authoring-ei-and-eos-authoring-shape"></a><a id="ei-and-eos-authoring-shape"></a>
**EI and EOS authoring shape:**

EI and [EOS][doc:sdk.eos] share the same authoring boundary: one leaf file declares typed settings, payloads, ports and behavior; shared SDK infrastructure compiles metadata, validates values and hosts lifecycle callbacks. For a built-in EI node, add `ei/node/<layer>/<group>/<node>.py` with its decorated class. A new Python layer or group also needs ordinary package `__init__.py` files; keep those files as explicit export surfaces. No central catalog or factory edit is required. Shared public payloads additionally need their governed root `contract/` definitions; private helpers remain beside the node.

The runtime capabilities differ: EI graph publications use bounded FIFO admission, timers and cooperative tasks; EOS owner SDK callbacks are synchronous and use its admitted native delivery path. Reusing the same payload or port names does not add a cross-owner route, a pool binding or hardware authority. Choose the owner and supported carrier before copying a declaration.

The [IsOS SDK][doc:sdk.isos] follows the same leaf-file shape. IsOS and EOS share Rust node infrastructure; IsOS invokes compiled UI nodes through its server event interface.

<a id="doc-sdk-ei-authoring-compiled-definitions"></a><a id="compiled-definitions"></a>

This is the implemented Python interface for shipped EI built-ins. One `NodeDefinition` supplies identity, placement, catalog, settings validation, availability, exact route/schema claims and lazy runtime construction. Public type IDs and graph format remain independent of this source-level Python interface. Verified package contributions retain their existing package manifests and ABI/worker contracts; adding a file to an arbitrary directory does not register executable code.

Use the [authoring cookbook](#node-authoring) for the file structure, runnable demo-node composition, library usage and steps for adding a node. This page owns the descriptor field and lifecycle interface reference.

<a id="definitions-descriptor-discovery"></a><a id="descriptor-discovery"></a>

## Descriptor discovery

System discovery returns one cached, read-only mapping sorted by type ID.

Discovery rejects duplicate/invalid IDs, mismatched catalog identity or placement, missing factories for graph-available nodes, invalid factory references and undeclared admitted input names. A missing optional implementation is expressed through an explicit graph rejection code, not silently skipped. These failures prevent claiming a partial built-in inventory.

<a id="definitions-nodedefinition"></a><a id="nodedefinition"></a>

## NodeDefinition

`ei.lib.node.types.NodeDefinition` is the frozen compatibility descriptor. SDK authors normally obtain it through compiled declarations; the field table documents its owner-facing compiled form. `ei.core.system.builtins.definitions()` returns the validated mapping; `claims()` returns independent copies of exact route and payload declarations. `node_registry.load_registry(packages)` combines these shipped definitions with only the verified package stores supplied by IsOS and rejects collisions.

| Field | Type | Meaning / default |
| --- | --- | --- |
| `id` | string | Required exact `ei.<layer>.<group>.<name>@v0.2`; placement is derived from it. |
| `catalog_factory` | callable `(id, layer, group) -> dict` | Required pure metadata builder; returns the existing owner stage descriptor. |
| `runtime_factory` | string or null | Required trusted `ei.lib.node.runtime:factory` for compiled graph-available nodes; imported only at construction. Null for unavailable/direct-only nodes. |
| `documentation` | string | Required owning documentation path relative to `docs/api/node/built-ins/ei/`; used for generated registry links. |
| `settings_model` | Pydantic model class or null | Legacy null requires `{}`. Compiled SDK nodes always have a model including reserved `execution` settings; publishes fields/defaults/ranges from JSON Schema and validates effective runtime settings through the same model. |
| `graph_error` | string or null | Default null: graph available. Otherwise the exact rejection code; construction also rejects. |
| `graph_inputs` | frozen set or null | Default null: catalog input names. A set restricts authored inputs, excluding owner-injected ports. It does not authorize edges. |
| `bridge` | boolean | Default false: publish an existing Unix bridge adapter claim only when implemented. |
| `routes` | tuple of objects | Default empty: exact legacy/cross-core `port_routes` declarations. SDK local publication connections use the advertised `publication_router_v1` capability and endpoint compatibility instead of pair-specific routes; other hosts retain exact-route admission. |
| `data_types` | tuple of objects | Default empty: shared payload descriptors; conflicting definitions for the same ID reject. |

The SDK compiler produces node IDL metadata from `@node`, Pydantic models and `Setup` declarations. A settings model can use string, integer, number, boolean, array and object fields, including an optional nullable scalar; unsupported shapes reject rather than becoming an invented setting type. Defaults, required flags, numeric bounds, descriptions and optional `unit` schema annotations are derived from that model. Keep model-specific validation in its validators. No central placement dictionary, setup conditional or owner factory conditional needs updating for a new descriptor.

<a id="definitions-runtime-factory-and-lifecycle"></a><a id="runtime-factory-and-lifecycle"></a>

## Runtime factory and lifecycle

A factory accepts `(context: NodeContext, emit: Emit)` and returns a `Node`. `NodeContext` carries the graph instance with validated/defaulted settings, exact `run_id` and `revision`; `Emit` accepts one existing `{port,payload}` object. The `Node` protocol requires `input(dict) -> None`, `ready() -> bool`, and `stop() -> None`. `create(definition, context, emit)` rejects unavailable definitions, validates settings, imports the selected factory and verifies the lifecycle methods. For SDK nodes, the adapter constructs a prepared `Runtime`; owner composition installs all local bindings before starting SDK lifecycles and checking readiness. Ordinary `create()` calls start SDK runtimes by default; owner composition uses its explicit prepared path. All executable built-ins use the SDK runtime factory; reusable domain services retain their own direct-library interfaces.

Construction must release acquired resources if it raises before returning. A returned node supports Stop after readiness failure; the [lifecycle rules](#lifecycle-rejection-and-owned-work) define cancellation and quiescence. Emit only validated, bounded, run-owned outputs through the owner callback.

<a id="definitions-current-discovered-inventory"></a><a id="current-discovered-inventory"></a>

## Current discovered inventory

<!-- ei-builtins:start -->

| Type | Layer / group | Graph execution |
| --- | --- | --- |
| [ei.cognition.context.compiler@v0.2](../../node/ei/cognition/context.md) | cognition/context | available |
| ei.cognition.context.environment@v0.2 | cognition/context | available |
| ei.cognition.context.observations@v0.2 | cognition/context | available |
| ei.cognition.context.part@v0.2 | cognition/context | available |
| [ei.cognition.input.arm_status@v0.2](../../node/ei/cognition/input.md) | cognition/input | available |
| [ei.cognition.link.gateway@v0.2](../../node/ei/cognition/link.md) | cognition/link | available |
| [ei.cognition.model.anthropic@v0.2](../../node/ei/cognition/model.md) | cognition/model | available |
| ei.cognition.model.infer@v0.2 | cognition/model | available |
| ei.cognition.model.llama@v0.2 | cognition/model | available |
| ei.cognition.model.openai@v0.2 | cognition/model | available |
| [ei.cognition.monitor.arm_status@v0.2](../../node/ei/cognition/monitor.md) | cognition/monitor | available |
| ei.cognition.monitor.health@v0.2 | cognition/monitor | available |
| [ei.cognition.output.translator@v0.2](../../node/ei/cognition/output.md) | cognition/output | available |
| [ei.cognition.policy.system1_native@v0.2](../../node/ei/cognition/policy.md) | cognition/policy | isolated_node_only |
| ei.cognition.policy.system1_python@v0.2 | cognition/policy | isolated_node_only |
| ei.cognition.policy.vla@v0.2 | cognition/policy | isolated_node_only |
| [ei.cognition.world.predictor@v0.2](../../node/ei/cognition/world.md) | cognition/world | isolated_node_only |
| [ei.mission.command.execute@v0.2](../../node/ei/mission/command.md) | mission/command | available |
| [ei.mission.decision.mission@v0.2](../../node/ei/mission/decision.md) | mission/decision | available |
| [ei.mission.memory.history@v0.2](../../node/ei/mission/memory.md) | mission/memory | available |
| ei.mission.memory.skill@v0.2 | mission/memory | available |
| [ei.mission.plan.plan@v0.2](../../node/ei/mission/queue.md) | mission/plan | available |
| [ei.system.transfer.model_monitor@v0.2](../../node/ei/system/transfer.md) | system/transfer | available |
| [ei.system.transfer.trigger@v0.2](../../node/ei/system/transfer/trigger.md) | system/transfer | available |

<!-- ei-builtins:end -->

This generated inventory distinguishes graph availability from model/backend health. The planner and direct-only nodes retain their explicit admission gates; discovery does not enable missing implementations.

<a id="stateful-feedback-inputs"></a>

## Stateful feedback inputs

`setup.input(..., feedback=True)` declares a reusable state latch, not a different wire type. It requires queued in-process delivery and advertises `stateful_feedback_v1:<input>` in the SDK catalog. Payload type, contract and data class remain unchanged, so compatible text ports remain interchangeable. The owner excludes only qualified latch edges from local dependency-cycle checks; ordinary cycles still reject.

A feedback callback may update bounded node state and signal an existing supervised task. The SDK rejects publication on that callback's stack. The existing task explicitly decides when to consume the state, with its normal finite iteration, deadlines and Stop checks; the latch does not autonomously retry or schedule work. Delivery uses the same exposed execution queue capacity, byte budget and publication deadline as other graph inputs. Stop fences further input and wakes blocked publishers.

For an SDK output whose cross-owner delivery should be driven directly by authored graph edges, use `setup.route(output, target_type, input, owner_delivery=True)`. The output must use `unix_socket`; the SDK advertises `owner_bridge_output_v1:<output>`, and the EI owner delivers admitted publications through its fenced EOS input channel. This explicit opt-in also works for built-in SDK nodes. Legacy owner-managed activation routing retains its existing delivery path. Declaring the capability does not bypass graph route qualification, run identity, EOS ingress validation or Dispatcher admission.

<a id="choose-the-execution-boundary"></a>
**Compatibility.** The SDK is the current Python source interface. EI has no separately published Rust SDK; internal domain libraries have no cross-source-version compatibility promise.

<!-- doc-links:start -->
[doc:contracts]: <../../../api/type/descriptors.md#doc-contract-sources>
[doc:contributing]: <../../../contributing.md>
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei.md>
[doc:design.ei.runtime.bridge]: <bridge.md>
[doc:design.ei.runtime.sdk]: <node-host.md>
[doc:ei.examples.contextchainpy]: <../../../../ei/examples/README.md#doc-ei-examples-contextchainpy>
[doc:ei.examples.singlefilepy]: <../../../../ei/examples/README.md#doc-ei-examples-singlefilepy>
[doc:ei.first-use]: <../../../start/ei.md>
[doc:nodes.ei]: <../../../architecture.md#doc-specs-nodes-ei>
[doc:sdk.ei.authoring:zh]: <../../../../docs_cn/specs/core/ei/node-sdk_cn.md>
[doc:sdk.ei.worker.package-contributed-ei-nodes]: <worker.md#doc-sdk-ei-worker-package-contributed-ei-nodes>
[doc:sdk.eos]: <../eos/node-sdk.md>
[doc:sdk.isos]: <../isos/node-sdk.md>
[doc:sdk.node]: <../../../api.md#doc-api-nodes>
[doc:sdk.node.graph-edges]: <../../../api/node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.private-settings]: <../../../api/node/declaration.md#doc-sdk-node-private-settings>
[doc:sdk.package]: <../../../api.md#doc-api-packages>
<!-- doc-links:end -->
