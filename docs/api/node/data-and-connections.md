# Node port connections

[中文][doc:sdk.node.data-and-connections:zh] | [API][doc:interfaces] > Node port connections

A graph edge connects a declared output port to a declared input port. IsOS checks the exact payload type, the delivery contract, and the owner route before admitting a connection that carries data.

<a id="edges"></a><a id="edges--graph-edges"></a><a id="doc-sdk-node-graph-edges"></a>

## Graph edges

Each edge validated by the current server returns `reference` with ordered `output` and `input` endpoints. Each endpoint contains `node` (`node_type` and authored `path`), `direction`, `data_type` and the declared `port` name. These values derive from the validated graph and catalog. They require no separate edge allocation and are stable across declaration reordering.

An input reference has the form `{"node":"core/layer/group/node","output":"out"}`. The destination stores it under its declared input name. IsOS checks that both instances exist at registered placements, that the ports match, and that the graph has no cycle. A cross-core `topology_link` is admitted when both ends declare `transport: "none"` and `delivery_mode: "declaration"`; it needs no runtime bridge because no payload crosses the boundary.

A live edge additionally requires matching transport, delivery mode, exact registered payload ID, and the same protocol `contract` on sender and receiver ports. When both ports declare `data_class`, IsOS rejects differing classes with `edge_data_class`. For EI-local `in_process` event connections whose two node types advertise `publication_router_v1`, the generic publication router supplies route proof; no source-type/target-type pair registration is needed. Other live connections require a trusted owner catalog `port_routes` entry naming the exact source type and output port, target type and input port, transport, delivery mode, payload ID, and protocol contract. For cross-core Unix socket bridges, both endpoint profiles must also declare the bridge port and have owner bridge adapters. IsOS rejects an edge without this route proof. The validation response names the exact `source`, `output`, `target`, and `input` so clients can identify the admitted connection. Static `topology_link` edges remain declarations and carry no payload.

The preserved mock control example includes a button-driven command path. A button activation passes through the EI input and intent nodes before EOS; the EOS demo skill computes a small change internally, emits an absolute `joint_position_command@v0.2` target, and Dispatcher admits it to the mock arm. The status pool reads the arm observation independently, so no return edge is required.

The built-in catalog retains exact demo `port_routes` for legacy and cross-core boundaries. The generic EI publication capability does not extend to EOS, Unix sockets, native plugins or external workers. Those paths retain their existing route and adapter requirements. EOS Dispatcher admission remains mandatory for actuator commands.

EOS executable software endpoints may advertise `eos_sdk_sync_v1`. The EOS catalog generates exact compatible local event routes between supported internal software implementations using native v1 or a compiled SDK factory. Payload identity, protocol contract, carrier and data class must all match. This capability does not grant hardware/Dispatcher command delivery or cross-owner bridging, and does not claim a FIFO graph host. Other EOS carriers retain their current route and resource requirements. See [EOS node authoring][doc:sdk.eos].

An input binding accepts a source object, a source array, or either form under `sources`. Port rates are observations of the active run. Workbench can show the publication and delivery rates separately on the output and input ends of an edge when it has measurements. Rate declarations are unnecessary for graph admission and startup. For source scheduling, configure the node’s declared settings, such as `settings.capture_frequency_hz` for a native Vision source. A node type without that setting uses `node.adapter.settings.frequency_hz` within `(0, 1000]` Hz.

<a id="doc-sdk-node-publication-multiplicity"></a>

### Publication multiplicity

An output can feed several destination inputs: each receives the same logical value, rather than competing to take a message. Each destination input owns one bounded FIFO queue shared by all its connected producers. A handler receives only the declared payload; application-specific origin belongs in that payload when needed. Runtime source/run/revision bookkeeping remains separate. Per-source order is preserved, while concurrent producers are merged in admission order without a global source ordering guarantee.

An input may list multiple references when it declares `cardinality: many`. Apply validates the connections. EI selects single-destination or broadcast delivery and single-producer or merged-input operation automatically. Connection changes require Apply again. A single-link optimization preserves admission, queue and Stop semantics. Apply rejects nonzero edge `priority` on the generic EI FIFO route.

The generic EI router uses bounded backpressure, with user-configurable queue and publication limits under [node execution settings][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. A full destination queue waits within the source publication deadline; it does not silently drop a value. Publication success means admission to every connected destination, not completed handler execution. A slow consumer can therefore slow its producer. Fan-out is not atomic: earlier destinations can receive before a later destination times out or fails. Already admitted destinations are not resent during that publication; callers must not automatically retry the whole value. This provides neither transactional fan-out nor exactly-once processing. Stop interrupts pending waits and cancels queued work.

Publication uses the delivery semantics above. Endpoint declarations bind services and actions to typed ports. Each owner admits operations against its supported runtime. A trusted EI built-in can declare an action result binding. Its single in-process connection selects the provider's action result port. The caller sends the goal and consumes the correlated result through the SDK operation interface. The connection identifies the action for Workbench and owner admission.

Use [Protobuf package datatypes][doc:sdk.node.protobuf] to generate package descriptors from types and structured constraints at Build time.

<!-- doc-links:start -->
[doc:interfaces]: <../../api.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.node.data-and-connections:zh]: <../../../docs_cn/api/node/data-and-connections_cn.md>
[doc:sdk.node.protobuf]: <protobuf.md>
<!-- doc-links:end -->
