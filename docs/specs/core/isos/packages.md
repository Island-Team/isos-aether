# Package manager design

[Graph deployment and process supervision][doc:design.isos] · [Package SDK][doc:sdk.package] · [Operator guide][doc:packages] · [中文][doc:design.isos.pkg:zh]

The IsOS package manager turns a catalog entry, an archive, or an explicitly registered checkout into a verified package selection. It maintains three kinds of state: source trust and verified snapshots, installed payloads and receipts, and per-profile graph selections. Discovery reads the first two. Install changes the store. Graph admission consumes the exact selection and hands verified inputs to the execution owners.

## Catalog to installed receipt

Source registration records trust settings. Refresh or offline import authenticates the snapshot against the configured origin and its revision floor. A mirror supplies the envelope through another transport while the origin still determines trust and cache identity. Refresh replaces the cache only after verification. Failed refresh leaves the last verified snapshot on disk, with its existing freshness limits.

The planner resolves every exact dependency from the selected signed snapshot and orders dependencies before consumers. The approval digest binds the plan to the snapshot and selected releases. Execution rebuilds the plan with the current verified snapshot and compares the approval before acquisition. For each entry it rechecks reusable installed slots or passes the selected archive through the verifier.

```mermaid
flowchart TD
    A["Origin, mirror, or offline index"] --> B["Verify signature, source, and revision"]
    B --> C["Commit the verified source snapshot"]
    C --> D["Resolve and order the exact dependency closure"]
    D --> E["Rebuild the plan and match approval"]
    E --> F{"Matching verified slot?"}
    F -->|Yes| G["Reuse the installed receipt"]
    F -->|No| H["Verify archive and stage the payload"]
    H --> I["Publish the slot and receipt"]
    I --> J["Verify the full closure before saving graph selection"]
    G --> J
```

Named slots use the original manifest ID and version. UUID slots use UUID and version, retain the original manifest ID, and verify the established Center authority. Receipts bind checked release metadata, payload bytes and any signed acquisition evidence. Local source installation feeds its build output through archive verification. A local link records a payload fingerprint that must still match on use. The store uses locks and staged publication to protect installed slots. A failed multi-package sync preserves the previous profile selection and can retain verified downloads for retry.

## Graph admission and Check

Admission collects pins from the selected graph, verifies their stored receipts and payloads, then resolves type placement, resource IDs, and implementation bindings. It checks the selected setup reader, graph-reading runtime, and transport children against the required versions and capabilities before spawn. The manager sorts diagnostics by graph pointer and, for reader failures, by binary role and feature ID. It passes the exact verified inputs in the run-bound handoff. EI and EOS still validate their contributions and report readiness. EOS Dispatcher controls command admission. See the [reader identity and diagnostic contract][doc:sdk.package.verification] and [process handoff][doc:interfaces.server.isos.bound-package-process-handoff].

Package configuration Check resolves the exact package and configuration scope, verifies the checker and its runtime, and copies declared file inputs into read-only snapshots. The manager fingerprints the parsed values and mounted bytes so formatting changes can preserve a passing Check result. Concurrent checks for matching inputs can reuse a completed outcome. A later explicit attempt after rejection can execute again. Apply can reuse only a passing result for the exact selection. It records the saved revision and selected inputs, which Run rechecks independently before launching. Explicit Check history records a bounded outcome for the verified slot separately from the receipt used by Apply. See the [checker interface][doc:sdk.package.configuration].

## Managed qualification replay

Check and checked release exercise the actual owner APIs in an isolated installation. The manager selects replay lanes from the verified contribution declarations and the candidate graphs. Software probes share target selection and payload validation. The validator resolves port types from canonical SDK descriptors and verified contributions of the packages selected by the graph. The owner lane supplies the observations, admission decisions, and cleanup evidence specific to its route. See the [package SDK contract][doc:sdk.package.qualification] for probe formats and supported routes.

```mermaid
flowchart TD
    A["Verify the candidate archive, package selection, and graph"] --> B["Select replay lanes and Apply"]
    B --> C{"Shared hardware and software graph?"}
    C -->|Yes| D["Run once and exercise all selected lanes"]
    C -->|No| E["Run and exercise each selected lane separately"]
    D --> F["Confirm Stop for the run"]
    E --> F
    F --> G["Retain run, probe, and owner evidence"]
```

Each run binds requests to the selected owner and run identity. Direct probes exercise typed values and rejection through the owner. Routed EOS probes correlate advancing retained source samples with the software output on the same run. The manager checks Stop and collects any lane-specific post-Stop evidence before accepting replay. The [operator guide][doc:packages.qualification-and-publication] covers how that result gates publication.

## Updates and removal

Signed update discovery starts from the highest installed version for each verified identity. It checks successive patches in the current authority’s verified cache and stops at a gap or an unsupported patch. A candidate goes through exact install planning and approval. Existing graphs retain their selected pins.

Reviewed uninstall identifies the target by exact store slot and receipt digest. Under the removal locks, the manager verifies the receipt again and checks registered profiles, applied graphs, and active runs. Failed reference inspection blocks removal. Unapplied graph-pool drafts are outside this scan.

Start with the [packages module](../../../../crates/isos/src/domain/packages/mod.rs), [install planner](../../../../crates/isos/src/domain/packages/plan.rs), and [qualification replay](../../../../crates/isos/src/domain/packages/replay.rs). See the [contribution guide][doc:contributing.verify-the-changed-boundary] for boundary checks.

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
  - [Built-in discovery and external worker hosting](node-host.md)
  - [IsOS node SDK and external workers](node-sdk.md)
  - [Model control of simulated robots](robot.md)
  - [Workbench design](workbench.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos.md>
[doc:design.isos.pkg:zh]: <../../../../docs_cn/specs/core/isos/packages_cn.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../../../api/server/isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:packages]: <../../../start/cli/packages.md>
[doc:packages.qualification-and-publication]: <../../../start/cli/packages.md#doc-packages-qualification-and-publication>
[doc:project]: <../../../../README.md>
[doc:sdk.package]: <../../../api/package.md>
[doc:sdk.package.configuration]: <../../../api/package/configuration.md>
[doc:sdk.package.qualification]: <../../../api/package/qualification.md>
[doc:sdk.package.verification]: <../../../api/server/package-admission.md>
<!-- doc-links:end -->
