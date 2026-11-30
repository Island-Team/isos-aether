# Core runtime mechanisms

From the [system architecture][doc:system.overview], continue here to understand how the component responsibilities are implemented. Core design explains runtime mechanisms: how state is admitted and retained, how work is scheduled, and how failure and Stop propagate. These pages help contributors understand or change an implementation; public extension requirements remain in the [SDK][doc:sdk].

Choose [IsOS manager design][doc:design.isos] for graph admission and deployment supervision, [EI design][doc:design.ei] for cognition and Mission execution, or [EOS design][doc:design.eos] for hardware resources and Dispatcher admission. Follow each component overview into its focused mechanisms after understanding its lifecycle.

[IsOS][doc:design.isos] · [EI][doc:design.ei] · [EOS][doc:design.eos]

Each page owns its module’s algorithms, state, concurrency and limits. [Architecture][doc:system.overview] owns system dataflow; [contributing][doc:contributing.documentation-ownership] owns documentation boundaries.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [EI core][doc:design.ei]
- [EOS runtime design][doc:design.eos]
- [IsOS manager design][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Subfolders:
  - [ei/](ei/README.md)
  - [eos/](eos/README.md)
  - [isos/](isos/README.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.documentation-ownership]: <../contributing.md#doc-contributing-documentation-ownership>
[doc:design.ei]: <ei/README.md>
[doc:design.eos]: <eos/README.md>
[doc:design.isos]: <isos/README.md>
[doc:docs]: <../README.md>
[doc:project]: <../../README.md>
[doc:sdk]: <../api/sdk.md>
[doc:system.overview]: <../architecture.md>
<!-- doc-links:end -->
