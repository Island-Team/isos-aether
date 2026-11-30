# Built-in nodes

After the [repository introduction][doc:project], use this reference to choose capabilities for a graph. A built-in node is a repository-supplied declaration hosted by its owning component. Select nodes by their supported behavior and availability, then read their ports, settings and Stop behavior before wiring them. A compatible payload alone does not authorize an execution route.

[IsOS nodes][doc:nodes.isos] provide manager-owned capabilities, [EI nodes][doc:nodes.ei] provide cognition and execution composition, and [EOS nodes][doc:nodes.eos] provide hardware and low-level processing. To supply your own implementation, continue to the [SDK][doc:sdk]; to operate the resulting graph, follow [IsOS first use][doc:isos.first-use].

[IsOS][doc:nodes.isos] · [EI][doc:nodes.ei] · [EOS][doc:nodes.eos]

Related repository-supplied types share feature references. Each concrete type defines availability, ports, settings and specific behavior. [Shared types][doc:types] own reusable payloads; [SDK][doc:sdk] owns package authoring and direct libraries.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [EI built-in nodes][doc:nodes.ei]
- [EOS built-in nodes][doc:nodes.eos]
- [IsOS built-in nodes][doc:nodes.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: node</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Subfolders:
  - [ei/](ei/README.md)
  - [eos/](eos/README.md)
  - [isos/](isos/README.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:docs]: <../README.md>
[doc:isos.first-use]: <../start/isos.md>
[doc:nodes.ei]: <ei/README.md>
[doc:nodes.eos]: <eos/README.md>
[doc:nodes.isos]: <isos/README.md>
[doc:project]: <../../README.md>
[doc:sdk]: <../api/sdk.md>
[doc:types]: <../api/type.md>
<!-- doc-links:end -->
