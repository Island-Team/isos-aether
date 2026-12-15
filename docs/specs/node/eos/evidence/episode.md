# Episode

[中文][doc:node.eos-evidence.episode:zh] | [System architecture][doc:system.overview] | [`recorder`](../../../../../crates/eos-builtin-nodes/evidence/episode/recorder.rs)

The built-in Rust node `eos.evidence.episode.recorder@v0.2` appends bounded run metadata to an owner-supplied local store.

## Ports

<a id="doc-nodes-eos-evidence"></a><a id="direct-only-episode-recorder"></a>

The caller exchanges values through the Rust library. Catalog ports use `none` / `declaration`.

**`record`**, input, required for the call, declaration-only, `evidence_record@v0.2`\
Append one metadata record to the run’s episode.

**`gap`**, output, direct reply, declaration-only, `gap_record@v0.2`\
Report the accumulated lost count on overflow.

**`episode`**, output, direct reply, declaration-only, `episode_reference@v0.2`\
Return the flushed episode reference from Stop.

## Types

The linked contract owns JSON v1 encoding. Examples show values in protobuf text notation.

**`record`**, `evidence_record@v0.2`, [Registered payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, record_id, source_ref` | nonempty string ≤128 | — | Run, record, and source identities | required; no default |
| `source_time_ns` | integer ≥0 | ns | Source timestamp | required; no default |
| `kind` | `sample`, `command`, `event`, or `intervention` | — | Record class | required; no default |

```textproto
run_id: "run-001"
record_id: "record-001"
source_time_ns: 1000000000
kind: "sample"
source_ref: "sample-001"
```

**`gap`**, `gap_record@v0.2`, [Registered payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | Run and affected episode identities | required; no default |
| `lost_count` | integer ≥1 | records | Number of lost records | required; no default |
| `reason` | `byte_budget` or `write_failure` | — | Gap cause | required; no default |

```textproto
run_id: "run-001"
episode_id: "episode-001"
lost_count: 1
reason: "byte_budget"
```

**`episode`**, `episode_reference@v0.2`, [Registered payload catalog](../../../../../contract/foundation/schemas/node/payloads.json)

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | Run and flushed episode identities | required; no default |
| `record_count` | integer ≥0 | records | Flushed record count | required; no default |
| `sha256` | 64 lowercase hex characters | — | Digest of append-only JSONL bytes | required; no default |

```textproto
run_id: "run-001"
episode_id: "episode-001"
record_count: 1
sha256: "acb41937facb649e780f9b134bbb5811c02b44b2ed4fe9fb7f956654c6197b00"
```

## Limits and safety

The recorder runs on demand. Graph setup rejects it with `isolated_node_graph_runtime_unavailable`. Successful local Stop confirms a flush, seals input and returns the digest of the append-only JSONL bytes.

**`record`**. Invalid or duplicate record IDs, invalid source references and foreign runs reject. A failed write increases the lost count, degrades health and returns an error.

**`gap`**. A record that would exceed the byte budget produces a `byte_budget` gap. The type also admits `write_failure`. A write failure in this runtime returns an error.

**`episode`**. A flush or digest failure returns an error. A successful reference reports the count of written records.

There are no graph settings. The caller supplies the storage root, run identity, episode ID and byte budget of 128–16,777,216 bytes.

## Links and verification

Check the declaration and the [recorder implementation](../../../../../crates/eos-builtin-nodes/evidence/episode/recorder/runtime.rs). [Rust direct-call library][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-evidence.episode:zh]: <../../../../../docs_cn/specs/node/eos/evidence/episode_cn.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture.md>
<!-- doc-links:end -->
