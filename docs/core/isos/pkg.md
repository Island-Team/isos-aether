# Package admission design

[Core overview][doc:design.isos] · [Package contract][doc:sdk.package] · [Operator workflow][doc:packages]

## Graph admission and runtime selection

Graph admission rechecks the exact package pin, receipt, release and payload digests, type sidecar, resource IDs, owner and lifecycle capability. Apply fingerprints selected package configuration and external requirements. Run rechecks those inputs before launching verified entrypoints. Uninstall checks registered profile selections, applied deployment graphs and active uses, rejecting removal when reference inspection fails. Arbitrary un-applied graph-pool drafts are not scanned.

Package names and executable filenames do not choose special runtime code. Contribution declarations select a generic owner path. IsOS owns verification and direct children; EI and EOS revalidate their semantic contributions. A valid package never grants actuator authority: EOS Dispatcher still decides command admission.

## Profile selection and shared storage

A launch profile persists graph binding and exact package selections in an isolated home. Shared storage retains releases by package ID and version; runtime catalogs accept only the selected version. Graph summarization and deployment admission reject multiple versions of one ID. Apply fingerprints selections and Run rechecks them; changing selections requires stopped owners and another Apply. Multi-package sync verifies all required releases before committing selections, preserving old selections on failure while retaining verified downloads as cache.

Store-level locks coordinate shared writes and uninstall. Uninstall inspects profile selections and deployment state across registered homes. A profile does not select another product executable: graph product bounds and package manifest compatibility are independently checked against the current build. The [operator guide][doc:packages.profiles] owns commands and directory defaults.

## Updates and compatibility limits

Package update discovery starts at the highest installed stable version of each distinct verified package ID, probes only contiguous approved patch releases, and stops at the first absent patch or after 32 requests. The bounded discovery snapshot does not authorize installation: upgrade rechecks installed inventory and refetches the selected exact release, then applies the same asset-bound consent and install verifier. New versions are side by side; graph pins and running workers do not change.

The support map reports independently versioned product and contract identities. Current manifest admission consumes that map, while graph and owner validation still use their current validators. Exact dependency closures are resolved before approval and verified at runtime. A version-range dependency solver, graph/package transaction, offline trust cache and signed registry trust root are not implemented. Wider admission consolidation, portable host selection and registry trust gates are [target architecture][doc:system.overview.isos].

Public metadata and assets must exclude hardware identities, credentials, calibration and field evidence. The private source repository is not itself a package registry. Historical qualification and reproduction commands are in [verification records][doc:versions].

[中文][doc:design.isos.pkg:zh]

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
  - [Model control of simulated robots](robot.md)
  - [IsOS runtime design](runtime.md)
  - [IsOS node SDK runtime](sdk.md)
- Subfolders:
  - [ui/](ui/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <README.md>
[doc:design.isos.pkg:zh]: <../../../docs_cn/core/isos/pkg_cn.md>
[doc:packages]: <../../package.md>
[doc:packages.profiles]: <../../package.md#doc-packages-profiles>
[doc:project]: <../../../README.md>
[doc:sdk.package]: <../../api/sdk/package.md>
[doc:system.overview.isos]: <../../architecture.md#doc-system-overview-isos>
[doc:versions]: <../../changelog.md>
<!-- doc-links:end -->
