# API reading map

API defines the shared node and datatype contracts, the interface for adding an external package, and each core’s server interface.

- [Nodes][doc:sdk.node] covers declarations, ports, lifecycle, and registration.
- [Datatypes][doc:types] covers descriptors, versioning, encoding, and registration.
- [External packages][doc:sdk.package] covers declaring, building, and qualifying a contribution.
- [Core servers][doc:interfaces.servers] covers the transport and messages for IsOS, EI, and EOS.

**Target, not fully implemented.** Every node, datatype, and external package uses the same platform extension contracts. The [runtime specifications][doc:design] document the current owner bindings and shipped implementations. [First use][doc:isos.first-use] covers installation and deployment.

[中文][doc:interfaces:zh]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [Node authoring overview][doc:sdk.node]
- [Package authoring and registry contracts][doc:sdk.package]
- [Server interfaces][doc:interfaces.servers]
- [Datatype interfaces][doc:types]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.2.md)
  - [Unified IsOS release](release.md)
  - [Runtime specifications](specs.md)
  - [IsOS first use](start.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <specs.md>
[doc:docs]: <README.md>
[doc:interfaces.servers]: <api/server.md>
[doc:interfaces:zh]: <../docs_cn/api_cn.md>
[doc:isos.first-use]: <start.md>
[doc:project]: <../README.md>
[doc:sdk.node]: <api/node.md>
[doc:sdk.package]: <api/package.md>
[doc:types]: <api/type.md>
<!-- doc-links:end -->
