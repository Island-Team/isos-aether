# Node declarations

[中文][doc:sdk.node.declaration:zh] | [API][doc:interfaces] > Node declarations

A node declaration identifies a reusable implementation and tells its execution owner which payloads it accepts and emits, which settings it uses, and which dependencies it needs.

<a id="what-to-declare"></a>

## Declaration fields

| Declaration | What the author supplies |
| --- | --- |
| Definition | Versioned type ID, owning core, layer and group, label, and short description. |
| Implementation | For a package node, a package-relative entrypoint or library and supported owner interface or ABI version. IsOS verifies the artifact and the owner manages its lifecycle. |
| Ports | Stable names, directions, exact payload types and delivery contracts. Reuse SDK types where possible. Custom payloads require a versioned descriptor. Nodes without graph I/O can leave their ports empty. |
| Settings and dependencies | Declare the node's operational settings and dependencies, with types, defaults, units, bounds, and selection sources where applicable. A hardware adapter declares its accepted selector and constraints. Nodes without settings can leave them empty. |

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a>

## Names and scope

A namespace says what kind of object a name identifies and where it is unique. The separators below are part of each contract; dotted names, slash paths, and short labels are not interchangeable. In these templates, `<...>` marks a placeholder to replace, not literal text.

| Name / example | Scope and interpretation |
| --- | --- |
| Core `isos`, `ei`, `eos` | Execution owner. A package selects a supported core; its publisher name does not create another core. |
| Definition `ei.cognition.custom.filter@v0.2` | `<core>.<layer>.<group>.<type>@<version>`. `cognition` is the layer, `custom` the group, and `filter` the type's local name. Placement must match the registered declaration. The suffix versions the type contract, not the package release. |
| Node type `ei/cognition/custom/filter_a` | `<core>/<layer>/<group>/<id>`, unique as a whole key in the saved graph. The final `id` is chosen for this instance and need not equal the type's local name. Several instances can select one type. |
| EOS node type `eos/primary/hardware/mock/arm` | `primary` is a declared `eos_instances` key; `hardware/mock` is layer/group and `arm` is the node's local instance ID. The EOS instance is associated with a robot through `robot_id`; neither the robot nor `primary` is inserted into a registered type ID. |
| Port `observation` | Local to its node's declared port direction. A graph connection identifies the node and port together; a bare port name does not identify a graph endpoint. |
| Package `vendor/custom` with version `1.0.0` | Publisher/package release identity, selected with an exact pin. Its slash does not identify a graph node, and the package name is not automatically prepended to node types or payload IDs. |
| Payload `joint_state@v0.2` or contributed `vendor.sample@v0.2` | Exact data descriptor ID in the selected registry. Built-ins retain their declared names; contributed IDs use their required dotted namespace. A type's package pin does not make a colliding payload ID safe to register. |
| Port contract `{owner, id, version}` | Names the protocol contract independently of the payload ID and carrier. Read all three fields; a protocol owner is not an instance path. |

The instance path is a logical key. Changing a label leaves that key intact. Changing its layer, group, local ID or EOS instance creates a different key and requires updating its references.

<a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--registered-node-type"></a>

## Registered definition

A registered type fixes `core`, `layer`, `group`, settings, ports, capabilities, and lifecycle. Its ID has the form `<core>.<layer>.<group>.<type>@v0.2`, where `core` is `isos`, `ei`, or `eos`. An instance supplies identity and declared values; it cannot change placement or behavior. IsOS merges owner catalogs and verifies each selected type at Apply. EI and EOS implement their own interface behavior; graph nodes are wrappers over those interfaces.

| Field | Current meaning |
| --- | --- |
| `id`, `core`, `layer`, `group` | Exact versioned identity and saved placement. |
| `kind`, `description`, `lifecycle` | Node category, human-readable purpose and lifecycle model. The owner defines setup, failure and Stop behavior. |
| `interaction_roles` | Legacy node roles retained for older readers and existing operation checks. Read `port_type` on the individual ports. |
| `endpoints` | Each entry names a unique endpoint, its `role` (service or action), registered request `input` and result `output`. An action can name an optional `feedback` output. The linked ports carry the endpoint role. Older declarations can supply the matching node role. |
| `capabilities` | Owner-advertised functions; an empty array is valid. |
| `settings` | Allowed instance values and defaults. |
| `extensions` | Optional versioned configuration and editor descriptors; see [extensions](#doc-sdk-node-versioned-node-extensions). |
| `inputs`, `outputs` | Declared input and output ports. Each live port names a data type, carrier, delivery mode and versioned protocol. |
| `deprecated` | Legacy type remains valid for saved graphs but is hidden from IsosUI's add menus. |
| `implementation`, `service_inputs`, `service_outputs` | Optional owner implementation and service declarations; a declaration alone does not enable a route. |

The fields above define the type declaration for readers; [ports](#doc-sdk-node-node-ports) and [edges][doc:sdk.node.graph-edges] explain how it connects. Contributors maintaining validation can find the machine-readable definition in [`contract/node/`][doc:contract.node].

**Port types.** A node can combine several types of interaction. Catalog readers derive each port’s `port_type` from its endpoint bindings and direction, including for older declarations. An explicit value must agree with the binding. The payload, transport, permissions and Stop rules still apply independently.

| Port type | Binding |
| --- | --- |
| `sub` | Input outside any endpoint. |
| `pub` | Output outside any endpoint. |
| `service` | Request input and reply output of a declared service. |
| `action` | Request input, result output and optional feedback output of a declared action. |

For a port shared by both endpoint kinds in the same direction, the catalog reports `port_type:"action"` and `port_types:["action","service"]`. For example, a device can expose a `service` request and reply alongside an independent `pub` status stream.

<a id="ports"></a><a id="ports--node-ports"></a><a id="doc-sdk-node-node-ports"></a>

## Node ports

[Type](#doc-sdk-node-type)

An input port receives and an output port sends. A live port declares a communication channel in `transport`, a delivery mode, an exact registered payload `data_type`, and a protocol `contract` with `owner`, `id`, and `version`. Both ends must agree. When both ports declare `data_class`, their classes must also agree. IsOS admits the edge only when an owner-supported route implements it: the generic EI publication capability or an exact route claim, as defined under [edges][doc:sdk.node.graph-edges]. A matching payload name alone does not establish delivery.

| Field | Meaning |
| --- | --- |
| `name` | Unique port name within its direction. |
| `port_type`, `port_types` | Interaction as defined above. Only shared ports need the second field. |
| `data_type` | Exact registered payload type, or `topology_link` for a static declaration. |
| `data_class` | Optional semantic class: `image`, `observation`, `command`, `event`, `state`, or `opaque` for package ports. If both endpoints declare it, their values must match. It does not substitute for the exact `data_type`. |
| `required` | Declares that the node needs this connection. A disconnected required input is retained and reported as a warning; its path cannot deliver until connected and reapplied. |
| `transport` | Required channel: `none` for a static declaration; an explicit supported carrier for a live port. |
| `delivery_mode` | `declaration` for a static declaration; the exact live delivery behavior otherwise. |
| `contract` | Required `{owner,id,version}` protocol identity for a live port; forbidden on a static port. |
| `cardinality` | Input connection count: `one` or `many`. SDK inputs default to `many`; an output can broadcast to multiple inputs. |

Port declarations use runtime measurement for frequency. Omit rate fields in new declarations. The manager and EOS ignore legacy `frequency_hz` and `max_rate_hz` on package ports and omit them from active profiles. These fields do not affect Check, Apply or Launch. `expected_rate_hz` remains unsupported. Node settings can still control source scheduling. [Connections and delivery][doc:sdk.node.graph-edges]

`none` and `declaration` must occur together. IsOS checks source and destination declarations during Apply. EI and EOS independently validate their owner projections. Runtime health comes from owner process status, not from a port. This table defines the caller-visible port fields; contributors maintaining validation can use the machine-readable definition under [`contract/node/`][doc:contract.node].

For a hardware command port, the selected part binds the upstream representation to its hardware representation. EOS checks the binding and command at Dispatcher admission. See the [parts dispatcher][doc:nodes.eos.dispatcher.dispatcherparts-group] for accepted producers, conversions and Stop.

<a id="selectors"></a><a id="selectors--settings-and-selectors"></a><a id="doc-sdk-node-settings-and-selectors"></a>

## Settings and selectors

Keep built-in settings shallow. Declare independent values as top-level keys and group related values in a named record only when they share a purpose. Use deeper records when the node’s data genuinely needs that structure. Workbench renders nested fields recursively.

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

<a id="doc-sdk-node-private-settings"></a>

### Private settings profiles

Private settings profiles version 1 provide reusable local values for settings explicitly declared by a node type. The graph carries a stable profile name in `settings.private_profile`. The verified catalog supplies the allowed fields and their types; the execution owner resolves and validates the values before starting the node. The current admitted runtime is the EI built-in node SDK. Other owners and external package workers require their own qualified resolution path before advertising this feature.

| Declaration / value | Contract |
| --- | --- |
| `settings[].private: true` | A scalar setting may be supplied by a local profile. Its registered type and ordinary validation still govern the effective value. |
| `settings[].secret: true` | A private field whose values must stay outside saved graph JSON. Workbench uses a masked input and never reads back the secret. A secret field also declares `private: true`. |
| `settings[].nullable: true` | The private scalar may be null when the registered settings model accepts it. |
| `settings.private_profile` | Optional profile name, 1–48 lowercase ASCII letters, digits, underscores or hyphens, starting with a letter. The node definition declares the selector and private fields. |

Select a profile and omit all of its declared private values from the saved graph. Without a profile, the graph can supply ordinary nonsecret settings. The editor and manager admission reject directly authored secret values for known declarations. A draft that selects a private profile needs its qualified built-in declaration available from Build before it can be saved. A profile supplies the exact set of the node's declared private fields; unknown or missing fields and invalid values fail owner startup. A profile may be shared by nodes with compatible declarations. Local profile selection supplies settings within the node's existing permissions and routes.

The manager stores profiles under the active IsOS home's ignored `data/isos/private-settings/.env.<profile>` directory. Select **Private settings profile** in Workbench, enter the fields declared by the selected type and save the private values. Saving a different set of local values under the same name does not edit the graph. A new profile name changes only the portable selection. Each node fixes its validated effective settings at startup and retains them for its Run.

The [private-settings v1 schema](../../../contract/foundation/schemas/graph/private-settings.v1.schema.json) specifies profile names, field names and scalar values. A file contains one exact `field=JSON scalar` assignment per line, including JSON-quoted strings, numbers, booleans or null. Names begin with a lowercase ASCII letter followed by at most 47 lowercase ASCII letters, digits or underscores. Each profile has 1–32 distinct fields, strings of at most 8,192 UTF-8 bytes, and at most 32,768 bytes of serialized file content. The directory must be owned by the executing user with permissions 0700 and the regular file with permissions 0600; symlinks and hard-linked files reject. Profile values are local data and are never shell-expanded. The [manager API][doc:interfaces.server.isos.private-settings] writes only the local file and returns its name. Configuration inspection and diagnostics expose the binding and redacted failure reasons, with no profile values. Secret values never appear in node outputs. A registered output contract may explicitly carry a nonsecret effective value, such as a model alias. External package workers receive no profile-directory environment binding.

<a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a>

## Versioned node extensions

[Settings](#doc-sdk-node-settings-and-selectors)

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
    "isos_min_inclusive": "0.2.2",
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

[Type](#doc-sdk-node-type)

Choose a current execution path before writing the graph:

| Core | Supported contributed implementation | Current graph limit |
| --- | --- | --- |
| EI | Linux `isos_node_v1` `.so` or `ei.owner.stage.v1` external worker; [EI node contract][doc:sdk.ei.worker.ei-activation-nodes] | EI run/path checks and EOS admission remain mandatory for actuator delivery. |
| EOS | Linux `isos_node_v1` for software, `isos_node_v2` for service-bound adapters, and `isos_node_v3` for pool-backed media. The [native ABI][doc:sdk.native] and [EOS contribution contract][doc:interfaces.server.eos.eos-package-node-contributions] define each execution path. | v2 service-bound actuators require a declared Dispatcher route, and v2 has no typed software input callback. The v3 media path has no actuator authority. |

Declare the payloads and ports through the owner SDK, then list the implementation and supported routes in the [package release][doc:sdk.package.package-release-contract]. After selecting the type in a graph, verify delivery, invalid inputs, dependency failure and Stop at the owner boundary.

The [graph API][doc:interfaces.server.isos.graph-api-v1] defines revision admission; [registry][doc:sdk.node.custom-node-registry-v023] defines package and owner claims. For creation, validation, and runtime commands, follow the [node first-use guide][doc:isos.first-use].

<!-- doc-links:start -->
[doc:contract.node]: <../type/descriptors.md#doc-contract-node-source>
[doc:interfaces]: <../../api.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:interfaces.server.isos.private-settings]: <../server/isos.md#doc-interfaces-server-isos-private-settings>
[doc:isos.first-deployment]: <../../start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start.md>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../specs/node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:sdk.ei.worker.ei-activation-nodes]: <../../specs/core/ei/worker.md#doc-sdk-ei-worker-ei-activation-nodes>
[doc:sdk.native]: <native.md>
[doc:sdk.node.custom-node-registry-v023]: <registry-and-inspection.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.declaration:zh]: <../../../docs_cn/api/node/declaration_cn.md>
[doc:sdk.node.graph-edges]: <data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.package.generic-package-resources]: <../package/contributions.md#doc-sdk-package-generic-package-resources>
[doc:sdk.package.package-release-contract]: <../package/manifest.md#doc-sdk-package-package-release-contract>
<!-- doc-links:end -->
