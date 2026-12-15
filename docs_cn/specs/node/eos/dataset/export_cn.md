# 导出

[English][doc:node.eos-dataset.export:en] | [系统架构][doc:system.overview] | [`manifest`](../../../../../crates/eos-builtin-nodes/dataset/export/manifest.rs)

内置 Rust 节点 `eos.dataset.export.manifest@v0.2` 根据所有者授权的回合引用写入本地数据集清单。

## 端口

<a id="doc-nodes-eos-dataset"></a><a id="direct-only-manifest-export"></a>

调用方通过 Rust 库交换数据。目录端口使用 `none` / `declaration`。

**`request`**，输入，调用必需，仅声明，`manifest_request@v0.2`\
选择回合并记录划分策略与标签策略标识。

**`manifest`**，输出，直接返回，仅声明，`dataset_manifest_reference@v0.2`\
返回运行、清单标识、回合数和持久化字节的摘要。

## 类型

所链接的契约定义 JSON v1 编码。示例使用 protobuf 文本记法展示取值。

**`request`**，`manifest_request@v0.2`，[注册载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id` | nonempty string ≤128 | — | 已授权运行身份 | 必填；无默认值 |
| `episodes` | array of 1–128 unique objects | episodes | 已验证片段选择 | 必填；无默认值 |
| `episodes[].episode_id` | nonempty string ≤128 | — | 片段身份 | 每项必填；无默认值 |
| `episodes[].record_count` | integer ≥0 | records | 预期记录数 | 每项必填；无默认值 |
| `episodes[].sha256` | 64 lowercase hex characters | — | 预期片段摘要 | 每项必填；无默认值 |
| `split_policy_id, label_policy_id` | nonempty string ≤64 | — | 划分与标签来源策略 ID | 必填；无默认值 |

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

**`manifest`**，`dataset_manifest_reference@v0.2`，[注册载荷目录](../../../../../contract/foundation/schemas/node/payloads.json)

| 字段 | 类型及校验 | 单位 | 用途 | 缺省及兼容规则 |
| --- | --- | --- | --- | --- |
| `run_id, manifest_id` | nonempty string ≤128 | — | 运行与已写入清单身份 | 必填；无默认值 |
| `episode_count` | integer ≥1 | episodes | 所含片段数 | 必填；无默认值 |
| `sha256` | 64 lowercase hex characters | — | 已写入清单摘要 | 必填；无默认值 |

```textproto
run_id: "run-001"
manifest_id: "manifest_024ba00c78dd9dd81dd8d0d3"
episode_count: 1
sha256: "024ba00c78dd9dd81dd8d0d3859caa393b197d6cca8c229be313c99e03bb9ed6"
```

## 限制与安全

导出器按调用执行。图设置以 `isolated_node_graph_runtime_unavailable` 拒绝此类型。本地 Stop 关闭输入，仍可读取最近一次成功结果。

**`request`**。运行标识必须匹配。回合标识须唯一且已获授权，每个源文件上限为 16,777,216 字节。文件缺失、记录无效、运行不匹配或摘要、计数不符时拒绝请求。

**`manifest`**。采用确定性的划分（`train` 或 `test`）。相同输入生成相同的经过排序的清单字节与引用。存储或写入错误返回错误，不产生新的引用。策略标识记录来源。导出器不创建标签、不上传数据。

没有图设置。调用方提供存储根目录、运行标识和已授权的回合标识。

## 链接与验证

检查声明和[清单实现](../../../../../crates/eos-builtin-nodes/dataset/export/manifest/runtime.rs)。[Rust 直接调用库][doc:sdk.eos.library.isolated-eos-node-library]

<!-- doc-links:start -->
[doc:node.eos-dataset.export:en]: <../../../../../docs/specs/node/eos/dataset/export.md>
[doc:sdk.eos.library.isolated-eos-node-library]: <../../../core/eos/library_cn.md#doc-sdk-eos-library-isolated-eos-node-library>
[doc:system.overview]: <../../../../architecture_cn.md>
<!-- doc-links:end -->
