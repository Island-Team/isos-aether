<a id="doc-nodes-eos-evidence"></a>

# Episode 记录器

[English][doc:node.eos-evidence.episode:en] | [系统架构][doc:system.overview] > Episode 记录器

**节点声明** [`recorder`](../../../../../crates/eos-builtin-nodes/evidence/episode/recorder.rs)

在归属方提供的本地存储中记录有界运行元数据。

这些节点仅通过 Rust 库按调用执行，无周期定时器。图部署拒绝此类节点，诊断为 `isolated_node_graph_runtime_unavailable`。 [直接调用的载体、时间校验和 Stop][doc:sdk.eos.library.isolated-eos-node-library]

节点无设置。调用方提供存储根目录、运行与 Episode 标识及 128–16,777,216 字节的预算。输入 `record` 携带 `evidence_record@v0.2`。超出预算时输出 `gap`（`gap_record@v0.2`），成功停止时返回 `episode`（`episode_reference@v0.2`）。

<a id="direct-only-episode-recorder"></a>

`eos.evidence.episode.recorder@v0.2` 的 `evidence_record@v0.2` 必须含 `run_id`、`record_id`、`source_time_ns`、`kind`（`sample`、`command`、`event`、`intervention`）及 `source_ref`；只携带元数据。重复 ID 或其他运行被拒绝。确认刷盘后，`episode_reference@v0.2` 返回运行、episode ID、记录数量和只追加 JSONL 字节的 SHA-256。`gap_record@v0.2` 报告运行、episode、正数丢失计数及 `byte_budget` 或 `write_failure`。写入失败会增加丢失计数、降低健康状态并返回错误。

## 负载 Schema 与有效示例

[注册表 Schema](../../../../../contract/foundation/schemas/node/payloads.json) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `evidence_record@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, record_id, source_ref` | nonempty string ≤128 | — | 运行、记录和来源身份 | 必填；无默认值 |
| `source_time_ns` | integer ≥0 | ns | 源时间戳 | 必填；无默认值 |
| `kind` | `sample`, `command`, `event`, or `intervention` | — | 记录类别 | 必填；无默认值 |

`run_id`、`record_id`、`source_ref`：非空字符串，各不超过 128 字符；`source_time_ns`：非负整数，单位 ns；`kind`：`sample`、`command`、`event` 或 `intervention`。

有效 JSON 负载：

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

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | 运行与已刷盘片段身份 | 必填；无默认值 |
| `record_count` | integer ≥0 | records | 已刷盘记录数 | 必填；无默认值 |
| `sha256` | 64 lowercase hex characters | — | 追加式 JSONL 字节摘要 | 必填；无默认值 |

`run_id`、`episode_id`：非空字符串，各不超过 128 字符；`record_count`：非负整数；`sha256`：64 位小写十六进制字符串。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "record_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

### `gap_record@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, episode_id` | nonempty string ≤128 | — | 运行与受影响片段身份 | 必填；无默认值 |
| `lost_count` | integer ≥1 | records | 丢失记录数 | 必填；无默认值 |
| `reason` | `byte_budget` or `write_failure` | — | 缺口原因 | 必填；无默认值 |

`run_id`、`episode_id`：非空字符串，各不超过 128 字符；`lost_count`：正整数；`reason`：`byte_budget` 或 `write_failure`。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "episode_id": "episode-001",
  "lost_count": 1,
  "reason": "byte_budget"
}
```

<!-- doc-links:start -->
[doc:node.eos-evidence.episode:en]: <../../../../../docs/specs/node/eos/evidence/episode.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
<!-- doc-links:end -->
