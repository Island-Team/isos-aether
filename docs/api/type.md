# Datatype interfaces

A datatype is a payload contract shared by built-in nodes and external packages. Its descriptor defines the exact versioned ID, meaning, encoding, shape, and byte bound. Ports reference the descriptor by ID.

[API overview][doc:interfaces] · [Node interfaces][doc:sdk.node] · [External packages][doc:sdk.package] · [Core servers][doc:interfaces.servers] · [中文][doc:types:zh]

## Find a datatype

| What you need | Where to look |
| --- | --- |
| Declare or register a type | [Descriptors and registration][doc:types.descriptors] |
| Find existing descriptor IDs | [Built-in descriptor catalog][doc:design.catalog-types] |
| Look up payload fields or units | [Cognition][doc:types.cognition], [hardware][doc:types.hardware], or [scene][doc:types.scene] |
| Supply a type from an external package | [Package contributions][doc:sdk.package.contributions] and [payload bindings][doc:sdk.package.bindings] |

## Use a datatype between node ports

1. **Choose or define a type.** Reuse a descriptor with the right semantics, or register a new exact, versioned ID. External packages declare their descriptors in `node_contributions.data_types`.
2. **Declare the ports.** Set `data_type` to the same exact ID on the output and the receiving input. Each port also declares its transport and delivery contract.
3. **Connect and check.** In the saved graph, point the receiving input at the source node and output port. IsOS checks port compatibility and route availability using the [connection rules][doc:sdk.node.graph-edges]. At runtime, the receiving owner checks the payload against the descriptor and its admission rules.

For example, the IsOS button publishes [`button_activation@v0.2`][doc:types.button-activation] on its `activation` output. The demo graph connects it to the EI trigger’s `activation` input. The shared ID defines what both ports mean by the payload. Delivery also depends on the supported transport and owner admission for that route. See the [saved graph example][doc:sdk.node.node-profile-in-the-saved-graph].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [API reading map][doc:interfaces]

**Read next:**

- [Datatype descriptors and registration][doc:types.descriptors]
- [Built-in descriptor catalog][doc:design.catalog-types]
- [Shared EI cognition data types][doc:types.cognition]
- [Shared hardware payloads][doc:types.hardware]
- [Scene data types][doc:types.scene]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Node authoring overview](node.md)
  - [Package authoring and registry contracts](package.md)
  - [Server interfaces](server.md)
- Subfolders:
  - [node/](node/)
  - [package/](package/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.catalog-types]: <type/catalog.md>
[doc:interfaces]: <../api.md>
[doc:interfaces.servers]: <server.md>
[doc:project]: <../../README.md>
[doc:sdk.node]: <node.md>
[doc:sdk.node.graph-edges]: <node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.node-profile-in-the-saved-graph]: <node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.package]: <package.md>
[doc:sdk.package.bindings]: <package/bindings.md>
[doc:sdk.package.contributions]: <package/contributions.md>
[doc:types.button-activation]: <type/catalog.md#doc-types-button-activation>
[doc:types.cognition]: <type/cognition.md>
[doc:types.descriptors]: <type/descriptors.md>
[doc:types.hardware]: <type/hardware.md>
[doc:types.scene]: <type/scene.md>
[doc:types:zh]: <../../docs_cn/api/type_cn.md>
<!-- doc-links:end -->
