# Node declarations

[Node overview][doc:sdk.node] · [中文][doc:sdk.node.declaration:zh]

Use this reference when defining what a node type accepts, emits, and requires from its execution owner.

## What to declare

| Declaration | What the author supplies |
| --- | --- |
| Node type | Versioned type ID, owning core, layer and group, label, and short description. |
| Implementation | For a package node, a package-relative entrypoint or library and supported owner interface or ABI version. IsOS verifies the artifact and the owner manages its lifecycle. |
| Ports | Stable names, directions, exact payload types and delivery contracts. Reuse SDK types where possible. Custom payloads require a versioned descriptor. Nodes without graph I/O can leave their ports empty. |
| Settings and dependencies | Declare the node's operational settings and dependencies, with types, defaults, units, bounds, and selection sources where applicable. A hardware adapter declares its accepted selector and constraints. Nodes without settings can leave them empty. |

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a>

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

The instance path is a logical key. Changing a label leaves that key intact. Changing its layer, group, local ID or EOS instance creates a different key and requires updating its references.

<a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--registered-node-type"></a>

## Registered node type

[中文][doc:sdk.node.type:zh] · [Node interfaces][doc:nodes] · [Instance][doc:sdk.node.saved-node-instance]

A registered type fixes `core`, `layer`, `group`, settings, ports, capabilities, and lifecycle. Its ID has the form `<core>.<layer>.<group>.<type>@v0.2`, where `core` is `isos`, `ei`, or `eos`. An instance supplies identity and declared values; it cannot change placement or behavior. IsOS merges owner catalogs and verifies each selected type at Apply. EI and EOS implement their own interface behavior; graph nodes are wrappers over those interfaces.

| Field | Current meaning |
| --- | --- |
| `id`, `core`, `layer`, `group` | Exact versioned identity and saved placement. |
| `kind`, `description`, `lifecycle` | Node category, human-readable purpose and lifecycle model. The owner defines setup, failure and Stop behavior. |
| `interaction_roles` | Optional communication roles: `publisher`, `subscriber`, `service`, and `action`; more than one may apply. |
| `endpoints` | Each entry names a unique endpoint, its `role` (service or action), registered request `input` and result `output`. An action can name an optional `feedback` output. The type must declare the corresponding interaction role. |
| `capabilities` | Owner-advertised functions; an empty array is valid. |
| `settings` | Allowed instance values and defaults. |
| `extensions` | Optional versioned configuration and editor descriptors; see [extensions][doc:sdk.node.versioned-node-extensions]. |
| `inputs`, `outputs` | Declared input and output ports. Each live port names a data type, carrier, delivery mode and versioned protocol. |
| `deprecated` | Legacy type remains valid for saved graphs but is hidden from IsosUI's add menus. |
| `implementation`, `service_inputs`, `service_outputs` | Optional owner implementation and service declarations; a declaration alone does not enable a route. |

The fields above define the type declaration for readers; [ports][doc:sdk.node.node-ports] and [edges][doc:sdk.node.graph-edges] explain how it connects. Contributors maintaining validation can find the machine-readable definition in [`contract/node/`][doc:contract.node].

`interaction_roles` describes how a registered type participates in communication; it is not a transport, graph edge, or authority grant. A publisher emits typed data and a subscriber consumes it. A service handles a bounded request and reply. An action represents a command with admission, progress or result, and Stop semantics. A processing node may declare both publisher and subscriber. The four roles apply across IsOS, EI, and EOS. The owner still declares exact ports, delivery mode, carrier, and route proof separately. An omitted role list keeps existing type declarations readable; readers derive publisher and subscriber presentation from live output and input ports, but never infer service or action authority from a port name.

<a id="ports"></a><a id="ports--node-ports"></a><a id="doc-sdk-node-node-ports"></a>

## Node ports

[中文][doc:sdk.node.node-ports:zh] · [Type][doc:sdk.node.type] · [Edges][doc:sdk.node.graph-edges]

An input port receives and an output port sends. A live port declares a communication channel in `transport`, a delivery mode, an exact registered payload `data_type`, and a protocol `contract` with `owner`, `id`, and `version`. Both ends must agree. When both ports declare `data_class`, their classes must also agree. IsOS admits the edge only when an owner-supported route implements it: the generic EI publication capability or an exact route claim, as defined under [edges][doc:sdk.node.graph-edges]. A matching payload name alone does not establish delivery.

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

For a hardware command port, the selected part binds the upstream representation to its hardware representation. EOS checks the binding and command at Dispatcher admission. See the [parts dispatcher][doc:nodes.eos.dispatcher.dispatcherparts-group] for accepted producers, conversions and Stop.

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

[中文][doc:sdk.node.versioned-node-extensions:zh] · [Settings][doc:sdk.node.settings-and-selectors] · [Package compatibility][doc:sdk.package.verified-package-admission]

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
    "required_owner_capabilities": [{"owner": "ei", "capability": "node-extensions-v1"}]
  },
  "node_contributions": {
    "node_types": [{"id": "ei.cognition.example.instruction@v0.2", "core": "ei", "layer": "cognition", "group": "example", "kind": "software", "description": "Configure an instruction", "lifecycle": "process", "capabilities": [], "settings": [{"name": "instruction", "data_type": "string", "description": "Instruction applied at the next run", "required": false, "default": "Inspect the scene"}], "inputs": [], "outputs": [], "extensions": [{"id": "isos.node.presentation", "version": "1", "kind": "presentation", "required": false, "config": {"settings": {"instruction": {"widget": "multiline", "placeholder": "Describe the inspection", "rows": 4}}}}, {"id": "isos.node.string_constraints", "version": "1", "kind": "validation", "required": true, "config": {"settings": {"instruction": {"min_length": 1, "max_length": 4096}}}}]}]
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

## Rust node diagnostics and recovery

A Rust node can retain its injected `Runtime` and call `runtime.log(NodeLogLevel::Info, "Source connected")`. The owner binds the sink and attributes records to the admitted instance. The SDK bounds the sanitized UTF-8 message to 1024 bytes. Use Debug, Info, Warn and Error for operational messages. Omit secrets, raw payloads and command contents.

With a sink, the SDK host reports start, failures during construction and callbacks, input recovery, and confirmed or unconfirmed Stop. Schema and byte-bound rejection happens before the node callback. It leaves readiness unchanged. An unexpected input callback error closes that instance's admission by default. For an expected transient error, implement `Node::recover_input` and return true only after the node is safe for fresh input. The failed input still returns its error. There is no automatic replay of an input or of a partially delivered output. Unconfirmed cleanup keeps the generation fenced and permits a later Stop attempt.

<a id="authoring"></a><a id="authoring--node-declaration-rules"></a><a id="doc-sdk-node-node-declaration-rules"></a>

## Node declaration rules

[中文][doc:sdk.node.node-declaration-rules:zh] · [Profile][doc:sdk.node.node-profile-in-the-saved-graph] · [Type][doc:sdk.node.type]

Choose a current execution path before writing the graph:

| Core | Supported contributed implementation | Current graph limit |
| --- | --- | --- |
| IsOS | `isos.ui.external.v1`, version `1`, `unix-socket-v1` direct child; [request/reply contract][doc:nodes.isos] | Its declared UI ports support independent input and read; graph edges to the node are rejected. |
| EI | Linux `isos_node_v1` `.so` or `ei.owner.stage.v1` external worker; [EI node contract][doc:sdk.ei.worker.ei-activation-nodes] | EI run/path checks and EOS admission remain mandatory for actuator delivery. |
| EOS | Linux `isos_node_v1` `.so` for software nodes and `isos_node_v2` for service-bound adapters; [EOS contribution contract][doc:interfaces.server.eos.eos-package-node-contributions] | A complete mock-arm demo can run with contributed observation and software nodes on registered routes. Cross-package actuator commands are rejected; service-bound v2 actuators require the declared Dispatcher route. The v2 ABI has no typed software input callback. |

Declare the payloads and ports through the owner SDK, then list the implementation and supported routes in the [package release][doc:sdk.package.package-release-contract]. After selecting the type in a graph, verify delivery, invalid inputs, dependency failure and Stop at the owner boundary.

The [graph API][doc:interfaces.server.isos.graph-api-v1] defines revision admission; [registry][doc:sdk.node.custom-node-registry-v023] defines package and owner claims. For creation, validation, and runtime commands, follow the [node first-use guide][doc:isos.first-use].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Node authoring overview][doc:sdk.node]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Author nodes and package extensions](authoring.md)
  - [Node port connections](data-and-connections.md)
  - [Shared IsOS foundation](foundation.md)
  - [Shared CPU bridge infrastructure](infra.md)
  - [Native plugin C ABI](native.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)
  - [Saved node instances](saved-instances.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node]: <../../../contract/node/README.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:isos.first-deployment]: <../../start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start.md>
[doc:nodes]: <../../specs/node.md>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../specs/node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:nodes.isos]: <../../specs/node/isos.md>
[doc:project]: <../../../README.md>
[doc:sdk.ei.worker.ei-activation-nodes]: <../../specs/core/ei/worker.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.node]: <../node.md>
[doc:sdk.node.custom-node-registry-v023]: <registry-and-inspection.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.declaration:zh]: <../../../docs_cn/api/node/declaration_cn.md>
[doc:sdk.node.graph-edges]: <data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-declaration-rules:zh]: <../../../docs_cn/api/node/declaration_cn.md#doc-sdk-node-node-declaration-rules>
[doc:sdk.node.node-ports]: <declaration.md#doc-sdk-node-node-ports>
[doc:sdk.node.node-ports:zh]: <../../../docs_cn/api/node/declaration_cn.md#doc-sdk-node-node-ports>
[doc:sdk.node.node-profile-in-the-saved-graph]: <../node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.saved-node-instance]: <saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <declaration.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.settings-and-selectors:zh]: <../../../docs_cn/api/node/declaration_cn.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.node.type]: <declaration.md#doc-sdk-node-type>
[doc:sdk.node.type:zh]: <../../../docs_cn/api/node/declaration_cn.md#doc-sdk-node-type>
[doc:sdk.node.versioned-node-extensions]: <declaration.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.node.versioned-node-extensions:zh]: <../../../docs_cn/api/node/declaration_cn.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.generic-package-resources]: <../package/contributions.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.package-release-contract]: <../package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../server/package-admission.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
