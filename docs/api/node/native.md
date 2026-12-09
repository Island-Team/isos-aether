# Native plugin C ABI

The `isos_node_v1`, `isos_node_v2` and `isos_node_v3` names are literal shared-library export symbols identifying C ABI entry tables. The `isos_` prefix names the shared ABI; it does not mean the IsOS core hosts native plugins. Host support is listed in the [SDK implementation table][doc:sdk.choose-an-implementation]. C callbacks, registered graph type IDs and payload IDs belong to separate [namespaces][doc:sdk.node.namespaces].

[SDK overview][doc:sdk] · [Node declaration][doc:sdk.node.custom-node-registry-v023] · [EOS contributions][doc:sdk.eos] · [中文][doc:sdk.native:zh]

Linux native plugins expose an immutable C function table from a verified package-relative `.so`. The owner verifies the release pin, declared library path and SHA-256, exported symbol, ABI identity, table size, and required callbacks before use. The plugin receives an admitted instance configuration, not unrestricted access to IsOS, EI, or EOS memory and services. The authored [v1 header](../../../contract/node/isos_node_v1.h) and [v2 header](../../../contract/node/isos_node.h) own the v1/v2 binary layouts. The [v3 header](../../../contract/node/isos_node_v3.h) owns the observation/software media layout.

<a id="doc-sdk-native-choose-the-abi"></a>

## Choose the ABI

| Boundary | `isos_node_v1` | `isos_node_v2` |
| --- | --- | --- |
| Export | `const isos_node_api_v1 *isos_node_v1(void)` | `const isos_node_api_v2 *isos_node_v2(void)` |
| Table prefix | `abi_version: 1`, `struct_size` | `abi_version: 2`, `struct_size` |
| Handle | Opaque `isos_node_handle *` | Opaque `isos_node_v2_handle *` |
| Create | Bounded JSON config, host table, output handle | Bounded JSON with run, revision, instance and private service endpoint, host table, output handle |
| Processing | `input(handle, bytes, length)` | `observe(handle, bytes, length)` and `command(handle, bytes, length)` |
| Stop | `stop(handle)` | `stop(handle, bytes, length)` and run-bound host proof |
| Host callbacks | `emit`, `log` | `emit`, `log`, `stop_proof` |
| Current use | EI native stages and EOS software nodes | EOS service-bound observation/actuator adapters |

v2 is a different interface, not a general replacement for v1. It separates observations from Dispatcher-admitted commands and has no generic software input callback. Keep v1 for software nodes whose selected owner supports its `input` path. Changing the ABI declaration without implementing the new table and owner protocol is invalid.

<a id="doc-sdk-native-binary-media-abi-v3"></a>

## Binary media ABI v3

EOS camera and software contributions may select `implementation.abi: "isos_node_v3"`. v1/v2 remain compatible. v3 is restricted to exact `image_frame@v0.2` ports and rejects actuator kinds, command ports, other cores and safety-adapter declarations. It grants no Dispatcher or command authority. Apply rejects authored movement settings and ordinary input edges on v3 instances. A v3 consumer receives image data through an admitted pool resource; its type may declare a compatible image input for resource resolution. A v3 source may still publish to a host ingest writer through that writer's graph input.

The exported `const isos_node_api_v3 *isos_node_v3(void)` returns an immutable table with `abi_version: 3` and exact `struct_size`. Required callbacks are `create`, `start`, `observe`, `input`, `health`, `stop` and `destroy`. `observe` accepts a bounded JSON capture request; `input` accepts a small JSON graph envelope and a separate immutable raw-image span. Unused processing callbacks return a failure status. `create`, health status and zero-success conventions match v1. `stop(handle)` must quiesce callbacks before returning zero; v3 has no actuator Stop proof.

The host serializes lifecycle and processing calls per v3 instance. Invoke host callbacks synchronously on the thread entering the plugin; plugin-created threads must not invoke host callbacks.

The host table contains `emit_media` and sanitized `log`. `emit_media(context, metadata, metadata_length, data, data_length)` carries UTF-8 JSON `{port,payload:{sample,width_px,height_px,encoding}}` and raw `rgb8` or `jpeg` bytes. Metadata is at most 65536 bytes and omits `payload.data`; unknown fields reject. Source sample, dimensions, codec and raw length retain the [image contract][doc:types.hardware.imageframev02]. Raw RGB length must equal width × height × 3; JPEG markers and declared dimensions must match. The complete host packet must fit the admitted finite output bound. The host copies both spans before returning zero; rejected callbacks return a negative status. Plugins must not retain input spans, mutate them or invoke callbacks after Stop/teardown.

For `input`, metadata is the host graph envelope (run/revision and source/target routing identities, `port`, and `payload` with `data` omitted); the second span contains the raw image. This is a synchronous borrowed view of host-owned storage valid through callback return. Resource access remains an admitted owned copy for unqualified native plugins; selecting v3 does not authorize a durable pool lease or pointer retention. Internal immutable storage can be shared by the source, writer and export. JSON consumers materialize base64 only at their compatibility boundary. The private packet format is not a public network protocol, and v3 does not add a new Vision WebSocket format or GPU handle support.

## Calls, ownership, and errors

The owner calls `create` → `start` → processing/`health` → `stop` → `destroy`. `create` returns the opaque handle through its output argument; the plugin owns its allocation and releases it in `destroy`. The returned API table remains valid until `dlclose`. Configuration, input and callback byte spans are borrowed for the duration of each call only; copy bytes before retaining them. The host copies emitted bytes before `emit` returns. Do not retain borrowed payload pointers or use host callbacks after teardown.

Lifecycle and processing calls return a bounded integer status; zero denotes success where applicable. `health` uses `1` for ready, `0` for degraded, and a negative value for failure. A failed creation/start is an owner-visible failure, not an empty successful node. Implementations must quiesce their work and callbacks during Stop; destruction alone does not prove that an actuator stopped. Owner validation, run fences, output schemas, and declared byte bounds apply to callback data too.

In v1, `emit` carries the owner's bounded JSON envelope and `log` carries bounded sanitized UTF-8. In v2, `emit` carries JSON `{port,payload}` within the declared output bound; `command` receives the Dispatcher-admitted envelope. The v2 host `stop_proof` copies a JSON proof of at most 16 KiB. The [adapter protocol][doc:sdk.eos] defines the concrete create/observe/command/proof fields and service generation checks.

Zero from v1 Stop confirms quiescence and applicable owner Stop proof. Zero from v2 Stop requires the matching run-bound proof emitted through `host.stop_proof`. A nonzero result or missing/invalid proof cannot establish safe actuator unload. The owner retains responsibility for failed readiness, unknown Stop, worker cleanup, and reporting.

The SDK log levels passed through the native callback are `1` Debug, `2` Info, `3` Warn and `4` Error. The Rust v1 adapter forwards diagnostics only within the synchronous owner call.

Logs may include identifiers and compact state, but never secrets, raw image/command data, or arbitrary payloads. Neither callback table provides arbitrary core queries, a generic network client, or an actuator bypass. Native plugins execute in the owner's process; the C ABI itself supplies no memory isolation. Use a supported external worker when process isolation is required.

## Build and verify

Use the public header matching the exported symbol and build a Linux shared object for the owner's architecture. The repository's [EI demo](../../../ei/native/demo_stage.c) shows the v1 lifecycle. Declare the `.so` once in `node_contributions.libraries`, record its actual SHA-256, and refer to the same safe relative path in `implementation.library`; declare `implementation.kind: "native_plugin"` and the exact `abi`.

The [SDK walkthrough][doc:sdk.package.minimal-native-release-example] connects these pieces. Exercise creation, processing, malformed/oversized input, health failure and Stop at the owner boundary. A copied `.so`, a successfully resolved symbol, or a passing direct-call test does not prove graph route support. [Package admission][doc:sdk.package.verified-package-admission] and [registry admission][doc:sdk.node.custom-node-registry-v023] apply independently.

Image exports with an ABI3 binary-source ancestry, including pass-through writers and exports, support `latest`/`newer` only. Apply explicitly rejects automatic `history` export for that ancestry; qualified legacy JSON history remains supported. Ordinary output edges from ABI3 sources may connect only to a host pool writer.

### C++ software facade

The [C++ facade](../../../eos/lib/node/include/isos_node_v1.hpp) uses the existing EOS v1 software callbacks. Use [generated package bindings][doc:sdk.package.generated-payload-bindings] for supported closed JSON records with nested records and homogeneous arrays. For other records, define payload descriptors and JSON encoders beside the node. Bind the same `Input<T>` and `Output<T>` handles to its declaration and callback code. An empty payload schema refers to a descriptor already registered with EOS. An owned local payload declares its exact object schema and byte bound. The node receives a borrowed JSON input envelope. For generated bindings, call `sample.decode(envelope)` on the declared input handle to get an owned value. An empty result identifies a mismatched port or invalid payload. JSON routing metadata remains available in the borrowed envelope for custom callbacks. The facade encodes typed output through `Host::emit` and the EOS host validates emitted graph values against the registered constraints and bounds before routing.

Implement the node constructor and `input` callback. For example, an input and an output of the same generated payload type can forward the decoded value.

```cpp
std::int32_t input(std::string_view envelope) {
  const auto value = sample.decode(envelope);
  return value ? host_.emit(measured, *value) : -1;
}
```

Inherit `SoftwareNode` to use the synchronous default start, health and Stop callbacks or provide those callbacks explicitly. The facade maps a C++ exception to native callback failure. Call `ISOS_EOS_NATIVE_NODE` once per target. The [package scaffold][doc:sdk.package.scaffolds] compiles the declaration and the C ABI library from the same source. Event delivery is the default. Set the third field of a typed `Input<T>` or `Output<T>` to `DataClass::Image` to declare an image event port with its exact registered datatype. Use `DataClass::Observation` for an in-process observation event port, such as an input with the registered `arm_monitor_state@v0.2` datatype. EOS admits the saved graph route and validates delivered payloads. Specialized hardware and Dispatcher admission use their owning interfaces.

Verify the scaffold and offline install with `cargo test --locked -p isos --test package_cpp_authoring_cli`. To exercise typed delivery through the installed archive, set `ISOS_TEST_EOS_BIN_DIR` to the directory containing compatible `aether-profile` and `aether-runtime` binaries. Run `cargo test --locked -p isos --test package_cpp_authoring_cli -- --ignored installed_cpp_archive_enters_eos_catalog_and_processes_events`. The real EOS host test exercises two synchronous native nodes, required and optional nullable fields, stale revision rejection and confirmed Stop.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Author nodes and package extensions][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Author nodes and package extensions](authoring.md)
  - [Node port connections](data-and-connections.md)
  - [Node declarations](declaration.md)
  - [Shared IsOS foundation](foundation.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)
  - [Saved node instances](saved-instances.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../README.md>
[doc:sdk]: <authoring.md>
[doc:sdk.choose-an-implementation]: <authoring.md#doc-sdk-choose-an-implementation>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.native:zh]: <../../../docs_cn/api/node/native_cn.md>
[doc:sdk.node.custom-node-registry-v023]: <registry-and-inspection.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.namespaces]: <declaration.md#doc-sdk-node-namespaces>
[doc:sdk.package.generated-payload-bindings]: <../package/bindings.md#doc-sdk-package-generated-payload-bindings>
[doc:sdk.package.minimal-native-release-example]: <../package/native-example.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.scaffolds]: <../package/scaffolds.md>
[doc:sdk.package.verified-package-admission]: <../server/package-admission.md#doc-sdk-package-verified-package-admission>
[doc:types.hardware.imageframev02]: <../type/hardware/camera.md#doc-types-hardware-imageframev02>
<!-- doc-links:end -->
