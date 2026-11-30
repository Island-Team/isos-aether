# Shared data types

This catalog owns payloads reused across nodes and SDK interfaces. Registration provides neither an implementation nor a transport route. Descriptor identity, version, encoding and byte bounds belong to the [node contract][doc:sdk.node.node-data-types]. Payloads specific to one node remain in its owning reference.

**[Cognition][doc:types.cognition]:** context, semantic actions, inference and isolated policy values.

**[Hardware][doc:types.hardware]:** observations, actuator commands, images and point clouds.

**[Scene][doc:types.scene]:** depth, masks, cloud references and physical sensor metadata.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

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
  - [API reading map](README.md)
  - [Package and extension SDK](sdk.md)
  - [Server interfaces](server.md)
- Subfolders:
  - [sdk/](sdk/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:docs]: <../README.md>
[doc:project]: <../../README.md>
[doc:sdk.node.node-data-types]: <sdk/node.md#doc-sdk-node-node-data-types>
[doc:types.cognition]: <type/cognition.md>
[doc:types.hardware]: <type/hardware.md>
[doc:types.scene]: <type/scene.md>
<!-- doc-links:end -->
