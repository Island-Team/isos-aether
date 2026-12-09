# P01 frozen verification cases

[中文][doc:crates.isos.tests.fixtures.package-verification:zh]

These design fixtures support the [IsOS verification contract][doc:sdk.package.verified-package-admission]. `cases.json` fixes the exact pin, operation, mutation, classification and graph/process invariants. The implementation test builder creates a tiny executable, resource descriptor, asset, and schema `0.2.1` release with computed hashes under fresh `ISOS_HOME`; placeholder digests are never accepted. Each negative case mutates one byte, mode, link or identity after creating the positive bundle. Cases marked `recheck` run through Apply and Run as well as package APIs.

For every failure assert no partial store publication, unchanged saved graph bytes/revision, unchanged active revision and child PID, and sanitized response/log without source path or raw stderr. On success assert receipt schema 2, exact release/payload/sidecar digests, owner-only metadata, pinned sidecar and no deployment activation. An unrelated corrupt installed package cannot affect a graph that does not pin it. The owning core validates device semantics; IsOS checks declared paths and bytes.

[中文契约][doc:sdk.package.verified-package-admission:zh]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification:zh]: <README_cn.md>
[doc:project]: <../../../../../README.md>
[doc:sdk.package]: <../../../../../docs/api.md#doc-api-packages>
[doc:sdk.package.verified-package-admission]: <../../../../../docs/api/server/package-admission.md#doc-sdk-package-verified-package-admission>
[doc:sdk.package.verified-package-admission:zh]: <../../../../../docs_cn/api/server/package-admission_cn.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
