<a id="isos-runtime-design"></a>

# IsOS manager design

IsOS owns graph persistence, exact package admission, Apply and deployment identity. This directory explains decisions, state transitions, dataflow and implementation limits. Public contracts live in [API][doc:interfaces.server.isos], [nodes][doc:nodes.isos] and [packages][doc:sdk.package]; operator procedures live in [first use][doc:isos.first-use].

| Design | Scope |
| --- | --- |
| [Architecture][doc:system.overview.isos] | Current owner responsibilities and supported foundations. |
| [Runtime][doc:design.isos.runtime] | Graph admission, Apply, launch, readiness, reconnect and Stop. |
| [Node SDK][doc:design.isos.sdk] | Compiled built-in discovery, shared Rust infrastructure and external worker hosting. |
| [Packages][doc:design.isos.pkg] | Verification algorithm, immutable inventory and admission limits. |
| [Logs][doc:design.isos.logger] | Producer ownership, durable aggregation and cursor recovery. |
| [WebUI][doc:design.isos.ui.webui] | Client projections, editor generations and presentation state. |

[中文][doc:design.isos:zh]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Core runtime mechanisms][doc:design]

**Read next:**

- [Log aggregation design][doc:design.isos.logger]
- [Package admission design][doc:design.isos.pkg]
- [Model control of simulated robots][doc:design.isos.robot]
- [IsOS runtime design][doc:design.isos.runtime]
- [IsOS node SDK runtime][doc:design.isos.sdk]
- [Workbench design][doc:design.isos.ui.webui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/isos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Log aggregation design](logger.md)
  - [Package admission design](pkg.md)
  - [Model control of simulated robots](robot.md)
  - [IsOS runtime design](runtime.md)
  - [IsOS node SDK runtime](sdk.md)
- Subfolders:
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design]: <../README.md>
[doc:design.isos.logger]: <logger.md>
[doc:design.isos.pkg]: <pkg.md>
[doc:design.isos.robot]: <robot.md>
[doc:design.isos.runtime]: <runtime.md>
[doc:design.isos.sdk]: <sdk.md>
[doc:design.isos.ui.webui]: <ui/webui.md>
[doc:design.isos:zh]: <../../../docs_cn/core/isos/README_cn.md>
[doc:interfaces.server.isos]: <../../api/server/isos.md>
[doc:isos.first-use]: <../../start/isos.md>
[doc:nodes.isos]: <../../node/isos/README.md>
[doc:project]: <../../../README.md>
[doc:sdk.package]: <../../api/sdk/package.md>
[doc:system.overview.isos]: <../../architecture.md#doc-system-overview-isos>
<!-- doc-links:end -->
