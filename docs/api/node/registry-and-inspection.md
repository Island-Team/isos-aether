# Node registry and inspection

[中文][doc:sdk.node.registry-and-inspection:zh] | [API][doc:interfaces] > Node registry and inspection

IsOS resolves built-in declarations and verified package contributions into the catalog selected for a graph. The same catalog supports inspection of node types and the owner boundaries that govern instance debugging. Port payloads use the [shared datatype registry][doc:sdk.node.unified-datatype-registration].

<a id="registry"></a><a id="registry--custom-node-registry-v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a>

## Custom node registry

IsOS assembles one selected catalog for the graph from its local declarations and the selected EI and EOS owner catalogs. Both registration paths use the same node declaration and port contracts.

- **Built-in nodes.** In this repository, add the SDK declaration beside its implementation in the owning core’s node tree. Rust discovery generates the IsOS and EOS registries and bindings at build time. EI discovers its shipped Python declarations at runtime. A saved instance selects a built-in type by its registered type ID without a package pin.
- **External packages.** Declare types in the release’s `node_contributions`. The manager verifies the exact selected `{id,version}` release and its package files, and the selected owner must support the declared implementation. The instance selects the type by its registered ID and exact package pin. An external declaration that conflicts with a built-in type ID is rejected.

The selected catalog is the common input to type lookup and graph admission. Each route still needs the applicable owner claims, and each implementation must meet its owner’s readiness checks.

The public catalog includes a `type_usage` index keyed by exact datatype ID. Each entry lists the node type, port name, and direction, with the package pin when present. IsOS derives it from the selected catalog’s declared ports.

<a id="registry--package-and-core-registry-boundary"></a>

### Package and core registry boundary

The package manager is the sole source of installed package releases, verified bytes, contributed node types, data types, resources, processes, and exact pins. IsOS passes only the selected core projection and verified package references to that core's setup interface. The core returns supported types, routes, adapters, and diagnostics through catalog and validation operations. IsOS combines claims by full type ID and exact package pin, checks each authored edge against both endpoint owners, and publishes the graph only after every selected owner accepts it. Package name, group name, executable filename, and hardware implementation do not select a special registry path. Unknown packages use the same admission sequence and remain unknown until their release is installed or linked and verified.

Graph format `0.2.1` keeps the `isos`, `ei`, and `eos` cores and existing `@v0.2` type identities. A package may choose layer and group names under one of those cores; its type ID must match the declared placement. Each type fixes its placement, settings, ports, carrier, and implementation. An instance selects the type at that placement and supplies values and its exact package pin. The non-mock EOS hardware types are package declarations rather than built-ins. Duplicate type or data IDs, mismatched placement, undeclared libraries, changed bytes, unsupported ABI, and unavailable owner implementations fail closed.

<a id="registry--implementation-forms"></a>

### Implementation forms

`implementation.kind: "native_plugin"` declares a Linux `.so` and the ABI supported by its selected owner. Use the [native ABI reference][doc:sdk.native] for version, callback, byte ownership, and Stop semantics. Declare the safe package-relative library path and SHA-256 once in `node_contributions.libraries`.

`implementation.kind: "external"` names a version `1` owner interface and lifecycle adapter. The owner validates the interface, starts or attaches the declared worker, fences it to the selected run and revision, and proves Stop before reporting completion. The interface is owner-private; a node declaration cannot supply an arbitrary executable command or actuator route.

<a id="registry--data-and-carrier"></a>

### Data and carrier

The [type interface][doc:sdk.node.type] defines node metadata for readers; a registered [data type][doc:sdk.node.node-data-types] carries its JSON Schema, codec, media type, and byte limit. A live port selects exactly one `in_process` or `unix_socket` carrier, delivery mode, data type, and `{owner,id,version}` protocol contract. `none` remains available only for static declarations. An owner advertises generic publication capability where implemented and exact `port_routes`/`bridge_adapters` for other paths; [edge admission][doc:sdk.node.graph-edges] defines the scope. Matching port names alone do not authorize delivery. Unix socket envelopes include the run ID, graph revision, source node, output port, data type, and bounded payload. IsOS and both endpoint owners check these fences at the crossing.

<a id="doc-sdk-node-inspection"></a>

## Inspect the selected node

With the manager serving the mock control graph, inspect the same EI input from the example.

```sh
isos node info ei/system/transfer/trigger --json
```

**Identity and ports.** `node_type_path` gives the Workbench node type, here `ei/system/transfer/trigger`. `definition_id` gives its versioned definition. Inspect the [port types][doc:sdk.node.node-ports] on `definition.inputs` and `definition.outputs`.

- **Authored configuration.** `node` and `instance` identify the saved entry. `connections` lists its incoming and outgoing references. `revision` identifies the saved graph.
- **Selected declaration.** `definition` is the registered type matching that instance and its package selection. `data_types` gives the payload descriptors and provenance for the bound ports. Use these fields for declared types, codecs and byte bounds.
- **Observed state.** Compare `revision` with `active_revision` and check `run_id` to identify the running graph. `owner_state` describes the owner process. `debug_capabilities` reports operation availability and reasons under the current run, graph opt-ins and owner admission.

For example, a visible `activation` input tells you which payload the type accepts. Debug publication additionally requires the instance’s explicit allowlist and an available operation on the active run. The [debug interface][doc:interfaces.servers.owner-node-debugging] defines the request and its run fences.

<a id="doc-sdk-node-debug-input-admission"></a>

## Debug input admission

An instance may declare `debug_inputs`, an optional array of up to 64 distinct registered input names (ASCII letters followed by letters, digits or underscores; at most 48 characters). Omission or `[]` disables debug publication. The successor instance schemas are `contract/node/{node-instance,saved-node-instance}.v3.schema.json`; the earlier pinned schemas remain immutable. This additive instance option does not change graph format `0.2.1` or payload versions. Save, Apply and Run the changed graph before using it.

The separate instance allowlist `debug_endpoints` names callable services and actions. It has the same name and count bounds as `debug_inputs` and defaults to empty. Save, Apply and Run to activate a change. An EOS actuator service also requires its selected Dispatcher part binding.

Only software nodes outside the Dispatcher layer may admit debug input; hardware and safety adapters reject it. EI admits registered runtime inputs. EOS admits supported native software inputs. A debug input receives the registered payload through the normal callback/queue and graph delivery. It cannot impersonate a hardware output, create a graph edge or grant movement authority. Downstream actuator commands still require normal Dispatcher admission. A successful debug reply means input acceptance, not physical completion. Remove the allowlist and Apply/Run to close the input.

```json
{
  "node_type": "ei.system.transfer.trigger@v0.2",
  "debug_inputs": ["activation"],
  "inputs": {
    "activation": {
      "node": "isos/ui/button/trigger",
      "output": "activation"
    }
  }
}
```

<!-- doc-links:start -->
[doc:interfaces]: <../../api.md>
[doc:interfaces.servers.owner-node-debugging]: <../server/isos.md#doc-interfaces-servers-owner-node-debugging>
[doc:sdk.native]: <native.md>
[doc:sdk.node.graph-edges]: <data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-data-types]: <../type/descriptors.md#doc-sdk-node-node-data-types>
[doc:sdk.node.node-ports]: <declaration.md#doc-sdk-node-node-ports>
[doc:sdk.node.registry-and-inspection:zh]: <../../../docs_cn/api/node/registry-and-inspection_cn.md>
[doc:sdk.node.type]: <declaration.md#doc-sdk-node-type>
[doc:sdk.node.unified-datatype-registration]: <../type/descriptors.md#doc-sdk-node-unified-datatype-registration>
<!-- doc-links:end -->
