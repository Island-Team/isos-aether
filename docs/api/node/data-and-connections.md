# Node port connections

[Node overview][doc:sdk.node] · [Datatype descriptors][doc:types.descriptors]

Check an edge against the exact datatypes and delivery contracts of its declared ports.

<a id="edges"></a><a id="edges--graph-edges"></a><a id="doc-sdk-node-graph-edges"></a>

## Graph edges

[中文][doc:sdk.node.graph-edges:zh] · [Ports][doc:sdk.node.node-ports]

The IsOS client model version 0.1.3 describes the optional metadata for compatibility with older servers. Each edge validated by the current server returns `reference` with ordered `output` and `input` endpoints. Each endpoint contains `node` (`node_type` and authored `path`), `direction`, `data_type` and the declared `port` name. These values derive from the validated graph and catalog. They require no separate edge allocation and are stable across declaration reordering.

An input reference has the form `{"node":"core/layer/group/node","output":"out"}`. The destination stores it under its declared input name. IsOS checks that both instances exist at registered placements, that the ports match, and that the graph has no cycle. A cross-core `topology_link` is admitted when both ends declare `transport: "none"` and `delivery_mode: "declaration"`; it needs no runtime bridge because no payload crosses the boundary.

A live edge additionally requires matching transport, delivery mode, exact registered payload ID, and the same protocol `contract` on sender and receiver ports. When both ports declare `data_class`, IsOS rejects differing classes with `edge_data_class`. For EI-local `in_process` event connections whose two node types advertise `publication_router_v1`, the generic publication router supplies route proof; no source-type/target-type pair registration is needed. Other live connections require a trusted owner catalog `port_routes` entry naming the exact source type and output port, target type and input port, transport, delivery mode, payload ID, and protocol contract. For cross-core Unix socket bridges, both endpoint profiles must also declare the bridge port and have owner bridge adapters. IsOS rejects an edge without this route proof. The validation response names the exact `source`, `output`, `target`, and `input` so clients can identify the admitted connection. Static `topology_link` edges remain declarations and carry no payload.

The preserved mock control example includes a button-driven command path. A button activation passes through the EI input and intent nodes before EOS; the EOS demo skill computes a small change internally, emits an absolute `joint_position_command@v0.2` target, and Dispatcher admits it to the mock arm. The status pool reads the arm observation independently, so no return edge is required.

The built-in catalog retains exact demo `port_routes` for legacy and cross-core boundaries. The generic EI publication capability does not extend to EOS, Unix sockets, native plugins or external workers. Those paths retain their existing route and adapter requirements. EOS Dispatcher admission remains mandatory for actuator commands.

EOS executable software endpoints may advertise `eos_sdk_sync_v1`. The EOS catalog generates exact compatible local event routes between supported internal software implementations using native v1 or a compiled SDK factory. Payload identity, protocol contract, carrier and data class must all match. This capability does not grant hardware/Dispatcher command delivery or cross-owner bridging, and does not claim a FIFO graph host. Other EOS carriers retain their current route and resource requirements. See [EOS node authoring][doc:sdk.eos].

An input port may wrap its source as `{"sources":{"node":"<source-path>","output":"<port>"},"desired_rate_hz":{"min":10,"max":30}}`. Both rate bounds are optional positive finite hertz values; omit the wrapper to leave the port uncapped. For paths that implement delivery caps, IsOS derives the cap from `max`; the generic EI FIFO path rejects this control as described under [edges][doc:sdk.node.graph-edges]. IsOS warns when the registered source output's optional official `frequency_hz` is below `min`. The minimum is a preference, not a frame generator. Edge `frequency_hz` is no longer an authored field. A source may omit the package output `frequency_hz`; samples then pass without an official frequency comparison until a later output declares one. For a source with configurable capture cadence, prefer its declared `settings.capture_frequency_hz` (including the registered default); node types without that setting use legacy `node.adapter.settings.frequency_hz` to a value within `(0, 1000]` Hz on the graph instance. For a v1 or v2 native Vision source, this setting is required to capture frames into the source pool; the official package frequency alone does not schedule capture, and without the instance setting no frames are pooled. This custom adapter setting controls that source but does not become the official package frequency. Migrate old package `expected_rate_hz` declarations to `frequency_hz`.

<a id="doc-sdk-node-publication-multiplicity"></a>

### Publication multiplicity

An output can feed several destination inputs: each receives the same logical value, rather than competing to take a message. Each destination input owns one bounded FIFO queue shared by all its connected producers. A handler receives only the declared payload; application-specific origin belongs in that payload when needed. Runtime source/run/revision bookkeeping remains separate. Per-source order is preserved, while concurrent producers are merged in admission order without a global source ordering guarantee.

Saved graph input references remain unchanged: one input may list multiple references when its declared `cardinality` is `many`. Apply validates the selected connections without changing payload types; EI binding selects single-destination or broadcast delivery and single-producer or merged-input operation automatically. Connection changes require Apply again. A single-link optimization preserves the same admission, queue and Stop semantics. The generic EI FIFO router has no priority or rate-cap scheduler: Apply rejects nonzero edge `priority` and a requested `desired_rate_hz.max` (or a delivery cap in the owner projection), rather than silently ignoring them. `desired_rate_hz.min` remains an advisory preference without a throughput guarantee; nominal output `frequency_hz` describes the source, not a delivery cap.

The generic EI router uses bounded backpressure, with user-configurable queue and publication limits under [node execution settings][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. A full destination queue waits within the source publication deadline; it does not silently drop a value. Publication success means admission to every connected destination, not completed handler execution. A slow consumer can therefore slow its producer. Fan-out is not atomic: earlier destinations can receive before a later destination times out or fails. Already admitted destinations are not resent during that publication; callers must not automatically retry the whole value. This provides neither transactional fan-out nor exactly-once processing. Stop interrupts pending waits and cancels queued work.

Publication uses the delivery semantics above. Endpoint declarations bind services and actions to typed ports. Each owner admits operations against its supported runtime.

Use [Protobuf package datatypes][doc:sdk.node.protobuf] to generate package descriptors from types and structured constraints at Build time.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Node authoring overview][doc:sdk.node]

**Read next:**

- [Protobuf package datatypes][doc:sdk.node.protobuf]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Author nodes and package extensions](authoring.md)
  - [Node declarations](declaration.md)
  - [Shared IsOS foundation](foundation.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [Native plugin C ABI](native.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)
  - [Saved node instances](saved-instances.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../README.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.node]: <../node.md>
[doc:sdk.node.graph-edges]: <data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.graph-edges:zh]: <../../../docs_cn/api/node/data-and-connections_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-ports]: <declaration.md#doc-sdk-node-node-ports>
[doc:sdk.node.protobuf]: <protobuf.md>
[doc:types.descriptors]: <../type/descriptors.md>
<!-- doc-links:end -->
