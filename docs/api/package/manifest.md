# Package release manifest

[中文][doc:sdk.package.manifest:zh] · [Package overview][doc:sdk.package]

Start here to declare an exact release, its assets, provenance and dependencies.

<a id="release"></a><a id="release--package-release-contract"></a><a id="doc-sdk-package-package-release-contract"></a>

`isos.package@v1` is the active IsOS contribution identity. Release schema `0.2.4` adds UUID-bearing dependencies. The official Package Center exchanges only schema `0.2.4` manifests. For local and independent-source verification, releases with earlier supported schemas `0.2.3`, `0.2.2`, `0.2.1`, `0.2.0`, and `0.1.0` retain their existing pin semantics. `node_contributions` declares registered node types, Linux `.so` libraries, external interfaces, routes, processes, resources, data types, and node sets. IsOS reads a release only through an exact `{id,version}` pin. A selected package type must be declared in that verified release before Apply, Run, or Restart; a runtime service list alone does not register a type. Historical releases with general EOS hardware names remain readable, but Apply requires an actual verified type declaration.

A release with extension-bearing node types must use manifest schema `0.2.2` through `0.2.4` and require `node-extensions-v1` for each affected type core in `compatibility.required_owner_capabilities`. Schema `0.2.2` requires strict node extension admission: older managers reject the unsupported manifest schema before they can ignore unknown declaration fields. The capability check additionally prevents a new configuration contract from reaching an unsupported owner; see [node extensions][doc:sdk.node.versioned-node-extensions]. Keep legacy deployments on their original exact pins.

| Field | Type / unit | Purpose and validation | Absence/default |
| --- | --- | --- | --- |
| `contract` | string / identity | Must equal `isos.package@v1`. | Required. |
| `schema_version` | string / version | Use `0.2.4` for UUID-bearing dependencies. Earlier supported schemas are `0.2.3`, `0.2.2`, `0.2.1`, `0.2.0`, and `0.1.0`. | Required. |
| `id`, `version` | strings / exact package pin | Canonical package ID and exact release version; never infer latest. | Required. |
| `kind` | string / catalog class | Bounded stable descriptor for discovery; it is metadata and does not select behavior or a parser. | Required. |
| `source_commit` | 40-hex string / Git commit | Publisher provenance; independent of payload digest. | Required. |
| `description`, `license`, `source_url`, `release_url` | strings / display or URL | Catalog metadata only; cannot grant runtime capability. | Optional, absent. |
| `contracts` | string array / identities | Declared external capabilities; owner admission still verifies them. | Optional, empty. |
| `compatibility` | object / qualification bounds | `isos_min_inclusive` and `isos_max_exclusive` are SemVer bounds; `required_owner_capabilities[]` contains unique `{owner,capability}` pairs for `isos`, `ei`, or `eos`. IsOS rejects an incompatible installed build; the selected owner must advertise required capabilities before launch. | Optional for existing releases. |
| `node_contributions` | object / declarations | Types, libraries, processes, data types, routes, bridges, and node sets; IsOS validates structure and ownership. | Required for Apply/Run. |
| `assets` | array / candidate artifacts | Host-matched, bounded download candidates with URL, byte length, and SHA-256. | Required for archive install. |

**Dependencies.** Schema `0.2.3` accepts up to 256 exact `{id,version}` pins. Schema `0.2.4` requires `{id,version,uuid}` for every dependency, with an exact SemVer version and lowercase canonical UUIDv4. The parent release declares its own UUID in `contracts` and includes the digest-bound lineage file. IsOS rejects duplicate dependency IDs and UUIDs, self-dependencies, cycles and version conflicts. For a UUID-bearing dependency, IsOS reuses a matching verified local release or resolves it from the selected signed Package Center index. A missing UUID pin cannot trigger a source build or a legacy catalog fetch. Dependencies default to an empty array. For signed UUID-store installation, a historical ID requires the selected version 2 Center’s signed name and release bindings for the declared UUID and version. The manager records the canonical destination on the installed parent receipt and preserves the authored dependency in the release manifest.

**Complete graphs.** Schemas `0.2.3` and `0.2.4` support optional `graphs` arrays, which default to empty. `graphs[]` contains at most 64 records with unique deployment-safe `id`, `description` (at most 1024 UTF-8 bytes), package-relative `path` and 64-hex `sha256`. Paths must be contained regular files without symlinks or empty, `.` or `..` components. Graph imports verify the digest, supported graph format and package references, with a 1 MiB graph bound. Graphs are complete draft contributions, separate from reusable node sets. Imports preserve their bytes and never overwrite an existing pool name or grant Apply/Run authority.

**Optional lineage claim.** A release can declare `isos.package-lineage.v1` in `contracts` and include `package-lineage.json` at the root of every asset. This JSON object has exactly `contract` (the same identity), `id`, numeric `version` (both match the release), and `uuid` (a lowercase canonical UUIDv4 kept across releases). The manifest binds this file through the selected archive SHA-256. For a local link, the receipt binds it through the verified payload fingerprint. IsOS verifies the file and exposes `package_uuid` through installed inventory. Refreshing a source slot with a recorded UUID requires the same UUID. Saved graph pins retain exact `{id,version}`. Schema `0.2.4` additionally checks each dependency’s UUID. Publisher authorization and catalog trust remain independent of the claim. Existing releases without this declaration retain their current behavior and older readers can consume the unchanged package envelope.

New scaffolds also advertise `isos.package-uuid.<uuid>` in `contracts`. IsOS compares this claim with the digest-bound lineage file. A participating Package Center can compare the advertised UUID with its registered publisher binding before publication. Installed archives with only the original lineage token are still readable. See [graph lineage bindings][doc:sdk.node.requirements] for pinning a verified release closure.

**Historical receipt.** An approved adoption of a legacy manifest uses its unchanged release bytes and installs a schema 4 UUID receipt. The receipt adds `historical_attestation_sha256`, the digest of the manager-owned `historical-attestation.json` file. This sidecar retains the exact signed historical proof and the Center public key. Offline verification checks the proof signature and pin against the stored UUID authority, receipt and manifest. When a legacy payload has an embedded UUID claim, it must match the reviewed UUID. Adoption leaves the original release schema, archive content and named receipt intact. See [package operations][doc:packages] for acquisition and migration.

**Center authority continuity.** The `isos.package-origin-transfer@v1` signing payload contains `uuid`, positive `sequence`, `previous_sha256`, `from`, `to` and `releases`, alongside `contract`. Each authority object contains the source ID and lowercase SHA-256 `key_id` of its raw Ed25519 public key. The release map associates each exact published version with the canonical verified manifest SHA-256. Keep every previously committed release at its original digest and include every release issued by the outgoing Center. IsOS reports the digest as `receipt_manifest_sha256` for compatible signed index manifests and `release_sha256` on installed receipts. Start with sequence 1 and a null predecessor. Later payloads use the prior accepted proof digest and the next sequence.

Handoffs carrying reviewed historical releases use `isos.package-origin-transfer@v2` with the same fields and an additional required `historical_reviews` map. Each key is an exact version already present in `releases`. Each value is the lowercase SHA-256 of compact JSON with sorted keys containing exactly `id`, `version`, `uuid`, `manifest_sha256`, `review_id` and `evidence_sha256` from the approved binding. The original manifest is covered by its digest. All later handoffs preserve the accepted map. Version 1 readers reject version 2, and version 1 remains available for handoffs without review commitments.

Sign the exact UTF-8 payload bytes with both keys. Supply the padded standard base64 `payload`, `from_signature` and `to_signature`, with lowercase hexadecimal `from_public_key` and `to_public_key`, in a JSON envelope. The proof digest reported by IsOS hashes the compact envelope serialized in that order of fields `payload`, `from_public_key`, `to_public_key`, `from_signature`, `to_signature`. A proof cannot return authority to a retired source-and-key pair. IsOS verifies the chain against the UUID store's original trust root and retains it in the authority record. Transferred stores require a reader that supports authority record schema 2. See [package operations][doc:packages] for approval and recovery of exact graph bindings.

Keep the UUID when moving a checkout or contributing to the upstream package from a clone. Assign an independent fork its own package ID and UUID. IsOS records the verified UUID in the private checkout binding. See [package operations][doc:packages] for moving a registered checkout.

**Disk bounds:** Each asset may declare `unpacked_size_bytes`, an unsigned byte upper bound enforced during extraction. Omission means unknown, not zero. Installation previews aggregate downloads and available space; installed and peak disk bounds are unknown if any selected archive lacks a bound. Source build disk use is unknown. Dependency resolution and the complete download/disk preview precede approval; the approval digest binds the selected plan.

Schema `0.2.1` adds `node_contributions.runtime_services[]` and `package_config`. Each service declares an ID, package-relative entrypoint, bounded arguments (supported `${socket}` and declared resource placeholders expand), configuration service type, and contributed node type IDs. `package_config` binds a package-relative JSON descriptor and TOML template with SHA-256 digests. The descriptor contract is `isos.package-config@v1`, schema `0.1.0`; its `package`, `host`, and `services.<instance>` sections carry typed fields and bilingual labels and descriptions. Local TOML is stored per deployment and exact package pin outside the verified archive. Saving an unchanged configuration does not create a new revision; a rejected edit preserves the saved revision. The HTTP `packages/config` endpoint returns descriptor, TOML, parsed values, and revision; revision-checked `PUT` saves, and `packages/config/validate` checks without saving.

A release may contain owner-defined opaque metadata only inside a bounded owner extension. IsOS never interprets that metadata as scene, device, library, or adapter authority. The owning core validates its semantics before declaring readiness. The [process contract][doc:sdk.package.generic-process-contribution] defines the generic contribution fields.

The package ID is a stable `namespace/name`; the version is an exact pin. A new version gets its own receipt and payload, so installing it does not replace older pins or rewrite saved graphs. Package kind and publisher name do not select a runtime parser. A contributed node type's core prefix and declared owner must agree; a managed process runs under its own core's `process` layer. The narrowly supported IsOS external UI worker instead uses the `isos/ui` placement described in [process contributions][doc:sdk.package.generic-process-contribution]. Historical receipts remain readable, while a cross-owner process placement is rejected at admission.

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/sample-a",
  "kind": "component",
  "version": "1.2.3",
  "source_commit": "0000000000000000000000000000000000000000",
  "node_contributions": {
    "node_types": [],
    "libraries": [],
    "port_routes": [],
    "bridge_adapters": [],
    "processes": [],
    "node_sets": []
  },
  "assets": [{"os": "linux", "arch": "x86_64", "url": "https://github.com/vendor/sample-a/releases/download/v1.2.3/sample-a.tar.gz", "size_bytes": 1, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]
}
```

This envelope illustrates the field structure. Replace placeholder provenance, asset metadata and digests with real values; add the selected type and its implementation contributions before graph admission. The [CLI publication procedure][doc:design.isos.pkg] is separate from package admission.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/package</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Develop an external package](authoring.md)
  - [Package payload bindings](bindings.md)
  - [Package configuration and checkers](configuration.md)
  - [Package contributions](contributions.md)
  - [Minimal native release example](native-example.md)
  - [Source build and checked publication](qualification.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.pkg]: <../../specs/core/isos/packages.md>
[doc:packages]: <../../start/cli/packages.md>
[doc:project]: <../../../README.md>
[doc:sdk.node.requirements]: <../node/saved-instances.md#doc-sdk-node-requirements>
[doc:sdk.node.versioned-node-extensions]: <../node/declaration.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package]: <../package.md>
[doc:sdk.package.generic-process-contribution]: <contributions.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.manifest:zh]: <../../../docs_cn/api/package/manifest_cn.md>
<!-- doc-links:end -->
