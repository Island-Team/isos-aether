# Memory

[中文][doc:node.ei-mission.memory:zh] | [Mission nodes][doc:nodes.ei.mission] | [`remember`](../../../../../ei/node/mission/memory/remember.py), [`recall`](../../../../../ei/node/mission/memory/recall.py)

The built-in `ei.mission.memory.remember@v0.2` and `ei.mission.memory.recall@v0.2` write and query typed references in an injected, bounded EI cognition store.

<a id="direct-memory"></a><a id="direct-call-memory"></a><a id="doc-sdk-ei-library-direct-call-memory"></a><a id="memory-memory-reference-payload-and-behavior"></a><a id="memory-reference-payload-and-behavior"></a><a id="memory-memoryreferencev02-schema"></a><a id="memory_referencev02-schema"></a><a id="memory-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-2"></a>

## Ports

Use in-process direct invocation. Call the appropriate input, then read the latest `output`. Graph validation rejects both nodes with `isolated_node_only`.

**`record`** on `remember`, input, direct-call argument, `memory_reference@v0.2`\
Stores a unique memory reference.

**`query`** on `recall`, input, direct-call argument, `memory_reference@v0.2`\
Looks up a record by ID and policy scope.

**`output`** on `remember`, output, direct read, `memory_reference@v0.2`\
Returns the accepted reference.

**`output`** on `recall`, output, direct read, `memory_reference@v0.2`\
Returns the stored reference.

## Types

The linked contracts own JSON serialization. The examples use protobuf text notation for the corresponding fields.

**`record`** on `remember`, `memory_reference@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

**`query`** on `recall`, `memory_reference@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

**`output`** on `remember`, `memory_reference@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

**`output`** on `recall`, `memory_reference@v0.2`. [EI direct payload definitions](../../../../../ei/node/node.py)

```textproto
source_id: "fixture-camera"
source_time: "2026-01-01T00:00:00+00:00"
sequence: 4
frame_id: "base_link"
record_id: "m1"
policy_id: "public"
digest: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

Every reference requires the shared attribution fields. `record_id` and `policy_id` are 1–128 characters each. `digest` is exactly 64 lowercase hexadecimal characters. Examples use the fixture clock. Update source time and expiry as applicable before a live call.

## Limits and safety

Stop closes input and confirms local quiescence. The direct host rejects wrong types, unknown settings, stale or future input and values exceeding 65,536 encoded bytes.

**`record`**. Duplicate IDs or an exhausted store reject the write.

**`query`**. A missing record or mismatched policy ID rejects the query.

**`output` on `remember`**. Read returns the last accepted reference without writing another record.

**`output` on `recall`**. Read returns the last accepted reference without repeating the query.

The direct host validates deadline, output budget, and call-rate settings. The `execution` field describes graph scheduling and the direct host rejects it.

### Settings

**`ei.mission.memory.remember@v0.2`**

<!-- ei-node:ei.mission.memory.remember@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `max_records` | integer | `32` | false | 1..256 |

<!-- ei-node:ei.mission.memory.remember@v0.2:settings:end -->

**`ei.mission.memory.recall@v0.2`**

<!-- ei-node:ei.mission.memory.recall@v0.2:settings:start -->

| Setting | Type / unit | Default | Required | Limits |
| --- | --- | --- | --- | --- |
| `execution` | object | See linked settings | false | [Queue, publication, and Stop limits][doc:sdk.ei.authoring.graph-connections-and-execution-settings] |
| `max_input_age_ms` | integer / ms | `5000` | false | 1..60000 |
| `frame_id` | string | — | false | — |
| `deadline_ms` | integer / ms | `1000` | false | 1..30000 |
| `max_output_bytes` | integer / byte | `65536` | false | 1..65536 |
| `max_rate_hz` | number / Hz | `20` | false | 1e-06..100 |
| `max_records` | integer | `32` | false | 1..256 |

<!-- ei-node:ei.mission.memory.recall@v0.2:settings:end -->

## Links and verification

Check the fixture inputs, output and Stop behavior in the [isolated node tests](../../../../../tests/ei/ei/test_isolated.py). [Direct-call rules][doc:node.ei-cognition.policy]

<!-- doc-links:start -->
[doc:node.ei-cognition.policy]: <../cognition/policy.md>
[doc:node.ei-mission.memory:zh]: <../../../../../docs_cn/specs/node/ei/mission/memory_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
