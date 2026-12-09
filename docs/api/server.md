# Server interfaces

[Architecture][doc:system.overview] · [SDK][doc:sdk] · [Shared types][doc:types] · [中文][doc:interfaces.servers:zh]

| Server | Clients and transport | Contract |
| --- | --- | --- |
| [IsOS][doc:interfaces.server.isos] | Web/TUI/CLI over local HTTP/WebSocket; private manager IPC | Graphs, catalogs, packages, deployment control, owner handoffs, status, logs and monitoring |
| [EI][doc:interfaces.server.ei] | Private owner Unix HTTP; northbound WebSockets | Setup, lifecycle, node delivery, operator input, missions and snapshots |
| [EOS][doc:interfaces.server.eos] | Private owner HTTP, resource/service exchange and compatibility transports | Setup, command admission, results, observations and Stop |

<a id="identity-admission-and-failure"></a>
**Identity and admission:** Follow the receiving server's public or owner-local path form and transport checks. [Graph naming][doc:sdk.node.namespaces] defines identities; [architecture][doc:system.overview] defines collaboration. A shared payload does not establish an executable route.

<a id="doc-interfaces-servers-versions-and-compatibility"></a><a id="versions-and-compatibility"></a>
**Compatibility:** Each interface states its accepted protocol and capability requirements. [Version identities][doc:versions.current-version-identities] are independent; product upgrades do not select new package pins or silently migrate saved graphs.

<a id="doc-interfaces-servers-owner-node-debugging"></a>

The [deployment and data trace architecture][doc:system.overview.time-trace] explains how the owner contracts join a deployment, a graph endpoint and a publication.

## Shared owner node debugging

The private owner accepts `POST /v1/debug-read` and `POST /v1/debug-pub`, with numeric `schema_version:1`, its own `core`, matching `op`, exact `run_id`/`revision`, owner-local `node`, registered `port`, `after_sequence` and `payload`. IsOS selects the owner; each owner interface defines its local node-path form. These calls are not browser routes. The [IsOS debug contract][doc:interfaces.server.isos.post-apiisosv1nodesdebug] owns the public fields and replies; the [instance allowlist][doc:sdk.node.debug-input-admission] owns publication admission. The runtime reads existing retained publications or admits normal typed software input; hardware and Dispatcher inputs cannot be directly debug-published. Stop and stale identities reject. An unavailable or unsupported output is explicit rather than an invented empty observation.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [API reading map][doc:interfaces]

**Read next:**

- [Verified package admission][doc:sdk.package.verification]
- [EI server interfaces][doc:interfaces.server.ei]
- [EOS server interfaces][doc:interfaces.server.eos]
- [IsOS server interfaces][doc:interfaces.server.isos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Node authoring overview](node.md)
  - [Package authoring and registry contracts](package.md)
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
[doc:interfaces.server.ei]: <server/ei.md>
[doc:interfaces.server.eos]: <server/eos.md>
[doc:interfaces.server.isos]: <server/isos.md>
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <server/isos.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:interfaces.servers:zh]: <../../docs_cn/api/server_cn.md>
[doc:project]: <../../README.md>
[doc:sdk]: <node/authoring.md>
[doc:sdk.node.debug-input-admission]: <node/registry-and-inspection.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.namespaces]: <node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.package.verification]: <server/package-admission.md>
[doc:system.overview]: <../architecture.md>
[doc:system.overview.time-trace]: <../architecture.md#doc-system-overview-time-trace>
[doc:types]: <type.md>
[doc:versions.current-version-identities]: <../changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
