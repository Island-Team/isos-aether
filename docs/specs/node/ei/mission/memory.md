# Direct-call memory

[中文][doc:node.ei-mission.memory:zh] | [Mission nodes][doc:nodes.ei.mission] > Direct-call memory

**Node declarations** [`remember`](../../../../../ei/node/mission/memory/remember.py), [`recall`](../../../../../ei/node/mission/memory/recall.py)

The memory nodes write and query typed record references in an injected cognitive store.

<a id="direct-memory"></a><a id="direct-call-memory"></a><a id="doc-sdk-ei-library-direct-call-memory"></a>

| Node type | Input port | Output type | Availability |
| --- | --- | --- | --- |
| `ei.mission.memory.remember@v0.2` | `record`: `memory_reference@v0.2` | `memory_reference@v0.2` | Bounded injected cognitive store. |
| `ei.mission.memory.recall@v0.2` | `query`: `memory_reference@v0.2` | `memory_reference@v0.2` | Bounded injected cognitive store. |

Both nodes are direct-call only; graph validation rejects them with `isolated_node_only`. They do not issue actuator commands.

<a id="memory-memory-reference-payload-and-behavior"></a><a id="memory-reference-payload-and-behavior"></a>

## Memory reference payload and behavior

`memory_reference@v0.2` uses the shared attribution fields plus `record_id` and `policy_id` (each 1–128 characters) and lowercase SHA-256 `digest`. A query must match the stored policy ID. The store remains EI cognition state, separate from EOS physical datasets. `max_records` defaults to 32 (1–256). `max_input_age_ms` defaults to 5000 (1–60000); `frame_id` constrains the input frame. Unknown settings, wrong types, stale or future source times, and payloads over 65,536 bytes reject. `read` returns the last typed output without invoking work; `health` includes generation and source time; `stop` closes input and confirms local quiescence.

<a id="memory-memoryreferencev02-schema"></a><a id="memory_referencev02-schema"></a>

### `memory_reference@v0.2` schema

| Field | JSON type / unit | Purpose | Absence / validation |
| --- | --- | --- | --- |
| `record_id` | string / — | Record identity. | Required; 1–128 characters. |
| `policy_id` | string / — | Policy scope for recall. | Required; 1–128 characters; must match stored record for a query. |
| `digest` | string / — | Declared content SHA-256. | Required; exactly 64 lowercase hexadecimal characters. |

At the [fixture](../../../../../tests/ei/ei/test_isolated.py) time `2026-01-01T00:00:00+00:00`, both `record` and matching `query` use:

```json
{
  "source_id": "fixture-camera",
  "source_time": "2026-01-01T00:00:00+00:00",
  "sequence": 4,
  "frame_id": "base_link",
  "record_id": "m1",
  "policy_id": "public",
  "digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<a id="memory-invocation-carrier-and-timing"></a><a id="invocation-carrier-and-timing-2"></a>
Invocation and timing follow the [common direct-call rules][doc:node.ei-cognition.policy].

## Registered settings

The tables come from the registered declarations. Every type uses the output port name `output`. The inherited `execution` object describes graph scheduling. The direct host rejects that key. The direct host validates `deadline_ms`, `max_output_bytes` and `max_rate_hz`; enforcement of those limits belongs to the policy handlers.

### `ei.mission.memory.remember@v0.2`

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

### `ei.mission.memory.recall@v0.2`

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

<!-- doc-links:start -->
[doc:node.ei-cognition.policy]: <../cognition/policy.md>
[doc:node.ei-mission.memory:zh]: <../../../../../docs_cn/specs/node/ei/mission/memory_cn.md>
[doc:nodes.ei.mission]: <../mission.md>
[doc:sdk.ei.authoring.graph-connections-and-execution-settings]: <../../../core/ei/node-sdk.md#doc-sdk-ei-authoring-graph-connections-and-execution-settings>
<!-- doc-links:end -->
