# Core modules

The first part of a node type ID is its core namespace, which identifies the execution owner. Each owner guide maps its runtime mechanisms and authoring interfaces to the module pages.

- **[Island OS (IsOS) manager][doc:design.isos]** (`isos`) verifies packages and turns saved graphs into supervised deployments.
- **[Embodied Intelligence (EI)][doc:design.ei]** (`ei`) turns observations and operator goals into context, plans, and action requests.
- **[Embodied OS (EOS)][doc:design.eos]** (`eos`) connects graphs to devices and simulators, retains observations, and admits actuator commands.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Runtime specifications][doc:design]

**Read next:**

- [Context, inference and mission execution][doc:design.ei]
- [Hardware resources and command admission][doc:design.eos]
- [Graph deployment and process supervision][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Built-in nodes](node.md)
- Subfolders:
  - [core/](core/)
  - [node/](node/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../specs.md>
[doc:design.ei]: <core/ei.md>
[doc:design.eos]: <core/eos.md>
[doc:design.isos]: <core/isos.md>
[doc:project]: <../../README.md>
<!-- doc-links:end -->
