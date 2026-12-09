# Node authoring overview

[SDK overview][doc:sdk] · [Payload types][doc:types]

A node type describes what an execution owner implements. A saved node profile places one instance of that type in a graph. Use this contract to read a profile, declare a type or check which parts of a declaration a selected owner can execute. The [built-in node reference][doc:nodes] describes individual behaviors.

<a id="profile"></a><a id="profile--node-profile-in-the-saved-graph"></a><a id="doc-sdk-node-node-profile-in-the-saved-graph"></a>

## Node profile in the saved graph

[中文][doc:sdk.node.node-profile-in-the-saved-graph:zh] · [Node interfaces][doc:nodes] · [Instance][doc:sdk.node.saved-node-instance]

A profile is one entry in the saved graph’s `nodes` map. When reading a node, use the source that answers your question.

| Question | Where to look |
| --- | --- |
| What can this type accept or emit? | The [registered type][doc:sdk.node.type] declares settings, ports, interaction roles, service/action endpoints and implementation. |
| What did this graph select? | The [saved instance][doc:sdk.node.saved-node-instance] gives the path, type, selected settings, connections and any required package pin. |
| Can the selected installation admit the connection? | The [registry][doc:sdk.node.custom-node-registry-v023] combines verified packages and owner catalog claims. Apply checks the exact revision and route. |
| Which run is using it, and which operations are available? | [Node inspection][doc:sdk.node.inspection] reports the saved and active revisions, owner state and debug capabilities. |

**Follow one connection.** These two entries come from the [software demo](../../config/graph-pool/demo.nodes.json). The excerpt omits the graph envelope and other nodes.

```json
{
  "nodes": {
    "isos/ui/button/trigger": {
      "description": "Send a sample activation to the EI input",
      "label": "Send activation",
      "node_type": "isos.ui.button.trigger@v0.2"
    },
    "ei/bridge/input/trigger": {
      "description": "Receive button activation",
      "inputs": {
        "activation": {
          "node": "isos/ui/button/trigger",
          "output": "activation"
        }
      },
      "label": "EI input",
      "node_type": "ei.bridge.input.trigger@v0.2"
    }
  }
}
```

Read the destination first. The `inputs.activation` entry on `ei/bridge/input/trigger` names the source instance and its output. The [button declaration](../../crates/isos-node/ui/button/trigger.rs) and [EI input declaration](../../ei/node/bridge/input/trigger.py) both bind `button_activation@v0.2` to the `unix_socket` carrier and protocol `{owner:"isos", id:"button-activation", version:"1"}`. The EI declaration also names the button type and output as its ingress. During Run, the button publishes an [activation value][doc:types.button-activation] over that admitted connection. The [button reference][doc:nodes.isos.ui.input.button-group-interface] covers event handling and Stop.

## Find the contract you need

<a id="namespaces"></a><a id="doc-sdk-node-namespaces"></a><a id="doc-sdk-node-type"></a><a id="type"></a><a id="type--registered-node-type"></a><a id="ports"></a><a id="ports--node-ports"></a><a id="doc-sdk-node-node-ports"></a><a id="selectors"></a><a id="selectors--settings-and-selectors"></a><a id="doc-sdk-node-settings-and-selectors"></a><a id="extensions"></a><a id="doc-sdk-node-versioned-node-extensions"></a><a id="authoring"></a><a id="authoring--node-declaration-rules"></a><a id="doc-sdk-node-node-declaration-rules"></a>

**[Node declarations][doc:sdk.node.declaration].** Define the type ID, ports, settings, and implementation.

<a id="data_types"></a><a id="data_types--node-data-types"></a><a id="doc-sdk-node-node-data-types"></a><a id="doc-sdk-node-unified-datatype-registration"></a><a id="data_types--isolated-library-and-scene-descriptor-identities"></a><a id="edges"></a><a id="edges--graph-edges"></a><a id="doc-sdk-node-graph-edges"></a><a id="doc-sdk-node-publication-multiplicity"></a>

**[Node datatypes and connections][doc:sdk.node.data-and-connections].** Reuse a shared datatype and check whether two ports can connect.

<a id="registry"></a><a id="registry--custom-node-registry-v023"></a><a id="doc-sdk-node-custom-node-registry-v023"></a><a id="registry--package-and-core-registry-boundary"></a><a id="registry--implementation-forms"></a><a id="registry--data-and-carrier"></a><a id="doc-sdk-node-inspection"></a><a id="doc-sdk-node-debug-input-admission"></a>

**[Node registry and inspection][doc:sdk.node.registry-and-inspection].** Check what the selected owner supports and inspect or debug a running node.

<a id="instance"></a><a id="instance--saved-node-instance"></a><a id="doc-sdk-node-saved-node-instance"></a><a id="requirements"></a><a id="doc-sdk-node-requirements"></a><a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a><a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

**[Saved node instances][doc:sdk.node.saved-instances].** Configure a node, review graph requirements, or migrate a saved graph.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [API reading map][doc:interfaces]

**Read next:**

- [Author nodes and package extensions][doc:sdk]
- [Node declarations][doc:sdk.node.declaration]
- [Node port connections][doc:sdk.node.data-and-connections]
- [Node registry and inspection][doc:sdk.node.registry-and-inspection]
- [Saved node instances][doc:sdk.node.saved-instances]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Package authoring and registry contracts](package.md)
  - [Server interfaces](server.md)
  - [Datatype interfaces](type.md)
- Subfolders:
  - [node/](node/)
  - [package/](package/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces]: <../api.md>
[doc:nodes]: <../specs/node.md>
[doc:nodes.isos.ui.input.button-group-interface]: <../specs/node/isos/ui/button.md#doc-nodes-isos-ui-input-button-group-interface>
[doc:project]: <../../README.md>
[doc:sdk]: <node/authoring.md>
[doc:sdk.node.custom-node-registry-v023]: <node/registry-and-inspection.md#doc-sdk-node-custom-node-registry-v023>
[doc:sdk.node.data-and-connections]: <node/data-and-connections.md>
[doc:sdk.node.declaration]: <node/declaration.md>
[doc:sdk.node.inspection]: <node/registry-and-inspection.md#doc-sdk-node-inspection>
[doc:sdk.node.node-profile-in-the-saved-graph:zh]: <../../docs_cn/api/node_cn.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.registry-and-inspection]: <node/registry-and-inspection.md>
[doc:sdk.node.saved-instances]: <node/saved-instances.md>
[doc:sdk.node.saved-node-instance]: <node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.type]: <node/declaration.md#doc-sdk-node-type>
[doc:types]: <type.md>
[doc:types.button-activation]: <type/catalog.md#doc-types-button-activation>
<!-- doc-links:end -->
