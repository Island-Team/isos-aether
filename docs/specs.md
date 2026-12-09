<a id="core-runtime-mechanisms"></a>

# Runtime specifications

The owner specs explain the algorithms, state, concurrency and limits behind a running graph. Choose the part of the graph lifecycle you are tracing.

- [How does a saved graph become a run?][doc:design.isos]
- [How do observations become context, plans and actions?][doc:design.ei]
- [How are hardware observations retained and commands admitted?][doc:design.eos]

See the [system architecture][doc:system.overview] for data flow across processes, the [node profile][doc:sdk.node] for declarations and saved instances, and the [built-in node reference][doc:nodes] for individual ports and settings.

Find implementation modules by responsibility in [Core modules][doc:design.core]. Browse shipped nodes by core, layer, and group in [Built-in nodes][doc:nodes].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [Built-in nodes][doc:nodes]
- [Core modules][doc:design.core]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [API reading map](api.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.2.md)
  - [Unified IsOS release](release.md)
  - [IsOS first use](start.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.core]: <specs/core.md>
[doc:design.ei]: <specs/core/ei.md>
[doc:design.eos]: <specs/core/eos.md>
[doc:design.isos]: <specs/core/isos.md>
[doc:docs]: <README.md>
[doc:nodes]: <specs/node.md>
[doc:project]: <../README.md>
[doc:sdk.node]: <api/node.md>
[doc:system.overview]: <architecture.md>
<!-- doc-links:end -->
