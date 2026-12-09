# EOS node and skill SDK

See the [documentation entry point][doc:sdk.node.namespaces] for source names and graph identities.

EOS currently provides Rust crates and Linux native headers, not a general node API for querying arbitrary core internals. These interfaces are distinct from the [HTTP owner and server routes][doc:interfaces.server.eos] and [node ports][doc:nodes.eos]. Source signatures remain authoritative; crate versions are source compatibility identities, independent of graph and wire versions.

<a id="single-file-node-sdk"></a>

## Single-file node SDK

Use [node authoring](#start-with-one-file) to define typed settings, payloads, ports and software behavior in one Rust file. The compiled declaration supplies catalog metadata and its factory; [runtime design][doc:design.eos.sdk] explains discovery, host limits and pool composition. Existing hardware, pool and native interfaces below retain their qualified boundaries.

| Library / interface | Callable boundary | Limits and ownership |
| --- | --- | --- |
| [`eos-node-sdk`](../../../../eos/lib/node/src/lib.rs) | Typed declarations, compiled factories, explicit local hosts/router and native software export | [Authoring](#start-with-one-file). Pools remain owner-injected resources; generic software graph hosts support synchronous transforms. |
| [`aether-node-profile`](../../../../eos/core/profile/src/lib.rs) | `Profile`, node registry and exact data descriptors; `isolated`, `pool`, `scene_data`, `camera_flow` modules | Parse and validate before constructing runtime nodes. Catalog registration does not supply a runnable route. Isolated handlers have [direct-call contracts][doc:sdk.eos.library] in the SDK. |
| [`aether-system`](../../../../eos/core/system/src/lib.rs) | `providers`, `pool`, `io::control`, `profile`, `worker` | Owner/runtime integration. Private control uses bounded I/O and deadlines; actuator requests still require Dispatcher admission. Internal Rust modules are not a remotely accessible node service. |
| [`aether-node`](../../../../eos/node/node.rs) | Built-in hardware, inference, pool modules and native `api()` table | Native callback lifecycle is create → start → input/health → stop → destroy. A failed Stop cannot prove safe unload. |
| [`aether-skill`](../../../../eos/lib/skill/src/lib.rs) | `Skill`, `Host`, `Descriptor`, `Completion`, `serve` | Confined executable SDK; `Host::call_primitive` is brokered. `Host::is_cancelled` exposes cancellation. No direct adapter access. |
| [Native v1 header](../../../../contract/node/isos_node_v1.h) / [v2 header](../../../../contract/node/isos_node.h) | Plugin callback table and host callbacks | v1 host offers `emit` and `log`; v2 also carries Stop-proof handling. Neither is a generic IsOS/EI/EOS introspection library. The owner validates ABI version, table size, callback presence and verified library digest. |

<a id="skills_rust"></a><a id="skills_rust--rust-skill-executable-contract"></a><a id="rust-skill-executable-contract"></a><a id="doc-sdk-eos-rust-skill-executable-contract"></a>

## Rust skill executable contract

EOS runs selected Rust skill executables as confined child processes. An author implements the `aether_skill::Skill` trait and calls `aether_skill::serve` from `main`. The skill declares one `Descriptor` with a name, SemVer version, description, object-valued parameter and result JSON Schemas, declared primitives, and reentrancy. A single executable may register up to 256 skills. Names use lowercase letters, digits, `.`, `_`, and `-`; each separator must be followed by a letter or digit.

The author contract is [`eos/lib/skill/src/lib.rs`](../../../../eos/lib/skill/src/lib.rs). `Skill::execute` receives a command ID, object arguments, and a `Host`. `Host::call_primitive` is the only actuator route. The result is one `Completion` with an object result. `Host::is_cancelled` reports a Stop request. EOS validates descriptor schemas and primitive declarations before publishing the catalog, then validates execution arguments and broker admission for each request.

<a id="skills_rust--graph-selection"></a><a id="graph-selection"></a>

### Graph selection

The EOS process node's optional `settings.skill_executables` is an array of at most 16 explicit entries. Each entry has `package: {id, version}` and `executable`, a relative path ending in `.skill`. IsOS verifies the package, exact path and digest at Apply and before Run or Restart. It writes `isos/skill-selection.json` into the selected generation and passes its path to EOS through `EOS_SKILL_SELECTION_FILE`. Package installation alone does not select a skill.

The selection file has integer `schema_version: 1`, the saved graph's SHA-256 `active_revision`, and an `executables` array sorted by package ID, package version and executable path. Each entry contains `package_id`, `package_version`, absolute `package_root` and `payload_root`, `receipt_sha256`, `release_sha256`, `payload_sha256`, relative `executable`, and `executable_sha256`. All digests are lowercase SHA-256 hex. EOS rejects changed files, path escapes, links, nonregular files, unsafe permissions, unsupported ELF dependencies and duplicate skill identities. It stages verified bytes privately and inspects each executable in a confined worker before publishing any descriptor.

The runtime reports feature `rust-skill-v1`. A nonempty selection requires that exact feature during IsOS candidate preflight. The preflight report echoes package identity, executable path, digest and skill count, with no package code path or grant exposed through SkillService.

<a id="skills_rust--process-and-protocol"></a><a id="process-and-protocol"></a>

### Process and protocol

Each inspection and execution starts a fresh `aether-runtime --skill-worker` child. The runtime passes only a private `SOCK_SEQPACKET` socket and the staged executable file descriptor. The child clears its environment, verifies its peer and descriptors, sets resource limits, Landlock and seccomp, then executes the staged Rust program. The process protocol is version `2` and carries `Inspect`, `Invoke`, `PrimitiveReply`, `Catalog`, `PrimitiveCall`, `Completion` and `Failure` messages. Messages are bounded; large messages use a sealed memory file. EOS owns cancellation, bounded reap, broker authorization and live status.

The skill process cannot open a network socket or create another process. Its primitive request is checked against the admitted descriptor, graph binding, dispatcher and deadline. Stop requests signal the process and lead to bounded termination if it does not exit. EOS stops admitted actuators before terminating its selected package service child.

<a id="skills_rust--authoring-and-verification"></a><a id="authoring-and-verification"></a>

### Authoring and verification

The runnable [`echo` example](../../../../eos/lib/skill/examples/echo.rs) shows the trait and completion shape. Build a skill as a Linux executable whose final filename ends in `.skill`; use a Cargo locked build. Build the binary with Cargo, include it in a verified IsOS skill release, and select its exact path through the graph.

Run `cargo fmt --all -- --check`, `cargo test -p aether-skill`, and `cargo test -p aether-runtime --features test-hooks --test rust_skill_worker --test rust_skill_catalog`. The process tests cover catalog admission, changed payload rejection, brokered primitive calls, completion and child reap.

<a id="provider-configuration"></a><a id="local-configuration"></a><a id="doc-sdk-eos-local-configuration"></a>

## Local configuration

Set `EOS_PROVIDERS_CONFIG` to an absolute local JSON file before starting the IsOS workbench or EOS owner. The file is outside the graph and package payload. Keep real endpoints and credentials in ignored deployment configuration. A graph node selects a stable `provider_id`; it cannot supply a URL or credential. A configuration file is needed only when the graph selects inference nodes. IsOS fingerprints its path and bytes at Apply and rejects changes at Run until Apply is repeated. Restart an existing owner service if its inherited configuration-file environment changes.

```json
{
  "providers": {
    "local": {
      "transport": "http",
      "endpoint": "http://127.0.0.1:18080/infer",
      "capabilities": ["vision.object_detection"],
      "bearer_token_env": "EOS_INFERENCE_TOKEN"
    }
  }
}
```

| Field | Type / unit | Meaning and validation | Absence/default |
| --- | --- | --- | --- |
| `providers` | object / — | Map from stable provider ID to connection profile; bounded local configuration. | Required. |
| `transport` | string / — | `http`; the endpoint may use HTTP or HTTPS. Other transports reject explicitly. | Required. |
| `endpoint` | URL / — | Private canonical-JSON inference endpoint. Redirects and environment proxies are disabled. | Required. |
| `capabilities` | string array / — | Exact capabilities served by this endpoint; the selected node's capability must be present. | Required. |
| `bearer_token_env` | string / environment variable name | Resolve a bearer token privately at execution; the variable name is configuration, its value never enters the graph or diagnostics. | Optional; no Authorization header. |

Setup validates selected provider identities and capabilities without sending inference. Run repeats validation and passes an immutable selected configuration to its worker through private stdin. Unselected profiles cannot create routes. The server receives the capability's canonical request as the JSON body of an HTTP POST and returns its canonical JSON response; it must perform inference rather than echoing a success envelope. Use distinct provider IDs/endpoints when capabilities require different server routes. The client does not translate arbitrary vendor API dialects.

[Local control and startup protocol][doc:interfaces.server.eos.startup-and-local-control-fields].

<a id="readme--contract-source-map"></a><a id="contract-source-map"></a><a id="doc-sdk-eos-contract-source-map"></a>

## Contract source map

The `contract/proto/` schema source defines `island.eos.v1` gRPC services in `gateway.proto`, `skills.proto`, and `workflow.proto`, and the `island.eos.v2` agent capability and operation service in `capabilities.proto`. Its `actions/`, `body/`, `world/`, `system/`, `robot/`, `perception/`, `workflow/`, and `skills/` folders hold domain messages; `options/` holds shared annotations and `external/` holds HTTP route annotations and private model contracts. Project imports use paths relative to `proto/`; each package declares its own wire version. Generated public JSON schemas are under `contract/schemas/`, and HTTP OpenAPI is under `contract/schemas/north-http.openapi.json`. The [southbound hardware boundary][doc:nodes.eos.hardware] is owned by the Rust runtime and has no protobuf or JSON Schema source: EOS admits selected adapters before Dispatcher releases validated commands.

<a id="contracts"></a><a id="contracts--eos-contract-sources"></a><a id="eos-contract-sources"></a>

## EOS contract sources

> Historical contract. This interface is not implemented by the current button-to-mock-arm graph. See [arm control][doc:interfaces.server.eos.eos-demo-arm-activation] for the active data and command path and [owner lifecycle][doc:interfaces.server.eos.eos-owner-lifecycle] for setup, Run, Status, and Stop.

IsOS maintains the authoritative shared source for EOS protobuf and JSON Schemas in `contract/proto/`. EOS compiles and validates against these definitions; its runtime still owns hardware behavior and Dispatcher admission. `gateway.proto`, `skills.proto`, and `capabilities.proto` define the process-facing service messages used by the current Rust runtime. Domain folders such as `robot/`, `perception/`, `skills/`, `actions/`, `body/`, and `world/` define payloads and validation annotations. The [Rust skill executable contract](#skills_rust) defines the separate worker protocol.

The generator derives JSON Schemas and a manifest under `contract/schemas/`. The 40 action/body/world JSON files and `eos.manifest.json` are ignored Build outputs, removed from Git; development/EI builds and source product packaging generate them before resource checks or copying. Installed bundles keep the same logical resource paths. `install.sh --no-build` validates existing prepared resources and does not generate them. Shared action, body and world messages declare fields, repeated values and nested records in Proto; `options/schema.proto` supplies structured constraints, defaults, nullability and conditional predicates. No embedded JSON Schema string or parallel handwritten runtime schema is maintained. Build runs `ei/.venv/bin/python scripts/generate_eos_contracts.py` with the reviewed `protobuf` dependency and system `protoc`, or the prepared EI environment with `grpcio-tools`; `--check` rejects missing, changed or obsolete generated files. The [Proto payload lifecycle][doc:sdk.node.protobuf] owns the Build, Check, Apply, Run and per-call responsibilities. The existing EOS JSON carrier preserves JSON integer numbers and key absence, rather than adopting the standard Protobuf JSON mapping. This shared compatibility projection does not expand the finite package command subset in the [Protobuf datatype contract][doc:sdk.node.protobuf]. A protobuf envelope supplies transport identity; the selected generated schema validates bounded arguments and results. Graph node type IDs, process wire schemas, source package versions, and external package versions are separate identities.

<a id="contracts--updating-a-contract"></a><a id="updating-a-contract"></a>

### Updating a contract

For shared action, body and world payloads, edit the owning `.proto` types and structured rules, regenerate derived artifacts, and update the owning interface page and Chinese mirror. Review schema identities and refresh the lock and compiled digest through [shared contract validation][doc:contracts.unified-contract-validation]. Preserve an existing identity only when its canonical schema is unchanged. Run:

```sh
ei/.venv/bin/python scripts/generate_eos_contracts.py --output contract/schemas
ei/.venv/bin/python scripts/generate_eos_contracts.py --output contract/schemas --check
cargo test --workspace
python3 scripts/check_doc_links.py --all
```

**Projection verification:** `ei/.venv/bin/python -m pytest -q tests/eos/test_proto_schema_projection.py` covers typed field propagation, deterministic generation, invalid declarations, conditional validation, explicit null and exact integer bounds. `ei/.venv/bin/python tests/eos/test_generate_eos_contracts.py` covers missing, altered and obsolete output detection. These Build-only tests perform no device I/O.

**Build-output verification:** `ei/.venv/bin/python -m pytest -q tests/eos/test_generated_schema_build.py` exercises a checkout with no generated JSON, explicit Build, installed resource loading without compiler calls, and source packaging with missing, modified or rewritten local manifests. `--no-build` compares the prepared EOS manifest against `contract/manifest.lock.json` without requiring Protobuf or a compiler.

Review generated diffs and add a request, success, rejection, and failure fixture for a public contract change. Keep hardware samples and commands as typed Rust values below the transport boundary.

[Local control and startup protocol][doc:interfaces.server.eos.runtime-service-invocation].

<a id="native-worker"></a><a id="native-callbacks-and-worker-interface"></a><a id="doc-sdk-eos-native-callbacks-and-worker-interface"></a>

## Native callbacks and worker interface

The Linux [v2 ABI](../../../../contract/node/isos_node.h) separates `observe` and `command` from `stop`, and requires a bounded run-bound stop proof through the host callback. Its create JSON carries `run_id`, `revision`, and the selected instance; a package service instance selects v2 and receives its private `adapter.settings.socket_path` in that instance. The EOS owner validates each declared command port and payload, durably reserves its command ID, then forwards it to the worker with a private run token. A duplicate ID returns the recorded result only for the same node, port, and payload; an ambiguous delivery inhibits further commands. Stop closes admission before the worker calls every v2 Stop callback. `stop` succeeds only when its proof repeats the run ID and revision with `outcome:"stopped"`. The old v1 ABI remains available to old package pins. macOS and Windows library loaders are future work.

A hardware command input with `contract:{"owner":"isos","id":"<data_type>","version":"1.0"}`, where `id` exactly equals its registered data type, receives the validated typed payload unchanged in the native adapter command callback. The adapter translates that payload into its backend service representation. EOS retains payload, device axis and mode, movement limit, run identity, and Dispatcher part checks before release. Older port contracts retain the owner translation used by their pinned adapters. This choice follows the registered input contract, independently of package identity or version.

`aether-runtime --probe-adapter <absolute .so>` reports the ABI it actually found, preferring `isos_node_v2` when both symbols exist.

The native ABI is defined by [isos_node_v1.h](../../../../contract/node/isos_node_v1.h). A native worker calls create, start, input, health, stop, and destroy in that order, fences input by run ID and graph revision, and requires successful Stop before unloading. A native graph worker loads up to 64 contributed software instances and routes emitted `{port,payload}` envelopes along registered in-process edges, with a bound of 256 deliveries per input. It validates each emitted port and typed payload against the verified output declaration before delivery.

Service-bound actuators use the run's Dispatcher; unbound actuators are rejected. The demo joint-position skill loads the shipped sibling `libaether_runtime.so`; the owner sends its prepared command through the selected Dispatcher before the mock-arm worker releases it to the hardware adapter. A complete demo chain can run beside native nodes under one owner. EOS rejects an incompatible callback table or changed library digest.

For a Dispatcher-admitted v2 actuator `op:"command"`, the worker accepts exactly one private `{port:"command_result",payload:{accepted:<boolean>,...}}` from the targeted node and returns it with that exact node path to the owner. It does not require a graph output declaration and never routes this result on graph edges. A missing result, duplicate result, wrong port, or nonboolean `accepted` invalidates the acknowledgement. `command_result` is reserved: graph output declarations and edges using that port are rejected, and ordinary graph input or observation cannot emit it.

Dispatcher classifies a valid reply as `completed` when `accepted:true` and `status` is absent or `"succeeded"`. It classifies `status:"failed"` with `error.code` of `invalid_command`, `invalid_movement`, `invalid_pose`, `out_of_range`, or `unreachable` as `rejected`. Other replies or a lost acknowledgement after release generally yield `unknown` and inhibit further motion through that Dispatcher. Recognized built-in mock errors have a separate rejection path. Callers read the Dispatcher [command receipt][doc:types.hardware.command-receipt] or the owner API response.

The owner gives the native worker a private verified `output_types` list of `{node,port,data_type}` for each declared native output, plus full `data_types` descriptors for referenced contributed types. Before queuing any local edge or returning an emission, the worker requires an exact output-port declaration and validates the payload against that type's bound and schema. An invalid emission fails the input without invoking downstream nodes.

The Rust `eos-node-sdk` crate lets one authored file contain a node's typed settings, payloads, port declarations and behavior. The same compiled declaration supplies its catalog metadata and runtime factory. Its source is under `eos/lib/node/`; shipped node declarations and node-specific algorithms live under `eos/node/<layer>/<group>/<node>.rs`. Cargo crate and executable names remain compatible with the existing installation.

<a id="start-with-one-file"></a><a id="doc-sdk-eos-start-with-one-file"></a>

## Start with one file

The complete [single-file example](../../../../eos/lib/node/examples/single_file.rs) declares settings and a numeric sample once using `settings!` and `payload!`, implements `Node`, and exports the native v1 adapter. Run these commands from the repository root:

```sh
cargo run -p eos-node-sdk --example single_file
cargo run -p eos-node-sdk --example single_file -- inspect
mkdir -p data/test/eos-sdk
cargo run -p eos-node-sdk --example single_file -- export data/test/eos-sdk/inventory
cargo build -p eos-node-sdk --example single_file_native
cargo run -p eos-node-sdk --example single_file -- export-native target/debug/examples/libsingle_file_native.so data/test/eos-sdk/package
```

Local execution prints a scaled sample. `inspect` prints the compiled inventory without constructing a node or opening runtime resources. Exports require a fresh destination and never overwrite existing files or write canonical contracts. The ordinary export contains review metadata; native export additionally stages the shared library, digest and an EOS-compatible `node-types.json` sidecar. The example uses exact package identity `example/sdk`, version `0.2.3`; independent packages choose their own identity.

An SDK inventory or sidecar is not an IsOS release manifest. Supply release provenance and host asset metadata through the existing [package contract][doc:sdk.package], then [link or install][doc:packages] the verified release, select its exact graph pin, validate, Apply, Run and inspect Stop. Installation does not create a graph instance. The owner generates exact compatible local event routes between software endpoints advertising `eos_sdk_sync_v1`; payload ID, protocol contract, carrier and data class must match. Cross-owner routes remain explicit supported bridge claims; a generated port does not itself authorize a cross-owner connection.

<a id="declare-settings-payloads-and-behavior"></a>

## Declare settings, payloads and behavior

`Node::metadata()` supplies identity and implementation selection. `Node::declare(&mut Setup)` declares static ports and optional pool requirements; it must not acquire resources. `CompiledNode::compile::<N>()` compiles settings, datatypes and factory together. `Node::create` receives admitted settings and `Runtime`; `start` opens owned resources, `input` handles an admitted port and payload, and `stop` releases resources. A node may decode a payload into its declared Rust type using Serde. Settings and payload validation run before application callbacks.

Use `runtime.log(NodeLogLevel::Info, "Scale is ready to accept numeric samples")` for a developer-authored diagnostic. Managed EOS captures the same message from an exported SDK node through its native host callback and attaches the admitted instance identity. Send concise operational context and leave payloads, credentials and configuration dumps out of messages.

`settings!` and `payload!` generate strict Serde models and closed JSON-object schemas from their fields. Authors may implement `Settings::schema()` or `Payload::datatype()` explicitly for additional supported shapes. Settings must be representable by the current EOS catalog; unsupported constraints reject rather than silently disappearing during export. Payloads have an exact versioned identity and encoded byte limit. `Setup::input::<P>` and `output::<P>` derive matching event ports from that payload. The default protocol contract uses owner `eos`, the full payload ID and its version; a different port name does not change the payload contract.

For existing contracts such as pool observations, use `Setup::input_with::<P>` or `output_with::<P>` with `PortOptions` to set the transport, data class, required flag, cardinality and optional exact `PortContract`. `bridge_input` and `bridge_output` declare Unix socket ports. These declarations describe compatibility; the owner still admits connections and resources.

A package-local datatype uses `Datatype::local`. A canonical reference uses `Datatype::from_shared_descriptor` with the complete admitted descriptor, or `read_shared` with a trusted descriptor file. A schema document alone is not a descriptor. The registry checks canonical references against its exact inventory and rejects replacement, conflicting local definitions and duplicate node identities. Shared public identities remain governed under root [contract/][doc:contracts]. The SDK does not publish new canonical types during execution.

<a id="built-in-discovery"></a>

## Built-in discovery

The node build script deterministically discovers trusted source files at `eos/node/<layer>/<group>/<node>.rs`. A public `compiled()` function returns the compiled SDK node; existing specialized owner/adapter declarations use `declaration()` and node-owned host requirements. The collector validates identity and placement against the source path. It never scans an arbitrary package directory at runtime. New ordinary SDK nodes require no second catalog tuple or central constructor match. A built-in entrypoint returns `Result<CompiledNode>` from `CompiledNode::compile::<N>()`; keep the standalone CLI and `export_native_v1!` symbol export in an independent native library, not in the built-in owner module.

Layer helpers use `<layer>/<layer>.rs`, group helpers use `<group>/<group>.rs`, and node helpers use `<node>_<module>.rs`. Generated module wiring and registry collections are build outputs; do not edit them. Direct-only definitions remain unavailable to graph execution until their owner lifecycle and routes are qualified. Catalog presence does not prove readiness.

<a id="local-routing-and-owner-hosts"></a>

## Local routing and owner hosts

The explicit local `Router` supplies bounded FIFO inboxes shared by all connected producers and sequential fan-out. Count and byte limits, publication deadlines and Stop cancellation bound admission. Each target owns its value. Partial fan-out is not rolled back or retried automatically. `Host` is caller-driven and serial: `start`, `input`, `ready` and `stop` are explicit. Schema rejection leaves an otherwise healthy host ready; application callback failure fences it. Stop closes publication and pool access before cleanup, and a failed cleanup remains unconfirmed for retry. Lifecycle hooks are synchronous and must cooperate with shutdown.

The EOS owner adapter supports synchronous software transforms. It passes emitted values through the existing worker's validated delivery path. Startup publication is rejected, and it does not advertise EI's `publication_router_v1` FIFO graph capability. The native v1 adapter supports bounded synchronous JSON software nodes; it rejects actuator kinds and declared owner pool dependencies, and emits only from the active owner callback. Existing EOS media, inference and source hosts retain their qualified scheduling and transport behavior.

<a id="pools-and-hardware-authority"></a>

## Pools and hardware authority

Pools remain EOS run-scoped data resources. `Setup::pool` declares a named requirement; a local composing host binds a matching capability with `Runtime::with_pool`, and the node obtains that typed handle through `Runtime::pool`. The composing owner must validate the actual resource identity, access, budgets and generation. The SDK does not allocate a second pool, manufacture a lease or grant authority from a payload reference.

The generic graph SDK/native v1 host rejects unimplemented pool dependency bindings. Existing hardware sources, pool writers/exports, inference resource consumers and ABI3 media continue through the [pool contract][doc:sdk.eos.pools]: broker quotas, immutable samples, latest/newer/history rules, copy/borrow grants and Stop accounting stay in Core. Ordinary node queues do not replace retained pools. Actuator commands always pass through Dispatcher; SDK calls and direct library handlers grant no actuator bypass.

<a id="ei-and-eos-authoring-shape"></a>
**EI and EOS authoring shape:**

Like the [EI SDK][doc:sdk.ei.authoring.ei-and-eos-authoring-shape], ordinary EOS SDK nodes keep settings, payloads, ports and behavior in one leaf file. Add `eos/node/<layer>/<group>/<node>.rs` with `pub fn compiled() -> Result<CompiledNode>`; discovery generates module wiring even for a new layer or group, so a second catalog or central constructor edit is unnecessary. Helpers are optional. Public reusable types additionally follow root `contract/` governance. Specialized hardware, pool and inference hosts retain explicit owner bindings and admission; their declarations are not templates for ordinary software transforms.

The common declaration shape does not imply identical scheduling. EI supports graph FIFO admission, timers and cooperative tasks. EOS owner SDK callbacks currently use synchronous native delivery; its explicit local FIFO router is a separate composing-host API. Ports must still use a supported carrier and admitted route, and actuator commands retain Dispatcher admission.

The [IsOS SDK][doc:sdk.isos] uses the same shared Rust infrastructure from `crates/node-sdk/` behind its owner facade. Its package host implements independent external-worker input/read; it does not inherit EOS native graph routes.

`Runtime::instance()` returns the owner-assigned instance identity; nodes use it to validate their own configured bindings without accepting a caller-supplied identity.

<a id="deferred-dispatcher-capability"></a>

## Deferred Dispatcher capability

Executable SDK software may declare `setup.dispatcher("receipt")` after declaring its receipt output. The EOS host binds `Runtime::with_dispatcher` only for a compiled requirement and an owner-admitted grant. For the built-in Dispatcher graph node the grant identifies that same node; a separately qualified SDK consumer requires an authored `dispatcher` setting naming an admitted local Dispatcher. `Runtime::dispatch(intent)` queues one bounded intent during the synchronous input callback. It returns `()` on successful enqueue; the actual result is published through the declared receipt output after owner admission. Package metadata or matching port types do not grant this capability.

The worker returns the intent to its owner before admission runs, so no callback synchronously calls its own waiting owner. The complete single-intent batch is checked before execution, the existing command/Stop admission remains authoritative, and failure does not trigger replay. Runtime Stop fences later capability calls. The [Dispatcher graph node][doc:nodes.eos.dispatcher] is the built-in SDK example: its `request` graph input reaches this internal admission hook, and its `receipt` output carries the actual result. The [command ingress][doc:nodes.eos.interface.eosinterfaceingresscommandv02] only forwards typed command data across the EI/EOS boundary and the in-process graph edge; it does not invoke this capability. This addition does not make generic SDK pool capabilities available in the graph host: use the existing [pool ingest][doc:nodes.eos.pool] host for hardware status and camera producers.

<a id="node_contributions--verified-node-type-sidecar"></a><a id="verified-node-type-sidecar"></a>

### Verified node-type sidecar

IsOS passes each verified sidecar as a repeatable `--node-types <absolute-path>` argument to `aether-profile` and `aether-server`; the persistent EOS owner reloads selected sidecars from verified package references at setup and Run. The worker receives only the selected library path. Each sidecar is at most 1 MiB. EOS loads all safety declarations before the corresponding types, rejects duplicate or malformed definitions, and validates the graph against the combined built-in and contributed registry. All enum values use `snake_case`; unknown fields fail decoding.

The following sidecar shape illustrates an unrelated EOS package; the complete type schema is linked below.

```json
{
  "package": {
    "id": "vendor/camera-driver",
    "version": "1.2.3"
  },
  "safety_adapters": [],
  "data_types": [],
  "libraries": [{"path": "lib/camera.so", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],
  "adapter_families": [],
  "node_types": [{"id": "eos.hardware.camera.driver@v0.2", "core": "eos", "layer": "hardware", "group": "camera", "kind": "camera", "lifecycle": "adapter", "description": "Vendor camera driver", "capabilities": [], "settings": [], "inputs": [], "outputs": [], "implementation": {"kind": "native_plugin", "abi": "isos_node_v1", "library": "lib/camera.so"}}]
}
```

`package` is an exact `{id, version}` reference. The ID has two valid address segments separated by `/`; version has three nonempty numeric components. A contributed node instance must carry the same `node.package` value as the type's sidecar. Built-in nodes omit `node.package`. Registration checks a declared stop capability, but EOS admits a physical actuator only when a compiled adapter and stop implementation exist for its type and package.

`node_types` is an array of `NodeType` definitions from [the hardware contract][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]; `safety_adapters` is an array of `SafetyAdapterType`. Their Rust and JSON fields are identical. `core`, `layer`, and `group` are required placement segments; the graph cannot infer hardware kind from a group. The `kind` values are `camera`, `base`, `manipulator`, `gripper`, `torso`, `gimbal`, and `software`; lifecycle values are `internal`, `process`, and `adapter`. IsOS package node sets use these type IDs and symbolic graph references, but the applied graph contains only concrete paths.

`data_types` is an optional array of `DataTypeDescriptor` entries. Each entry has `id` (string, unique versioned identifier such as `vendor.camera.depth@v0.2`), `version` (string, `0.2`, matching the ID suffix), `purpose` (nonempty description string), `media_type` (nonempty MIME string), `codec` (nonempty registered runtime codec ID), `schema` (JSON object describing logical fields, including `description`, `x-unit`, and JSON Schema validation keywords), and `max_payload_bytes` (positive integer, bytes). Built-in IDs remain snake case, such as `camera_frame` and `vision_frame`. A contributed port can reference a data type only when its codec is compiled into EOS. `json_v1` and `vision_frame_jpeg_v1` are built-in codecs. EOS exposes the combined catalog through `aether-profile catalog` and `GET /api/eos/v2/data-types` on the config server.

An edge requires the exact same registered `data_type` ID at its source and input. Its schema's `x-unit` annotations describe payload fields for display and validation within that type; they do not make two different type IDs interchangeable. No implicit unit conversion occurs on a graph edge. A contributed descriptor cannot redefine a registered ID with different units; duplicate IDs fail registration. IsOS owns edge-addressed Apply diagnostics, while EOS owns runtime health after launch. The [hardware edge contract][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary] defines source QoS, route classification, transport and safety restrictions. A package-contributed port cannot claim a command route merely by setting `data_class: "command"` or matching a built-in movement type: a hardware command input accepts only its selected Dispatcher output with the exact bound hardware node, input, and named part port.

`adapter_families` is an optional array. Each descriptor requires `id` (valid family segment), `device_kinds` (nonempty list of `camera`, `base`, `manipulator`, `gripper`, `torso`, or `gimbal`), `transport` (one of `in_process`, `unix_socket`, `websocket`, or `ros2`), and `description` (nonblank string). Optional `settings_schema` is a JSON object; optional `supported_primitives` is an array of registered `<name>@<version>` strings. The sidecar's outer `package` supplies exact provenance. Package authors cannot set `compiled`; EOS derives it from its compiled adapter factory and exposes `compiled` and `reason` in the catalog. Generic hardware instances carry this package in `node.adapter.package`, independently of the built-in node type.

Each input or output port requires `name` (graph-local string), `data_type` (registered ID), and `required` (boolean). Optional `description` explains its purpose; `frequency_hz` is a positive finite rate in hertz; `transport` may be `in_process`, `unix_socket`, `websocket`, or `ros2`; `data_class` may be `image`, `observation`, `command`, `event`, `state`, or `opaque`; and `cardinality` is `one` or `many` (default `one`). Edge validation uses cardinality, transport, and data class. Camera package authors may declare the official output frequency on the camera frame port. Native Vision capture prefers a declared `settings.capture_frequency_hz` value or registered default; node types without that setting use legacy `node.adapter.settings.frequency_hz` within `(0, 1000]` Hz. The official output frequency alone does not schedule capture. When omitted, EOS passes samples without an official frequency comparison until a later node declares one; EOS does not infer it from `observation.max_rate_hz`, which is only a ceiling. For an output port, optional `frequency_hz` is the registered official frequency for safety and diagnostics, not a delivery cap; a processing node declares its own output frequency even when it differs from its input. A graph node input may use `{"sources": <source object or array>, "desired_rate_hz": {"min": <Hz>, "max": <Hz>}}` in place of the legacy direct source object or array. Each desired bound is optional and must be finite and positive, with `min <= max` when both are present. The minimum is a preference and cannot create source frames; IsOS derives the edge delivery cap from `max`. Omitted bounds add no cap. Every `@v0.2` type declares transport and data class for its ports. Runtime data identity is the exact registered `data_type` ID. See the [vision interface][doc:nodes.eos.interface.eosinterfaceegresscameraflowv02] for JPEG codec and read-only transport.

<a id="node_contributions--typed-data-identity"></a><a id="typed-data-identity"></a>

### Typed data identity

EOS may wrap an in-process hardware value in `NodeDataEnvelope<T>`. The envelope carries `source_node` (canonical graph path), `port` (registered output name), `data_type` (`PortDataType`), `contract_version` (`2.0.0`), and the typed `payload`. `NodeDataEnvelope::output` rejects an output port whose declared type differs from `T::DATA_TYPE`. The envelope is metadata for identifying data against the IsOS graph; it does not grant command admission or create a second actuator path.

`TypedDataHub` publishes such envelopes to registered output keys. `subscribe<T>` validates the node's output port and returns a typed cursor; `poll_latest` returns only a newer value. The hub retains one value per output, so a slow subscriber skips intermediate values without a growing queue. Dropping the cursor disconnects that reader. A compiled `DataTransformer<Input, Output>` names its codec ID and accepts typed options; `CameraJpegTransformer` converts `camera_frame` to `vision_frame` with `vision_frame_jpeg_v1`.

Invalid sidecar JSON, duplicate type IDs, missing safety adapters, package mismatches, unknown types, placement mismatches, and incompatible port edges fail validation before runtime construction. Missing compiled actuator implementations fail runtime adapter construction before the EOS socket binds.

<a id="node_contributions--type-descriptions"></a><a id="type-descriptions"></a>

### Type descriptions

New contributed `@v0.2` node types require a nonblank `description` explaining the node's purpose, inputs, outputs, and operator-visible effect. The EOS catalog displays it. The built-in types also provide this field. Registration rejects a blank description, duplicate type ID, mismatched package pin, or unsupported codec before Apply. The outer `package` and adapter-family descriptions keep their existing meanings.

<a id="node_contributions--target-setting-selector"></a><a id="target-setting-selector"></a>

### Target setting selector

`Setting.selector` is an optional JSON object on new type definitions. It describes where IsOS obtains options; it never embeds executable code or an arbitrary filesystem path. Existing `name`, `data_type`, `required`, `description`, `unit`, bounds, and static choices retain the rules in [hardware][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary].

| Field | JSON type and unit | Purpose, default, validation, compatibility |
| --- | --- | --- |
| `provider` | string enum, — | Required when `selector` exists: `package`, `registry`, or `graph`; absent `selector` keeps the ordinary editor. |
| `resource` | nonblank string ID, — | Required option family, such as `scene`, `device`, `adapter_family`, or `node`; resolved only by the selected provider. Unknown families fail registration. |
| `package_from` | optional string enum, — | Required for `provider=package`: `node.package` or `node.adapter.package`; forbidden otherwise. It selects the exact verified pin in the draft graph. |

```json
{
  "name": "scene",
  "data_type": "string",
  "required": true,
  "description": "Verified package resource ID",
  "selector": {
    "provider": "package",
    "resource": "scene",
    "package_from": "node.package"
  }
}
```

<a id="node_contributions--structured-setting-metadata"></a><a id="structured-setting-metadata"></a>

### Structured setting metadata

A registered `object_array` setting declares an `items_schema` and entry bounds. The registry validates its shape and size; IsOS validates package pins and executable paths. The EOS process node's `settings.skill_executables` selects verified Rust `.skill` files. Each item identifies an exact package and relative executable. The [Rust skill contract](#skills_rust) defines the selection handoff and worker boundary.

**Proto command carrier:** New package commands may explicitly select [IsOS 1.1 hardware command registration][doc:sdk.eos.hardware.protobuf-commands], which uses generated bounded descriptors and preserves the selected payload without action-name mapping.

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
  - [Hardware worker readiness and shutdown](hardware-runtime.md)
  - [Hardware adapter selection and sampling](hardware.md)
  - [EOS direct-call node library](library.md)
  - [Hardware node discovery and construction](node-host.md)
  - [EOS pool resources and export nodes](pool-sdk.md)
  - [Observation storage, leases and freshness](pools.md)
  - [Inference requests and cancellation](providers.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <../../../contract.md>
[doc:contracts.unified-contract-validation]: <../../../contract.md#doc-contracts-unified-contract-validation>
[doc:design.eos]: <../eos.md>
[doc:design.eos.sdk]: <node-host.md>
[doc:interfaces.server.eos]: <../../../api/server/eos.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-owner-lifecycle]: <../../../api/server/eos.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.runtime-service-invocation]: <../../../api/server/eos.md#doc-interfaces-server-eos-runtime-service-invocation>
[doc:interfaces.server.eos.startup-and-local-control-fields]: <../../../api/server/eos.md#doc-interfaces-server-eos-startup-and-local-control-fields>
[doc:nodes.eos]: <../../node/eos.md>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher.md>
[doc:nodes.eos.hardware]: <../../node/eos/hardware.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../node/eos/hardware/mock.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.interface.eosinterfaceegresscameraflowv02]: <../../node/eos/interface/egress.md#doc-nodes-eos-interface-eosinterfaceegresscameraflowv02>
[doc:nodes.eos.interface.eosinterfaceingresscommandv02]: <../../node/eos/interface/ingress.md#doc-nodes-eos-interface-eosinterfaceingresscommandv02>
[doc:nodes.eos.pool]: <../../node/eos/pool.md>
[doc:packages]: <../../../start/cli/packages.md>
[doc:project]: <../../../../README.md>
[doc:sdk.ei.authoring.ei-and-eos-authoring-shape]: <../ei/node-sdk.md#doc-sdk-ei-authoring-ei-and-eos-authoring-shape>
[doc:sdk.eos.hardware.protobuf-commands]: <adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.eos.library]: <library.md>
[doc:sdk.eos.pools]: <pool-sdk.md>
[doc:sdk.isos]: <../isos/node-sdk.md>
[doc:sdk.node.namespaces]: <../../../api/node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.protobuf]: <../../../api/node/protobuf.md>
[doc:sdk.package]: <../../../api/package.md>
[doc:types.hardware.command-receipt]: <../../../api/type/hardware.md#doc-types-hardware-command-receipt>
<!-- doc-links:end -->
