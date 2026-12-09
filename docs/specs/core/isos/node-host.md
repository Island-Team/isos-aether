<a id="isos-node-sdk-runtime"></a>

# Built-in discovery and external worker hosting

[Graph deployment and process supervision][doc:design.isos] · [Node authoring][doc:sdk.isos] · [External worker][doc:sdk.isos] · [中文][doc:design.isos.sdk:zh]

IsOS separates compiled node declarations, generic lifecycle infrastructure and owner services. Built-in leaf modules under `crates/isos-node/<layer>/<group>/<node>.rs` own settings, ports and node-specific behavior. `crates/isos-node-sdk/` adapts shared Rust node infrastructure to IsOS declarations and the external UI worker protocol. `crates/isos/` retains saved graphs, verified packages, Apply, run identity, HTTP/WebSocket transport and direct-child supervision.

## Discovery and ownership

The built-in build script discovers trusted source leaves deterministically and generates module wiring and the compiled inventory. A new ordinary leaf requires no second catalog entry or central constructor edit. Discovery validates identity and placement; it does not scan package directories at runtime. Inspection compiles declarations without starting workers or acquiring resources.

Button and Vision retain their existing registered identities, ports and workbench adapters. The button translates admitted operator intent into an activation through the existing EI/EOS route. Vision consumes admitted image data for presentation. Their node-owned bindings describe supported operations; neither SDK metadata nor a matching payload authorizes an additional route. Server handlers keep revision, path, active-run and caller admission checks.

## Shared infrastructure and worker hosting

`crates/node-sdk/` owns reusable typed declarations, schema compilation, registry validation, bounded publication and local lifecycle hosting. The IsOS and EOS SDKs provide owner-specific adapters. EI uses the same authoring shape through its Python SDK. This common shape does not make their transports or scheduling interchangeable.

The external IsOS SDK host binds the selected private Unix socket and implements the existing fenced health/input/read/stop exchange. Settings and payloads are validated before application callbacks. Reads expose declared output values, while independent HTTP inputs remain subject to the manager's current admission. Contributed external nodes do not gain generic graph delivery from local SDK publication. A worker Stop reply is only part of the evidence: the manager still confirms child exit before reporting completion.

Each worker is a direct child of its owning manager. Runtime failure, malformed data, stale identity and cleanup failure remain observable rejections or unconfirmed lifecycle outcomes. SDK host state cannot replace manager readiness, persisted run receipts or Stop proof. Lifecycle callbacks must cooperate with shutdown; the synchronous local API starts no implicit timer or task executor.

The manager captures bounded stdout and stderr from each external UI worker. It assigns node and run identity from the launch receipt before writing to its rotating files. The SDK sends structured severity, event, message and optional port on stderr. A worker's ordinary stdout is informational and ordinary stderr is a warning. Each stream admits up to 16 complete lines per one-second capture window and reports additional dropped lines. Worker-supplied identity fields cannot attribute a record to a different run or node.

The owner rechecks each live worker's health independently and records health transitions. Each health exchange has a 500 ms deadline. A timed-out observation can recover on the next successful probe. A failed or uncertain operation is returned to its caller without replay. An exited worker remains unavailable for the current Run. Stop attempts the remaining workers even when one worker's Stop is unconfirmed.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Graph deployment and process supervision][doc:design.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Graph admission and deployment lifecycle](deployment.md)
  - [IsOS build and deployment preparation](init.md)
  - [Log aggregation design](logs.md)
  - [IsOS node SDK and external workers](node-sdk.md)
  - [Package manager design](packages.md)
  - [Model control of simulated robots](robot.md)
  - [Workbench design](workbench.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <../isos.md>
[doc:design.isos.sdk:zh]: <../../../../docs_cn/specs/core/isos/node-host_cn.md>
[doc:project]: <../../../../README.md>
[doc:sdk.isos]: <node-sdk.md>
<!-- doc-links:end -->
