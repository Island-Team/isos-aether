<a id="doc-nodes-eos-dataset"></a>

# 数据集清单导出器

[English][doc:node.eos-dataset.export:en] | [系统架构][doc:system.overview] > 数据集清单导出器

**节点声明** [`manifest`](../../../../../crates/eos-builtin-nodes/dataset/export/manifest.rs)

根据授权的 Episode 引用生成清单。

这些节点仅通过 Rust 库按调用执行，无周期定时器。图部署拒绝此类节点，诊断为 `isolated_node_graph_runtime_unavailable`。 [直接调用的载体、时间校验和 Stop][doc:sdk.eos.library.isolated-eos-node-library]

节点无设置。调用方提供存储根目录、运行标识和获授权的 Episode 标识。输入 `request` 携带 `manifest_request@v0.2`，输出 `manifest` 携带 `dataset_manifest_reference@v0.2`。

<a id="direct-only-manifest-export"></a>

`eos.dataset.export.manifest@v0.2` 的 `manifest_request@v0.2` 必须含 `run_id`、一个或多个包含 `episode_id`、`record_count`、`sha256` 的引用，以及 `split_policy_id` 和 `label_policy_id`。导出器检查归属方授权集合、记录运行与模式、字节摘要和数量，生成确定性的 `train` 或 `test` 分组。`dataset_manifest_reference@v0.2` 返回运行、清单 ID、episode 数量和 SHA-256。相同输入得到相同的字节和引用。策略 ID 只记录标签来源；不会生成标签或上传数据。

## 负载 Schema 与有效示例

[注册表 Schema](../../../../../contract/foundation/schemas/node/payloads.json) 要求下列字段全部存在，并拒绝未知字段；数值必须为有限值。

### `manifest_request@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string ≤128 | — | 已授权运行身份 | 必填；无默认值 |
| `episodes` | array of 1–128 unique objects | episodes | 已验证片段选择 | 必填；无默认值 |
| `episodes[].episode_id` | nonempty string ≤128 | — | 片段身份 | 每项必填；无默认值 |
| `episodes[].record_count` | integer ≥0 | records | 预期记录数 | 每项必填；无默认值 |
| `episodes[].sha256` | 64 lowercase hex characters | — | 预期片段摘要 | 每项必填；无默认值 |
| `split_policy_id, label_policy_id` | nonempty string ≤64 | — | 划分与标签来源策略 ID | 必填；无默认值 |

`run_id`：非空字符串，不超过 128 字符；`episodes`：1–128 个互不重复的对象，每个对象包含非空 `episode_id`（不超过 128 字符）、非负 `record_count` 和 64 位小写十六进制 `sha256`；`split_policy_id`、`label_policy_id`：非空字符串，各不超过 64 字符。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "episodes": [{"episode_id": "episode-001", "record_count": 1, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],
  "split_policy_id": "default",
  "label_policy_id": "unlabelled"
}
```

### `dataset_manifest_reference@v0.2`

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, manifest_id` | nonempty string ≤128 | — | 运行与已写入清单身份 | 必填；无默认值 |
| `episode_count` | integer ≥1 | episodes | 所含片段数 | 必填；无默认值 |
| `sha256` | 64 lowercase hex characters | — | 已写入清单摘要 | 必填；无默认值 |

`run_id`、`manifest_id`：非空字符串，各不超过 128 字符；`episode_count`：正整数；`sha256`：64 位小写十六进制字符串。

有效 JSON 负载：

```json
{
  "run_id": "run-001",
  "manifest_id": "manifest-001",
  "episode_count": 1,
  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
}
```

<!-- doc-links:start -->
[doc:node.eos-dataset.export:en]: <../../../../../docs/specs/node/eos/dataset/export.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
<!-- doc-links:end -->
