<a id="isos-runtime-design"></a><a id="isos-manager-design"></a>

# Graph deployment and process supervision

The Island OS (IsOS) manager, which owns the `isos` node namespace, turns a saved graph into a supervised deployment. It verifies the selected packages, checks and applies the graph, assigns a run identity, and coordinates startup and Stop for the configured owners.

Public contracts live in [the application programming interface (API)][doc:interfaces.server.isos], [nodes][doc:nodes.isos] and [packages][doc:sdk.package]; operator procedures live in [first use][doc:isos.first-use].

**Deployment.** The manager owns initialization, admission and supervision.

- **[Architecture][doc:system.overview.isos].** Whole-core target, current foundation and future priorities.
- **[Deployment lifecycle][doc:design.isos.runtime].** Build inventories, Check, Apply, Run, readiness, supervision, and Stop.

**Hosting and packages.** The manager checks software contributions and supervises verified workers.

- **[Built-in discovery and external worker hosting][doc:design.isos.sdk].** Compiled built-in discovery, shared Rust infrastructure and external worker hosting.
- **[Package verification and inventory][doc:design.isos.pkg].** Verification algorithm, immutable inventory and admission limits.

**Operator projections.** Logs and the Workbench expose manager and owner state.

- **[Log aggregation and cursor recovery][doc:design.isos.logger].** Producer ownership, durable aggregation and cursor recovery.
- **[Graph editing and workbench state][doc:design.isos.ui.webui].** Client projections, editor generations and presentation state.
- **[Model control of simulated robots][doc:design.isos.robot].** Trace a model decision to the simulated actuator.

**Authoring.** The SDK declares built-in and external IsOS nodes.

- **[IsOS node software development kit (SDK)][doc:sdk.isos].** Node declarations, local routing, and the external worker interface.

[中文][doc:design.isos:zh]

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Context, inference and mission execution](ei.md)
  - [Hardware resources and command admission](eos.md)
- Subfolders:
  - [ei/](ei/)
  - [eos/](eos/)
  - [isos/](isos/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.logger]: <isos/logs.md>
[doc:design.isos.pkg]: <isos/packages.md>
[doc:design.isos.robot]: <isos/robot.md>
[doc:design.isos.runtime]: <isos/deployment.md>
[doc:design.isos.sdk]: <isos/node-host.md>
[doc:design.isos.ui.webui]: <isos/workbench.md>
[doc:design.isos:zh]: <../../../docs_cn/specs/core/isos_cn.md>
[doc:interfaces.server.isos]: <../../api/server/isos.md>
[doc:isos.first-use]: <../../start.md>
[doc:nodes.isos]: <../../specs.md#doc-specs-nodes-isos>
[doc:sdk.isos]: <isos/node-sdk.md>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:system.overview.isos]: <../../architecture.md#doc-system-overview-isos>
<!-- doc-links:end -->
