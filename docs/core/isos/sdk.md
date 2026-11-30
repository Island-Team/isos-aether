# IsOS node SDK runtime

[IsOS runtime][doc:design.isos] · [Node authoring][doc:sdk.isos] · [External worker][doc:sdk.isos] · [中文][doc:design.isos.sdk:zh]

IsOS separates compiled node declarations, generic lifecycle infrastructure and owner services. Built-in leaf modules under `crates/isos-node/<layer>/<group>/<node>.rs` own settings, ports and node-specific behavior. `crates/isos-node-sdk/` adapts shared Rust node infrastructure to IsOS declarations and the external UI worker protocol. `crates/isos/` retains saved graphs, verified packages, Apply, run identity, HTTP/WebSocket transport and direct-child supervision.

## Discovery and ownership

The built-in build script discovers trusted source leaves deterministically and generates module wiring and the compiled inventory. A new ordinary leaf requires no second catalog entry or central constructor edit. Discovery validates identity and placement; it does not scan package directories at runtime. Inspection compiles declarations without starting workers or acquiring resources.

Button and Vision retain their existing registered identities, ports and workbench adapters. The button translates admitted operator intent into an activation through the existing EI/EOS route. Vision consumes admitted image data for presentation. Their node-owned bindings describe supported operations; neither SDK metadata nor a matching payload authorizes an additional route. Server handlers keep revision, path, active-run and caller admission checks.

## Shared infrastructure and worker hosting

`crates/node-sdk/` owns reusable typed declarations, schema compilation, registry validation, bounded publication and local lifecycle hosting. The IsOS and EOS SDKs provide owner-specific adapters. EI uses the same authoring shape through its Python SDK. This common shape does not make their transports or scheduling interchangeable.

The external IsOS SDK host binds the selected private Unix socket and implements the existing fenced health/input/read/stop exchange. Settings and payloads are validated before application callbacks. Reads expose declared output values, while independent HTTP inputs remain subject to the manager's current admission. Contributed external nodes do not gain generic graph delivery from local SDK publication. A worker Stop reply is only part of the evidence: the manager still confirms child exit before reporting completion.

Each worker is a direct child of its owning manager. Runtime failure, malformed data, stale identity and cleanup failure remain observable rejections or unconfirmed lifecycle outcomes. SDK host state cannot replace manager readiness, persisted run receipts or Stop proof. Lifecycle callbacks must cooperate with shutdown; the synchronous local API starts no implicit timer or task executor.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS manager design][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [IsOS manager design](README.md)
  - [Log aggregation design](logger.md)
  - [Package admission design](pkg.md)
  - [Model control of simulated robots](robot.md)
  - [IsOS runtime design](runtime.md)
- Subfolders:
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <README.md>
[doc:design.isos.sdk:zh]: <../../../docs_cn/core/isos/sdk_cn.md>
[doc:project]: <../../../README.md>
[doc:sdk.isos]: <../../api/sdk/isos.md>
<!-- doc-links:end -->
