<a id="doc-nodes-eos-dataset"></a>

# Dataset manifest exporter

[中文][doc:node.eos-dataset.export:zh] | [System architecture][doc:system.overview] > Dataset manifest exporter

**Node declarations** [`manifest`](../../../../../crates/eos-builtin-nodes/dataset/export/manifest.rs)

Build manifests from authorized episode references.

These nodes execute on demand through the Rust library and declare no periodic rate. Graph setup rejects these types with `isolated_node_graph_runtime_unavailable`. [Direct-call carrier, timing and Stop][doc:sdk.eos.library.isolated-eos-node-library]

The node has no settings. The caller supplies the storage root, run identity and authorized episode IDs. Input `request` carries `manifest_request@v0.2` and output `manifest` carries `dataset_manifest_reference@v0.2`.

<a id="direct-only-manifest-export"></a>

For `eos.dataset.export.manifest@v0.2`, `manifest_request@v0.2` requires `run_id`, one or more episode references with `episode_id`, `record_count`, and `sha256`, plus `split_policy_id` and `label_policy_id`. The exporter checks owner authorization, record run and schema, changed bytes and count, then writes a deterministic `train` or `test` split. `dataset_manifest_reference@v0.2` returns run, manifest ID, episode count, and SHA-256. Identical input yields identical bytes and reference. Policy IDs record label provenance; no labels are created and no data are uploaded.

## Payload schemas and valid examples

### `manifest_request@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string ≤128 | — | Authorized run identity | required; no default |
| `episodes` | array of 1–128 unique objects | episodes | Qualified episode selection | required; no default |
| `episodes[].episode_id` | nonempty string ≤128 | — | Episode identity | required per item; no default |
| `episodes[].record_count` | integer ≥0 | records | Expected record count | required per item; no default |
| `episodes[].sha256` | 64 lowercase hex characters | — | Expected episode digest | required per item; no default |
| `split_policy_id, label_policy_id` | nonempty string ≤64 | — | Split and label provenance policy IDs | required; no default |

`run_id`: nonempty string ≤128; `episodes`: 1–128 unique objects, each with nonempty `episode_id` ≤128, nonnegative `record_count`, and 64-character lowercase hexadecimal `sha256`; `split_policy_id`, `label_policy_id`: nonempty strings ≤64.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "episodes": [{"episode_id": "episode-001", "record_count": 1, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],
  "split_policy_id": "default",
  "label_policy_id": "unlabelled"
}
```

### `dataset_manifest_reference@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, manifest_id` | nonempty string ≤128 | — | Run and written manifest identities | required; no default |
| `episode_count` | integer ≥1 | episodes | Included episode count | required; no default |
| `sha256` | 64 lowercase hex characters | — | Written manifest digest | required; no default |

`run_id`, `manifest_id`: nonempty strings ≤128; `episode_count`: positive integer; `sha256`: 64 lowercase hexadecimal characters.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "manifest_id": "manifest-001",
  "episode_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<!-- doc-links:start -->
[doc:node.eos-dataset.export:zh]: <../../../../../docs_cn/specs/node/eos/dataset/export_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
<!-- doc-links:end -->
