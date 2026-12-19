# Package release manifest

[中文][doc:sdk.package.manifest:zh] | [API][doc:interfaces] > Package release manifest

IsOS uses `release.json` to select an archive for the host, verify package files, and check declared requirements before owner admission. The manifest binds its archives and runtime contributions to one exact package release.

For SDK package authoring, edit `isos-package.toml` at the root of the package checkout. `isos pkg new` creates it. `isos pkg build` reads that source entry and writes `release.json` alongside the archive, recording the archive's size and SHA-256 after it is built. See the [package source entry][doc:sdk.package.scaffolds] for the editable fields.

<a id="release"></a><a id="release--package-release-contract"></a><a id="doc-sdk-package-package-release-contract"></a>

## Example release manifest

The MuJoCo checkout used here builds through its own `build.sh`, which calls `tools/bundle.py` to write the same release format. This JSON excerpt follows the generated MuJoCo `0.2.8` manifest. The node and service declarations are abridged. The commit, digests, and archive size are placeholders. Installation uses the complete generated manifest and its matching archive.

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.4",
  "id": "island/mujoco-sim",
  "version": "0.2.8",
  "kind": "backend",
  "source_commit": "0000000000000000000000000000000000000000",
  "description": "MuJoCo robot hardware: native and isolated RoboCasa services",
  "license": "Apache-2.0",
  "source_url": "https://github.com/Island-Team/isos-mujoco-sim",
  "release_url": "https://github.com/Island-Team/isos-mujoco-sim/releases/tag/v0.2.8",
  "contracts": ["mujoco-v2", "isos.package-lineage.v1", "isos.package-uuid.1a3400de-5895-41a4-b9c7-bb7588820a33"],
  "compatibility": {
    "isos_min_inclusive": "0.2.2",
    "isos_max_exclusive": "0.3.0",
    "required_owner_capabilities": [{"owner": "isos", "capability": "package-service-v1"}, {"owner": "eos", "capability": "native-plugin-v2"}]
  },
  "node_contributions": {
    "node_types": [{"id": "eos.hardware.camera.device@v0.2"}],
    "libraries": [{"path": "lib/libmujoco-eos-node.so", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
    "runtime_services": [{"id": "native", "entrypoint": "bin/eos-mujoco-sim"}, {"id": "robocasa", "entrypoint": "bin/robocasa-worker"}]
  },
  "package_config": {
    "descriptor": "config/package-config.json",
    "descriptor_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
    "template": "config/package.toml",
    "template_sha256": "0000000000000000000000000000000000000000000000000000000000000000"
  },
  "adapters": [{"family": "mujoco-v2", "library": "lib/libmujoco-eos-node.so", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
  "assets": [{"name": "mujoco-sim-v0.2.8-linux-x86_64.tar.gz", "os": "linux", "arch": "x86_64", "libc": "glibc>=2.39", "url": "https://github.com/Island-Team/isos-mujoco-sim/releases/download/v0.2.8/mujoco-sim-v0.2.8-linux-x86_64.tar.gz", "size_bytes": 1, "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}]
}
```

## Field reference

**Release identity**

- `contract` is the required string `isos.package@v1`.
- `schema_version` is the required string selecting the manifest rules. The reader accepts release schemas `0.2.0` through `0.2.4`. To replace a schema `0.1.0` release, build a new archive and manifest under the current schema, then select the new exact release in the graph. See [version compatibility][doc:versions.current-version-identities] for current reader support.
- `id` is the required stable `namespace/name` package ID.
- `version` is the required exact release version string. IsOS resolves releases by `{id,version}`.
- `kind` is a required bounded catalog class string used for discovery.
- `source_commit` is the required 40-hex Git commit that records build provenance.
- `description` is an optional catalog description string.
- `license` is an optional license string.
- `source_url` is an optional source repository URL string.
- `release_url` is an optional release page URL string.
- `contracts` is an optional array of contract identity strings and defaults to empty. Owners still check admission. See the lineage rules below for lineage tokens.

**Compatibility and contributions**

- `compatibility` is an optional object. When declared, IsOS rejects installed builds outside its bounds.
- `compatibility.isos_min_inclusive` is the inclusive lower SemVer bound as a string.
- `compatibility.isos_max_exclusive` is the exclusive upper SemVer bound as a string.
- `compatibility.required_owner_capabilities[]` contains unique `{owner,capability}` pairs. The `owner` is `isos`, `ei`, or `eos` and must advertise the named `capability` before launch.
- `compatibility.python_versions[]` lists unique supported CPython minor versions from `3.10` through `3.14`. An omitted field preserves legacy compatibility. `compatibility.python_tested_versions[]` lists the subset exercised by the authoring SDK export.
- `compatibility.system_profiles[]` lists unique supported Ubuntu release profiles (`ubuntu-22.04` through `ubuntu-26.10`) or the reserved `macos` placeholder. The selected host must match a declared profile. macOS execution remains unavailable.
- `node_contributions` is the [contribution object][doc:sdk.package.contributions] used for Apply and Run. IsOS validates its structure and ownership.
- `node_contributions.node_types[].id` identifies a registered type. A selected type needs a full declaration in the verified release before Apply, Run, or Restart. Historical releases remain readable, with verified type declarations required for Apply.
- `node_contributions.libraries[].path` names a package-relative shared library.
- `node_contributions.libraries[].sha256` binds the exact library bytes.
- `node_contributions.runtime_services[].id` identifies a service. A full service declaration identifies eligible types, which are registered through `node_types`.
- `node_contributions.runtime_services[].entrypoint` is the package-relative executable path.
- `package_config` optionally binds the files for [package configuration][doc:sdk.package.configuration].
- `package_config.descriptor` names the package-relative JSON form descriptor.
- `package_config.descriptor_sha256` binds the descriptor bytes.
- `package_config.template` names the package-relative TOML template.
- `package_config.template_sha256` binds the template bytes.
- `adapters[]` is an optional adapter array. The selected owner admits each adapter.
- `adapters[].family` identifies the adapter family.
- `adapters[].library` names a package-relative library.
- `adapters[].sha256` binds the library bytes.

**Archive assets**

- `assets` is an array. Archive installation requires an asset matching the host.
- `assets[].name` is an optional asset name string.
- `assets[].os` is the required target OS string.
- `assets[].arch` is the required target architecture string.
- `assets[].libc` is an optional host libc requirement string.
- `assets[].url` is the required archive download URL string.
- `assets[].size_bytes` is the required compressed archive length in bytes.
- `assets[].sha256` is the required archive SHA-256. IsOS checks the length and digest after downloading.

## Additional manifest rules

A release with extension-bearing node types must use manifest schema `0.2.2` through `0.2.4` and require `node-extensions-v1` for each affected type core in `compatibility.required_owner_capabilities`. Schema `0.2.2` requires strict node extension admission: older managers reject the unsupported manifest schema before they can ignore unknown declaration fields. The capability check additionally prevents a new configuration contract from reaching an unsupported owner; see [node extensions][doc:sdk.node.versioned-node-extensions]. Keep legacy deployments on their original exact pins.

**Dependencies.** Schema `0.2.3` accepts up to 256 exact `{id,version}` pins. Schema `0.2.4` requires `{id,version,uuid}` for every dependency, with an exact SemVer version and lowercase canonical UUIDv4. The parent release declares its own UUID in `contracts` and includes the digest-bound lineage file. IsOS rejects duplicate dependency IDs and UUIDs, self-dependencies, cycles and version conflicts. For a UUID-bearing dependency, IsOS reuses a matching verified local release or resolves it from the selected signed Package Center index. A missing UUID pin cannot trigger a source build or a legacy catalog fetch. Dependencies default to an empty array. For signed UUID-store installation, a historical ID requires the selected version 2 Center’s signed name and release bindings for the declared UUID and version. The manager records the canonical destination on the installed parent receipt and preserves the authored dependency in the release manifest.

**Complete graphs.** Schemas `0.2.3` and `0.2.4` support optional `graphs` arrays, which default to empty. `graphs[]` contains at most 64 records with unique deployment-safe `id`, `description` (at most 1024 UTF-8 bytes), package-relative `path` and 64-hex `sha256`. Paths must be contained regular files without symlinks or empty, `.` or `..` components. Graph imports verify the digest, supported graph format and package references, with a 1 MiB graph bound. Graphs are complete draft contributions, separate from reusable node sets. Imports preserve their bytes and never overwrite an existing pool name or grant Apply/Run authority.

**Generated package catalog.** Guided builds include `generated/catalog.json` in the payload. The archive digest in `release.json` binds the index. Archives without an index use the inline release contributions. When present, the index is a JSON object of at most 64 KiB and requires inline `node_contributions`. Guided Build writes `contract: "isos.package-catalog@v3"`, required `node_types`, `types`, `type_usage`, and `foundation_catalog` references, and an optional `proto_sources` array that defaults to empty. For a superseded generated catalog, review the package lock again, build a new exact package release, and update saved graph pins to that release. The foundation reference identifies `generated/foundation-catalog.json`, the ProtoJSON representation of the shared type heads and node port profiles. Verify recomputes it from the registered datatypes and node declarations. With a reviewed plain Protobuf lock, the index also includes `plain_catalog`, an array of digest-bound JSON references under `generated/proto/`. The index there points to the reviewed lock, type heads, schemas, and descriptors. Verification checks the exported schemas, descriptors, and locked public port profiles against the release contributions. The usage reference names `generated/type-usage.json`, an object up to 4 MiB keyed by the exact datatype IDs used by the package’s declared graph ports. Each entry records the node type, port name, and input or output direction. Verification recomputes it from the node catalog. Standalone datatype exports remain available in `types.json`. Extra fields and explicit null are invalid. Each file reference has a package-relative `path` and a 64-character lowercase hexadecimal `sha256`. The node reference names a nested `node-types.json`. The manager owns that filename at the archive root. The type reference names `types.json`. Both files are JSON arrays of at most 4 MiB each. IsOS verifies their exact bytes and checks that their entries and order match `node_contributions.node_types` and `node_contributions.data_types`.

The catalog can retain up to 128 referenced UTF-8 `.proto` files, each at most 1 MiB. Reference paths are distinct and use only ASCII letters, digits, dots, underscores, hyphens and path separators, with a 240-byte limit. They resolve to regular files inside the payload, with symlinks, empty components, `.` and `..` rejected. Installation verifies the retained source bytes by digest and records the selected archive and payload digests in the receipt. The node and datatype declarations still pass existing owner admission checks.

**Optional lineage claim.** A release can declare `isos.package-lineage.v1` in `contracts` and include `package-lineage.json` at the root of every asset. This JSON object has exactly `contract` (the same identity), `id`, exact `version` string (both match the release), and `uuid` (a lowercase canonical UUIDv4 kept across releases). The manifest binds this file through the selected archive SHA-256. For a local link, the receipt binds it through the verified payload fingerprint. IsOS verifies the file and exposes `package_uuid` through installed inventory. Refreshing a source slot with a recorded UUID requires the same UUID. Saved graph pins retain exact `{id,version}`. Schema `0.2.4` additionally checks each dependency’s UUID. Publisher authorization and catalog trust remain independent of the claim. Existing releases without this declaration retain their current behavior and older readers can consume the unchanged package envelope.

New scaffolds also advertise `isos.package-uuid.<uuid>` in `contracts`. IsOS compares this claim with the digest-bound lineage file. A participating Package Center can compare the advertised UUID with its registered publisher binding before publication. Installed archives with only the original lineage token are still readable. See [graph lineage bindings][doc:sdk.node.requirements] for pinning a verified release closure.

**Historical receipt.** An approved adoption of a legacy manifest uses its unchanged release bytes and installs a schema 4 UUID receipt. The receipt adds `historical_attestation_sha256`, the digest of the manager-owned `historical-attestation.json` file. This sidecar retains the exact signed historical proof and the Center public key. Offline verification checks the proof signature and pin against the stored UUID authority, receipt and manifest. When a legacy payload has an embedded UUID claim, it must match the reviewed UUID. Adoption leaves the original release schema, archive content and named receipt intact. See [package operations][doc:packages] for reviewed acquisition.

**Center authority continuity.** The `isos.package-origin-transfer@v1` signing payload contains `uuid`, positive `sequence`, `previous_sha256`, `from`, `to` and `releases`, alongside `contract`. Each authority object contains the source ID and lowercase SHA-256 `key_id` of its raw Ed25519 public key. The release map associates each exact published version with the canonical verified manifest SHA-256. Keep every previously committed release at its original digest and include every release issued by the outgoing Center. IsOS reports the digest as `receipt_manifest_sha256` for compatible signed index manifests and `release_sha256` on installed receipts. Start with sequence 1 and a null predecessor. Later payloads use the prior accepted proof digest and the next sequence.

Handoffs carrying reviewed historical releases use `isos.package-origin-transfer@v2` with the same fields and an additional required `historical_reviews` map. Each key is an exact version already present in `releases`. Each value is the lowercase SHA-256 of compact JSON with sorted keys containing exactly `id`, `version`, `uuid`, `manifest_sha256`, `review_id` and `evidence_sha256` from the approved binding. The original manifest is covered by its digest. All later handoffs preserve the accepted map. Version 1 readers reject version 2, and version 1 remains available for handoffs without review commitments.

Sign the exact UTF-8 payload bytes with both keys. Supply the padded standard base64 `payload`, `from_signature` and `to_signature`, with lowercase hexadecimal `from_public_key` and `to_public_key`, in a JSON envelope. The proof digest reported by IsOS hashes the compact envelope serialized in that order of fields `payload`, `from_public_key`, `to_public_key`, `from_signature`, `to_signature`. A proof cannot return authority to a retired source-and-key pair. IsOS verifies the chain against the UUID store's original trust root and retains it in the authority record. Transferred stores require a reader that supports authority record schema 2. See package operations for approval and recovery of exact graph bindings.

Keep the UUID when moving a checkout or contributing to the upstream package from a clone. Assign an independent fork its own package ID and UUID. IsOS records the verified UUID in the private checkout binding. See package operations for moving a registered checkout.

**Disk bounds.** Each asset may declare `unpacked_size_bytes`, an unsigned byte upper bound enforced during extraction. Omission means unknown, not zero. Installation previews aggregate downloads and available space; installed and peak disk bounds are unknown if any selected archive lacks a bound. Source build disk use is unknown. Dependency resolution and the complete download/disk preview precede approval; the approval digest binds the selected plan.

Schema `0.2.1` adds `node_contributions.runtime_services[]` and `package_config`. Each service declares an ID, package-relative entrypoint, bounded arguments (supported `${socket}` and declared resource placeholders expand), configuration service type, and contributed node type IDs. `package_config` binds a package-relative JSON descriptor and TOML template with SHA-256 digests. The descriptor contract is `isos.package-config@v1`, schema `0.1.0`; its `package`, `host`, and `services.<instance>` sections carry typed fields and bilingual labels and descriptions. Local TOML is stored per deployment and exact package pin outside the verified archive. Saving an unchanged configuration does not create a new revision; a rejected edit preserves the saved revision. The HTTP `packages/config` endpoint returns descriptor, TOML, parsed values, and revision; revision-checked `PUT` saves, and `packages/config/validate` checks without saving.

A release may contain owner-defined opaque metadata only inside a bounded owner extension. IsOS never interprets that metadata as scene, device, library, or adapter authority. The owning core validates its semantics before declaring readiness. The [process contract][doc:sdk.package.generic-process-contribution] defines the generic contribution fields.

The package ID is a stable `namespace/name`; the version is an exact pin. A new version gets its own receipt and payload, so installing it does not replace older pins or rewrite saved graphs. Package kind and publisher name do not select a runtime parser. A contributed node type's core prefix and declared owner must agree; a managed process runs under its own core's `process` layer. Historical receipts remain readable, while a cross-owner process placement is rejected at admission.

<!-- doc-links:start -->
[doc:interfaces]: <../../api.md>
[doc:packages]: <../../start/packages.md>
[doc:sdk.node.requirements]: <../node/saved-instances.md#doc-sdk-node-requirements>
[doc:sdk.node.versioned-node-extensions]: <../node/declaration.md#doc-sdk-node-versioned-node-extensions>
[doc:sdk.package.configuration]: <configuration.md>
[doc:sdk.package.contributions]: <contributions.md>
[doc:sdk.package.generic-process-contribution]: <contributions.md#doc-sdk-package-generic-process-contribution>
[doc:sdk.package.manifest:zh]: <../../../docs_cn/api/package/manifest_cn.md>
[doc:sdk.package.scaffolds]: <scaffolds.md>
[doc:versions.current-version-identities]: <../../../README.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
