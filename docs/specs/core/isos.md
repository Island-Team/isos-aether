<a id="isos-runtime-design"></a><a id="isos-manager-design"></a>

# Graph deployment and process supervision

[中文][doc:design.isos:zh] | [System architecture][doc:system.overview] > Graph deployment and process supervision

The Island OS (IsOS) manager turns a saved graph into a supervised deployment. It owns the `isos` node namespace, verifies exact package selections, and checks and applies the saved graph. For each Run it assigns an identity and coordinates owner startup and Stop.

Public contracts live in [the application programming interface (API)][doc:interfaces.server.isos], [nodes][doc:nodes.isos] and [packages][doc:sdk.package]; operator procedures live in [first use][doc:isos.first-use].

**Deployment.** The manager owns initialization, admission and supervision.

- **Architecture.** Manager and owner responsibilities across the platform.
- **[Deployment lifecycle][doc:design.isos.runtime].** Build inventories, Check, Apply, Run, readiness, supervision, and Stop.

**Hosting and packages.** The manager supplies verified package inputs to all three cores. For an IsOS-owned external UI node, it binds the selected executable to a run-scoped Unix socket and supervises the direct child through Stop. It separately supervises declared package services selected by EOS hardware. The EOS owner retains device admission on that path.

- **[Built-in discovery and external worker hosting][doc:design.isos.sdk].** Compiled built-in discovery, shared Rust infrastructure and external worker hosting.
- **[Package verification and inventory][doc:design.isos.pkg].** Verification algorithm, immutable inventory and admission limits.

**Operator projections.** Logs and the Workbench expose manager and owner state.

- **[Log aggregation and cursor recovery][doc:design.isos.logger].** Producer ownership, durable aggregation and cursor recovery.
- **[Graph editing and workbench state][doc:design.isos.ui.webui].** Client projections, editor generations and presentation state.
- **[Model control of simulated robots][doc:design.isos.robot].** Trace a model decision to the simulated actuator.

**Authoring.** The SDK declares built-in and external IsOS nodes.

- **[IsOS node software development kit (SDK)][doc:sdk.isos].** Node declarations, local routing, and the external worker interface.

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
[doc:nodes.isos]: <../../architecture.md#doc-specs-nodes-isos>
[doc:sdk.isos]: <isos/node-sdk.md>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:system.overview]: <../../architecture.md>
<!-- doc-links:end -->
