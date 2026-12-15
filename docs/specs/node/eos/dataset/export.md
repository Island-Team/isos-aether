# Export

[中文][doc:node.eos-dataset.export:zh] | [System architecture][doc:system.overview] | [`manifest`](../../../../../crates/eos-builtin-nodes/dataset/export/manifest.rs)

The built-in Rust node `eos.dataset.export.manifest@v0.2` writes a local dataset manifest from owner-authorized episode references.

## Ports

<a id="doc-nodes-eos-dataset"></a><a id="direct-only-manifest-export"></a>

The caller exchanges values through the Rust library. Catalog ports use `none` / `declaration`.

**`request`**, input, required for the call, declaration-only, `manifest_request@v0.2`\
Select episodes and record the split and label policy IDs.

**`manifest`**, output, direct reply, declaration-only, `dataset_manifest_reference@v0.2`\
Return the run, manifest ID, episode count and digest of the persisted bytes.

## Types

The linked contract owns JSON v1 encoding. Examples show values in protobuf text notation.

**`request`**, `manifest_request@v0.2`, [Registered payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string ≤128 | — | Authorized run identity | required; no default |
| `episodes` | array of 1–128 unique objects | episodes | Qualified episode selection | required; no default |
| `episodes[].episode_id` | nonempty string ≤128 | — | Episode identity | required per item; no default |
| `episodes[].record_count` | integer ≥0 | records | Expected record count | required per item; no default |
| `episodes[].sha256` | 64 lowercase hex characters | — | Expected episode digest | required per item; no default |
| `split_policy_id, label_policy_id` | nonempty string ≤64 | — | Split and label provenance policy IDs | required; no default |

```textproto
run_id: "run-001"
episodes {
  episode_id: "episode-001"
  record_count: 1
  sha256: "acb41937facb649e780f9b134bbb5811c02b44b2ed4fe9fb7f956654c6197b00"
}
split_policy_id: "default"
label_policy_id: "unlabelled"
```

**`manifest`**, `dataset_manifest_reference@v0.2`, [Registered payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, manifest_id` | nonempty string ≤128 | — | Run and written manifest identities | required; no default |
| `episode_count` | integer ≥1 | episodes | Included episode count | required; no default |
| `sha256` | 64 lowercase hex characters | — | Written manifest digest | required; no default |

```textproto
run_id: "run-001"
manifest_id: "manifest_024ba00c78dd9dd81dd8d0d3"
episode_count: 1
sha256: "024ba00c78dd9dd81dd8d0d3859caa393b197d6cca8c229be313c99e03bb9ed6"
```

## Limits and safety

The exporter runs on demand. Graph setup rejects it with `isolated_node_graph_runtime_unavailable`. Local Stop closes inputs. The last successful reference remains readable.

**`request`**. The run must match. Episode IDs must be unique and authorized, and each source file is bounded to 16,777,216 bytes. Missing files, malformed records, foreign runs, and mismatched digests or counts reject the request.

**`manifest`**. The split is deterministic (`train` or `test`). Identical input yields the same sorted manifest bytes and reference. Store and write errors return an error without a new reference. The policy IDs record provenance. The exporter creates no labels and uploads no data.

There are no graph settings. The caller supplies the storage root, run identity and authorized episode IDs.

## Links and verification

Check the declaration and the [manifest implementation](../../../../../crates/eos-builtin-nodes/dataset/export/manifest/runtime.rs). [Rust direct-call library][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-dataset.export:zh]: <../../../../../docs_cn/specs/node/eos/dataset/export_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
<!-- doc-links:end -->
