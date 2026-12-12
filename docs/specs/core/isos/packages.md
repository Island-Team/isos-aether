# Package manager design

[中文][doc:design.isos.pkg:zh] | [Graph deployment and process supervision][doc:design.isos] > Package manager design

The IsOS package manager verifies a package from a catalog entry, supplied archive, or explicitly registered checkout. Source trust and verified snapshots support discovery alongside installed payloads and receipts. Installation writes the store. When a profile selects packages for a graph, admission resolves the exact selection and supplies the verified inputs to execution owners.

<a id="doc-design-isos-pkg-build-registration"></a>

## Build inputs and registration

The [system architecture][doc:system.overview.package-execution] shows how a verified package reaches its execution owner. The manager uses one registration path for a [package contribution][doc:sdk.package.contributions]. Three choices stay independent: which product build supplies the `isos` command, how the package enters the store, and which owner interface runs each contribution. An installed product uses its bundled owners and SDK by default. A development product uses its prepared source owners and SDK paths. The package verifier and graph selection rules are shared by both product forms.

**Authoring.** `isos-package.toml` is the common source entry for the guided builder. Each node target names an owner interface and a build target. Today the guided targets are the EI Python stage and the EOS v1 software library. An authorized checkout install invokes the same CLI’s `pkg build` when it finds the source entry. Checkouts using the custom `build.sh` entry can supply other supported interfaces through the same `release.json` manifest and archive. Declared EOS runtime services can ship alongside the node targets. See the [source entry and scaffold contract][doc:sdk.package.scaffolds].

**Registration.** The manager stages the archive from a signed release, a supplied manifest and payload, or an explicitly authorized checkout build. It checks any [generated catalog][doc:sdk.package.package-release-contract] against the release contributions before publishing the receipt. A source build can publish a development `source` slot. The manifest retains its numeric build version and the receipt records the source origin. The graph’s `source` selector therefore resolves to the verified development slot, while an exact numbered pin resolves to its selected named or UUID slot. The [operator workflow][doc:packages] owns the commands and approval steps.

**Host selection.** The selected contribution supplies its owner, implementation kind, versioned ABI or worker protocol, and any service binding. The manager resolves exact files, declarations and resource grants before passing them to the relevant owner. The owner validates the host capability, then loads the library, starts its child, or binds the selected service socket. Language, archive origin and successful installation confer no execution capability by themselves.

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

<a id="doc-design-isos-pkg-shared-registration"></a>

## Shared registration and runtime hosting

IsOS and EOS use `island-node-sdk` for reusable declaration, validation and local hosting mechanisms. EI translates Python declarations into the shared format. All three use `island-foundation` for lower-level primitives. EI uses its shipped Python facade for shared operations such as identities and clocks, and the shared transport contract for owner exchanges.

**Shared datatype registration.** The EI SDK passes serialized datatype descriptors, contributions and references through a bounded versioned binding to the Rust `island-node-sdk` validator. Source builds prepare the shared library, and the installed Python wheel carries it. Registration checks descriptor validity, identity and exact collisions. Owner-independent checks for complete node declarations are a separate migration step. The manager still verifies release receipts and bytes. Owners still decide which interfaces and routes they can admit. Registry validation consumes declarations as data, so validating an archive does not execute its node callbacks.

**Runtime boundary.** The EI SDK owns Python lifecycle callbacks, queues, scheduling and cancellation. IsOS and EOS use Rust SDK hosting mechanisms with the ABI, worker or service adapter each owner admits. Registry intake verifies static declarations. Owners instantiate the selected implementations and confirm Stop for the run.

### Protobuf build and catalog design

The package generator stages declared sources alongside canonical product Protobuf and available compiler includes. A digest-addressed source store deduplicates bytes. Each snapshot has a path-to-digest index and a read-only import tree. IsOS verifies cached bytes before reuse and publishes complete snapshots through a staged rename. Dependencies in the release manifest participate in package selection. Protobuf import resolution uses the staged package, product, and compiler sources.

For plain Protobuf, the generator projects candidate payloads and reads SDK port declarations. It retains the referenced types and explicit standalone exports. The reviewed lock binds resolved inputs, type identities, and public port profiles. Build compiles against that lock, checks the exported node declarations, and writes the catalogs into the archive. Verify recomputes type usage and port profiles from the release contributions. The foundation catalog projects shared metadata while each owner retains route admission and runtime authority.

The [package build guide][doc:sdk.package.scaffolds] describes Protobuf source staging and lock review. The [release manifest][doc:sdk.package.package-release-contract] defines the generated catalog and its verification rules.

## Graph admission and Check

Admission collects pins from the selected graph, verifies their stored receipts and payloads, then resolves type placement, resource IDs, and implementation bindings. It checks the selected setup reader, graph-reading runtime, and transport children against the required versions and capabilities before spawn. The manager sorts diagnostics by graph pointer and, for reader failures, by binary role and feature ID. It passes the exact verified inputs in the run-bound handoff. EI and EOS still validate their contributions and report readiness. EOS Dispatcher controls command admission. See the [reader identity and diagnostic contract][doc:sdk.package.verification] and [process handoff][doc:interfaces.server.isos.bound-package-process-handoff].

Package configuration Check resolves the exact package and configuration scope, verifies the checker and its runtime, and copies declared file inputs into read-only snapshots. The manager fingerprints the parsed values and mounted bytes so formatting changes can preserve a passing Check result. Concurrent checks for matching inputs can reuse a completed outcome. A later explicit attempt after rejection can execute again. Apply can reuse only a passing result for the exact selection. It records the saved revision and selected inputs, which Run rechecks independently before launching. Explicit Check history records a bounded outcome for the verified slot separately from the receipt used by Apply. See the [checker interface][doc:sdk.package.configuration].

## Managed qualification replay

Check and checked release exercise the actual owner APIs in an isolated installation. The manager selects replay lanes from the verified contribution declarations and the candidate graphs. Software probes share target selection and payload validation. The validator resolves port types from canonical SDK descriptors and verified contributions of the packages selected by the graph. The owner lane supplies the observations, admission decisions, and cleanup evidence specific to its route. See the [package SDK contract][doc:sdk.package.qualification] for probe formats and supported routes.

```mermaid
flowchart LR
    A["Verify the candidate archive, package selection, and graph"] --> B["Select replay lanes and Apply"]
    B --> C{"Shared hardware and software graph?"}
    C -->|Yes| D["Run once and exercise all selected lanes"]
    C -->|No| E["Run and exercise each selected lane separately"]
    D --> F["Confirm Stop for the run"]
    E --> F
    F --> G["Retain run, probe, and owner evidence"]
```

Each run binds requests to the selected owner and run identity. Direct probes exercise typed values and rejection through the owner. Routed EOS probes correlate advancing retained source samples with the software output on the same run. The manager checks Stop and collects any lane-specific post-Stop evidence before accepting replay. The [operator guide][doc:packages.qualification-and-publication] covers how that result gates publication.

**Planned authoring coverage.** Extend the common source entry to describe build targets for supported hosts beyond the two guided presets. Authors should be able to keep their toolchain, declare the versioned interface in one entry, and use the same CLI to build, register and inspect the resulting package. Preserve the existing custom archive workflow for compatible packages.

**Planned release parity.** Add a qualification matrix keyed by owner interface, supported platform and product build. Replay the same digest-bound package and graph through installation, inventory inspection, graph Check, Apply, typed Run probes, and confirmed Stop with both a source-built CLI and the corresponding installed release. Hide the product checkout during the installed replay and use only the bundle’s shipped owners. Record the installed receipt, selected host and capabilities, graph revision and Run/Stop evidence. Verify rejection for absent capabilities, incompatible ABIs and missing service bindings through the same CLI. The existing product gate covers an external EI Python worker; the existing package replay covers EI Python, EOS v1 software and selected EOS hardware service profiles. Remaining supported interfaces, including EI native libraries and direct executable stages, need their own managed replay cases before the full matrix can be claimed.

## Updates and removal

Signed update discovery starts from the highest installed version for each verified identity. It checks successive patches in the current authority’s verified cache and stops at a gap or an unsupported patch. A candidate goes through exact install planning and approval. Existing graphs retain their selected pins.

Reviewed uninstall identifies the target by exact store slot and receipt digest. Under the removal locks, the manager verifies the receipt again and checks registered profiles, applied graphs, and active runs. Failed reference inspection blocks removal. Unapplied graph-pool drafts are outside this scan.

Start with the [packages module](../../../../crates/isos-server/src/domain/packages/mod.rs), [install planner](../../../../crates/isos-server/src/domain/packages/plan.rs), and [qualification replay](../../../../crates/isos-server/src/domain/packages/replay.rs). See the [contribution guide][doc:contributing.verify-the-changed-boundary] for boundary checks.

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.isos]: <../isos.md>
[doc:design.isos.pkg:zh]: <../../../../docs_cn/specs/core/isos/packages_cn.md>
[doc:interfaces.server.isos.bound-package-process-handoff]: <../../../api/server/isos.md#doc-interfaces-server-isos-bound-package-process-handoff>
[doc:packages]: <../../../start/packages.md>
[doc:packages.qualification-and-publication]: <../../../api/package/qualification.md#doc-packages-qualification-and-publication>
[doc:sdk.package.configuration]: <../../../api/package/configuration.md>
[doc:sdk.package.contributions]: <../../../api/package/contributions.md>
[doc:sdk.package.package-release-contract]: <../../../api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <../../../api/package/qualification.md>
[doc:sdk.package.scaffolds]: <../../../api/package/scaffolds.md>
[doc:sdk.package.verification]: <../../../api/server/package-admission.md>
[doc:system.overview.package-execution]: <../../../architecture.md#doc-system-overview-package-execution>
<!-- doc-links:end -->
