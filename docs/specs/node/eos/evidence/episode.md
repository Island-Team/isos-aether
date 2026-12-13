<a id="doc-nodes-eos-evidence"></a>

# Episode recorder

[中文][doc:node.eos-evidence.episode:zh] | [System architecture][doc:system.overview] > Episode recorder

**Node declarations** [`recorder`](../../../../../crates/eos-builtin-nodes/evidence/episode/recorder.rs)

Record bounded run metadata in an owner-supplied local store.

These nodes execute on demand through the Rust library and declare no periodic rate. Graph setup rejects these types with `isolated_node_graph_runtime_unavailable`. [Direct-call carrier, timing and Stop][doc:sdk.eos.library.isolated-eos-node-library]

The node has no settings. The caller supplies the storage root, run and episode identities, and a byte budget of 128–16,777,216 bytes. Input `record` carries `evidence_record@v0.2`. Overflow emits `gap` (`gap_record@v0.2`), and successful Stop returns `episode` (`episode_reference@v0.2`).

<a id="direct-only-episode-recorder"></a>

For `eos.evidence.episode.recorder@v0.2`, `evidence_record@v0.2` requires `run_id`, `record_id`, `source_time_ns`, `kind` (`sample`, `command`, `event`, `intervention`), and `source_ref`; it carries metadata only. Duplicate IDs and foreign runs reject. After confirmed flush, `episode_reference@v0.2` returns the run, episode ID, record count, and SHA-256 of append-only JSONL bytes. `gap_record@v0.2` reports run, episode, positive lost count, and `byte_budget` or `write_failure`. A write failure increases the lost count, degrades health and returns an error.

## Payload schemas and valid examples

### `evidence_record@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, record_id, source_ref` | nonempty string ≤128 | — | Run, record, and source identities | required; no default |
| `source_time_ns` | integer ≥0 | ns | Source timestamp | required; no default |
| `kind` | `sample`, `command`, `event`, or `intervention` | — | Record class | required; no default |

`run_id`, `record_id`, `source_ref`: nonempty strings ≤128; `source_time_ns`: nonnegative integer nanoseconds; `kind`: `sample`, `command`, `event`, or `intervention`.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "record_id": "record-001",
  "source_time_ns": 1000000000,
  "kind": "sample",
  "source_ref": "sample-001"
}
```

### `episode_reference@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | Run and flushed episode identities | required; no default |
| `record_count` | integer ≥0 | records | Flushed record count | required; no default |
| `sha256` | 64 lowercase hex characters | — | Digest of append-only JSONL bytes | required; no default |

`run_id`, `episode_id`: nonempty strings ≤128; `record_count`: nonnegative integer; `sha256`: 64 lowercase hexadecimal characters.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "record_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

### `gap_record@v0.2`

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | Run and affected episode identities | required; no default |
| `lost_count` | integer ≥1 | records | Number of lost records | required; no default |
| `reason` | `byte_budget` or `write_failure` | — | Gap cause | required; no default |

`run_id`, `episode_id`: nonempty strings ≤128; `lost_count`: positive integer; `reason`: `byte_budget` or `write_failure`.

A valid JSON payload:

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "lost_count": 1,
  "reason": "byte_budget"
}
```

<!-- doc-links:start -->
[doc:node.eos-evidence.episode:zh]: <../../../../../docs_cn/specs/node/eos/evidence/episode_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
<!-- doc-links:end -->
