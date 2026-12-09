# Verified package admission

[中文][doc:sdk.package.verification:zh] · [Package overview][doc:sdk.package]

Review how IsOS verifies installed bytes, reader capabilities and receipts.

<a id="verification"></a><a id="verification--verified-package-admission"></a><a id="doc-sdk-package-verified-package-admission"></a>

Pin the exact installed `{id,version}` in the saved graph. Relink explicitly when a linked payload changes. For a changed source checkout, run `pkg install --source <absolute-checkout> --allow-source-build` or explicitly refresh the source before Apply. Development builds can use uncommitted files. A failed rebuild preserves the previous installation. See [installation operations][doc:packages] and the [manager admission flow][doc:design.isos.pkg].

| Failure | Outcome | State effect |
| --- | --- | --- |
| Missing required generic contributions | `unsupported_package_contract` | No saved graph or active run change. |
| Invalid release, unsafe path, symlink, digest mismatch, or oversized metadata | Bounded package diagnostic with graph pointer and stage | No partial install or replacement. |
| Unknown registered type, placement, owner, or adapter | Typed admission diagnostic | No child spawn or graph publication. |
| Unknown resource ID or changed resource bytes | Typed resource diagnostic | No child spawn or graph publication. |
| Stale saved revision or run fence | Conflict diagnostic | No active replacement. |

Direct install/link errors use an empty graph pointer; graph-time errors use the actual selected node pointer. Diagnostics contain a stable code, stage, exact pin, sanitized message, and canonical pointer; they never expose local paths, raw metadata, or secrets. See [HTTP packages][doc:interfaces.server.isos.packages-http-api] for the response envelope.

<a id="verification--reader-and-feature-preflight"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a>

## Reader and feature preflight

Before Apply, Run, or Restart, select a reader that supports the graph version, full type IDs, and required features. Its capability reply must describe the bytes that will launch. Changes to the executable, interpreter, module tree, or package receipt require renewed admission. Prepare the selected interpreter before deployment. Preflight does not run `uv sync`. The external setup reply uses schema 3, and the IsOS HTTP API independently uses `"0.1.0"`.

<a id="verification--reader-identity-fields"></a>

## Reader identity fields

| Field | JSON type / unit | Purpose, absence and validation |
| --- | --- | --- |
| `supported_graph_versions` | nonempty array of unique strings / graph versions | Exact versions read by the selected binary. Required when the selected reader declares graph-version support. |
| `supported_node_type_versions` | nonempty array of unique strings / type suffixes | Exact suffixes read by the binary; never sufficient to admit a full type ID. |
| `supported_node_types` | array of unique full IDs / types | Built-in IDs implemented by the reader. A contributed type additionally requires a verified exact package pin and owner catalog. |
| `features` | array of unique ASCII strings / capabilities | Actual capabilities of that binary. Missing means empty; required feature then fails. |
| `binary` | string / selected executable identity | Runtime `--capabilities` role, such as `aether-runtime`; setup uses `core`. |
| `product_version` | nonempty string / release version | Display and provenance only, not the compatibility predicate. |
| `setup_schema_version` | integer / external setup schema | Current selected setup identity must equal `3`. |

For a `package-process-v1` contribution, use an owner that advertises the corresponding capability. Depending on the graph, the selected runtime may also require `managed-control-grants`, `managed-config-v1`, or `eos-gateway-client-v2`. Missing required features block launch. Check runtime health separately for readiness.

When a selected package declares `compatibility.required_owner_capabilities`, IsOS compares each EI or EOS requirement against the exact selected owner's capability reply. The manager supports `node-extensions-v1` for IsOS-owned configuration extensions; other unsupported external-node capability requirements remain rejected. A missing capability rejects the selected pin before launch. The declared IsOS version range is checked when the release is verified; it does not substitute for a selected owner's capability proof.

<a id="verification--diagnostic-fields"></a>

## Diagnostic fields

| Field | JSON type / unit | Purpose and validation |
| --- | --- | --- |
| `code` | stable string / failure | One of `reader_identity_invalid`, `reader_graph_unsupported`, `reader_type_unsupported`, `reader_feature_unsupported`, `reader_binary_mismatch`, `reader_package_pin_mismatch`. |
| `path` | JSON Pointer / graph field | Exact selected type/package or `/version`; selected child errors may use `/settings/role`. |
| `message` | bounded string / repair text | Sanitized action; no raw stderr, local paths, or secrets. |
| `stage` | `graph`, `package`, `reader`, `feature` / phase | Identifies the failed admission step. |
| `reader.core`, `.binary`, `.binary_sha256` | strings and optional 64-hex / selected binary | Exact selected owner, executable identity, and byte provenance. |
| `reader.requested` | object / requested claim | Applicable graph version, full type, feature, and exact package pin; inapplicable values are null. |
| `reader.supported` | object / advertised claims | Sorted graph versions, type versions, full IDs, and features; untrusted claims are empty arrays. |

[P01 frozen verification cases][doc:crates.isos.tests.fixtures.package-verification] · [Reader feature cases][doc:crates.isos.tests.fixtures.reader-features]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Server interfaces][doc:interfaces.servers]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/server</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EI server interfaces](ei.md)
  - [EOS server interfaces](eos.md)
  - [IsOS server interfaces](isos.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification]: <../../../crates/isos/tests/fixtures/package_verification/README.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../../../crates/isos/tests/fixtures/reader_features/README.md>
[doc:design.isos.pkg]: <../../specs/core/isos/packages.md>
[doc:interfaces.server.isos.packages-http-api]: <isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:interfaces.servers]: <../server.md>
[doc:packages]: <../../start/cli/packages.md>
[doc:project]: <../../../README.md>
[doc:sdk.package]: <../package.md>
[doc:sdk.package.verification:zh]: <../../../docs_cn/api/server/package-admission_cn.md>
<!-- doc-links:end -->
