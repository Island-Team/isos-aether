# Node authoring, graph profiles, and registration

[SDK overview][doc:sdk] · [Payload types][doc:types]

This contract follows a node from its registered type through a saved graph instance, verified package registration, route admission, and execution. It applies to package authors and core maintainers. Concrete nodes shipped in this repository are documented separately under [built-in nodes][doc:nodes].

<a id="namespaces"></a>

## Names and scope

A namespace says what kind of object a name identifies and where it is unique. The separators below are part of each contract; dotted names, slash paths, and short labels are not interchangeable. In these templates, `<...>` marks a placeholder to replace, not literal text.

| Name / example | Scope and interpretation |
| --- | --- |
| Core `isos`, `ei`, `eos` | Execution owner. A package selects a supported core; its publisher name does not create another core. |
| Type `ei.cognition.custom.filter@v0.2` | `<core>.<layer>.<group>.<type>@<version>`. `cognition` is the layer, `custom` the group, and `filter` the type's local name. Placement must match the registered declaration. The suffix versions the type contract, not the package release. |
| Instance `ei/cognition/custom/filter_a` | `<core>/<layer>/<group>/<id>`, unique as a whole key in the saved graph. The final `id` is chosen for this instance and need not equal the type's local name. Several instances can select one type. |
| EOS instance path `eos/primary/hardware/mock/arm` | `primary` is a declared `eos_instances` key; `hardware/mock` is layer/group and `arm` is the node's local instance ID. The EOS instance is associated with a robot through `robot_id`; neither the robot nor `primary` is inserted into a registered type ID. |
| Port `observation` | Local to its node's declared port direction. A graph connection identifies the node and port together; a bare port name does not identify a graph endpoint. |
| Package `vendor/custom` with version `1.0.0` | Publisher/package release identity, selected with an exact pin. Its slash does not identify a graph node, and the package name is not automatically prepended to node types or payload IDs. |
| Payload `joint_state@v0.2` or contributed `vendor.sample@v0.2` | Exact data descriptor ID in the selected registry. Built-ins retain their declared names; contributed IDs use their required dotted namespace. A type's package pin does not make a colliding payload ID safe to register. |
| Port contract `{owner, id, version}` | Names the protocol contract independently of the payload ID and carrier. Read all three fields; a protocol owner is not an instance path. |

For example, two graph keys ending in `filter_a` and `filter_b` may both select `ei.cognition.custom.filter@v0.2` from the same exact package release. Names under another layer, group, or EOS instance identify different graph placements. Display labels do not participate in lookup. These are logical graph/registry names, not filesystem paths or Python/Rust imports; arbitrary shortening or changing separators changes identity.

<a id="doc-sdk-node-namespaces"></a><a id="namespaces"></a>

See the [documentation entry point](#namespaces) for names and concepts. This page owns node syntax, declarations, and validation rules.

<a id="profile"></a><a id="profile--node-profile-in-the-saved-graph"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

## Node profile in the saved graph

[中文][doc:sdk.node.node-profile-in-the-saved-graph:zh] · [Node interfaces][doc:nodes] · [Instance](#instance)

A node profile is a saved instance, not a second type declaration or a live status record. Current graph format `0.2.1` stores instances in a single `nodes` map. IsOS and EI keys have four segments `<core>/<layer>/<group>/<id>`; EOS keys have five segments `eos/<instance>/<layer>/<group>/<id>`. A registered type fixes `<core>.<layer>.<group>.<type>@v0.2`; the EOS instance segment is not part of the type ID. Equal local IDs at different placements or EOS instances remain distinct. For example:

```text
nodes["isos/ui/button/trigger"]
nodes["ei/bridge/input/trigger"]
nodes["ei/bridge/output/forwarder"]
nodes["eos/primary/interface/ingress/trigger"]
nodes["eos/primary/skill/demo/joint_position"]
nodes["eos/primary/dispatcher/parts/control"]
nodes["eos/primary/hardware/mock/arm"]
nodes["eos/primary/hardware/status/arm"]
```

Each profile selects its type and may supply a label, description, declared settings, and input references when its registered type has ports. The starter edges have typed inputs and outputs. The [robot demo graph](../../../config/graph-pool/demo.nodes.json) contains the full deployable example.

IsOS saves and verifies the graph, then renders owner projections. EI and EOS validate their own projections and supervise their processes. Owner status reports readiness and failure independently. The mock hardware adapter stores six joint positions in memory; it does not contact physical hardware.

<a id="instance"></a><a id="instance--saved-node-instance"></a><a id="doc-sdk-node-saved-node-instance"></a>

## Saved node instance

[中文][doc:sdk.node.saved-node-instance:zh] · [Profile](#profile) · [Type](#type)

Graph format `0.2.1` has one top-level `nodes` object, plus `robots`, `eos_instances` and [requirements](#requirements). IsOS and EI keys have four nonempty segments; EOS keys have five, including the declared EOS instance. All segments use registered identifier rules. The key is the sole node instance identity; an `id` field or a top-level `cores` object is rejected. `node_type` selects a registered `<core>.<layer>.<group>.<type>@v0.2` at that exact placement. JSON and TOML both use the whole path as one map key; TOML quotes it, for example `[nodes."eos/primary/dispatcher/parts/control"]`. Node type and package versions remain independent of graph format. Released graph `0.2.0` and development `0.3.0`/`0.3.1` files require explicit migration.

| Field | Meaning |
| --- | --- |
| `nodes` map key, `node_type` | Canonical instance path and registered wrapper type. |
| `label`, `description` | Display text. `label` must be nonblank; `description` may be omitted or an empty string. |
| `settings` | Only settings declared by the selected type. |
| `inputs` | References to declared source ports. |
| `package` | Exact verified release pin when a package type requires one. |

Type identity is the full `node_type` ID plus its exact `package` `{id, version}` pin. Two installed releases may declare the same type ID and placement; their settings and ports do not merge. A contributed type without a matching instance pin is rejected. A built-in type has no top-level package pin. For package hardware, `package` selects the verified type and `adapter.package` selects the verified adapter and service; EOS checks both pins. The mock hardware and status pool reader types are built in.

Communication roles belong to the registered type's optional `interaction_roles`, not to each saved instance. A graph profile does not repeat or override those roles. A node with both live inputs and outputs may be presented as both subscriber and publisher; route admission still depends on its exact typed ports and owner-supported edges.

The current starter is the [robot demo](../../../config/graph-pool/demo.nodes.json), with explicit pool ingest and separate context, llama inference, command translation and EOS ingress nodes. The [mock control example](../../../examples/mock-control.nodes.json) remains available separately; its hardware status reader samples arm state independently. The saved graph does not contain live process state, owner socket paths, credentials, event values, or a hardware command. IsOS owns revisions and Apply; EI and EOS receive their respective core projections. The mock example declares six arm joints, its adapter and movement limits. Contributors maintaining the validator can find its machine-readable instance definition in [`contract/node/`][doc:contract.node].

The following saved instance is the EOS hardware status pool reader. Its map key is `eos/primary/hardware/status/arm`; `source_node` and `source_port` name the exact observation producer. `max_age_ms` bounds a read's accepted sample age, not the source sampling rate.

```json
{
  "node_type": "eos.hardware.status.pool@v0.2",
  "label": "Arm status pool",
  "description": "Read the latest validated arm observation",
  "settings": {
    "source_node": "eos/primary/hardware/mock/arm_observer",
    "source_port": "observation",
    "max_age_ms": 100
  }
}
```

<a id="requirements"></a><a id="doc-sdk-node-requirements"></a>

## Graph requirements

Saved graph `0.2.1` requires a top-level `requirements` object. It declares the supported IsOS product range and one package selector per required ID: an exact numeric release or the registered development `source` selector.

```json
{
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {
      "island/mujoco-sim": "source"
    }
  }
}
```

**Development package selector:** A package reference may use `version:"source"`; its entry in `requirements.packages` must also be `source`. This selects the explicitly registered local source directory for that ID and builds the current disk content, including uncommitted changes. The manager resolves it to a verified numeric build for admission; the saved graph retains the selector. Source and numeric references for the same ID conflict. Missing bindings reject preparation. See [package preparation][doc:packages] for registration and approval.

The product bounds are SemVer values with an inclusive minimum and exclusive maximum. New graphs and explicit migrations default to the running IsOS version through the next patch, exclusive; saves preserve an authored range. Package-free graphs use an empty `packages` map. Product, graph and package versions remain independent.

The package map summarizes all concrete package references, including node and adapter pins; it does not replace them. Saving and composition regenerate the summary without requiring installed packages. Two versions of the same package ID anywhere in one graph are rejected, including across EOS instances. A hand-edited graph must have a matching summary before admission; use `isos pkg requirements --graph FILE` to refresh it explicitly. Ordinary reads, install, validation, Apply and Run do not rewrite graph files. See [profile selection and installation][doc:packages.profiles] for the local installation workflow.

<a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a>

## Robot-bound graph `0.2.1`

[中文][doc:sdk.node.robot-bound-graph-031:zh] · [Parts dispatcher][doc:nodes.eos.dispatcher.dispatcherparts-group]

Graph `0.2.1` retains a nonempty `robots` map and a nonempty `eos_instances` map beside the flat `nodes` map. A robot key is a canonical 1–48 character ASCII identifier; its value requires a nonblank `name` and may carry an `id` only when it equals the key. An EOS instance key follows the same identifier rule, and its value requires `robot_id`, naming a declared robot, and optionally declares `pools` and `pool_budget_bytes` following the [EOS pool contract][doc:sdk.eos.pools]. Several EOS instances may name one robot. Every EOS node belongs to exactly one instance, and an instance belongs to exactly one robot.

IsOS and EI node paths keep four segments. EOS node paths add the instance segment: `eos/<instance>/<layer>/<group>/<id>`. The registered type still uses `eos.<layer>.<group>.<type>@v0.2`; the instance segment does not change type identity. A saved edge names the full path. EOS local edges may connect only nodes in the same instance; cross-instance cooperation is outside Dispatcher. The graph validator rejects a missing instance, wrong placement, cross-instance local edge, and a dispatcher part bound outside its instance. It checks named part ports against the exact registered hardware command input and requires that hardware input to reference the selected dispatcher output. One hardware node has one dispatcher owner per run. The multi-part control Dispatcher additionally declares a `request` input and `receipt` output; these names are reserved and cannot be selected part names. Its request consumes a typed command envelope from a local EOS interface or skill, while the receipt uses its separately qualified cross-core route. Static ports retain their catalog contracts alongside the hardware-derived part ports. Single-part Dispatcher nodes retain their existing `command` interface.

For example, the graph envelope can name two independent EOS owners for one robot and a third owner for another robot. The full deployable starter graph contains the node definitions and edges; this example shows the robot and EOS instance maps:

```json
{
  "version": "0.2.1",
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {}
  },
  "robots": {
    "robot-a": {
      "name": "Robot A"
    },
    "robot-b": {
      "name": "Robot B"
    }
  },
  "eos_instances": {
    "arms": {
      "robot_id": "robot-a"
    },
    "base": {
      "robot_id": "robot-a"
    },
    "scout": {
      "robot_id": "robot-b"
    }
  }
}
```

Each EOS instance runs in its own owner process. A Dispatcher serves only parts within that instance and therefore one robot. Different Dispatchers may divide one robot's parts, while fleet-wide scheduling and cooperation remain outside Dispatcher.

Existing saved `0.3.0` graphs remain readable during migration. A deliberate migration keeps the existing robot ID and name, assigns all EOS nodes to the `primary` instance, and rewrites EOS node and edge references to five-part paths; simply changing `version` is invalid. Apply and owner projections retain the robot and EOS instance identities, while the owner receives only its selected instance.

<a id="edges"></a><a id="edges--graph-edges"></a><a id="doc-sdk-node-graph-edges"></a>

## Graph edges

[中文][doc:sdk.node.graph-edges:zh] · [Ports](#ports)

An input reference has the form `{"node":"core/layer/group/node","output":"out"}`. The destination stores it under its declared input name. IsOS checks that both instances exist at registered placements, that the ports match, and that the graph has no cycle. A cross-core `topology_link` is admitted when both ends declare `transport: "none"` and `delivery_mode: "declaration"`; it needs no runtime bridge because no payload crosses the boundary.

A live edge additionally requires matching transport, delivery mode, exact registered payload ID, and the same protocol `contract` on sender and receiver ports. When both ports declare `data_class`, IsOS rejects differing classes with `edge_data_class`. For EI-local `in_process` event connections whose two node types advertise `publication_router_v1`, the generic publication router supplies route proof; no source-type/target-type pair registration is needed. Other live connections require a trusted owner catalog `port_routes` entry naming the exact source type and output port, target type and input port, transport, delivery mode, payload ID, and protocol contract. For cross-core Unix socket bridges, both endpoint profiles must also declare the bridge port and have owner bridge adapters. IsOS rejects an edge without this route proof. The validation response names the exact `source`, `output`, `target`, and `input` so clients can identify the admitted connection. Static `topology_link` edges remain declarations and carry no payload.

The preserved mock control example includes a button-driven command path. A button activation passes through the EI input and intent nodes before EOS; the EOS demo skill computes a small change internally, emits an absolute `joint_position_command@v0.2` target, and Dispatcher admits it to the mock arm. The status pool reads the arm observation independently, so no return edge is required.

The built-in catalog retains exact demo `port_routes` for legacy and cross-core boundaries. The generic EI publication capability does not extend to EOS, Unix sockets, native plugins or external workers. Those paths retain their existing route and adapter requirements. EOS Dispatcher admission remains mandatory for actuator commands.

<a id="doc-sdk-node-publication-multiplicity"></a>

### Publication multiplicity

An output can feed several destination inputs: each receives the same logical value, rather than competing to take a message. Each destination input owns one bounded FIFO queue shared by all its connected producers. A handler receives only the declared payload; application-specific origin belongs in that payload when needed. Runtime source/run/revision bookkeeping remains separate. Per-source order is preserved, while concurrent producers are merged in admission order without a global source ordering guarantee.

Saved graph input references remain unchanged: one input may list multiple references when its declared `cardinality` is `many`. Apply validates the selected connections without changing payload types; EI binding selects single-destination or broadcast delivery and single-producer or merged-input operation automatically. Connection changes require Apply again. A single-link optimization preserves the same admission, queue and Stop semantics. The generic EI FIFO router has no priority or rate-cap scheduler: Apply rejects nonzero edge `priority` and a requested `desired_rate_hz.max` (or a delivery cap in the owner projection), rather than silently ignoring them. `desired_rate_hz.min` remains an advisory preference without a throughput guarantee; nominal output `frequency_hz` describes the source, not a delivery cap.

The generic EI router uses bounded backpressure, with user-configurable queue and publication limits under [node execution settings][doc:sdk.ei.authoring.graph-connections-and-execution-settings]. A full destination queue waits within the source publication deadline; it does not silently drop a value. Publication success means admission to every connected destination, not completed handler execution. A slow consumer can therefore slow its producer. Fan-out is not atomic: earlier destinations can receive before a later destination times out or fails. Already admitted destinations are not resent during that publication; callers must not automatically retry the whole value. This provides neither transactional fan-out nor exactly-once processing. Stop interrupts pending waits and cancels queued work.

These semantics describe publication endpoints. Service/action roles in metadata do not implement request correlation, goal cancellation or broadcast operations. Those require separately implemented contracts.

<a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--registered-node-type"></a>
EOS executable software endpoints may advertise `eos_sdk_sync_v1`. The EOS catalog generates exact compatible local event routes between supported internal software implementations using native v1 or a compiled SDK factory. Payload identity, protocol contract, carrier and data class must all match. This capability does not grant hardware/Dispatcher command delivery or cross-owner bridging, and does not claim a FIFO graph host. Other EOS carriers retain their current route and resource requirements. See [EOS node authoring][doc:sdk.eos].

## Registered node type

[中文][doc:sdk.node.type:zh] · [Node interfaces][doc:nodes] · [Instance](#instance)

A registered type fixes `core`, `layer`, `group`, settings, ports, capabilities, and lifecycle. Its ID has the form `<core>.<layer>.<group>.<type>@v0.2`, where `core` is `isos`, `ei`, or `eos`. An instance supplies identity and declared values; it cannot change placement or behavior. IsOS merges owner catalogs and verifies each selected type at Apply. EI and EOS implement their own interface behavior; graph nodes are wrappers over those interfaces.

| Field | Current meaning |
| --- | --- |
| `id`, `core`, `layer`, `group` | Exact versioned identity and saved placement. |
| `kind`, `description`, `lifecycle` | Display role and owner lifecycle. |
| `interaction_roles` | Optional communication roles: `publisher`, `subscriber`, `service`, and `action`; more than one may apply. |
| `capabilities` | Owner-advertised functions; an empty array is valid. |
| `settings` | Allowed instance values and defaults. |
| `extensions` | Optional versioned configuration and editor descriptors; see [extensions](#extensions). |
| `inputs`, `outputs` | Typed connection declarations. |
| `deprecated` | Legacy type remains valid for saved graphs but is hidden from IsosUI's add menus. |
| `implementation`, `service_inputs`, `service_outputs` | Optional owner implementation and service declarations; a declaration alone does not enable a route. |

The current robot demo uses the shared SDK node declarations. Explicit pool-ingest writers feed combined EOS status and the selected agent image into the EI context node alongside operator text. Context feeds the llama inference node; its text output passes through the EI command bridge and EOS SDK command ingress to Dispatcher and the declared hardware. Only the free spectator camera feeds UI Vision. Hardware, pool/resource and model settings remain explicit. See the [canonical graph](../../../config/graph-pool/demo.nodes.json) and [robot composition][doc:design.isos.robot].

The fields above define the type declaration for readers; [ports](#ports) and [edges](#edges) explain how it connects. Contributors maintaining validation can find the machine-readable definition in [`contract/node/`][doc:contract.node].

`interaction_roles` describes how a registered type participates in communication; it is not a transport, graph edge, or authority grant. A publisher emits typed data and a subscriber consumes it. A service handles a bounded request and reply. An action represents a command with admission, progress or result, and Stop semantics. A processing node may declare both publisher and subscriber. The four roles apply across IsOS, EI, and EOS. The owner still declares exact ports, delivery mode, carrier, and route proof separately. An omitted role list keeps existing type declarations readable; readers derive publisher and subscriber presentation from live output and input ports, but never infer service or action authority from a port name.

The built-in button type illustrates the placement and output declaration. Its output identifies the payload and delivery contract; the emitted event is shown under [data types](#data_types).

```json
{
  "id": "isos.ui.button.trigger@v0.2",
  "core": "isos",
  "layer": "ui",
  "group": "button",
  "kind": "software",
  "description": "Run-fenced, general-purpose one-click activation",
  "lifecycle": "internal",
  "capabilities": [
    "bridge"
  ],
  "settings": [],
  "inputs": [],
  "outputs": [
    {
      "name": "activation",
      "data_type": "button_activation@v0.2",
      "required": false,
      "transport": "unix_socket",
      "delivery_mode": "event",
      "cardinality": "one",
      "data_class": "event",
      "contract": {
        "owner": "isos",
        "id": "button-activation",
        "version": "1"
      }
    }
  ]
}
```

<a id="ports"></a><a id="ports--node-ports"></a><a id="doc-sdk-node-node-ports"></a>

## Node ports

An individual [part node][doc:nodes.eos.dispatcher] separates hardware binding and conversion from upstream control logic. Its selected input representation and hardware output representation may differ. The implemented graph producer is the built-in demo skill in direct mode; delta commands currently use the owner command API with the part input disconnected. Arbitrary package interface/skill outputs do not gain a new executable command ingress merely by matching the input type. Supporting one requires a registered producer and an owner-implemented admission route. Package software cannot claim a part's hardware output or call an adapter directly to bypass the shared Rust Dispatcher. Extending a producer does not add a new core conversion mode; those modes require owner implementation and verification.

[中文][doc:sdk.node.node-ports:zh] · [Type](#type) · [Edges](#edges)

An input port receives and an output port sends. A live port declares a communication channel in `transport`, a delivery mode, an exact registered payload `data_type`, and a protocol `contract` with `owner`, `id`, and `version`. Both ends must agree. When both ports declare `data_class`, their classes must also agree. IsOS admits the edge only when an owner-supported route implements it: the generic EI publication capability or an exact route claim, as defined under [edges](#edges). A matching payload name alone does not establish delivery.

The starter graph's registered types have typed ports. The IsOS → EI and EI → EOS boundaries use `unix_socket`; owner-local edges use `in_process`. Activation edges carry `button_activation@v0.2`; the two EOS command edges carry `joint_position_command@v0.2`.

| Field | Meaning |
| --- | --- |
| `name` | Unique port name within its direction. |
| `data_type` | Exact registered payload type, or `topology_link` for a static declaration. |
| `data_class` | Optional semantic class: `image`, `observation`, `command`, `event`, `state`, or `opaque` for package ports. If both endpoints declare it, their values must match. It does not substitute for the exact `data_type`. |
| `frequency_hz` | Optional positive finite nominal port rate in hertz; it does not set the runtime sampling cadence. The former `expected_rate_hz` field is rejected in package declarations. |
| `required` | Declares that the node needs this connection. A disconnected required input is retained and reported as a warning; its path cannot deliver until connected and reapplied. |
| `transport` | Required channel: `none` for a static declaration; an explicit supported carrier for a live port. |
| `delivery_mode` | `declaration` for a static declaration; the exact live delivery behavior otherwise. |
| `contract` | Required `{owner,id,version}` protocol identity for a live port; forbidden on a static port. |
| `cardinality` | Input connection count: `one` or `many`. SDK inputs default to `many`; an output can broadcast to multiple inputs. |

`none` and `declaration` must occur together. IsOS checks source and destination declarations during Apply. EI and EOS independently validate their owner projections. Runtime health comes from owner process status, not from a port. This table defines the caller-visible port fields; contributors maintaining validation can use the machine-readable definition under [`contract/node/`][doc:contract.node].

<a id="data_types"></a><a id="data_types--node-data-types"></a><a id="doc-sdk-node-node-data-types"></a>

## Node data types

This contract is for producers, consumers, and IsosUI renderers. A release contribution or core catalog declares a data type once; registered [ports](#ports) reference its exact `id`. IsOS rejects duplicate IDs, missing payload metadata, and mismatched port identities before Apply. An incompatible structure or meaning needs a distinct versioned ID. A producer owns payload bytes and authorization.

| Field | Type / unit | Meaning and validation | Absence/default |
| --- | --- | --- | --- |
| `id` | nonblank string / type ID | Stable identity used by ports and edges. Package-contributed IDs end in `@v<version>`. | Required. |
| `version` | nonblank string / schema version | Version of this payload meaning, independent of package and HTTP versions. | Required. |
| `purpose` | nonblank string / display text | Explains what consumers may use the value for. | Required. |
| `media_type` | nonblank string / MIME type | Describes representation; `json_v1` requires `application/json`. Consumers must also check codec and schema. | Required. |
| `codec` | nonblank string / encoding ID | Identifies exact encoding such as JSON, UTF-8, image, pixel, or audio encoding. | Required. |
| `schema` | valid JSON Schema object / payload structure | Owner-defined shape and units for structured values or planes. `x-unit`, when present, is a nonblank string. | Required. |
| `max_payload_bytes` | integer 1–100,000,000 / bytes | Caps one encoded payload before presentation or delivery. | Required. |

The same fields can describe records, text, time series, images, pixel planes, depth, detections, and audio. A renderer chooses a method only after checking the registered port, codec, media type, schema, bound, and its own capabilities; [UI selection][doc:sdk.isos.generic-output-data-selection] describes that choice. Type names alone do not authorize decoding.

IsOS checks descriptor completeness, JSON Schema syntax, unit annotations, and the declared byte bound at package verification or Apply. The owner checks each encoded value against that bound, the schema, and its semantic rules, including source identity, freshness, frame, unit, finite numbers, vector and image dimensions, and resource availability. An exact data ID does not imply conversion, delivery, or permission to actuate. Large media and datasets use bounded references; a new binary codec requires a decoder and byte bound before registration.

<a id="doc-sdk-node-unified-datatype-registration"></a>

### Unified datatype registration

Root `contract/` resources remain the authority for reusable payload definitions; no new network registry is introduced. The Rust shared node SDK and Python EI SDK implement one registry contract. Each owner constructs its selected registry from canonical descriptors and verified package contributions before runtime. Nodes import canonical SDK payloads or declare a namespaced local payload beside their node; SDK compilation derives registration and export metadata. Adding a normal node does not require a handwritten Core catalog entry.

A descriptor retains exactly the seven fields above. Equal repeated references resolve to one definition; any difference in version, purpose, media type, codec, schema or encoded bound rejects. A local/package declaration cannot claim a canonical identity, even with an identical definition. Package pins and origin are separate provenance, not part of payload meaning. Identical contributed definitions can be shared by multiple verified packages; the selected catalog keeps deterministic attribution. New contributed identities use a dotted namespace and an exact `@v<major>.<minor>` suffix matching `version`; canonical compatibility retains existing published identities.

Registry lookup is exact, deterministic and immutable to callers. SDK validation resolves schema references offline before message handling; unresolved references reject registration. JSON Schema dialect follows an explicit `$schema` or defaults to draft 2020-12. Generic byte/schema checks assert supported standard formats and use the registered descriptor and an explicitly admitted bound. Owner facades retain semantic validation and authorization: matching datatypes never create routes or grant movement. Existing EOS quaternion/channel checks and the separately admitted image-size policy remain owner contracts, not generic registry exceptions inferred by nodes.

`node info` exposes each used datatype's complete descriptor, its canonical/package provenance and the owning port binding. Declaration metadata and effective runtime bounds must remain distinguishable. Configuration, service dependencies and unsupported capabilities must be explicit; an unavailable registry/owner cannot be replaced with guessed payload metadata. The shared conformance fixture `contract/node/datatype-registry-v1.fixture.json` checks identity, collisions, canonical protection and encoded payload rejection in both SDKs.

<a id="data_types--isolated-library-and-scene-descriptor-identities"></a>

### Isolated library and scene descriptor identities

The isolated node library uses the owner-profile representation `0.2.1` and node type suffix `@v0.2`; the saved graph remains `0.2.1`. It preserves the starter's existing data meanings. Its additional JSON v1 descriptors use exact IDs; the owning interfaces define their fields and executable validation. New isolated handler input ports are optional declarations; direct owner calls do not create a graph edge or route. The scene descriptors below have no handler or port.

| Owner | Existing registered IDs | Additional IDs |
| --- | --- | --- |
| EI | `resource_bundle@v0.2`, `observation_set@v0.2`, `context_snapshot@v0.2`, `selected_mission@v0.2`, `primitive_proposal@v0.2`, `health_update@v0.2` | `language_instruction@v0.2`, `vla_input@v0.2`, `grounded_goal@v0.2`, `motion_proposal@v0.2`, `prediction@v0.2`, `memory_reference@v0.2` |
| EOS | `image_frame@v0.2`, `joint_state@v0.2` and the existing hardware and arm types below | `sample_request@v0.2`, `physical_event@v0.2`, `device_status@v0.2`, `stop_request@v0.2`, `stop_latch@v0.2`, `evidence_record@v0.2`, `episode_reference@v0.2`, `gap_record@v0.2`, `manifest_request@v0.2`, `dataset_manifest_reference@v0.2` |
| EOS scene data only | — | `depth_frame_ref@v0.2`, `segmentation_mask_ref@v0.2`, `point_cloud_ref@v0.2`, `physical_detection@v0.2`, `imu_sample@v0.2`, `force_torque_sample@v0.2`, `tactile_sample@v0.2`, `contact_event@v0.2`, `audio_chunk_ref@v0.2` |

These names are distinct meanings, not aliases. EI owns cognition and proposal semantics; an EI motion proposal is never an EOS command. EOS owns measurements, physical status, evidence provenance, and Dispatcher admission. The [EI isolated library][doc:sdk.ei.library.isolated-ei-cognition-nodes] and [EOS isolated library][doc:sdk.eos.library.isolated-eos-node-library] specify direct handler validation, unavailable states, and Stop behavior. The [EOS scene data contract][doc:types.scene.eos-physical-scene-data] specifies the descriptor-only types and their limits.

The starter registers JSON v1 payloads `button_activation@v0.2` (1,024-byte bound) and `joint_position_command@v0.2` (16,384-byte bound). The [button node][doc:nodes.isos.ui.input.button-group-interface] owns the activation fields, while [shared manipulator types][doc:types.hardware.jointpositioncommandv02] define the standard position command used by several nodes. IsOS passes the first type through EI; EOS alone creates the second. See [EOS arm control][doc:interfaces.server.eos.eos-demo-arm-activation] for bounds and admission.

The [button node interface][doc:nodes.isos.ui.input] gives the complete activation value, field constraints, and event behavior.

The general EOS hardware declarations add `image_frame@v0.2`, `base_state@v0.2`, `joint_state@v0.2`, `base_twist_command@v0.2`, and `joint_position_command@v0.2`. They use JSON v1 descriptors and exact edge type identity. See the [EOS general hardware contract][doc:sdk.eos.hardware.general-eos-hardware-declarations] for their semantics and command admission boundary.

[中文][doc:sdk.node.node-data-types:zh]

<a id="selectors"></a><a id="selectors--settings-and-selectors"></a><a id="doc-sdk-node-settings-and-selectors"></a>

## Settings and selectors

This page is for type publishers and UI authors. IsOS currently validates instance settings against the registered type and projects selector choices from declared sources. A selector is a setting declaration, not a package-specific form or a request-time actuator parameter. [Resources][doc:sdk.package.generic-package-resources] explain verified package choices.

| Field | Type / unit | Meaning and validation | Absence/default |
| --- | --- | --- | --- |
| `name` | nonblank string / setting ID | Unique within one registered type. | Required. |
| `data_type` | enum / JSON value kind | `string`, `number`, `integer`, `boolean`, `array`, `object`; current aliases also include `string_array`, `string_table`, `positive_integer`, `positive_number`, and `nonnegative_integer`. | Required. |
| `required` | boolean / presence rule | A missing required instance value needs a type-declared default. | Required. |
| `description` | nonblank string / display text | Tells the author what to choose and its unit. | Required. |
| `unit` | nonblank string / physical or display unit | States how a numeric or textual value is measured. | Optional. |
| `min`, `max` | finite numbers / setting unit | Bound numeric instance values; `min` cannot exceed `max`. | Optional; no corresponding bound. |
| `default` | value matching `data_type` | Supplies an omitted instance value. | Optional; no default. |
| `choices` | nonempty array of matching values | Bounds valid selections. | Optional; no finite list. |
| `selector.provider` | nonblank string / choice provider | Names `package`, `graph`, `owner`, or local `ui` choice discovery. `owner` asks the selected EOS or EI setup service for contextual choices; `ui` supplies browser-local choices. | Required when `selector` exists. |
| `selector.resource` | nonblank string / resource family | Names the kind of choices requested. | Required when `selector` exists. |
| `selector.package_from` | nonblank string / setting reference | Selects the exact package pin supplying choices. | Optional. |
| `selector.filter` | object / provider filter | Restricts options without interpreting owner payload. | Optional; empty filter. |

IsosUI renders provider-backed choices from the declaration. Graph, package, and owner choices are previews; Apply repeats validation so stale selections cannot be admitted. A missing owner result blocks the selector instead of permitting unverified text. A key or key chord illustrates a fixed node setting: it belongs to the instance profile, while any emitted signal belongs to the output port's separate payload contract. A setting declaration does not enable browser keyboard control.

**Positive numeric settings:** `positive_number` accepts a finite integer or fractional number greater than zero. Its optional `min` and `max` may be fractional and are inclusive; the default must satisfy the same type and bounds. EOS registry admission retains integer-only values and bounds for integer setting aliases.

[中文][doc:sdk.node.settings-and-selectors:zh]

<a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a>

## Versioned node extensions

[中文][doc:sdk.node.versioned-node-extensions:zh] · [Settings](#selectors) · [Package compatibility][doc:sdk.package.verified-package-admission]

A registered type may declare `extensions`; an omitted list means no extensions and preserves the existing declaration behavior. Extensions belong to the verified type, not the saved instance. They add validated configuration or editor descriptions without changing graph `0.2.1`, native ABI v1/v2, or owner worker protocols. They cannot add executable ports, handlers, routes, or actuator authority. Those require implementation support and the existing exact port and admission contracts.

| Field | Type / unit | Validation and compatibility | Absence/default |
| --- | --- | --- | --- |
| `extensions` | array / descriptors | At most 32; unique `id` values. | Optional; empty. |
| `id` | string / namespaced identity | At most 128 ASCII characters; lowercase dotted namespace, each component begins with a lowercase letter and continues with lowercase letters, digits or `_`. | Required. |
| `version` | string / extension version | Nonblank, at most 32 characters; interpretation is specific to the exact ID and version. | Required. |
| `kind` | enum / interpretation | `presentation` or `validation`. | Required. |
| `required` | boolean / reader requirement | Unknown presentation requires `false`; validation requires support and cannot be ignored. | Required. |
| `config` | object / extension settings | At most 65,536 bytes when serialized as compact UTF-8 JSON. Known configurations reject unknown fields. | Required. |

Descriptor fields are strict. Unknown optional presentation IDs preserve their bounded opaque `config` through catalogs and editing but may render with the ordinary editor. Unknown required extensions and unknown validation extensions are rejected. A known ID with the wrong version, kind, or required flag is rejected rather than downgraded to opaque metadata. Each known configuration has exactly one `settings` object with 1–64 entries, keyed by existing string setting names. An extension does not change the base setting type, required/default semantics, or owner constraints.

`isos.node.presentation`, version `1`, requires `kind:"presentation"` and `required:false`. Each setting entry requires `widget:"text"` or `"multiline"`, may have a `placeholder` of at most 256 Unicode code points, and may have integer `rows` from 2 to 20 only for `multiline`. An omitted row count uses the editor's ordinary size. Presentation cannot target a setting with a selector or choices; selector choice validation cannot be replaced with unrestricted text. This extension describes the Web editor; other clients can edit the same value using their ordinary string editor.

`isos.node.string_constraints`, version `1`, requires `kind:"validation"` and `required:true`. Each setting entry has `min_length`, `max_length`, or both, each an integer from 0 to 1,048,576 Unicode code points. The minimum cannot exceed the maximum. Bounds apply to declared defaults and effective instance values, including omitted settings resolved from defaults; an absent optional setting without a default remains absent. Base owner rules still apply: for example, EOS strings must remain nonblank even when `min_length` is zero. Code points are not UTF-8 bytes or JavaScript UTF-16 code units.

A package containing an extension-bearing type must use manifest schema `0.2.2` and include `{ "owner": "<type core>", "capability": "node-extensions-v1" }` in `compatibility.required_owner_capabilities`. Include each affected core once. Package verification checks the declaration; selected-owner preflight checks advertised support before launch. A new reader accepts supported legacy declarations without adding extensions or changing their values. An older manager that does not recognize manifest schema `0.2.2` rejects the release before interpreting node extensions; retain the old exact package pin for legacy deployments. Required constraints are never stripped to force compatibility.

Rust source callers constructing `NodeType` literals initialize the new `extensions` field (use an empty vector for legacy behavior). Recompile those source consumers; existing serialized declarations and native C tables require no edit.

### Configuration example

The following contribution fragment configures an existing `instruction` string setting. It is not a complete runnable release: the publisher must supply the owner-supported implementation, package pin, declared routes where needed, and verified artifacts. A resource selector uses the existing `settings[].selector` contract rather than a text widget extension. An instruction received during a run would be a typed input port, not this persistent setting.

```json
{
  "schema_version": "0.2.2",
  "compatibility": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.3.0",
    "required_owner_capabilities": [
      {
        "owner": "ei",
        "capability": "node-extensions-v1"
      }
    ]
  },
  "node_contributions": {
    "node_types": [
      {
        "id": "ei.cognition.example.instruction@v0.2",
        "core": "ei",
        "layer": "cognition",
        "group": "example",
        "kind": "software",
        "description": "Configure an instruction",
        "lifecycle": "process",
        "capabilities": [],
        "settings": [
          {
            "name": "instruction",
            "data_type": "string",
            "description": "Instruction applied at the next run",
            "required": false,
            "default": "Inspect the scene"
          }
        ],
        "inputs": [],
        "outputs": [],
        "extensions": [
          {
            "id": "isos.node.presentation",
            "version": "1",
            "kind": "presentation",
            "required": false,
            "config": {
              "settings": {
                "instruction": {
                  "widget": "multiline",
                  "placeholder": "Describe the inspection",
                  "rows": 4
                }
              }
            }
          },
          {
            "id": "isos.node.string_constraints",
            "version": "1",
            "kind": "validation",
            "required": true,
            "config": {
              "settings": {
                "instruction": {
                  "min_length": 1,
                  "max_length": 4096
                }
              }
            }
          }
        ]
      }
    ]
  }
}
```

Select the release's exact pin, set `settings.instruction` or retain its declared default, validate, Apply, and start a new Run using the [first-use sequence][doc:isos.first-deployment]. An oversized instruction, unsupported extension version, missing required capability, or a text widget on a selector setting fails admission. Editing the value does not mutate an already applied generation.

### Reader and owner compatibility

Extension support does not make all base setting types or selector providers portable. The selected owner's accepted declaration remains the execution boundary; a broad authored schema or a rendered control is not proof of owner support.

| Reader or owner | Existing setting and selector boundary | Extension behavior |
| --- | --- | --- |
| IsOS | Validates declared values and defaults, package pins and exact routes; supports a broader JSON setting vocabulary than the EOS strict reader. Selector choices come from admitted providers. | Validates known descriptors, constraints and package capability requirements; preserves unknown optional presentation. |
| EI | Owns cognition implementation and execution bookkeeping; package declarations are validated separately from native/external invocation. | Validates known configuration extensions without adding an invocation protocol or bypassing EOS admission. |
| EOS | Strict setting kinds are `string`, `positive_integer`, `nonnegative_integer`, `string_array`, `string_table`, `object_array`, `object`. Its selector providers are `package`, `registry`, `graph`, subject to owner-specific resource combinations. | Validates configuration extensions and effective string values within these existing limits. |
| Web UI | Renders settings and provider choices; browser-local `ui` selectors remain unsupported and block the form. | Renders text/multiline metadata; keeps selectors authoritative and preserves opaque optional presentation. |
| TUI and other clients | Use the existing settings and graph operations; editor presentation is client-specific. | May use ordinary string editing for optional presentation; server/owner validation still enforces required constraints. |

A new optional setting needs defined absence/default behavior and a new exact package release. An incompatible setting meaning, port, or payload requires a distinct public contract and deliberate migration. A new native invocation requires a supported ABI; a configuration extension alone does not justify changing that ABI.

<a id="authoring"></a><a id="authoring--node-declaration-rules"></a><a id="doc-sdk-node-node-declaration-rules"></a>

## Node declaration rules

[中文][doc:sdk.node.node-declaration-rules:zh] · [Profile](#profile) · [Type](#type)

Graph format `0.2.1` declares robots and EOS instances above the `nodes` map; IsOS and EI paths have four segments and EOS paths have five, including the instance. Each registered ID follows `<core>.<layer>.<group>.<type>@v0.2`; its instance must use the same core, layer, and group. The [starter graph](../../../config/graph-pool/demo.nodes.json) is a representative declaration.

Choose a current execution path before writing the graph:

| Core | Supported contributed implementation | Current graph limit |
| --- | --- | --- |
| IsOS | `isos.ui.external.v1`, version `1`, `unix-socket-v1` direct child; [request/reply contract][doc:nodes.isos] | Its declared UI ports support independent input and read; graph edges to the node are rejected. |
| EI | Linux `isos_node_v1` `.so` or `ei.owner.stage.v1` external worker; [EI node contract][doc:sdk.ei.worker.ei-activation-nodes] | EI run/path checks and EOS admission remain mandatory for actuator delivery. |
| EOS | Linux `isos_node_v1` `.so` for software nodes and `isos_node_v2` for service-bound adapters; [EOS contribution contract][doc:interfaces.server.eos.eos-package-node-contributions] | A complete mock-arm demo can run with contributed observation and software nodes on registered routes. Cross-package actuator commands are rejected; service-bound v2 actuators require the declared Dispatcher route. The v2 ABI has no typed software input callback. |

A contributed type declares versioned data types and exact ports as described in the [type interface](#type). Its verified [package release][doc:sdk.package.package-release-contract] lists the type, native library or external process, and only routes the owner can deliver. An instance uses its canonical path as the sole map key identity (without a redundant `id` field), an exact `{id,version}` package pin, allowed settings, and required input references at `<core>/<layer>/<group>/<id>` for IsOS/EI or `eos/<instance>/<layer>/<group>/<id>` for EOS. IsOS rejects a type without a verified implementation, mismatched placement or port, or an undeclared route.

The [graph API][doc:interfaces.server.isos.graph-api-v1] defines revision admission; [registry](#registry) defines package and owner claims. For creation, validation, and runtime commands, follow the [node first-use guide][doc:isos.first-use].

The 9-node starter declares a typed control chain and a separate EOS status reader. One activation travels through EI to EOS; the EOS demo skill computes a bounded change internally and emits an absolute six-joint position target for the mock adapter. The mock observer publishes independently sampled state to the EOS status pool; the IsOS monitor endpoint reads the selected snapshot without a graph return edge. The mixed example leaves the control path without an activation source and also routes a package camera frame through EOS vision flow to a UI vision monitor. Unknown types, wrong placement, incompatible ports fail admission; missing required inputs produce warnings. The mock adapter has no physical actuator route.

The mixed demo's Vision chain is `front_camera` → `front_camera_flow` → `front_monitor`. The MuJoCo camera setting remains 1280×720 at 30 Hz with JPEG output. Both downstream desired maximum rates are 32 Hz; this permits 30 Hz capture through the millisecond delivery interval. These settings are not a guarantee of measured browser FPS.

A disconnected required input remains in the authored graph. Apply can save it, and the affected path cannot deliver data until the input is connected and the graph is applied again.

An input port may wrap its source as `{"sources":{"node":"<source-path>","output":"<port>"},"desired_rate_hz":{"min":10,"max":30}}`. Both rate bounds are optional positive finite hertz values; omit the wrapper to leave the port uncapped. For paths that implement delivery caps, IsOS derives the cap from `max`; the generic EI FIFO path rejects this control as described under [edges](#edges). IsOS warns when the registered source output's optional official `frequency_hz` is below `min`. The minimum is a preference, not a frame generator. Edge `frequency_hz` is no longer an authored field. A source may omit the package output `frequency_hz`; samples then pass without an official frequency comparison until a later output declares one. For a source with configurable capture cadence, prefer its declared `settings.capture_frequency_hz` (including the registered default); node types without that setting use legacy `node.adapter.settings.frequency_hz` to a value within `(0, 1000]` Hz on the graph instance. For a v1 or v2 native Vision source, this setting is required to capture frames into the source pool; the official package frequency alone does not schedule capture, and without the instance setting no frames are pooled. This custom adapter setting controls that source but does not become the official package frequency. Migrate old package `expected_rate_hz` declarations to `frequency_hz`.

<a id="registry"></a><a id="registry--custom-node-registry-v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a>

## Custom node registry (v0.2.3)

[中文][doc:sdk.node.custom-node-registry-v023:zh] · [Node interfaces][doc:nodes] · [Package release][doc:sdk.package.package-release-contract]

IsOS assembles a graph-specific registry from its own UI declarations and the selected EI and EOS owner catalogs. A package contributes declarations through `node_contributions`; its exact `{id,version}` pin selects verified bytes. Registration does not grant execution. IsOS requires owner catalog claims for a cross-core route before graph admission.

The optional `interaction_roles` on a registered type describe its general communication behavior: `publisher`, `subscriber`, `service`, or `action`. A type may declare multiple roles. The roles help graph readers and the Web UI distinguish node cards; they do not replace exact port declarations, owner route claims, or dispatcher admission. A catalog without roles remains valid, and the UI may infer publisher or subscriber from live output or input ports. Service and action require an explicit declaration.

<a id="registry--package-and-core-registry-boundary"></a>

### Package and core registry boundary

The package manager is the sole source of installed package releases, verified bytes, contributed node types, data types, resources, processes, and exact pins. IsOS passes only the selected core projection and verified package references to that core's setup interface. The core returns supported types, routes, adapters, and diagnostics through catalog and validation operations. IsOS combines claims by full type ID and exact package pin, checks each authored edge against both endpoint owners, and publishes the graph only after every selected owner accepts it. Package name, group name, executable filename, and hardware implementation do not select a special registry path. Unknown packages use the same admission sequence and remain unknown until their release is installed or linked and verified.

Graph format `0.2.1` keeps the `isos`, `ei`, and `eos` cores and existing `@v0.2` type identities. A package may choose layer and group names under one of those cores; its type ID must match the declared placement. Each type fixes its placement, settings, ports, carrier, and implementation. An instance selects the type at that placement and supplies values and its exact package pin. The non-mock EOS hardware types are package declarations rather than built-ins. Duplicate type or data IDs, mismatched placement, undeclared libraries, changed bytes, unsupported ABI, and unavailable owner implementations fail closed.

<a id="registry--implementation-forms"></a>

### Implementation forms

`implementation.kind: "native_plugin"` selects Linux `isos_node_v1` or `isos_node_v2` and a safe package-relative `.so` path declared once in `node_contributions.libraries` with its SHA-256. The owning process loads it and owns its memory, threads, lifecycle, and Stop proof. The [v1 C header](../../../contract/node/isos_node_v1.h) and [v2 C header](../../../contract/node/isos_node.h) define the ABIs. All calls return a bounded status; the host copies emitted bytes before returning from the callback. A nonzero Stop result cannot establish actuator quiescence.

`implementation.kind: "external"` names a version `1` owner interface and lifecycle adapter. The owner validates the interface, starts or attaches the declared worker, fences it to the selected run and revision, and proves Stop before reporting completion. The interface is owner-private; a node declaration cannot supply an arbitrary executable command or actuator route.

<a id="registry--data-and-carrier"></a>

### Data and carrier

The [type interface](#type) defines node metadata for readers; a registered [data type](#data_types) carries its JSON Schema, codec, media type, and byte limit. A live port selects exactly one `in_process` or `unix_socket` carrier, delivery mode, data type, and `{owner,id,version}` protocol contract. `none` remains available only for static declarations. An owner advertises generic publication capability where implemented and exact `port_routes`/`bridge_adapters` for other paths; [edge admission](#edges) defines the scope. Matching port names alone do not authorize delivery. Unix socket envelopes include the run ID, graph revision, source node, output port, data type, and bounded payload. IsOS and both endpoint owners check these fences at the crossing.

<a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

## Migrate a saved profile or package implementation

Saved flat graph `0.2.1` and nested owner runtime profile `0.2.1` are separate contracts distinguished by their owning interface and structure. IsOS converts the saved `nodes` map into selected-owner `cores`/layers projections; matching version strings do not make the representations interchangeable. Current saved instances use graph `0.2.1`, including robot/EOS instance maps and canonical path keys. The [graph conversion API][doc:interfaces.server.isos.graph-api-v1] returns a draft; conversion itself does not save or Apply it.

Preserve the original bytes and revision, preview conversion, inspect node paths and input references, review Dispatcher part bindings, then save against the original revision. Validate and Apply before Run. For `0.3.0`, conversion preserves robot identity, introduces EOS instance `primary`, and rewrites EOS references to five-part paths. Older nested representations need structural conversion through the supported reader; changing only the version string is invalid. Exercise successful delivery, rejection, failure and Stop after migration.

Package migration is independent: publish a new exact release when implementation bytes or contracts change, select its exact pin, review settings and ports, and repeat admission. Installing beside an older release does not upgrade graph pins. A linked development payload must be explicitly relinked after changes. A different data meaning requires a distinct payload ID; an ABI change requires an implementation of that ABI and owner support. The v2 native interface cannot substitute for v1 generic software input. See [native ABI choices][doc:sdk.native.choose-the-abi] and [package compatibility][doc:sdk.package.verified-package-admission].

Built-in payload identities, schemas, codecs and byte limits come from root `contract/schemas/node/payloads.json`; consumers resolve its offline schema references. Reusing an identity with different content is rejected. Publish a new versioned identity for changed meaning and preserve the previous definition. Verified external packages supply their own immutable namespaced schemas. Identical definitions across package releases share one registry entry; node and package selection still retains exact release identity. See [shared contract governance][doc:contracts.unified-contract-validation].

<a id="doc-sdk-node-debug-input-admission"></a>

## Debug input admission

An instance may declare `debug_inputs`, an optional array of up to 64 distinct registered input names (ASCII letters followed by letters, digits or underscores; at most 48 characters). Omission or `[]` disables debug publication. The successor instance schemas are `contract/node/{node-instance,saved-node-instance}.v2.schema.json`; the earlier pinned schemas remain immutable. This additive instance option does not change graph format `0.2.1` or payload versions. Save, Apply and Run the changed graph before using it.

Only software nodes outside the Dispatcher layer may admit debug input; hardware and safety adapters reject it. EI admits registered runtime inputs. EOS admits supported native software inputs. IsOS supports contributed external-worker inputs; built-in UI nodes do not expose this generic debug interface. A debug input receives the registered payload through the normal callback/queue and graph delivery. It cannot impersonate a hardware output, create a graph edge or grant movement authority. Downstream actuator commands still require normal Dispatcher admission. A successful debug reply means input acceptance, not physical completion. Remove the allowlist and Apply/Run to close the input.

```json
{
  "node_type": "ei.bridge.input.trigger@v0.2",
  "debug_inputs": [
    "activation"
  ],
  "inputs": {
    "activation": {
      "node": "isos/ui/button/trigger",
      "output": "activation"
    }
  }
}
```

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package and extension SDK][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/sdk</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS node and skill SDK](eos.md)
  - [Shared IsOS foundation](foundation.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [IsOS node SDK and external workers](isos.md)
  - [Native plugin C ABI](native.md)
  - [Package authoring and registry contracts](package.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node]: <../../../contract/node/README.md>
[doc:contracts.unified-contract-validation]: <../../contract.md#doc-contracts-unified-contract-validation>
[doc:design.isos.robot]: <../../core/isos/robot.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:isos.first-deployment]: <../../start/isos.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start/isos.md>
[doc:nodes]: <../../node/README.md>
[doc:nodes.eos.dispatcher]: <../../node/eos/dispatcher.md>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../node/eos/dispatcher.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:nodes.isos]: <../../node/isos/README.md>
[doc:nodes.isos.ui.input]: <../../node/isos/ui/input.md>
[doc:nodes.isos.ui.input.button-group-interface]: <../../node/isos/ui/input.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:packages]: <../../package.md>
[doc:packages.profiles]: <../../package.md#doc-packages-profiles>
[doc:project]: <../../../README.md>
[doc:sdk]: <../sdk.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <ei/authoring.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
[doc:sdk.ei.library.isolated-ei-cognition-nodes]: <ei/library.md#doc-sdk-ei-library-isolated-ei-cognition-nodes>
[doc:sdk.ei.worker.ei-activation-nodes]: <ei/worker.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.eos]: <eos.md>
[doc:sdk.eos.hardware.general-eos-hardware-declarations]: <eos/hardware.md#doc-sdk-eos-hardware-general-eos-hardware-declarations>
[doc:sdk.eos.library.isolated-eos-node-library]: <eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:sdk.eos.pools]: <eos/pools.md>
[doc:sdk.isos.generic-output-data-selection]: <isos.md#doc-sdk-isos-generic-output-data-selection>
[doc:sdk.native.choose-the-abi]: <native.md#doc-sdk-native-choose-the-abi>
[doc:sdk.node.custom-node-registry-v023:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.graph-edges:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-data-types:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-node-data-types>
[doc:sdk.node.node-declaration-rules:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.node-ports:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-node-ports>
[doc:sdk.node.node-profile-in-the-saved-graph:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.robot-bound-graph-031:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-robot-bound-graph-031>
[doc:sdk.node.saved-node-instance:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.type:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-type>
[doc:sdk.node.versioned-node-extensions:zh]: <../../../docs_cn/api/sdk/node_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.generic-package-resources]: <package.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.package-release-contract]: <package.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <package.md#doc-sdk-package-verified-package-admission>
[doc:types]: <../type.md>
[doc:types.hardware.jointpositioncommandv02]: <../type/hardware.md#doc-types-hardware-jointpositioncommandv02>
[doc:types.scene.eos-physical-scene-data]: <../type/scene.md#doc-types-scene-eos-physical-scene-data>
<!-- doc-links:end -->
